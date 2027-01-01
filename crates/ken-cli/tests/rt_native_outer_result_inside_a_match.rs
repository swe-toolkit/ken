//! LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN: a fold may read a child's result
//! inside a match on another container, whose arms read results of their own. Native code
//! refused such a fold, or computed the result in front of the match, where a fault in it is
//! seen by a run that does not read it. Now the fold is a function that calls itself.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_53tm29625951d.
//!
//! **Promise classes.** That both lanes end alike, that the work follows the tree, and that
//! the object does not grow with each result, are durable invariants. Each status is a
//! normative compatibility vector: what the fold answers for the tree in the source.
//!
//! **MEASURED:** the exit status and the output of both lanes for 0 to 3 operands; the
//! size of two objects; that a run ends within a limit of processor time that work which
//! doubles at each of 64 levels exceeds. **CLAIMED:** a child's result is read inside another
//! match as anywhere else: a run that does not read it does not see its fault, and one place
//! computes it once. **THE GAP:** a result that can fault, and that a run reads under
//! conditions, is computed at each read. So work can double at each level where the read
//! stands behind a condition in the turns of an inner fold, or behind two conditions beside
//! each other: `RT-NATIVE-CHILDREN-RESULTS-SHARED`, with its programs `cond_fault` and
//! `two_if` of the Architect's ruling. A fold that answers a function, and one that has its
//! children in a pair, stay as they were.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// For one build or one run.
const SECONDS: libc::rlim_t = 60;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (print_line)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn number (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ rest ↦ add_int 1 (number rest) }
";

/// `$answer` is what the program ends with. `ws` are the operands.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput ws _ _ ↦ host_pure FullAccess ExitCode
    (ExitCode.Failure (int_to_uint8_raw ($answer))) }
";

const FAULT: Option<i32> = None;

/// How a program ends with 0, 1, 2 and 3 operands.
type Ends = [Option<i32>; 4];

fn all(statuses: [i32; 4]) -> Ends {
    statuses.map(Some)
}

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    #[track_caller]
    fn built(functions: &str, answer: &str) -> Self {
        Self::of(&format!("{functions}{}", MAIN.replace("$answer", answer)))
    }

    #[track_caller]
    fn of(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, format!("{HEAD}{text}")).unwrap();
        let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
        build
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(native_library::PROFILE));
        let output = limited(build);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{}: {error}{text}", output.status);
        Self { directory, source }
    }

    fn object_size(&self) -> u64 {
        let object = self.directory.path().join("artifact/ken-entrypoint.o");
        std::fs::metadata(object).unwrap().len()
    }

    fn interpreted(&self, operands: usize) -> Output {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(&self.source).arg("--");
        run.args(std::iter::repeat_n("x", operands));
        limited(run)
    }

    fn native(&self, operands: usize) -> Output {
        let mut run = Command::new(self.directory.path().join("artifact/ken-starter"));
        run.args(std::iter::repeat_n("x", operands));
        limited(run)
    }

    #[track_caller]
    fn ends(&self, name: &str, ends: Ends) {
        for (operands, expected) in ends.into_iter().enumerate() {
            let lanes = [self.interpreted(operands), self.native(operands)];
            let said = lanes
                .each_ref()
                .map(|lane| String::from_utf8_lossy(&lane.stderr));
            let faulted = [
                said[0].contains("zero divisor"),
                said[1].contains("ken native trap"),
            ];
            let codes = lanes.each_ref().map(|lane| lane.status.code());
            let wanted = expected.map_or([Some(101), Some(1)], |status| [Some(status); 2]);
            assert_eq!(codes, wanted, "{name}, {operands} operands: {said:?}");
            assert_eq!(
                faulted,
                [expected.is_none(); 2],
                "{name}, {operands}: {said:?}"
            );
            assert_eq!(
                lanes[0].stdout, lanes[1].stdout,
                "{name}, {operands} operands"
            );
        }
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

/// `$name` stands for the recursive result for the variable `name`.
fn with_results(text: &str) -> String {
    let mut parts = text.split('$');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |text, part| {
        let end = part
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(part.len());
        let (name, rest) = part.split_at(end);
        format!("{text}(recursive result for {name}){rest}")
    })
}

/// Trees with two optional children. `grow` makes one of `n` levels.
const TWO: &str = "
data T = Leaf Int | Node (Option T) (Option T)
fn small (n : Nat) (k : Int) : Option T = match n { Zero ↦ None T; Suc _ ↦ Some T (Leaf k) }
fn grow (n : Nat) (k : Int) : T = match n { Zero ↦ Leaf k;
  Suc m ↦ Node (Some T (grow m (add_int k 1))) (small m 2) }
fn full (n : Nat) (k : Int) : T = match n { Zero ↦ Leaf k;
  Suc m ↦ Node (Some T (full m (add_int k 1))) (Some T (full m k)) }
";

/// Trees with a list of children.
const LISTS: &str = "
data T = Leaf Int | Node (List T)
fn row (n : Nat) (last : Int) : List T = match n { Zero ↦ Cons T (Leaf last) (Nil T);
  Suc m ↦ Cons T (Leaf 3) (row m last) }
";

/// `leaf` is the fold's arm for a leaf with number `k`, `only` that for a first child `p`
/// without a second one, `both` that for `p` and `q`.
fn two(leaf: &str, only: &str, both: &str) -> String {
    with_results(&format!(
        "{TWO}
fn sum (t : T) : Int = match t {{ Leaf k ↦ {leaf}; Node c d ↦ match c {{ None ↦ 1;
  Some p ↦ match d {{ None ↦ {only}; Some q ↦ {both} }} }} }}
"
    ))
}

/// `arm` is the fold's arm for a list with the first child `p` and the rest `more`.
fn listed(leaf: &str, arm: &str) -> String {
    with_results(&format!(
        "{LISTS}
fn sum (t : T) : Int = match t {{ Leaf k ↦ {leaf}; Node c ↦ match c {{ Nil ↦ 1;
  Cons p more ↦ {arm} }} }}
"
    ))
}

#[test]
fn a_sum_over_two_optional_children_builds() {
    let one_node = "sum (Node (Some T (Leaf 20)) (small (count ws) 3))";
    for (name, both, ends) in [
        ("both", "add_int $p $q", all([20, 23, 23, 23])),
        ("the other", "$q", all([20, 3, 3, 3])),
        ("the same", "add_int 30 $p", all([20, 50, 50, 50])),
    ] {
        Program::built(&two("k", "$p", both), one_node).ends(name, ends);
    }
    let deep = "sum (full (Suc (Suc (Suc (Suc (Suc (count ws)))))) 1)";
    let both = "mod_int (add_int $p $q) 89";
    Program::built(&two("k", "$p", both), deep).ends("five levels and more", all([23, 78, 42, 34]));
}

#[test]
fn a_fold_that_looks_at_the_second_cell_of_a_list_builds() {
    let tree = "sum (Node (Cons T (Node (row (count ws) 5)) (row (count ws) 5)))";
    for (name, arm, ends) in [
        ("one of them", "match more { Nil ↦ $p; Cons b _ ↦ $b }", all([5, 3, 3, 3])),
        (
            "both in one arm",
            "match more { Nil ↦ $p; Cons b _ ↦ add_int $p $b }",
            all([10, 11, 9, 9]),
        ),
        (
            "the first in each arm",
            "match more { Nil ↦ add_int 40 $p; Cons b _ ↦ add_int $p $b }",
            all([50, 11, 9, 9]),
        ),
        (
            "both in the last arm",
            "match more { Nil ↦ 7; Cons b _ ↦ add_int $p $b }",
            all([12, 11, 9, 9]),
        ),
        (
            "named in front",
            "let x : Int = $p in match more { Nil ↦ x; Cons b _ ↦ $b }",
            all([5, 3, 3, 3]),
        ),
        (
            "three children",
            "match more { Nil ↦ $p; Cons b rest ↦ match rest { Nil ↦ add_int $p $b; Cons d _ ↦ $d } }",
            all([10, 5, 3, 3]),
        ),
        (
            "read twice",
            "match more { Nil ↦ add_int $p $p; Cons b _ ↦ $b }",
            all([5, 3, 3, 3]),
        ),
        (
            "beside the rest",
            "match more { Nil ↦ $p; Cons _ _ ↦ add_int $p (add_int 10 $more) }",
            all([20, 46, 72, 98]),
        ),
    ] {
        Program::built(&listed("k", arm), tree).ends(name, ends);
    }
}

/// Both containers may hold any number of children, and an arm may walk one of them.
#[test]
fn the_rest_of_a_list_is_walked_beside_an_outer_result() {
    let family = "
data T = Leaf Int | Beside (List T) (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 4) (row m) }
fn sum (t : T) : Int = match t { Leaf k ↦ k; Beside c d ↦ match c { Nil ↦ 1; Cons p more ↦ match d {
  Nil ↦ $p; Cons q rest ↦ add_int (add_int $p $more) (mul_int 3 $rest) } } }
";
    let program = Program::built(
        &with_results(family),
        "mod_int (sum (Beside (Cons T (Leaf 7) (row (count ws))) (row (count ws)))) 97",
    );
    program.ends("two lists", all([7, 45, 31, 44]));
}

/// A fold inside the function that goes over what the function answers, and one that reads
/// the outer result in the function that it is given. Both become functions beside it.
#[test]
fn a_fold_over_a_child_s_result_builds() {
    let family = |both: &str| {
        with_results(&format!(
            "
data T = Leaf Int | Node (List T)
fn total (t : T) : Int = match t {{ Leaf k ↦ k; Node c ↦ match c {{ Nil ↦ 0;
  Cons p more ↦ add_int $p $more }} }}
fn pick (g : Int → T) (u : T) : T = match u {{ Leaf k ↦ g k; Node c ↦ match c {{ Nil ↦ Leaf 9;
  Cons x y ↦ Node (Cons T $x y) }} }}
fn leaves (n : Nat) (k : Int) : List T = match n {{ Zero ↦ Nil T;
  Suc m ↦ Cons T (Leaf k) (leaves m k) }}
fn f (t : T) : T = match t {{ Leaf k ↦ Leaf (div_int 12 k); Node c ↦ match c {{ Nil ↦ Leaf 5;
  Cons a more ↦ match more {{ Nil ↦ Leaf 8; Cons b _ ↦ {both} }} }} }}
"
        ))
    };
    let kept = family("pick (λk. match eq_int k 3 { True ↦ Leaf 1; False ↦ $b }) $a");
    Program::built(
        &kept,
        "add_int 40 (total (f (Node (Cons T (Leaf 4) (Cons T (Leaf 0) (leaves (count ws) 0))))))",
    )
    .ends("the outer result is in a function", all([41, 41, 41, 41]));
    let twice = family("Leaf (add_int (total $a) (mul_int 2 (total $b)))");
    Program::built(
        &twice,
        "total (f (Node (Cons T (Leaf 4) (Cons T (Leaf 3) (leaves (count ws) 0)))))",
    )
    .ends("two folds in one arm", all([11, 11, 11, 11]));
}

/// The leaf divides 60 by its number. A child with a zero is read by some runs only.
#[test]
fn a_fault_in_an_outer_result_is_seen_by_the_runs_that_read_it() {
    let both = |arm: &str| two("div_int 60 k", "$p", arm);
    let made = "sum (Node (Some T (Leaf (number ws))) (small (count ws) 3))";
    // The first leaf holds 0, 0, 2 and 6.
    let known = "sum (Node (Some T (Leaf (mul_int (number ws) (sub_int (number ws) 1))))
      (Some T (Leaf 3)))";
    // The other child is there for one operand or more, and its result is 20.
    for (name, arm, tree, ends) in [
        (
            "read without a brother",
            "$q",
            made,
            [FAULT, Some(20), Some(20), Some(20)],
        ),
        (
            "read beside a brother",
            "add_int $p $q",
            known,
            [FAULT, FAULT, Some(50), Some(30)],
        ),
        ("not read", "$q", known, all([20, 20, 20, 20])),
    ] {
        Program::built(&both(arm), tree).ends(name, ends);
    }
    let below = "sum (Node (Some T (Node (Some T (Leaf 0)) (small (Suc (count ws)) 3)))
      (small (Suc (count ws)) 4))";
    Program::built(&both("$q"), below).ends("not read at two levels", all([15, 15, 15, 15]));
}

/// The first child of the only list is read twice, or in each turn over a second list. A
/// run in which the list ends before that does not read it.
#[test]
fn a_repeated_read_is_computed_once_and_only_where_it_is_reached() {
    let twice = listed(
        "div_int 60 k",
        "match more { Nil ↦ add_int $p $p; Cons b _ ↦ $b }",
    );
    let tree = "sum (Node (match ws { Nil ↦ Cons T (Leaf 0) (row Zero 4);
      Cons _ _ ↦ Cons T (Leaf (sub_int (number ws) 1)) (Nil T) }))";
    Program::built(&twice, tree).ends("twice in one arm", [Some(15), FAULT, Some(120), Some(60)]);

    let few = "sum (Beside (Cons T (Leaf (number ws)) (Nil T)) (row (count ws)))";
    Program::built(&with_results(TURNS), few).ends("in each turn", all([4, 76, 88, 3]));
}

/// The first child of the first list is read in each turn over the second one.
const TURNS: &str = "
data T = Leaf Int | Beside (List T) (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }
fn grow (n : Nat) (k : Nat) : T = match n { Zero ↦ Leaf 3;
  Suc m ↦ Beside (Cons T (grow m k) (Nil T)) (row k) }
fn sum (t : T) : Int = match t { Leaf k ↦ div_int 60 k; Beside c d ↦ match c { Nil ↦ 1;
  Cons p _ ↦ match d { Nil ↦ 4; Cons q rest ↦ mod_int (add_int (add_int $p $q) $rest) 97 } } }
";

/// Work that doubles at each of 64 levels does not end.
#[test]
fn work_does_not_double_with_each_level() {
    let levels = "
fn double (n : Nat) : Nat = match n { Zero ↦ Zero; Suc m ↦ Suc (Suc (double m)) }
fn power (n : Nat) : Nat = match n { Zero ↦ Suc Zero; Suc m ↦ double (power m) }
fn levels (_ : Nat) : Nat = power (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))
";
    let once = two("div_int 60 k", "$p", "mod_int (add_int $p $q) 97");
    let twice = two("div_int 60 k", "7", TWICE_AND_ONCE);
    let chain = "
fn chain (n : Nat) : T = match n { Zero ↦ Leaf 3; Suc m ↦ Node (Cons T (chain m) (Nil T)) }
";
    let listed = listed(
        "div_int 60 k",
        "match more { Nil ↦ mod_int (add_int $p $p) 97; Cons b _ ↦ $b }",
    );
    for (name, family, tree, answer) in [
        ("read once", once, "grow (levels (count ws)) 1", 47),
        ("read twice", twice, "grow (levels (count ws)) 1", 80),
        (
            "read twice in a list",
            listed + chain,
            "chain (levels (count ws))",
            56,
        ),
        (
            "read in two turns",
            with_results(TURNS),
            "grow (levels (count ws)) (Suc (Suc Zero))",
            87,
        ),
    ] {
        let program = Program::built(
            &format!("{family}{levels}"),
            &format!("add_int 1 (sum ({tree}))"),
        );
        program.ends(name, all([answer + 1; 4]));
    }
}

/// Three keys decide which of the two results a node reads. The leaf holds the number of
/// operands. Both lists stand in the source, or one is made at run time.
#[test]
fn a_node_with_two_lists_reads_only_the_result_that_its_key_names() {
    let family = with_results(
        "
data T = Leaf Int | Two Int (List T) (List T)
fn some_of (n : Int) (w : List Int) : List T = match w { Nil ↦ Nil T;
  Cons x r ↦ Cons T (Leaf (add_int n x)) (some_of n r) }
fn cost (t : T) : Int = match t { Leaf j ↦ div_int 60 j; Two k a c ↦ match a { Nil ↦ 0;
  Cons p _ ↦ match c { Nil ↦ 1; Cons q more ↦ match leq_int k 1 { True ↦ $q;
    False ↦ match leq_int k 2 { True ↦ add_int $p $q; False ↦ match leq_int k 3 { True ↦ $q;
      False ↦ $p } } } } } }
fn tree (a : Int) (c : List T) : T = Two a (Cons T (Two (add_int a 1)
  (Cons T (Leaf a) (Nil T)) c) (Nil T)) c
",
    );
    for (name, list, ends) in [
        (
            "both written out",
            "(Cons T (Leaf 3) (Nil T))",
            all([60, 60, 80, 60]),
        ),
        (
            "one made at run time",
            "(some_of (number ws) (Cons Int 3 (Nil Int)))",
            all([60, 55, 64, 50]),
        ),
    ] {
        let answer = format!("add_int 40 (cost (tree (number ws) {list}))");
        Program::built(&family, &answer).ends(name, ends);
    }
}

/// The turns over the second list read the first child's result only with more than one
/// operand.
#[test]
fn a_read_behind_a_condition_faults_only_if_the_condition_holds() {
    let family = with_results(
        "
data T = Leaf Int | Beside (Option T) (List T)
fn sum (z : Int) (t : T) : Int = match t { Leaf k ↦ div_int 60 k; Beside c d ↦ match c { None ↦ 1;
  Some p ↦ match d { Nil ↦ 4; Cons q rest ↦ match leq_int z 1 { True ↦ add_int $q $rest;
    False ↦ add_int (add_int $p $q) $rest } } } }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }
",
    );
    for (name, leaf, ends) in [
        ("a leaf that faults", "0", [Some(4), Some(16), FAULT, FAULT]),
        ("a leaf that does not", "60", all([4, 16, 30, 43])),
    ] {
        let answer = format!("sum (number ws) (Beside (Some T (Leaf {leaf})) (row (count ws)))");
        Program::built(&family, &answer).ends(name, ends);
    }
}

/// A node has these many outer results that a fold over `C` reads in each turn. `C` has two
/// constructors with a next turn.
fn outer_results(count: usize) -> Program {
    let numbers = || 0..count;
    let list = |part: &dyn Fn(usize) -> String| numbers().map(part).collect::<String>();
    let sum = numbers().fold("$q".to_owned(), |sum, i| format!("(add_int {sum} $p{i})"));
    let arms = ["L", "M"].map(|c| format!("{c} q r ↦ mod_int (add_int {sum} $r) 97"));
    let matches = numbers().rev().fold(
        format!("match e {{ E ↦ 0; {}; {} }}", arms[0], arms[1]),
        |inner, i| format!("match c{i} {{ None ↦ {i}; Some p{i} ↦ {inner} }}"),
    );
    let family = format!(
        "
data C a = E | L a (C a) | M a (C a)
data T = Leaf Int | Node{fields} (C T)
fn sum (t : T) : Int = match t {{ Leaf k ↦ div_int 60 k; Node{names} e ↦ {matches} }}
fn turns (n : Nat) : C T = match n {{ Zero ↦ E T;
  Suc m ↦ match m {{ Zero ↦ L T (Leaf 6) (E T); Suc _ ↦ M T (Leaf 5) (turns m) }} }}
",
        fields = list(&|_| " (Option T)".to_owned()),
        names = list(&|i| format!(" c{i}")),
    );
    let children = list(&|i| format!(" (Some T (Leaf {}))", i + 1));
    let answer = format!("add_int 20 (sum (Node{children} (turns (count ws))))");
    Program::built(&with_results(&family), &answer)
}

#[test]
fn the_object_does_not_grow_with_a_copy_for_each_outer_result() {
    let [three, five] = [3, 5].map(outer_results);
    three.ends("three results", all([20, 43, 68, 93]));
    five.ends("five results", all([20, 70, 25, 77]));
    let [small, large] = [&three, &five].map(Program::object_size);
    assert!(large < 2 * small, "{small}, {large}");
}

/// The first child counts twice, the second once.
const TWICE_AND_ONCE: &str = "mod_int (add_int (add_int $p $p) $q) 97";

/// The function that holds the fold calls itself in an arm of it.
#[test]
fn a_fold_in_a_function_that_calls_itself_builds() {
    for (name, leaf, only, both, ends) in [
        (
            "at a leaf",
            "add_int (div_int 60 k) (go m (Leaf 2))",
            "7",
            TWICE_AND_ONCE,
            all([61, 7, 8, 3]),
        ),
        (
            "at a node",
            "div_int 60 k",
            "go m (Leaf 3)",
            "mod_int (add_int (add_int $p $p) (add_int $q (go m t))) 97",
            all([60, 20, 76, 76]),
        ),
    ] {
        let family = with_results(&format!(
            "{TWO}
fn go (n : Nat) (t : T) : Int = match n {{ Zero ↦ 1; Suc m ↦ match t {{ Leaf k ↦ {leaf};
  Node c d ↦ match c {{ None ↦ 1; Some p ↦ match d {{ None ↦ {only}; Some q ↦ {both} }} }} }} }}
"
        ));
        Program::built(&family, "go (Suc (count ws)) (grow (count ws) 1)").ends(name, ends);
    }
}

/// What the fold reads from around it is chosen at run time and becomes a parameter.
#[test]
fn a_fold_takes_functions_and_pairs_from_around_it() {
    for (name, helpers, ty, leaf, given, ends) in [
        (
            "a function",
            "fn chosen (n : Nat) : Int → Int = match n { Zero ↦ λx. add_int x 1; Suc _ ↦ λx. mul_int x 2 }",
            "Int → Int",
            "g (div_int 60 k)",
            "chosen (count ws)",
            all([61, 7, 74, 14]),
        ),
        (
            "a pair",
            "fn chosen (n : Nat) (x : Int) : (_ : Int) × Int = match n { Zero ↦ (x, 4);
  Suc m ↦ chosen m (add_int x 1) }",
            "(_ : Int) × Int",
            "add_int g.1 (div_int 60 k)",
            "chosen (count ws) 2",
            all([62, 7, 48, 36]),
        ),
        (
            "data with a function",
            "data Box = MkBox Int (Int → Int)
fn chosen (n : Nat) : Box = match n { Zero ↦ MkBox 1 (λx. add_int x 1);
  Suc _ ↦ MkBox 2 (λx. mul_int x 2) }",
            "Box",
            "match g { MkBox i h ↦ add_int i (h (div_int 60 k)) }",
            "chosen (count ws)",
            all([62, 7, 76, 20]),
        ),
    ] {
        let family = with_results(&format!(
            "{TWO}{helpers}
fn sum (g : {ty}) (t : T) : Int = match t {{ Leaf k ↦ {leaf}; Node c d ↦ match c {{ None ↦ 1;
  Some p ↦ match d {{ None ↦ 7; Some q ↦ {TWICE_AND_ONCE} }} }} }}
"
        ));
        let answer = format!("sum ({given}) (grow (count ws) 1)");
        Program::built(&family, &answer).ends(name, ends);
    }
}

#[test]
fn a_proof_about_an_outer_result_is_dropped() {
    let laws = "
theorem same (n : Int) : Equal Int n n = Refl
fn with_law (n : Int) (e : Equal Int n n) (m : Int) : Int = add_int n m
";
    let both = "mod_int (with_law $q (same $q) (with_law $p (same $p) $p)) 97";
    let family = format!("{laws}{}", two("div_int 60 k", "7", both));
    Program::built(&family, "sum (grow (count ws) 1)").ends("a proof", all([60, 7, 44, 21]));
}

/// The answer is used by each turn of a loop that writes, and decides whether to write.
#[test]
fn an_answer_is_used_by_actions() {
    let family = two("div_int 60 k", "7", TWICE_AND_ONCE);
    let line = "host_bind FullAccess Unit ExitCode (host_console FullAccess Unit (print_line";
    let main = "proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] = match input { MkProcessInput ws _ _ ↦";
    let in_a_loop = format!(
        "{family}
fn word (n : Int) : String = match leq_int n 40 {{ True ↦ \"small\"; False ↦ \"large\" }}
proc walk (n : Nat) (k : Int) : HostIO FullAccess ExitCode visits [FS, Console] = match n {{
  Zero ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw k));
  Suc m ↦ {line} (word k)))
    (λ_. walk m (mod_int (add_int k (sum (grow n 1))) 90)) }}
{main} walk (Suc (count ws)) 3 }}
"
    );
    Program::of(&in_a_loop).ends("in a loop", all([10, 54, 75, 57]));
    let decides = format!(
        "{family}
{main} match leq_int (sum (grow (count ws) 1)) 40 {{
  True ↦ {line} \"small\")) (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 21));
  False ↦ host_pure FullAccess ExitCode (ExitCode.Failure 22) }} }}
"
    );
    Program::of(&decides).ends("in a condition", all([22, 21, 22, 21]));
}

#[test]
fn a_library_exports_such_a_fold() {
    let family = two("div_int 60 k", "7", TWICE_AND_ONCE);
    let library = format!(
        "{family}
pub fn total (n : Int) : Int = match leq_int n 0 {{ True ↦ sum (grow Zero 1);
  False ↦ sum (grow (Suc (Suc (Suc Zero))) n) }}
"
    );
    native_library::both_answer(
        &[("L", &library, &["total"])],
        &[],
        "import L (total)\n\nfn answer (n : Int) : Int = total n\n",
        &[(&["0", "1", "2"], "60\n21\n21\n")],
    );
}

/// Such a fold is no function, so its results are still bound in front of the match.
#[test]
fn a_fold_over_children_in_a_pair_still_builds() {
    let family = with_results(
        "
data T = Leaf Int | Node (Option ((x : T) × T)) (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }
fn sum (t : T) : Int = match t { Leaf k ↦ div_int 60 k; Node c d ↦ match c { None ↦ 1;
  Some p ↦ match d { Nil ↦ $p.1; Cons q rest ↦ add_int (add_int $p.2 $q) $rest } } }
",
    );
    let tree = "sum (Node (Some ((x : T) × T) (Leaf 4, Leaf 3)) (row (count ws)))";
    Program::built(&family, tree).ends("a pair", all([15, 47, 79, 111]));
}
