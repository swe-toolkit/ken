//! LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT: a recursive result is evaluated where
//! the program reads it, and a fault in one that the run does not read is not seen. Both
//! lanes agree on that for each child of a container.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_3gq440yggpy6n.
//!
//! **Promise classes.** That both lanes end alike is a durable invariant. Each status is a
//! normative compatibility vector: the leaf divides 12 by its number, and in every tree
//! one leaf holds 0.
//!
//! **MEASURED:** the exit status of both lanes for folds that differ only in where they
//! read the results. Each lane has a limit of processor time, which work that doubles at
//! 24 or 30 levels exceeds. **CLAIMED:** the rule of `42 §3.3`, whichever child holds the
//! fault, and that the work follows what is read. **THE GAP:** the fault is always a
//! division by zero. A result that can fault, and that some arms read and others don't
//! or that each of two arguments may read, is still computed at each read.
#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// `ken run` needs most of its time to load the catalog, a native program next to none.
const SECONDS: libc::rlim_t = 60;

const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_pure, host_console)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

fn other (a : Int) (b : Int) : Int = a

fn first (q : (x : Int) × Int) : Int = q.1
"#;

/// The length of the first argument chooses the fold, and the count of the others is the
/// depth of its tree.
const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ match arguments {
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons which more ↦ host_pure FullAccess ExitCode
      (ExitCode.Failure (int_to_uint8_raw (answer (bytes_length which) (count more)))) } }
"#;

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    fn new(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        Self { directory, source }
    }

    fn built(text: &str) -> Self {
        let program = Self::new(text);
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&program.source)
            .arg(program.directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{error}{text}");
        program
    }

    fn interpreted(&self, arguments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(&self.source).arg("--");
        limited(command, arguments)
    }

    fn native(&self, arguments: &[&str]) -> Output {
        let command = Command::new(self.directory.path().join("artifact/ken-starter"));
        limited(command, arguments)
    }

    /// Both lanes end with `expected`, or with a fault if that is `None`.
    #[track_caller]
    fn ends(&self, name: &str, arguments: &[&str], expected: Option<i32>) {
        let [interpreted, native] = [self.interpreted(arguments), self.native(arguments)];
        // A program that uses up its time has no status.
        let codes = [&interpreted, &native].map(|output| output.status.code());
        let said = [&interpreted, &native].map(|output| String::from_utf8_lossy(&output.stderr));
        // A native fault ends with 1, as an answer of 1 does.
        let trapped = said[1].contains("ken native trap");
        match expected {
            Some(status) => {
                assert_eq!(codes, [Some(status); 2], "{name}, {arguments:?}");
                assert!(!trapped, "{name}, {arguments:?}: {}", said[1]);
            }
            None => {
                assert_eq!(
                    codes,
                    [Some(101), Some(1)],
                    "{name}, {arguments:?}: a fault"
                );
                assert!(said[0].contains("zero divisor"), "{name}: {}", said[0]);
                assert!(trapped, "{name}: {}", said[1]);
            }
        }
    }
}

fn limited(mut command: Command, arguments: &[&str]) -> Output {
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
    command.args(arguments).output().unwrap()
}

const FAULT: Option<i32> = None;

/// One fold: its name, the arm for a list with a first element `p` and the
/// rest `more`, and how it ends for a tree of depth 0, 1 and 2.
type Row = (&'static str, &'static str, [Option<i32>; 3]);

/// The program with a fold for each of `arms`. `family` declares `T`, whose leaf holds a
/// number and whose node holds a list, and `deep`, which makes a tree of a depth.
fn folds<'a>(family: &str, arms: impl Iterator<Item = &'a str>) -> Program {
    let mut text = format!("{HEAD}{family}");
    let mut choice = "0".to_owned();
    for (i, arm) in arms.enumerate() {
        text += &format!(
            "\nfn sum{i} (t : T) : Int = match t {{ Leaf k ↦ div_int 12 k; Node c ↦ match c {{
  Nil ↦ 0; Cons p more ↦ {arm} }} }}\n"
        );
        let this = format!("eq_int which {i}");
        choice = format!("match {this} {{ True ↦ sum{i} (deep depth); False ↦ {choice} }}");
    }
    text += &format!("\nfn answer (which : Int) (depth : Nat) : Int = {choice}\n{MAIN}");
    Program::built(&text)
}

fn check(family: &str, rows: &[Row]) {
    let program = folds(family, rows.iter().map(|(_, arm, _)| *arm));
    for (i, (name, _, expected)) in rows.iter().enumerate() {
        let which = "w".repeat(i);
        for (depth, expected) in expected.iter().enumerate() {
            let mut arguments = vec![&which[..]];
            arguments.extend(std::iter::repeat_n("x", depth));
            program.ends(name, &arguments, *expected);
        }
    }
}

/// As [`check`] for one tree that the source writes down, so the native build unrolls
/// each fold and no recursive result is left in it.
fn check_known(family: &str, rows: &[(&str, &str, Option<i32>)]) {
    let program = folds(family, rows.iter().map(|(_, arm, _)| *arm));
    for (i, (name, _, expected)) in rows.iter().enumerate() {
        program.ends(name, &["w".repeat(i).as_str()], *expected);
    }
}

/// The good child stands first, and the last leaf of every list holds 0.
#[test]
fn each_tree_in_a_list_counts_for_itself() {
    let family = "
data T = Leaf Int | Node (List T)

fn deep (n : Nat) : T = match n {
  Zero ↦ Leaf 1; Suc m ↦ Node (Cons T (deep m) (Cons T (Leaf 0) (Nil T))) }
";
    let answers = |one, two| [Some(12), Some(one), Some(two)];
    let faults = [Some(12), FAULT, FAULT];
    check(
        family,
        &[
            (
                "the bad child is not named",
                "recursive result for p",
                answers(12, 12),
            ),
            (
                "no child is named",
                "add_int 5 (mul_int 3 (recursive result for more))",
                answers(20, 20),
            ),
            (
                "it is named in an arm that is not taken",
                "add_int (match p { Leaf j ↦ match eq_int j 0 { True ↦ 7;
                   False ↦ recursive result for p }; Node _ ↦ recursive result for p })
                 (mul_int 3 (recursive result for more))",
                answers(33, 54),
            ),
            (
                "it is named twice in an arm that is not taken",
                "match p { Leaf j ↦ match eq_int j 0 { True ↦ 7;
                   False ↦ recursive result for more };
                 Node _ ↦ match more { Nil ↦ add_int (recursive result for p)
                   (recursive result for p); Cons _ _ ↦ 9 } }",
                answers(7, 9),
            ),
            (
                "the condition is known",
                "match more { Nil ↦ recursive result for p; Cons _ _ ↦
                   match eq_int 1 1 { True ↦ 5; False ↦ recursive result for more } }",
                answers(5, 5),
            ),
            (
                "a function that is not called names it",
                "match more { Nil ↦ 1; Cons b _ ↦
                   let f : Int → Int = λx. add_int x (recursive result for b) in 5 }",
                answers(5, 5),
            ),
            (
                "it is read",
                "match more { Nil ↦ 1; Cons b _ ↦ recursive result for b }",
                faults,
            ),
            (
                "an unread let binds it",
                "match more { Nil ↦ 1; Cons b _ ↦ let u : Int = recursive result for b in 5 }",
                faults,
            ),
            (
                "an unread argument is it",
                "match more { Nil ↦ 1; Cons b _ ↦ other 5 (recursive result for b) }",
                faults,
            ),
        ],
    );
}

/// The second child of each pair is a leaf that holds 0.
#[test]
fn a_pair_of_children_is_read_by_projection_or_whole() {
    let family = "
data T = Leaf Int | Node (List ((x : T) × T))

fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1;
  Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 0) (Nil ((x : T) × T))) }
";
    let answers = |one, two| [Some(12), Some(one), Some(two)];
    let faults = [Some(12), FAULT, FAULT];
    check(
        family,
        &[
            (
                "the good one",
                "(recursive result for p).1",
                answers(12, 12),
            ),
            (
                "the good one, and the rest of the list",
                "add_int (recursive result for p).1 (add_int 1 (recursive result for more))",
                answers(13, 14),
            ),
            (
                "neither",
                "add_int 4 (recursive result for more)",
                answers(4, 4),
            ),
            (
                "the bad one in an arm that is not taken",
                "match p.2 { Leaf _ ↦ (recursive result for p).1;
                   Node _ ↦ (recursive result for p).2 }",
                answers(12, 12),
            ),
            (
                "both in an arm that is not taken",
                "match p.2 { Leaf _ ↦ 6; Node _ ↦ first (recursive result for p) }",
                answers(6, 6),
            ),
            ("the bad one", "(recursive result for p).2", faults),
            (
                "both, through a let",
                "let q : (x : Int) × Int = recursive result for p in q.1",
                faults,
            ),
            (
                "both, through a function",
                "first (recursive result for p)",
                faults,
            ),
            (
                "both, written out",
                "first ((recursive result for p).1, (recursive result for p).2)",
                faults,
            ),
        ],
    );
}

/// Conformance: `whole-pair-child-results-are-read-left-to-right`. The two children fault
/// in different operations, and `ken run` names the one that it meets first. The native
/// fault has no name: the order there is seen in the normal form that is compiled, by
/// `omega_erasure::tests::a_whole_pair_of_results_is_read_from_left_to_right`.
#[test]
fn a_whole_pair_of_results_is_read_from_left_to_right() {
    let pair = "(x : T) × T";
    for (arm, first_fault) in [
        ("let q : (x : Int) × Int = recursive result for p in q.1", "div_int"),
        ("(recursive result for p).1", "div_int"),
        ("(recursive result for p).2", "mod_int"),
    ] {
        let program = Program::built(&format!(
            "{HEAD}
data T = Leaf Int | RemainderLeaf Int | Node (List ({pair}))
fn deep (n : Nat) : T = match n {{ Zero ↦ Leaf 1;
  Suc _ ↦ Node (Cons ({pair}) (Leaf 0, RemainderLeaf 0) (Nil ({pair}))) }}
fn fold (t : T) : Int = match t {{ Leaf k ↦ div_int 12 k; RemainderLeaf k ↦ mod_int 12 k;
  Node children ↦ match children {{ Nil ↦ 0; Cons p _ ↦ {arm} }} }}
fn answer (_ : Int) (n : Nat) : Int = fold (deep n)
{MAIN}"
        ));
        program.ends(arm, &["w"], Some(12));
        program.ends(arm, &["w", "x"], FAULT);
        let said = program.interpreted(&["w", "x"]).stderr;
        let said = String::from_utf8_lossy(&said);
        let names = ["div_int", "mod_int"].map(|name| said.contains(name));
        assert_eq!(names, ["div_int", "mod_int"].map(|name| name == first_fault), "{arm}: {said}");
    }
}

/// The three children stand in one pair in a pair.
#[test]
fn a_pair_in_a_pair_is_read_by_the_part_that_is_named() {
    let of_three = "(x : (y : T) × T) × T";
    let family = format!(
        "
data T = Leaf Int | Node (List ({of_three}))

fn deep (n : Nat) : T = match n {{ Zero ↦ Leaf 1;
  Suc m ↦ Node (Cons ({of_three}) ((deep m, Leaf 0), Leaf 4) (Nil ({of_three}))) }}
"
    );
    check(
        &family,
        &[
            (
                "the last",
                "(recursive result for p).2",
                [Some(12), Some(3), Some(3)],
            ),
            (
                "the first",
                "(recursive result for p).1.1",
                [Some(12), Some(12), Some(12)],
            ),
            (
                "the first two",
                "first (recursive result for p).1",
                [Some(12), FAULT, FAULT],
            ),
            (
                "all three",
                "let q : (x : (y : Int) × Int) × Int = recursive result for p in q.2",
                [Some(12), FAULT, FAULT],
            ),
        ],
    );
}

/// One child beside a number: the pair's result is that child's alone.
#[test]
fn a_pair_with_one_child_has_one_result() {
    let family = "
data T = Leaf Int | Node (List ((n : Int) × T))

fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1;
  Suc m ↦ Node (Cons ((n : Int) × T) (5, deep m)
    (Cons ((n : Int) × T) (6, Leaf 0) (Nil ((n : Int) × T)))) }
";
    check(
        family,
        &[
            (
                "it is not named",
                "add_int p.1 (mul_int 3 (recursive result for more))",
                [Some(12), Some(23), Some(23)],
            ),
            ("the good one", "recursive result for p", [Some(12); 3]),
            (
                "the bad one",
                "match more { Nil ↦ recursive result for p; Cons b _ ↦
                   add_int 0 (recursive result for more) }",
                [Some(12), FAULT, FAULT],
            ),
        ],
    );
}

#[test]
fn a_list_of_trees_that_the_source_writes_down_follows_the_same_rule() {
    let family = "
data T = Leaf Int | Node (List T)

fn deep (_ : Nat) : T = Node (Cons T (Leaf 4) (Cons T (Leaf 0) (Nil T)))
";
    check_known(
        family,
        &[
            (
                "the bad child is not named",
                "recursive result for p",
                Some(3),
            ),
            (
                "the good child is read twice",
                "add_int (recursive result for p) (recursive result for p)",
                Some(6),
            ),
            (
                "the bad child is named in an arm that is not taken",
                "match more { Nil ↦ 1; Cons b _ ↦ match p {
                   Leaf j ↦ match eq_int j 0 { True ↦ recursive result for b; False ↦ 5 };
                   Node _ ↦ recursive result for b } }",
                Some(5),
            ),
            (
                "it is read",
                "match more { Nil ↦ 1; Cons b _ ↦ recursive result for b }",
                FAULT,
            ),
            (
                "an unread let binds it",
                "match more { Nil ↦ 1; Cons b _ ↦ let u : Int = recursive result for b in 5 }",
                FAULT,
            ),
            (
                "an unread argument is it",
                "match more { Nil ↦ 1; Cons b _ ↦ other 5 (recursive result for b) }",
                FAULT,
            ),
        ],
    );
}

#[test]
fn a_pair_of_trees_that_the_source_writes_down_follows_the_same_rule() {
    let family = "
data T = Leaf Int | Node (List ((x : T) × T))

fn deep (_ : Nat) : T =
  Node (Cons ((x : T) × T) (Leaf 4, Leaf 0) (Nil ((x : T) × T)))
";
    check_known(
        family,
        &[
            ("the good one", "(recursive result for p).1", Some(3)),
            ("the bad one", "(recursive result for p).2", FAULT),
            (
                "both, through a let",
                "let q : (x : Int) × Int = recursive result for p in q.1",
                FAULT,
            ),
            (
                "both, through a function",
                "first (recursive result for p)",
                FAULT,
            ),
        ],
    );
}

/// The source writes the node down, and its list is known only at run time. So the native
/// build unrolls the fold up to the list and recurs over that.
#[test]
fn a_list_made_at_run_time_in_a_node_that_is_known_follows_the_same_rule() {
    let family = "
data T = Leaf Int | Node (List T)

fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 0) (row m) }

fn deep (n : Nat) : T = Node (Cons T (Leaf 4) (row n))
";
    let faults = [Some(1), FAULT, FAULT];
    check(
        family,
        &[
            (
                "the bad child is not named",
                "recursive result for p",
                [Some(3); 3],
            ),
            (
                "no child is named",
                "add_int 1 (recursive result for more)",
                [Some(1), Some(2), Some(3)],
            ),
            (
                "it is named in an arm that is not taken",
                "match more { Nil ↦ recursive result for p; Cons b _ ↦ match p {
                   Leaf j ↦ match eq_int j 0 { True ↦ recursive result for b; False ↦ 5 };
                   Node _ ↦ 7 } }",
                [Some(3), Some(5), Some(5)],
            ),
            (
                "it is read",
                "match more { Nil ↦ 1; Cons b _ ↦ recursive result for b }",
                faults,
            ),
            (
                "an unread let binds it",
                "match more { Nil ↦ 1; Cons b _ ↦ let u : Int = recursive result for b in 5 }",
                faults,
            ),
        ],
    );
    let pairs = "
data T = Leaf Int | Node (List ((x : T) × T))

fn row (n : Nat) : List ((x : T) × T) = match n {
  Zero ↦ Nil ((x : T) × T); Suc m ↦ Cons ((x : T) × T) (Leaf 4, Leaf 0) (row m) }

fn deep (n : Nat) : T = Node (Cons ((x : T) × T) (Leaf 6, Leaf 3) (row n))
";
    check(
        pairs,
        &[
            (
                "the good one of each pair",
                "add_int (recursive result for p).1 (recursive result for more)",
                [Some(2), Some(5), Some(8)],
            ),
            (
                "both of each pair",
                "let q : (x : Int) × Int = recursive result for p in
                 add_int q.1 (recursive result for more)",
                [Some(2), FAULT, FAULT],
            ),
        ],
    );
}

/// The outer container is written down, and the one inside it ends at run time.
#[test]
fn a_container_in_a_container_that_is_known_follows_the_same_rule() {
    let tail =
        "fn tail (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 0) (tail m) }";
    let program = |data: &str, arm: &str, tree: &str| {
        let text = format!(
            "{HEAD}
data T = Leaf Int | {data}

{tail}

fn sum (t : T) : Int = match t {{ Leaf k ↦ div_int 12 k; {arm} }}

fn answer (_ : Int) (n : Nat) : Int = sum ({tree})
{MAIN}"
        );
        Program::built(&text)
    };
    let lists = program(
        "Rows (List (List T))",
        "Rows c ↦ match c { Nil ↦ 1;
           Cons r _ ↦ match r { Nil ↦ 2; Cons t _ ↦ recursive result for t } }",
        "Rows (Cons (List T) (Cons T (Leaf 4) (tail n)) (Nil (List T)))",
    );
    let option = program(
        "Opt (Option (List T))",
        "Opt o ↦ match o { None ↦ 1;
           Some r ↦ match r { Nil ↦ 2; Cons t _ ↦ recursive result for t } }",
        "Opt (Some (List T) (Cons T (Leaf 4) (tail n)))",
    );
    for (name, program) in [("a list of lists", lists), ("an option of a list", option)] {
        for arguments in [&[""][..], &["", "x"], &["", "x", "x"]] {
            program.ends(name, arguments, Some(3));
        }
    }
}

/// An outer result is read inside a match that reads a result of its own. In a tree that
/// the source writes down, that match is reduced, and nothing is in the way.
#[test]
fn a_result_beside_that_of_another_child_is_not_seen_in_a_known_tree() {
    let family = "
data T = Leaf Int | Node (List T)

fn deep (_ : Nat) : T = Node (Cons T (Leaf 0) (Cons T (Leaf 4) (Nil T)))
";
    check_known(
        family,
        &[
            (
                "read twice in the other arm",
                "match more { Nil ↦ add_int (recursive result for p) (recursive result for p);
                   Cons b _ ↦ recursive result for b }",
                Some(3),
            ),
            (
                "read once in the other arm",
                "match more { Nil ↦ recursive result for p; Cons b _ ↦ recursive result for b }",
                Some(3),
            ),
        ],
    );
}

/// The first child divides 12 by the length of the argument, and is read only if it has no
/// brother.
#[test]
fn a_result_beside_that_of_another_child_is_not_seen_in_a_tree_made_at_run_time() {
    let program = Program::built(&format!(
        "{HEAD}
data T = Leaf Int | Node (List T)

fn row (n : Nat) (first : Int) : List T = match n {{
  Zero ↦ Cons T (Leaf first) (Nil T); Suc m ↦ Cons T (Leaf first) (Cons T (Leaf 4) (Nil T)) }}

fn sum (t : T) : Int = match t {{ Leaf k ↦ div_int 12 k; Node c ↦ match c {{ Nil ↦ 1;
  Cons p more ↦ match more {{ Nil ↦ add_int (recursive result for p) (recursive result for p);
    Cons b _ ↦ recursive result for b }} }} }}

fn answer (length : Int) (n : Nat) : Int = sum (Node (row n length))
{MAIN}"
    ));
    for (arguments, expected) in [
        (&["ww"][..], Some(12)),
        (&["ww", "x"], Some(3)),
        (&[""], FAULT),
        (&["", "x"], Some(3)),
    ] {
        program.ends("the first child", arguments, expected);
    }
}

/// Native code has no form for a read inside a match that reads a result of its own. The
/// fold becomes a function that calls itself, or the result is bound in front of the match:
/// that of a pair part by part.
#[test]
fn a_result_that_is_read_once_beside_that_of_another_child_builds() {
    let trees = "
data T = Leaf Int | Node (List T)

fn deep (n : Nat) : T = match n {
  Zero ↦ Leaf 6; Suc m ↦ Node (Cons T (deep m) (Cons T (Leaf 3) (Nil T))) }
";
    check(
        trees,
        &[
            (
                "in the arm for the empty rest",
                "match more { Nil ↦ recursive result for p; Cons b _ ↦ recursive result for b }",
                [Some(2), Some(4), Some(4)],
            ),
            (
                "beside the rest of the list",
                "match more { Nil ↦ other (recursive result for p) 2;
                   Cons b q ↦ add_int (recursive result for b) (recursive result for q) }",
                [Some(2), Some(6), Some(10)],
            ),
        ],
    );
    let pairs = "
data T = Leaf Int | Node (List ((x : T) × T))

fn row (n : Nat) : List ((x : T) × T) = match n {
  Zero ↦ Nil ((x : T) × T); Suc m ↦ Cons ((x : T) × T) (Leaf 3, Leaf 2) (row m) }

fn deep (n : Nat) : T = Node (Cons ((x : T) × T) (Leaf 4, Leaf 6) (row n))
";
    check(
        pairs,
        &[
            (
                "a part of a pair",
                "match more { Nil ↦ (recursive result for p).1;
                   Cons b _ ↦ (recursive result for b).2 }",
                [Some(3), Some(6), Some(6)],
            ),
            (
                "both parts",
                "match more { Nil ↦ (let z : (x : Int) × Int = recursive result for p in z.2);
                   Cons b q ↦ add_int (recursive result for b).1 (recursive result for q) }",
                [Some(2), Some(6), Some(10)],
            ),
        ],
    );
}

/// A result of host type is performed where the program reaches it. Native code has no
/// form for the second program, so it is `ken run` alone that keeps what was printed.
#[test]
fn a_stored_action_faults_only_after_what_stands_before_it() {
    let program = |read: &str| {
        format!(
            "{HEAD}
data T = Leaf Int | Node (List T)

fn deep (n : Nat) : T = match n {{
  Zero ↦ Leaf 1; Suc m ↦ Node (Cons T (deep m) (Cons T (Leaf 0) (Nil T))) }}

proc sum (t : T) : HostIO FullAccess Int visits [Console] = match t {{
  Leaf k ↦ match leq_int (div_int 12 k) 3 {{
    True ↦ host_pure FullAccess Int 1; False ↦ host_pure FullAccess Int 2 }};
  Node c ↦ match c {{ Nil ↦ host_pure FullAccess Int 0; Cons p more ↦ match more {{
    Nil ↦ host_pure FullAccess Int 1; Cons b _ ↦ {read} }} }} }}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦ host_bind FullAccess Int ExitCode
    (sum (deep (count arguments))) (λn. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))) }}
"
        )
    };
    let not_taken = "match b { Leaf _ ↦ host_pure FullAccess Int 5; Node _ ↦ recursive result for b }";
    let built = Program::built(&program(not_taken));
    for (arguments, expected) in [(&[][..], 2), (&["x"], 5), (&["x", "x"], 5)] {
        built.ends("not taken", arguments, Some(expected));
    }
    let printed = "host_bind FullAccess Unit Int (host_console FullAccess Unit (print_line \"N\"))
      (λ_. recursive result for b)";
    let after = Program::new(&program(printed)).interpreted(&["x"]);
    assert_eq!(after.status.code(), Some(101), "{after:?}");
    assert_eq!(after.stdout, b"N\n", "{after:?}");
}

/// AC-2, and the two kinds of program that evaluating every child would lose: at 30 levels
/// of one shared subtree there are a thousand million paths, and a container matched twice
/// is evaluated twice at each level.
#[test]
fn the_work_follows_what_is_read() {
    let program = Program::built(
        r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

data T = Leaf Int | Node (List T)

fn shared (left : List UInt8) (t : T) : T =
  match left { Nil ↦ t; Cons _ rest ↦ shared rest (Node (Cons T t (Cons T t (Nil T)))) }

fn beside (left : List UInt8) (t : T) : T =
  match left { Nil ↦ t; Cons _ rest ↦ beside rest (Node (Cons T t (Cons T (Leaf 3) (Nil T)))) }

fn row (left : List UInt8) (xs : List T) : List T =
  match left { Nil ↦ xs; Cons _ rest ↦ row rest (Cons T (Leaf 3) xs) }

fn head (t : T) : Int = match t { Leaf k ↦ div_int 12 k; Node c ↦ match c {
  Nil ↦ 0; Cons p _ ↦ mod_int (add_int (recursive result for p) 1) 1000 } }

fn all (t : T) : Int = match t { Leaf k ↦ div_int 12 k; Node c ↦ match c {
  Nil ↦ 0; Cons p more ↦
    mod_int (add_int (recursive result for p) (recursive result for more)) 199 } }

fn twice (t : T) : Int = match t { Leaf k ↦ div_int 12 k; Node c ↦ mod_int (add_int
  (match c { Nil ↦ 0; Cons p _ ↦ recursive result for p })
  (match c { Nil ↦ 0; Cons _ more ↦ match more { Nil ↦ 1; Cons q _ ↦ recursive result for q } })) 1000 }

fn answer (which : Int) (text : Bytes) : Int =
  match eq_int which 0 { True ↦ head (shared (bytes_to_list text) (Leaf 2)); False ↦
  match eq_int which 1 { True ↦ twice (beside (bytes_to_list text) (Leaf 2)); False ↦
  match eq_int which 2 { True ↦ head (Node (row (bytes_to_list text) (Nil T))); False ↦
    all (Node (row (bytes_to_list text) (Nil T))) } } }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ match arguments {
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons which more ↦ match more { Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
      Cons text _ ↦ host_pure FullAccess ExitCode
        (ExitCode.Failure (int_to_uint8_raw (answer (bytes_length which) text))) } } }
"#,
    );
    let row = |name: &str, which: usize, size: usize, expected: i32| {
        let arguments = ["w".repeat(which), "x".repeat(size)];
        program.ends(name, &arguments.each_ref().map(|a| &a[..]), Some(expected));
    };
    row("the first of two equal subtrees", 0, 30, 36);
    row("a list that is matched twice", 1, 24, 102);
    row("the first of 1,000 trees", 2, 1_000, 5);
    row("all of 1,000 trees", 3, 1_000, 4_000 % 199);
    // The profile has no room for so many trees. Here it is the answers kept in the list's
    // evidence, one inside the other, that are dropped without a deep stack.
    let long = "x".repeat(100_000);
    let interpreted = program.interpreted(&["www", &long]);
    assert_eq!(
        interpreted.status.code(),
        Some(400_000 % 199),
        "{interpreted:?}"
    );
}
