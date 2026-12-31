//! `Capability.System.IO.readDirectoryEntries`, with every read of the
//! directory answered by hand. A real host does not fail a later read on
//! request, and does not say how many reads it was asked for.

use std::path::Path;

use ken_elaborator::NumericLitVal;
use ken_interp::{apply, eval, ConsoleIds, EvalStore, EvalVal};
use ken_kernel::{GlobalId, Term};

/// The function under test, and the answers the rows give it. The names in a
/// batch are its only `Bytes`.
const PROGRAM: &str = r#"
import Capability.System.IO (DirectoryListing, readDirectoryEntries)

proc read_all (dir : DirectoryHandle) (doublings : Nat)
    : HostIO FullAccess DirectoryListing visits [FS] =
  readDirectoryEntries FullAccess dir doublings

fn entry (name : Bytes) : DirEntry = DirEntry.MkDirEntry name FileKind.KFile

fn batch (entries : List DirEntry) : Result ResourceError DirectoryProgress =
  Ok ResourceError DirectoryProgress (DirectoryProgress.DirectoryEntries entries)

const two : Result ResourceError DirectoryProgress =
  batch (Cons DirEntry (entry b"a") (Cons DirEntry (entry b"b") (Nil DirEntry)))

const three : Result ResourceError DirectoryProgress =
  batch
    (Cons DirEntry (entry b"c")
      (Cons DirEntry (entry b"d") (Cons DirEntry (entry b"e") (Nil DirEntry))))

const end : Result ResourceError DirectoryProgress =
  Ok ResourceError DirectoryProgress DirectoryProgress.DirectoryEnd

const failure : Result ResourceError DirectoryProgress =
  Err ResourceError DirectoryProgress (ResourceError.ResourceHostIO IOError.IsDirectory)

const none : Nat = Zero

const one : Nat = Suc none

const second : Nat = Suc one

const third : Nat = Suc second
"#;

struct Reader {
    env: ken_elaborator::ElabEnv,
    ids: ConsoleIds,
    store: EvalStore,
}

impl Reader {
    fn new() -> Self {
        let roots = [Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/packages")
            .canonicalize()
            .unwrap()];
        let mut env = ken_elaborator::ElabEnv::new().expect("prelude");
        env.elaborate_module_from_roots(&roots, "Capability.System.IO")
            .expect("the package loads from the catalog root");
        env.elaborate_file(PROGRAM).expect("the program elaborates");
        let ids = ConsoleIds::from_elab(&env.prelude_env).expect("Console ABI");
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        for (id, literal) in &env.num_values {
            let value = match literal {
                NumericLitVal::Int(value) => EvalVal::from(value.clone()),
                NumericLitVal::Str(value) => EvalVal::Str(value.clone()),
                NumericLitVal::Bytes(value) => EvalVal::Bytes(value.clone()),
                _ => continue,
            };
            store.num_values.insert(*id, value);
        }
        Reader { env, ids, store }
    }

    fn id(&self, name: &str) -> GlobalId {
        *self
            .env
            .globals
            .get(name)
            .unwrap_or_else(|| panic!("no global {name}"))
    }

    fn global(&mut self, name: &str) -> EvalVal {
        let term = Term::const_(self.id(name), vec![]);
        eval(&[], &term, &self.env.env, &mut self.store)
    }

    fn apply(&mut self, head: EvalVal, arg: EvalVal) -> EvalVal {
        apply(head, arg, &self.env.env, &mut self.store)
    }

    /// Reads with the bound named `doublings`, answering each read with the
    /// next of `answers`. Returns how it ended with the names in order, and
    /// how many reads were made.
    fn read<'a>(
        &mut self,
        doublings: &str,
        answers: impl IntoIterator<Item = &'a str>,
    ) -> (String, usize) {
        let mut answers = answers.into_iter();
        let head = self.global("read_all");
        // The handle only goes into the operation, which nothing here runs.
        let head = self.apply(head, EvalVal::Neutral);
        let doublings = self.global(doublings);
        let mut tree = self.apply(head, doublings);
        let mut reads = 0;
        loop {
            let EvalVal::Ctor { id, args, .. } = tree else {
                panic!("an effect tree: {tree:?}");
            };
            if id == self.ids.ret_id {
                return (self.describe(args.last().unwrap()), reads);
            }
            assert_eq!(id, self.ids.vis_id);
            let mut operation = args[self.ids.params_len].clone();
            let next = args[self.ids.params_len + 1].clone();
            loop {
                let EvalVal::Ctor { id, args, .. } = &operation else {
                    panic!("an operation: {operation:?}");
                };
                if [self.env.prelude_env.inl_id, self.env.prelude_env.inr_id].contains(id) {
                    operation = args.last().unwrap().clone();
                    continue;
                }
                assert_eq!(
                    *id, self.env.prelude_env.private_fs_read_directory_batch_id,
                    "only reads of the directory are answered here"
                );
                break;
            }
            reads += 1;
            let answer = answers
                .next()
                .unwrap_or_else(|| panic!("read {reads} was not expected"));
            let answer = self.global(answer);
            tree = self.apply(next, answer);
        }
    }

    fn describe(&self, listing: &EvalVal) -> String {
        let EvalVal::Ctor { id, .. } = listing else {
            panic!("a listing: {listing:?}");
        };
        let ending = [
            "DirectoryListed",
            "DirectoryUnreadable",
            "DirectoryExceeded",
        ]
        .into_iter()
        .find(|name| *id == self.id(&format!("Capability.System.IO.{name}")))
        .unwrap_or_else(|| panic!("a listing: {listing:?}"));
        let mut text = ending.to_owned();
        self.names(listing, &mut text);
        if self.holds(listing, "IOError.IsDirectory") {
            text.push_str(" IsDirectory");
        }
        text
    }

    /// Adds the names in `value`, from left to right.
    fn names(&self, value: &EvalVal, text: &mut String) {
        match value {
            EvalVal::Bytes(name) => {
                text.push(' ');
                text.push_str(std::str::from_utf8(name).unwrap());
            }
            EvalVal::Ctor { args, .. } => args.iter().for_each(|arg| self.names(arg, text)),
            _ => {}
        }
    }

    fn holds(&self, value: &EvalVal, constructor: &str) -> bool {
        matches!(value, EvalVal::Ctor { id, args, .. }
            if *id == self.id(constructor) || args.iter().any(|arg| self.holds(arg, constructor)))
    }
}

/// Promise class: durable invariant (the package's contract).
///
/// MEASURED: the ending, the names in order and the number of reads, for
/// chosen answers and bounds. CLAIMED: each answer is used once and in order;
/// the read stops at the end and at a failure, and does not try again; with
/// `doublings` d and no end it makes exactly 2^d reads. Neither a failure nor
/// a reached bound looks like a complete listing, and both keep the names read
/// before. THE GAP: the answers are made by hand; the test file of the same name
/// in `ken-cli` reads a real directory in both lanes.
#[test]
fn every_answer_is_used_once_and_only_the_end_makes_a_listing() {
    let mut reader = Reader::new();
    let rows: [(&str, &[&str], &str); 9] = [
        ("none", &["end"], "DirectoryListed"),
        (
            "second",
            &["two", "three", "end"],
            "DirectoryListed a b c d e",
        ),
        (
            "second",
            &["three", "two", "two", "end"],
            "DirectoryListed c d e a b a b",
        ),
        ("third", &["failure"], "DirectoryUnreadable IsDirectory"),
        (
            "third",
            &["two", "three", "failure"],
            "DirectoryUnreadable a b c d e IsDirectory",
        ),
        ("none", &["two"], "DirectoryExceeded a b"),
        ("one", &["two", "three"], "DirectoryExceeded a b c d e"),
        (
            "second",
            &["two", "three", "three", "two"],
            "DirectoryExceeded a b c d e c d e a b",
        ),
        (
            "third",
            &["two", "two", "two", "two", "two", "two", "two", "two"],
            "DirectoryExceeded a b a b a b a b a b a b a b a b",
        ),
    ];
    let mut wrong = Vec::new();
    for (doublings, answers, expected) in rows {
        let (found, reads) = reader.read(doublings, answers.iter().copied());
        if found != expected || reads != answers.len() {
            wrong.push(format!(
                "{doublings} {answers:?}: {found} after {reads} reads"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
