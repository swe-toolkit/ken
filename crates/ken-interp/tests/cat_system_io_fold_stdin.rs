//! `Capability.System.IO.foldStdin`, with every read of standard input answered
//! by hand. A real host does not say how many reads it was asked for.

use std::path::Path;

use ken_elaborator::NumericLitVal;
use ken_interp::{apply, eval, ConsoleIds, EvalStore, EvalVal};
use ken_kernel::{GlobalId, Term};

/// The function under test, a loop of the same kind with a small bound, and the
/// answers the rows give. The state is the chunks so far, joined by dots.
const PROGRAM: &str = r#"
import Capability.System.IO
  (Again, Done, FileFold, InputChunk, InputEnd, InputFailed, InputOctets, Turn, foldStdin,
   readStdinChunk, repeat_turns)

import Capability.Process.Exit (host_bind, host_pure)

fn joined (seen : Bytes) (chunk : Bytes) : Bytes =
  bytes_concat seen (bytes_concat chunk b".")

proc fold_all : HostIO FullAccess (FileFold Bytes) visits [Console] =
  foldStdin FullAccess Bytes b"" joined

proc one_turn (seen : Bytes) : HostIO FullAccess (Turn Bytes Bytes) visits [Console] =
  host_bind FullAccess InputChunk (Turn Bytes Bytes) (readStdinChunk FullAccess)
    (\chunk. host_pure FullAccess (Turn Bytes Bytes) (match chunk {
      InputEnd |-> Done Bytes Bytes seen;
      InputFailed _ |-> Done Bytes Bytes seen;
      InputOctets octets |-> Again Bytes Bytes (joined seen octets)
    }))

proc four_turns : HostIO FullAccess (Turn Bytes Bytes) visits [Console] =
  repeat_turns FullAccess Bytes Bytes one_turn (Suc (Suc Zero)) b""

fn chunk (octets : Bytes) : Result IOError ReadResult =
  Ok IOError ReadResult (ReadResult.Chunk octets)

const ab : Result IOError ReadResult = chunk b"ab"

const c : Result IOError ReadResult = chunk b"c"

const end : Result IOError ReadResult = Ok IOError ReadResult ReadResult.Eof

const failure : Result IOError ReadResult = Err IOError ReadResult IOError.IsDirectory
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

    /// Runs `program`, answering each read with the next of `answers`. Returns
    /// how it ended with the state reached, and how many reads were made.
    fn read<'a>(
        &mut self,
        program: &str,
        answers: impl IntoIterator<Item = &'a str>,
    ) -> (String, usize) {
        let mut answers = answers.into_iter();
        let mut tree = self.global(program);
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
                    *id, self.ids.read_id,
                    "only reads of standard input are answered here"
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

    /// The constructor of `ended`, the state it carries, and the reason.
    fn describe(&self, ended: &EvalVal) -> String {
        let EvalVal::Ctor { id, .. } = ended else {
            panic!("a fold or a turn: {ended:?}");
        };
        let ending = [
            "FileFolded",
            "FileUnreadable",
            "FileExceeded",
            "Again",
            "Done",
        ]
        .into_iter()
        .find(|name| *id == self.id(&format!("Capability.System.IO.{name}")))
        .unwrap_or_else(|| panic!("a fold or a turn: {ended:?}"));
        let mut text = ending.to_owned();
        self.states(ended, &mut text);
        if self.holds(ended, "IOError.IsDirectory") {
            text.push_str(" IsDirectory");
        }
        text
    }

    /// Adds the octets in `value`, from left to right.
    fn states(&self, value: &EvalVal, text: &mut String) {
        match value {
            EvalVal::Bytes(state) => {
                text.push(' ');
                text.push_str(std::str::from_utf8(state).unwrap());
            }
            EvalVal::Ctor { args, .. } => args.iter().for_each(|arg| self.states(arg, text)),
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
/// MEASURED: how the fold ended, its state and the number of reads, for chosen
/// answers; and the same for the loop under a bound of four turns. CLAIMED: the
/// loop makes one read for each answer and takes the answers in order; the end
/// and a failure each stop it at once; a failure keeps the state of the chunks
/// before it; and with d doublings and no end it makes exactly 2^d turns. THE
/// GAP: the answers are made by hand; `ken-cli`'s `cat_system_io_fold_file`
/// reads real inputs. `foldStdin`'s own bound of 2^54 reads is never reached.
#[test]
fn every_answer_is_folded_once_and_a_failure_keeps_the_state() {
    let mut reader = Reader::new();
    let rows: [(&str, &[&str], &str); 8] = [
        ("fold_all", &["end"], "FileFolded "),
        ("fold_all", &["ab", "end"], "FileFolded ab."),
        ("fold_all", &["ab", "c", "ab", "end"], "FileFolded ab.c.ab."),
        ("fold_all", &["failure"], "FileUnreadable  IsDirectory"),
        (
            "fold_all",
            &["c", "ab", "failure"],
            "FileUnreadable c.ab. IsDirectory",
        ),
        ("four_turns", &["ab", "c", "c", "ab"], "Again ab.c.c.ab."),
        ("four_turns", &["ab", "c", "end"], "Done ab.c."),
        ("four_turns", &["ab", "c", "c", "end"], "Done ab.c.c."),
    ];
    let mut wrong = Vec::new();
    for (program, answers, expected) in rows {
        let (found, reads) = reader.read(program, answers.iter().copied());
        if found != expected || reads != answers.len() {
            wrong.push(format!(
                "{program} {answers:?}: {found} after {reads} reads"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
