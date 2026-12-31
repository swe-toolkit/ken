//! LANG-NATIVE-RESULT-WRITTEN-AT-EACH-READ-GROWS-THE-BUILD: a fold over a tree that the
//! source writes out is unrolled by the native build. A child's result that can fault was
//! written again at each place that reads it, with the results of its own children in it,
//! so the build grew several times with each level.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3 and `45-native-backend.md` section 4;
//! Architect evt_3w55dz1y07fqr.
//!
//! **Promise classes.** That both lanes end alike, and that the object grows with the tree,
//! are durable invariants. Each status is a normative compatibility vector: a leaf divides
//! 60 by its number, a zero there is a fault.
//!
//! **MEASURED:** the exit status of both lanes; the size of the object for trees of three
//! depths; that a build ends within a limit of processor time that work which doubles at
//! each of 24 levels exceeds. **CLAIMED:** a result that every run of a place reads is
//! written once there, also under a call, and a fault is seen by the runs that read it and
//! by no other. **THE GAP:** a result that some arms read and others don't, or that each of
//! two arguments may read, is written once and still computed at each read. If no
//! definition can give the answer, it is also written at each read.
#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The largest build here takes about 10 s in an unoptimized `ken`.
const SECONDS: libc::rlim_t = 120;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ rest ↦ add_int 1 (count rest) }

fn value (o : Option Int) : Int = match o { None ↦ 5; Some v ↦ v }

data T = Leaf Int | Node Int (List T)
";

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

/// A node with key `key` and these children.
fn node(key: &str, children: &[String]) -> String {
    let list = children
        .iter()
        .rev()
        .fold("(Nil T)".to_owned(), |rest, child| {
            format!("(Cons T {child} {rest})")
        });
    format!("(Node {key} {list})")
}

/// A tree in which each node has `children` children. `a` is the number of operands.
fn tree(levels: usize, children: usize) -> String {
    let leaf = "(Leaf (add_int a 2))".to_owned();
    (0..levels).fold(leaf, |below, level| {
        node(
            &format!("(add_int a {})", level % 4),
            &vec![below; children],
        )
    })
}

/// `arm` is the fold's arm for a node with key `k`, first child `p` and rest `more`.
fn fold(arm: &str, tree: &str) -> String {
    let arm = arm
        .replace("$p", "(recursive result for p)")
        .replace("$more", "(recursive result for more)");
    whole(&format!(
        "fn cost (t : T) : Int = match t {{ Leaf j ↦ div_int 60 j; Node k c ↦ match c {{ Nil ↦ 0;
  Cons p more ↦ mod_int ({arm}) 97 }} }}

fn answer (a : Int) : Int = cost {tree}"
    ))
}

/// The program whose exit status is 100 and the `answer` for the number of operands.
fn whole(functions: &str) -> String {
    format!(
        "{HEAD}
{functions}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput operands _ _ ↦ host_pure FullAccess ExitCode
    (ExitCode.Failure (int_to_uint8_raw (add_int 100 (answer (count operands))))) }}
"
    )
}

impl Program {
    #[track_caller]
    fn built(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
        build
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE));
        let output = limited(build);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{}: {error}{text}", output.status);
        Self { directory, source }
    }

    fn object_size(&self) -> u64 {
        let object = self.directory.path().join("artifact/ken-entrypoint.o");
        std::fs::metadata(object).unwrap().len()
    }

    /// Both lanes end with `expected` for this many operands, or with a fault if it is `None`.
    #[track_caller]
    fn ends(&self, name: &str, operands: usize, expected: Option<i32>) {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&self.source).arg("--");
        let native = Command::new(self.directory.path().join("artifact/ken-starter"));
        let [interpreted, native] = [interpreter, native].map(|mut lane| {
            lane.args(std::iter::repeat_n("x", operands));
            limited(lane)
        });
        let codes = [&interpreted, &native].map(|output| output.status.code());
        let said = [&interpreted, &native].map(|output| String::from_utf8_lossy(&output.stderr));
        // A native fault ends with 1.
        let trapped = said[1].contains("ken native trap");
        let faulted = said[0].contains("zero divisor");
        let wanted = expected.map_or([Some(101), Some(1)], |status| [Some(status); 2]);
        assert_eq!(codes, wanted, "{name}, {operands} operands: {said:?}");
        let faults = expected.is_none();
        assert_eq!(
            [faulted, trapped],
            [faults; 2],
            "{name}, {operands}: {said:?}"
        );
    }
}

fn limited(mut command: Command) -> Output {
    let limit = libc::rlimit {
        rlim_cur: SECONDS,
        rlim_max: SECONDS,
    };
    // SAFETY: `setrlimit` may be called between fork and exec.
    unsafe {
        command.pre_exec(move || match libc::setrlimit(libc::RLIMIT_CPU, &limit) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        });
    }
    command.output().unwrap()
}

/// `match` that answers `0` for a small key and reads the result twice otherwise.
const UNDER_A_CALL: &str = "add_int k (match leq_int k 0 { True ↦ 0; False ↦
  match leq_int $p 9 { True ↦ 9; False ↦ $p } })";

const ONCE_ON_EACH_WAY: &str = "match leq_int k 2 { True ↦ $p; False ↦ add_int $p 1 }";

const TWO_CHILDREN: &str = "add_int k (match leq_int k 0 { True ↦ 0; False ↦
  match leq_int $p $more { True ↦ $more; False ↦ $p } })";

/// Two more levels add at most `limit` times what the two before them added.
#[track_caller]
fn check_growth(
    name: &str,
    arm: &str,
    children: usize,
    levels: [usize; 3],
    limit: u64,
    ends: [i32; 2],
) {
    let programs = levels.map(|levels| Program::built(&fold(arm, &tree(levels, children))));
    let [small, middle, large] = programs.each_ref().map(Program::object_size);
    assert!(
        large - middle <= limit * (middle - small),
        "{name}: {small}, {middle}, {large}"
    );
    for (operands, expected) in ends.into_iter().enumerate() {
        programs[2].ends(name, operands, Some(expected));
    }
}

#[test]
fn a_result_read_twice_under_a_call_is_written_once() {
    check_growth("one child", UNDER_A_CALL, 1, [4, 6, 8], 2, [115, 140]);
}

#[test]
fn a_result_read_once_on_each_way_is_written_once() {
    check_growth("one child", ONCE_ON_EACH_WAY, 1, [4, 6, 8], 2, [132, 124]);
}

/// Each level has twice the nodes of the one before.
#[test]
fn the_results_of_two_children_are_written_once() {
    check_growth("two children", TWO_CHILDREN, 2, [1, 2, 3], 3, [106, 132]);
}

/// The object was right before, but the build reduced the result twice at each level.
#[test]
fn a_result_added_to_itself_is_reduced_once() {
    let program = Program::built(&fold("add_int k (add_int $p $p)", &tree(24, 1)));
    program.ends("24 levels", 0, Some(172));
    program.ends("24 levels", 1, Some(180));
}

/// The only leaf holds the number of operands, so without one it faults if it is read. The
/// node above it reads it if its key is 2. The upper node always has that key.
#[test]
fn a_result_that_a_run_does_not_read_does_not_fault() {
    let forms = [
        (
            "under a call",
            "add_int k (match leq_int k 1 { True ↦ 0; False ↦
               match leq_int k 2 { True ↦ add_int $p $p; False ↦ 5 } })",
            [
                [Some(102), Some(104), Some(129)],
                [None, Some(118), Some(120)],
            ],
        ),
        (
            "under a constructor",
            "value (match leq_int k 1 { True ↦ None Int; False ↦
               Some Int (match leq_int k 2 { True ↦ add_int $p $p; False ↦ 5 }) })",
            [
                [Some(110), Some(110), Some(123)],
                [None, Some(110), Some(110)],
            ],
        ),
        (
            "in two arguments",
            "add_int (match leq_int k 1 { True ↦ 0; False ↦ add_int $p $p })
               (match leq_int k 1 { True ↦ 3; False ↦ mul_int $p (add_int 1 $p) })",
            [
                [Some(118), Some(118), Some(172)],
                [None, Some(100), Some(172)],
            ],
        ),
    ];
    for (name, arm, ends) in forms {
        for (least, ends) in ends.into_iter().enumerate() {
            let below = node(
                &format!("(add_int a {})", 2 * least),
                &["(Leaf a)".to_owned()],
            );
            let program = Program::built(&fold(arm, &node("2", &[below])));
            for (operands, expected) in ends.into_iter().enumerate() {
                program.ends(name, operands, expected);
            }
        }
    }
}

/// One arm does not read the result, and one that does stands behind another decision.
const IN_SOME_ARMS: &str = "match leq_int k 1 { True ↦ $p; False ↦
  match leq_int k 2 { True ↦ add_int $p 1; False ↦
    match leq_int k 3 { True ↦ 7; False ↦ $p } } }";

/// Each argument may read the result, and the first does not use it.
const IN_TWO_ARGUMENTS: &str = "add_int
  (match leq_int k 1 { True ↦ 0; False ↦ let unused : Int = $p in 5 })
  (match leq_int 6 k { True ↦ 0; False ↦ $p })";

/// A tree with one child in each node, over a leaf that holds `leaf`. The keys are given
/// from the lowest node to the uppermost.
fn chain(leaf: &str, keys: &[&str]) -> String {
    let leaf = format!("(Leaf {leaf})");
    keys.iter().fold(leaf, |below, key| node(key, &[below]))
}

/// No place reads the result in every run, so it becomes a function that each read calls.
#[test]
fn a_result_that_only_some_arms_read_is_written_once() {
    check_growth("some arms", IN_SOME_ARMS, 1, [4, 6, 8], 2, [107, 107]);
}

#[test]
fn a_result_that_two_arguments_may_read_is_written_once() {
    check_growth(
        "two arguments",
        IN_TWO_ARGUMENTS,
        1,
        [4, 6, 8],
        2,
        [150, 150],
    );
}

/// The leaf holds the number of operands. Each node below the uppermost reads its child.
/// No key is known to the build, which would otherwise decide what is read.
#[test]
fn a_call_faults_where_the_result_is_read_and_only_there() {
    for (name, arm, top, ends) in [
        (
            "nobody uses it",
            IN_TWO_ARGUMENTS,
            "(add_int a 6)",
            [None, Some(105)],
        ),
        (
            "the arm is not taken",
            IN_SOME_ARMS,
            "(add_int a 3)",
            [Some(107), Some(107)],
        ),
        (
            "the arm is taken",
            IN_SOME_ARMS,
            "(add_int a 4)",
            [None, Some(107)],
        ),
    ] {
        let program = Program::built(&fold(
            arm,
            &chain(
                "a",
                &["(add_int a 2)", "(add_int a 1)", "(add_int a 2)", top],
            ),
        ));
        for (operands, expected) in ends.into_iter().enumerate() {
            program.ends(name, operands, expected);
        }
    }
}

/// The second child of each node faults without an operand, and nobody reads it.
#[test]
fn an_unread_brother_does_not_fault() {
    let leaf = |number: &str| format!("(Leaf {number})");
    let low = node("(add_int a 2)", &[leaf("(add_int a 2)"), leaf("a")]);
    let middle = node("(add_int a 0)", &[low, leaf("a")]);
    let top = node("(add_int a 2)", &[middle, leaf("a")]);
    let program = Program::built(&fold(IN_SOME_ARMS, &top));
    program.ends("two brothers", 0, Some(132));
    program.ends("two brothers", 1, Some(107));
}

/// Native code cannot compile a function with such an answer once, so the result is still
/// written at each read.
#[test]
fn an_answer_that_no_definition_can_give_still_builds() {
    let reads = |read: &str| IN_SOME_ARMS.replace("$p", read);
    let tree = chain("(add_int a 2)", &["(add_int a 1)", "(add_int a 0)"]);
    let holds_a_function = format!(
        "data Box = MkBox Int (Int → Int)
fn open (b : Box) : Int = match b {{ MkBox v f ↦ f v }}
fn cost (t : T) : Box = match t {{
  Leaf j ↦ MkBox (div_int 60 j) (λx. add_int x 1);
  Node k c ↦ match c {{ Nil ↦ MkBox 0 (λx. x);
    Cons p _ ↦ MkBox ({}) (λx. add_int x k) }} }}
fn answer (a : Int) : Int = open (cost {tree})",
        reads("(open (recursive result for p))")
    );
    let has_a_computed_type = format!(
        "fn Answer (t : T) : Type = match t {{ Leaf _ ↦ Int; Node _ _ ↦ Int }}
fn number (t : T) : Answer t → Int = match t {{ Leaf _ ↦ λx. x; Node _ _ ↦ λx. x }}
fn cost (t : T) : Answer t = match t {{ Leaf j ↦ div_int 60 j; Node k c ↦ match c {{ Nil ↦ 0;
  Cons p _ ↦ {} }} }}
fn answer (a : Int) : Int = cost {tree}",
        reads("(number p (recursive result for p))")
    );
    for (name, text, ends) in [
        ("it holds a function", holds_a_function, [132, 125]),
        ("its type is computed", has_a_computed_type, [130, 121]),
    ] {
        let program = Program::built(&whole(&text));
        for (operands, expected) in ends.into_iter().enumerate() {
            program.ends(name, operands, Some(expected));
        }
    }
}
