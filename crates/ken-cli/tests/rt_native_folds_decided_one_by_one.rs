//! LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER: a fold that reads a child's result inside
//! the match on another container becomes a function that calls itself. Some have no such
//! form, and one of these took the form from every other fold of the same definition: a run
//! then saw the fault of a result that it does not read. Now each fold is decided for itself.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_2gcv37p374vqa and
//! evt_4pkrh1s28g25k.
//!
//! **Promise classes.** That both lanes end alike, and that deep nesting builds within a limit,
//! are durable invariants. Each status is a normative compatibility vector: what the folds
//! answer for the trees in the source.
//!
//! **MEASURED:** how both lanes end for 0 to 3 operands. **CLAIMED:** a fold without such a
//! form changes nothing for its neighbours, wherever it stands: beside them, before or after
//! them, inside one, around one, or computing what one reads.
//!
//! **THE GAP.** These folds stay as they were. Each has a row that names what is wrong:
//! - `total` here has its children in a pair. Where no other fold of the definition becomes a
//!   function, each half is computed if a run reads the other one
//!   ([`a_half_that_no_run_reads_still_faults`]).
//! - Beside others, `total` does so only inside another match with results of its own, as in
//!   `deep` there.
//! - A fold that gives one without a form a function that reads its own result: both stay
//!   ([`a_fold_that_is_called_from_a_turn_of_such_a_fold_stays`]).
//!
//! Where no leaf of `total` can fault, native code refuses it with E0079 if it stands alone.
//! That has no row: it is no part of this package.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// For one build or one run.
const SECONDS: libc::rlim_t = 60;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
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

/// A fold with a form of its own. A run reads the result for `q`, if there is a `q`.
const SUM: &str = "
data T = Leaf Int | Node (List T) (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }
fn sum (t : T) : Int = match t { Leaf k ↦ div_int 60 k; Node c d ↦ match c { Nil ↦ 1;
  Cons p _ ↦ match d { Nil ↦ $p; Cons q _ ↦ $q } } }
";

/// A fold without such a form: the kernel does not see that a function ends which calls
/// itself with a half of a pair.
const TOTAL: &str = "
data P = Dot Int | Pairs (Option ((x : P) × P)) (List P)
fn dots (n : Nat) : List P = match n { Zero ↦ Nil P; Suc m ↦ Cons P (Dot 5) (dots m) }
fn total (t : P) : Int = match t { Dot k ↦ div_int 60 k; Pairs c d ↦ match c { None ↦ 1;
  Some p ↦ match d { Nil ↦ $p.1; Cons q rest ↦ add_int (add_int $p.2 $q) $rest } } }
fn some (n : Nat) : P = match n { Zero ↦ Dot 4;
  Suc m ↦ Pairs (Some ((x : P) × P) (Dot 4, some m)) (dots m) }
";

/// A list of the first child `k` and a `d` of as many leaves as there are operands.
fn sum_of(k: u32) -> String {
    format!("(sum (Node (Cons T (Leaf {k}) (Nil T)) (row (count ws))))")
}

/// The two halves of the pair hold `a` and `b`.
fn total_of(a: &str, b: &str) -> String {
    format!("(total (Pairs (Some ((x : P) × P) (Dot {a}, Dot {b})) (dots (count ws))))")
}

/// How the program with these `folds` and this `answer` ends.
#[track_caller]
fn ends(name: &str, folds: &[&str], answer: &str, statuses: Ends) {
    Program::built(&with_results(&folds.concat()), answer).ends(name, statuses);
}

/// The first run reads the leaf 0, and no other.
fn faults_first(statuses: [i32; 3]) -> Ends {
    let [one, two, three] = statuses.map(Some);
    [FAULT, one, two, three]
}

#[test]
fn a_fold_keeps_its_form_beside_one_without() {
    let (sum, total) = (sum_of(0), total_of("4", "3"));
    let both = faults_first([59, 91, 123]);
    ends(
        "before",
        &[SUM, TOTAL],
        &format!("add_int {sum} {total}"),
        both,
    );
    ends(
        "after",
        &[SUM, TOTAL],
        &format!("add_int {total} {sum}"),
        both,
    );
    let twice = format!("add_int (add_int {sum} {total}) {sum}");
    ends("twice", &[SUM, TOTAL], &twice, faults_first([71, 103, 135]));
}

/// Two other ways to have no form: a child beside a number, and no fault in the neighbour.
#[test]
fn the_neighbour_may_have_another_shape() {
    let keys = "
data P = Dot Int | Pairs (Option ((_ : Int) × P)) (List P)
fn dots (n : Nat) : List P = match n { Zero ↦ Nil P; Suc m ↦ Cons P (Dot 5) (dots m) }
fn total (t : P) : Int = match t { Dot k ↦ div_int 60 k; Pairs c d ↦ match c { None ↦ 1;
  Some p ↦ match d { Nil ↦ add_int p.1 $p; Cons q rest ↦ add_int (add_int $p $q) $rest } } }
";
    let total = "(total (Pairs (Some ((_ : Int) × P) (7, Dot 4)) (dots (count ws))))";
    let answer = format!("add_int {} {total}", sum_of(0));
    ends(
        "a number",
        &[SUM, keys],
        &answer,
        faults_first([61, 88, 115]),
    );

    let plain = SUM.replace("div_int 60 k", "k");
    let answer = format!("add_int {} {}", sum_of(0), total_of("4", "3"));
    ends(
        "no fault",
        &[&plain, TOTAL],
        &answer,
        all([15, 52, 84, 116]),
    );
}

#[test]
fn a_fold_keeps_its_form_where_one_without_reads_its_answer_and_the_other_way() {
    let leaf = format!(
        "(add_int 1 (match count ws {{ Zero ↦ 3; Suc _ ↦ {} }}))",
        sum_of(0)
    );
    let answer = total_of(&leaf, "3");
    ends(
        "reads the sum",
        &[SUM, TOTAL],
        &answer,
        all([15, 36, 68, 100]),
    );

    let leaf = format!("(Leaf (add_int 1 {}))", total_of("4", "3"));
    let answer = format!(
        "sum (Node (Cons T (Leaf 0) (Cons T {leaf} (Nil T))) (Cons T {leaf} (row (count ws))))"
    );
    ends("reads the total", &[SUM, TOTAL], &answer, all([3, 1, 1, 1]));
}

/// The fold with a form stands in a turn of the one without.
#[test]
fn a_fold_keeps_its_form_inside_one_without() {
    let total = TOTAL
        .replace("Dot Int", "Dot T Int")
        .replace("Dot k ↦ div_int 60 k", "Dot x k ↦ add_int (sum x) k")
        .replace("(Dot 5)", "(Dot (Leaf 4) 5)")
        .replace("Dot 4", "Dot (Leaf 4) 4");
    let tree = "(Node (Cons T (Leaf 0) (Nil T)) (row (count ws)))";
    let answer = total_of(&format!("{tree} 4"), &format!("{tree} 3"));
    ends(
        "inside",
        &[SUM, &total],
        &answer,
        faults_first([51, 86, 121]),
    );
}

/// `sum`, with `turn` where a run has a child `q`, for a tree with a `P` named `x`.
fn around(turn: &str, k: u32, statuses: Ends) {
    let sum = SUM
        .replace("Node (List T)", "Node P (List T)")
        .replace("Node c d", "Node x c d")
        .replace("Cons q _ ↦ $q", &format!("Cons q _ ↦ {turn}"));
    let tree = format!("sum (Node (some (count ws)) (Cons T (Leaf {k}) (Nil T)) (row (count ws)))");
    ends(&format!("{turn}, {k}"), &[TOTAL, &sum], &tree, statuses);
}

/// The fold without a form stands in a turn of the one with. There it becomes a function that
/// does not call itself. With a leaf 4 no result faults that a run does not read: that is a
/// program which built before, so it may not be refused.
#[test]
fn a_fold_keeps_its_form_around_one_without() {
    around("add_int (total x) $q", 0, faults_first([27, 54, 135]));
    around("add_int $q (total x)", 4, all([15, 27, 54, 135]));
}

#[test]
fn two_folds_without_a_form_stand_in_one_turn() {
    let turn = "add_int (total x) (add_int $q (div_int (total x) 3))";
    around(turn, 0, faults_first([32, 68, 176]));
    around(turn, 4, all([15, 32, 68, 176]));
}

#[test]
fn a_turn_chooses_by_the_answer_of_a_fold_without_a_form() {
    let turn = "(match leq_int (total x) 30 { True ↦ $q; False ↦ add_int $q (total x) })";
    around(turn, 0, faults_first([12, 54, 135]));
    around(turn, 4, all([15, 12, 54, 135]));
}

/// What the inner fold is over comes out of a call of the function around it.
#[test]
fn a_fold_without_a_form_is_over_what_the_other_answers() {
    let pick = "
fn pick (k : Int) (x : P) : P = match leq_int k 30 { True ↦ x;
  False ↦ Pairs (None ((a : P) × P)) (Nil P) }
";
    let sum = SUM
        .replace("Node (List T)", "Node P (List T)")
        .replace("Node c d", "Node x c d")
        .replace("Cons q _ ↦ $q", "Cons q _ ↦ total (pick $q x)");
    for (k, first) in [(0, FAULT), (4, Some(15))] {
        let tree =
            format!("sum (Node (some (count ws)) (Cons T (Leaf {k}) (Nil T)) (row (count ws)))");
        let statuses = [first, Some(15), Some(42), Some(123)];
        ends("over an answer", &[TOTAL, pick, &sum], &tree, statuses);
    }
}

/// A fold with a form in one without, and that in another with a form.
#[test]
fn folds_with_and_without_a_form_take_turns() {
    let inner = SUM
        .replace("T ", "U ")
        .replace("T)", "U)")
        .replace("T;", "U;")
        .replace("row", "urow")
        .replace("sum", "usum")
        .replace("Leaf", "ULeaf")
        .replace("Node", "UNode");
    let total = TOTAL
        .replace("Dot Int", "Dot U Int")
        .replace("Dot k ↦ div_int 60 k", "Dot x k ↦ add_int (usum x) k")
        .replace("(Dot 5)", "(Dot (ULeaf 4) 5)")
        .replace("Zero ↦ Dot 4", "Zero ↦ Dot (ULeaf 4) 4")
        .replace(
            "(Dot 4,",
            "(Dot (UNode (Cons U (ULeaf 0) (Nil U)) (Cons U (ULeaf 6) (Nil U))) 4,",
        );
    let sum = SUM
        .replace("Node (List T)", "Node P (List T)")
        .replace("Node c d", "Node x c d")
        .replace("Cons q _ ↦ $q", "Cons q _ ↦ add_int (total x) $q");
    for (k, first) in [(0, FAULT), (4, Some(15))] {
        let tree =
            format!("sum (Node (some (count ws)) (Cons T (Leaf {k}) (Nil T)) (row (count ws)))");
        let statuses = [first, Some(26), Some(60), Some(162)];
        ends("three deep", &[&inner, &total, &sum], &tree, statuses);
    }
}

/// A fold that stays gets its results bound where every run of an arm reads them. So a run
/// through another arm does not see the fault in the second half.
#[test]
fn a_fold_that_stays_reads_a_half_only_in_the_arm_that_does() {
    let answer = format!("add_int {} {}", sum_of(4), total_of("4", "0"));
    let statuses = [Some(30), FAULT, FAULT, FAULT];
    ends("a half", &[SUM, TOTAL], &answer, statuses);
}

/// `fold`, which takes the function `g` and applies it to each leaf.
fn taking(fold: &str) -> String {
    let fold = fold.replace("(t : ", "(g : Int → Int) (t : ");
    fold.replace("div_int 60 k", "g k")
}

/// `total`, whose leaves add `reads`, the result of a fold around it. That result is bound in
/// front before `total` is, and to read it there cannot fault.
fn total_that_reads(reads: &str) -> String {
    let halves = "(Some ((x : P) × P) (Dot 1, Dot 2))";
    format!("total (λk. add_int k {reads}) (Pairs {halves} (dots m))")
}

/// The fold that stays reads the result of a fold around it. Nothing else in it can fault.
#[test]
fn a_fold_that_stays_reads_the_result_of_one_around_it() {
    let total = taking(TOTAL);
    let over_list = format!(
        "
data R = RL Int | RN (List R)
fn one (n : Nat) : R = match n {{ Zero ↦ RL 6; Suc _ ↦ RN (Cons R (RL 10) (Nil R)) }}
fn outer (g : Int → Int) (t : R) (m : Nat) : Int = match t {{ RL j ↦ g j;
  RN c ↦ match c {{ Nil ↦ 1; Cons p _ ↦ {} }} }}
",
        total_that_reads("$p")
    );
    let sum = sum_of(4);
    ends(
        "over a list",
        &[SUM, &total, &over_list],
        &format!("add_int {sum} (outer (λk. div_int 60 k) (one (count ws)) (count ws))"),
        all([25, 38, 57, 76]),
    );

    // The fold around it has no form either.
    let over_pair = format!(
        "
data Q = QL Int | QN (Option ((x : Q) × Q)) (List Q)
fn qs (n : Nat) : List Q = match n {{ Zero ↦ Nil Q; Suc m ↦ Cons Q (QL 5) (qs m) }}
fn big (h : Int → Int) (m : Nat) (t : Q) : Int = match t {{ QL k ↦ h k;
  QN c d ↦ match c {{ None ↦ 1; Some p ↦ match d {{ Nil ↦ $p.1; Cons q _ ↦ {} }} }} }}
",
        total_that_reads("$q")
    );
    let pair = "(QN (Some ((x : Q) × Q) (QL 4, QL 3)) (qs (count ws)))";
    ends(
        "over a pair",
        &[SUM, &total, &over_pair],
        &format!("add_int {sum} (big (λk. div_int 60 k) (count ws) {pair})"),
        all([30, 56, 87, 118]),
    );

    // Both stand in a turn of one that has.
    let around = "
data V = VL Int | VN Q (List V) (List V)
fn vs (n : Nat) : List V = match n { Zero ↦ Nil V; Suc m ↦ Cons V (VL 5) (vs m) }
fn vsum (m : Nat) (t : V) : Int = match t { VL k ↦ div_int 60 k; VN x c d ↦ match c { Nil ↦ 1;
  Cons p _ ↦ match d { Nil ↦ $p; Cons q _ ↦ add_int (big (λk. div_int 60 k) m x) $q } } }
";
    ends(
        "in a turn",
        &[&total, &over_pair, around],
        &format!("vsum (count ws) (VN {pair} (Cons V (VL 4) (Nil V)) (vs (count ws)))"),
        all([15, 56, 87, 118]),
    );
}

/// No result of the fold that stays can fault.
#[test]
fn a_fold_that_stays_and_cannot_fault_builds_beside_another() {
    let total = TOTAL.replace("div_int 60 k", "add_int 2 k");
    let answer = format!("add_int {} {}", sum_of(4), total_of("4", "3"));
    ends("harmless", &[SUM, &total], &answer, all([21, 30, 42, 54]));
}

/// Promise class: transition sentinel. Native code faults in a result that the run does not
/// read, as it did before. It is red when such a fold gets a form of its own.
#[track_caller]
fn still_faults(name: &str, folds: &[&str], answer: &str, statuses: Ends) {
    let program = Program::built(&with_results(&folds.concat()), answer);
    for (operands, expected) in statuses.into_iter().enumerate() {
        let status = program.interpreted(operands).status.code();
        assert_eq!(
            status,
            expected.or(Some(101)),
            "{name}, {operands} operands"
        );
        let native = program.native(operands);
        let said = String::from_utf8_lossy(&native.stderr);
        assert!(
            said.contains("ken native trap"),
            "{name}, {operands}: {said}"
        );
        assert_eq!(native.status.code(), Some(1), "{name}, {operands} operands");
    }
}

#[test]
fn a_half_that_no_run_reads_still_faults() {
    let alone = [Some(15), FAULT, FAULT, FAULT];
    still_faults("alone", &[TOTAL], &total_of("4", "0"), alone);

    let deep = TOTAL.replace(
        "add_int (add_int $p.2 $q) $rest",
        "add_int $q (match leq_int $rest 900 { True ↦ $p.1; False ↦ $p.2 })",
    );
    let answer = format!("add_int {} {}", sum_of(4), total_of("4", "0"));
    still_faults("deep", &[SUM, &deep], &answer, all([30, 39, 39, 39]));
}

/// The function that `total` gets reads the result for `q`. So a function made of `total`
/// would call that made of `sum`, which the kernel would have to follow.
#[test]
fn a_fold_that_is_called_from_a_turn_of_such_a_fold_stays() {
    let total = taking(TOTAL);
    let sum = taking(SUM)
        .replace("Node (List T)", "Node P (List T)")
        .replace("Node c d", "Node x c d")
        .replace("Cons q _ ↦ $q", "Cons q _ ↦ total (λk. add_int (g k) $q) x");
    let tree = |k: u32| {
        format!(
            "sum (λk. div_int 60 k)
      (Node (some (count ws)) (Cons T (Leaf {k}) (Nil T)) (row (count ws)))"
        )
    };
    still_faults(
        "called",
        &[&total, &sum],
        &tree(0),
        faults_first([27, 78, 231]),
    );
    ends(
        "no fault",
        &[&total, &sum],
        &tree(4),
        all([15, 27, 78, 231]),
    );
    // A third fold, beside these, has its form all the same.
    let beside = SUM
        .replace("T ", "U ")
        .replace("T)", "U)")
        .replace("T;", "U;");
    let beside = ["row", "sum", "Leaf", "Node"]
        .iter()
        .fold(beside, |text, name| text.replace(name, &format!("{name}U")));
    let other = "(sumU (NodeU (Cons U (LeafU 0) (Nil U)) (rowU (count ws))))";
    let answer = format!("add_int {other} ({})", tree(4));
    let statuses = faults_first([39, 90, 243]);
    ends("beside", &[&total, &sum, &beside], &answer, statuses);
}

/// `$i` is the number of a level, `$h` that of the one below.
fn levels(count: usize, lowest: &str, level: &str) -> String {
    let above = (1..count).map(|i| {
        let text = level.replace("$i", &i.to_string());
        text.replace("$h", &(i - 1).to_string())
    });
    std::iter::once(lowest.to_owned()).chain(above).collect()
}

/// A turn of each fold without a form holds the next one. The work on them may not double
/// with each: [`SECONDS`] ends the build.
#[test]
fn folds_without_a_form_in_each_other_build_in_time() {
    let fold = |leaf: &str, arm: &str| {
        format!(
            "
data P$i = Dot$i {leaf} | Pairs$i (Option ((x : P$i) × P$i)) (List P$i)
fn total$i (t : P$i) : Int = match t {{ Dot$i k ↦ {arm}; Pairs$i c d ↦ match c {{ None ↦ 1;
  Some p ↦ match d {{ Nil ↦ %p.1; Cons q rest ↦ add_int (add_int %p.2 %q) %rest }} }} }}
fn dot$i (k : Int) : P$i = Dot$i $of
fn dots$i (n : Nat) : List P$i = match n {{ Zero ↦ Nil P$i; Suc m ↦ Cons P$i (dot$i 5) (dots$i m) }}
"
        )
    };
    const LEVELS: usize = 20;
    let lowest = fold("Int", "div_int 60 k")
        .replace("$of", "k")
        .replace("$i", "0");
    let level = fold("P$h", "total$h k").replace("$of", "(dot$h k)");
    let folds = levels(LEVELS, &lowest, &level).replace('%', "$");
    let i = LEVELS - 1;
    let answer = format!(
        "total{i} (Pairs{i} (Some ((x : P{i}) × P{i}) (dot{i} 4, dot{i} 3)) (dots{i} (count ws)))"
    );
    ends("nested", &[&folds], &answer, all([15, 47, 79, 111]));
}

/// Each fold without a form is over a tree that the answer of the next one chooses. None can
/// fault: else its answer is bound in front, and it stands in no other.
#[test]
fn folds_without_a_form_over_each_other_build_in_time() {
    let total = TOTAL.replace("div_int 60 k", "add_int 2 k");
    let pick = "
fn pick (k : Int) (x : P) : P = match leq_int k 30 { True ↦ x;
  False ↦ Pairs (None ((a : P) × P)) (Nil P) }
";
    let over = |inner, _| format!("(total (pick {inner} (some (count ws))))");
    let nested = (0..20).fold("4".to_owned(), over);
    let answer = format!("add_int {} {nested}", sum_of(4));
    ends("over", &[SUM, &total, pick], &answer, all([21, 18, 31, 13]));
}

/// The same with a fold that has a form around each, whose result it reads. Before, each fold
/// was copied with what stands in it, and four levels took more memory than a build may.
#[test]
fn folds_with_and_without_a_form_in_each_other_build_in_time() {
    let sum = |leaf: &str, turn: &str| {
        format!(
            "
data T$i = Leaf$i Int | Node$i {leaf}(List T$i) (List T$i)
fn row$i (n : Nat) : List T$i = match n {{ Zero ↦ Nil T$i; Suc m ↦ Cons T$i (Leaf$i 30) (row$i m) }}
fn sum$i (t : T$i) : Int = match t {{ Leaf$i k ↦ div_int 60 k; Node$i {turn} }} }} }}
fn tree$i (n : Nat) : T$i = Node$i $x(Cons T$i (Leaf$i 60) (Nil T$i)) (row$i n)
"
        )
    };
    let arms = |turn: &str| {
        format!("c d ↦ match c {{ Nil ↦ 1; Cons p _ ↦ match d {{ Nil ↦ %p; Cons q _ ↦ {turn}")
    };
    let lowest = sum("", &arms("%q")).replace("$x", "").replace("$i", "0");
    let total = "
data P$i = Dot$i T$h Int | Pairs$i (Option ((x : P$i) × P$i)) (List P$i)
fn total$i (z : Int) (t : P$i) : Int = match t { Dot$i y k ↦ add_int z (add_int (sum$h y) k);
  Pairs$i c d ↦ match c { None ↦ 1; Some p ↦ match d { Nil ↦ %p.1;
    Cons q rest ↦ add_int (add_int %p.2 %q) %rest } } }
";
    let around = sum("P$i ", &format!("x {}", arms("total$i %q x")));
    let level = format!("{total}{}", around.replace("$x", "(Dot$i (tree$h n) 1) "));
    const LEVELS: usize = 6;
    let folds = levels(LEVELS, &lowest, &level).replace('%', "$");
    let i = LEVELS - 1;
    let answer = format!("sum{i} (tree{i} (count ws))");
    ends("in turns", &[&folds], &answer, all([1, 17, 17, 17]));
}
