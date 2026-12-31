//! `Capability.System.IO.foldFile` when a read fails and a release then fails
//! too. No host makes a buffer's release fail, so this test answers each
//! operation of `foldFile`'s own effect tree by hand.

use std::path::Path;

use ken_elaborator::capabilities::{Cap, AUTH_FULL_ACCESS};
use ken_interp::eval::type_value_slots;
use ken_interp::{apply, eval, ConsoleIds, EvalStore, EvalVal};
use ken_kernel::Term;

struct Fold {
    env: ken_elaborator::ElabEnv,
    ids: ConsoleIds,
    store: EvalStore,
}

const READ_ERROR: &str = "IOError.IsDirectory";
const RELEASE_ERROR: &str = "IOError.BrokenPipe";

/// The two brackets of `foldFile`, and whether each one's release fails.
#[derive(Clone, Copy, Debug)]
struct Releases {
    buffer_fails: bool,
    file_fails: bool,
}

impl Fold {
    fn new() -> Self {
        let roots = [Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/packages")
            .canonicalize()
            .unwrap()];
        let mut env = ken_elaborator::ElabEnv::new().expect("prelude");
        env.elaborate_module_from_roots(&roots, "Capability.System.IO")
            .expect("the package loads from the catalog root");
        env.elaborate_file(
            "import Capability.System.IO (FileFold, foldFile)\n\
             fn keep (seen : Bytes) (chunk : Bytes) : Bytes = chunk\n\
             proc fold_one (cap : Cap FullAccess) (path : Bytes) \
               : HostIO FullAccess (FileFold Bytes) visits [FS] = \
               foldFile FullAccess Bytes cap path path keep\n",
        )
        .expect("the fold elaborates");
        let ids = ConsoleIds::from_elab(&env.prelude_env).expect("Console ABI");
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        for (id, literal) in &env.num_values {
            use ken_elaborator::NumericLitVal;
            let value = match literal {
                NumericLitVal::Int(value) => EvalVal::from(value.clone()),
                NumericLitVal::Str(value) => EvalVal::Str(value.clone()),
                NumericLitVal::Bytes(value) => EvalVal::Bytes(value.clone()),
                _ => continue,
            };
            store.num_values.insert(*id, value);
        }
        Fold { env, ids, store }
    }

    fn id(&self, name: &str) -> ken_kernel::GlobalId {
        *self.env.globals.get(name).unwrap_or_else(|| {
            let leaf = name.rsplit('.').next().unwrap();
            let near = self.env.globals.keys().filter(|key| key.contains(leaf));
            panic!("no global {name}; near it: {:?}", near.collect::<Vec<_>>())
        })
    }

    fn apply_all(&mut self, head: EvalVal, args: impl IntoIterator<Item = EvalVal>) -> EvalVal {
        args.into_iter().fold(head, |head, arg| {
            apply(head, arg, &self.env.env, &mut self.store)
        })
    }

    fn constructor(&mut self, name: &str, args: impl IntoIterator<Item = EvalVal>) -> EvalVal {
        let term = Term::constructor(self.id(name), vec![]);
        let head = eval(&[], &term, &self.env.env, &mut self.store);
        self.apply_all(head, args)
    }

    fn is(&self, value: &EvalVal, name: &str) -> bool {
        matches!(value, EvalVal::Ctor { id, .. } if *id == self.id(name))
    }

    /// `ResourceHostIO cause`, the form of a failed read or release.
    fn host_error(&mut self, cause: &str) -> EvalVal {
        let cause = self.constructor(cause, []);
        self.constructor("ResourceError.ResourceHostIO", [cause])
    }

    /// Runs the fold on hand-made answers. The one read gives `read`, a failing
    /// release gives `RELEASE_ERROR`, and everything else succeeds. Returns the
    /// `FileFold` and how many releases ran.
    fn run(&mut self, read: Result<&str, &str>, releases: Releases) -> (EvalVal, usize) {
        let fold = Term::const_(self.id("fold_one"), vec![]);
        let fold = eval(&[], &fold, &self.env.env, &mut self.store);
        let cap = EvalVal::Cap(Cap::mint(AUTH_FULL_ACCESS, "FS"));
        let mut tree = self.apply_all(fold, [cap, EvalVal::Bytes(b"operand".to_vec())]);
        let mut released = 0;
        loop {
            let EvalVal::Ctor { id, args, .. } = tree else {
                panic!("the fold is an effect tree: {tree:?}");
            };
            if id == self.ids.ret_id {
                return (args.last().unwrap().clone(), released);
            }
            assert_eq!(id, self.ids.vis_id);
            let (family, op) = (args[1].clone(), args[self.ids.params_len].clone());
            let next = args[self.ids.params_len + 1].clone();
            let answer_type = self.apply_all(family, [op.clone()]);
            let result = self.id("Result");
            let types = type_value_slots(&answer_type, result, &self.env.env)
                .unwrap_or_else(|| panic!("an operation answers with a Result: {op:?}"));

            let mut inner = op;
            while matches!(&inner, EvalVal::Ctor { id, .. }
                if [self.env.prelude_env.inl_id, self.env.prelude_env.inr_id].contains(id))
            {
                let EvalVal::Ctor { args, .. } = inner else {
                    unreachable!()
                };
                inner = args.last().unwrap().clone();
            }
            // The operations are private, so their names are gone by now.
            let EvalVal::Ctor { id: operation, .. } = inner else {
                panic!("an operation: {inner:?}");
            };
            let answer = if operation == self.env.prelude_env.private_fs_read_next_id {
                match read {
                    Ok(progress) => Ok(self.constructor(progress, [])),
                    Err(cause) => Err(self.host_error(cause)),
                }
            } else if operation == self.env.prelude_env.private_bracket_release_id
                || operation == self.env.prelude_env.private_resource_release_id
            {
                released += 1;
                let EvalVal::Ctor { args, .. } = &inner else {
                    unreachable!()
                };
                let buffer = args.iter().any(|arg| self.is(arg, "ResourceKind.Buffer"));
                let file = args.iter().any(|arg| self.is(arg, "ResourceKind.FsHandle"));
                assert!(buffer != file, "a release names its kind: {inner:?}");
                if (buffer && releases.buffer_fails) || (file && releases.file_fails) {
                    Err(self.host_error(RELEASE_ERROR))
                } else {
                    Ok(self.constructor("MkUnit", []))
                }
            } else {
                // An acquisition. Nothing below reads the resource itself.
                assert!(
                    operation == self.env.prelude_env.private_fs_open_id
                        || operation == self.env.prelude_env.private_buffer_allocate_id,
                    "an operation this test does not answer: {inner:?}"
                );
                Ok(EvalVal::Neutral)
            };
            let (name, payload) = match answer {
                Ok(payload) => ("Ok", payload),
                Err(payload) => ("Err", payload),
            };
            let answer = self.constructor(name, types.into_iter().chain([payload]));
            tree = self.apply_all(next, [answer]);
        }
    }

    /// The outcome's constructor, and the cause inside a `ResourceHostIO`.
    fn describe(&self, outcome: &EvalVal) -> String {
        if self.is(outcome, "Capability.System.IO.FileFolded") {
            return "folded".to_owned();
        }
        let payload = |value: &EvalVal, name: &str| match value {
            EvalVal::Ctor { args, .. } if self.is(value, name) => args.last().unwrap().clone(),
            other => panic!("expected {name}: {other:?}"),
        };
        let reason = payload(outcome, "Capability.System.IO.FileUnreadable");
        let EvalVal::Ctor { args, .. } = outcome else {
            unreachable!()
        };
        // The one read gives no octets, so the state is still the initial one.
        assert!(
            matches!(&args[args.len() - 2], EvalVal::Bytes(state) if state == b"operand"),
            "the state before the failure: {outcome:?}"
        );
        let cause = payload(&reason, "ResourceError.ResourceHostIO");
        let named = [READ_ERROR, RELEASE_ERROR]
            .into_iter()
            .find(|name| self.is(&cause, name))
            .unwrap_or_else(|| panic!("neither injected cause: {cause:?}"));
        format!("unreadable: {named}")
    }
}

/// Promise class: durable invariant (the package's contract for `foldFile`).
///
/// MEASURED: the outcome for a failed and a completed read, with each of the
/// two releases failing or not. CLAIMED: both bodies hand a read error to
/// their bracket as the body's error, so no release error replaces it. The
/// rows with a completed read show that each injected release failure does
/// reach the outcome. THE GAP: the answers are made by hand; the handoff's
/// `strace` table shows the file's release on a real host.
#[test]
fn a_read_error_survives_a_failed_release_of_either_resource() {
    let mut fold = Fold::new();
    let read_error = format!("unreadable: {READ_ERROR}");
    let release_error = format!("unreadable: {RELEASE_ERROR}");
    let mut wrong = Vec::new();
    for (buffer_fails, file_fails) in [(false, false), (true, false), (false, true), (true, true)] {
        let releases = Releases {
            buffer_fails,
            file_fails,
        };
        let completed = if buffer_fails || file_fails {
            &*release_error
        } else {
            "folded"
        };
        for (read, expected) in [
            (Err(READ_ERROR), &*read_error),
            (Ok("ReadProgress.ReadEof"), completed),
        ] {
            let (outcome, released) = fold.run(read, releases);
            assert_eq!(released, 2, "both resources are released: {releases:?}");
            let found = fold.describe(&outcome);
            if found != expected {
                wrong.push(format!("{read:?} {releases:?}: {found}, not {expected}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
