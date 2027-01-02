//! LANG-NATIVE-FOLD-THAT-ANSWERS-DATA-GROWS-THE-BUILD: a child's result that is read in
//! several places is compiled once as a function, whatever data it is. Before, only a number
//! or bytes were. Any other answer was written at each read, with the results of its own
//! children in it, and a tree of eight levels had no program.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.2 and §3.3; Architect evt_52jt0sj2p0y30.
//!
//! **Promise classes.** That both lanes end alike, that the object grows with the tree, and
//! that the type of an answer does not double it, are durable invariants. Each status is a
//! normative compatibility vector: a leaf divides 60 by its number, a zero there is a fault.
//!
//! **MEASURED:** the exit status of both lanes, the size of the object, and that a build and
//! a run end within a limit of processor time. **CLAIMED:** a result of any data that a
//! binding can hold is written once and computed by the runs that read it, once in each run
//! of a place that reads it twice. A type or a proof reads nothing. **THE GAP:** an answer
//! that holds a function, or whose type an earlier field decides, is still written at each
//! read, and so is one that is computed with a match on a type that another match computes.
//! A part that no run reads is now compiled with the rest. If native code has no form for a
//! construct in it, every result is written at each read after all, as long as the program
//! does not grow too large with that.
#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The largest build here takes about 5 s in an optimized `ken`.
const SECONDS: libc::rlim_t = 120;

const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ rest ↦ add_int 1 (count rest) }

data T = Leaf Int | Node Int (List T)
const Num : Type = Int
record R { ra : Int, rb : Int }
data W = MkW Int Int
fn low (w : W) : Int = match w { MkW x _ ↦ x }
fn first (o : Prod Int Int) : Int = match o { MkProd x _ ↦ x }
fn value (o : Option Int) : Int = match o { None ↦ 5; Some v ↦ v }
fn head (o : List Int) : Int = match o { Nil ↦ 5; Cons v _ ↦ v }
"#;

/// What a fold answers: a type, a value of it made of a number `x` and the node's key, and
/// that number taken out of a value again.
struct Answer {
    ty: &'static str,
    made: &'static str,
    taken: &'static str,
}

const INT: Answer = Answer {
    ty: "Int",
    made: "$x",
    taken: "$r",
};
const ALIAS: Answer = Answer { ty: "Num", ..INT };
const PAIR: Answer = Answer {
    ty: "((_ : Int) × Int)",
    made: "(($x, k) : (_ : Int) × Int)",
    taken: "$r.1",
};
const RECORD: Answer = Answer {
    ty: "R",
    made: "({ ra = $x, rb = k } : R)",
    taken: "($r : R).ra",
};
const FAMILY: Answer = Answer {
    ty: "W",
    made: "(MkW $x k)",
    taken: "(low $r)",
};
const PROD: Answer = Answer {
    ty: "(Prod Int Int)",
    made: "(MkProd Int Int $x k)",
    taken: "(first $r)",
};
const OPTION: Answer = Answer {
    ty: "(Option Int)",
    made: "(Some Int $x)",
    taken: "(value $r)",
};
const LIST: Answer = Answer {
    ty: "(List Int)",
    made: "(Cons Int $x (Nil Int))",
    taken: "(head $r)",
};
/// A number with a proof, which nothing computes.
const PROVED: Answer = Answer {
    ty: "((n : Int) × Holds True)",
    made: "(($x, about k) : (n : Int) × Holds True)",
    taken: "$r.1",
};

/// A pair with a proof.
const PROVED_PAIR: Answer = Answer {
    ty: "((n : (_ : Int) × Int) × Holds True)",
    made: "((($x, k) : (_ : Int) × Int), about k) : (n : (_ : Int) × Int) × Holds True",
    taken: "$r.1.1",
};

const PROOFS: &str = "fn Holds (b : Bool) : Prop = Equal Bool b True
theorem same (b : Bool) : Equal Bool b b = Refl
theorem about (x : Int) : Holds True = same True
";

impl Answer {
    fn made(&self, x: &str) -> String {
        self.made.replace("$x", &format!("({x})"))
    }

    fn taken(&self, r: &str) -> String {
        self.taken.replace("$r", &format!("({r})"))
    }

    /// `text` with the number in the first child's result for `$p` and that whole result
    /// for `$whole`.
    fn reads(&self, text: &str) -> String {
        const RESULT: &str = "recursive result for p";
        text.replace("$p", &self.taken(RESULT))
            .replace("$whole", &format!("({RESULT})"))
    }

    /// A fold whose arm for a node with key `k` and first child `p` computes the number `arm`.
    fn fold(&self, arm: &str, tree: &str) -> String {
        let arm = self.made(&format!("mod_int ({arm}) 97"));
        self.with_arm("", "", &arm, tree)
    }

    /// The same with the whole `arm`. `given` is a parameter of the fold, if there is one.
    fn with_arm(&self, declarations: &str, given: &str, arm: &str, tree: &str) -> String {
        let (ty, arm) = (self.ty, self.reads(arm));
        let parameter = given.split(':').next().unwrap().trim_start_matches('(');
        let cost = format!("cost {parameter} {tree}");
        format!(
            "{declarations}
fn cost {given} (t : T) : {ty} = match t {{ Leaf k ↦ {}; Node k c ↦ match c {{ Nil ↦ {};
  Cons p more ↦ {arm} }} }}
fn answer {given} (a : Int) : Int = {}",
            self.made("div_int 60 k"),
            self.made("0"),
            self.taken(&cost)
        )
    }
}

/// A tree with one child in each node, over a leaf that holds `leaf`. The keys are given
/// from the lowest node to the uppermost.
fn chain(leaf: &str, keys: impl IntoIterator<Item = usize>) -> String {
    keys.into_iter()
        .fold(format!("(Leaf {leaf})"), |below, key| {
            format!("(Node (add_int a {key}) (Cons T {below} (Nil T)))")
        })
}

/// A chain over a leaf that is never zero, with the keys `a`, `a + 1`, `a + 2` and so on.
fn tree(levels: usize) -> String {
    chain("(add_int a 2)", 0..levels)
}

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

/// A program that ends with 100 and `answer`, for as many operands as `a` says. `given` is
/// what the fold's parameter gets, if it has one.
fn whole(functions: &str, given: &str) -> String {
    format!(
        "{HEAD}
{functions}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput operands _ _ ↦ host_pure FullAccess ExitCode
    (ExitCode.Failure (int_to_uint8_raw (add_int 100 (answer {given} (count operands))))) }}
"
    )
}

fn native_build(text: &str) -> (Program, Output) {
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
    (Program { directory, source }, output)
}

impl Program {
    #[track_caller]
    fn built(text: &str) -> Self {
        let (program, output) = native_build(text);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{}: {error}{text}", output.status);
        program
    }

    fn object_size(&self) -> u64 {
        let object = self.directory.path().join("artifact/ken-entrypoint.o");
        std::fs::metadata(object).unwrap().len()
    }

    /// Both lanes end with each of `expected` for 0, 1 and more operands, or with a fault
    /// where it is `None`.
    #[track_caller]
    fn ends(&self, name: &str, expected: &[Option<i32>]) {
        for (operands, expected) in expected.iter().enumerate() {
            let [interpreted, native] = [self.interpreted(), self.native()].map(|mut lane| {
                lane.args(std::iter::repeat_n("x", operands));
                limited(lane)
            });
            let codes = [&interpreted, &native].map(|output| output.status.code());
            let said =
                [&interpreted, &native].map(|output| String::from_utf8_lossy(&output.stderr));
            // A native fault ends with 1.
            let wanted = expected.map_or([Some(101), Some(1)], |status| [Some(status); 2]);
            assert_eq!(codes, wanted, "{name}, {operands} operands: {said:?}");
            let faulted = said[0].contains("zero divisor");
            let trapped = said[1].contains("ken native trap");
            let faults = [expected.is_none(); 2];
            assert_eq!([faulted, trapped], faults, "{name}, {operands}: {said:?}");
        }
    }

    fn interpreted(&self) -> Command {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&self.source).arg("--");
        interpreter
    }

    fn native(&self) -> Command {
        Command::new(self.directory.path().join("artifact/ken-starter"))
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

/// One arm does not read the result, and one that does stands behind another decision.
const IN_SOME_ARMS: &str = "match leq_int k 1 { True ↦ $p; False ↦
  match leq_int k 2 { True ↦ add_int $p 1; False ↦
    match leq_int k 3 { True ↦ 7; False ↦ $p } } }";

/// Two more levels add at most twice what the two before them added.
#[track_caller]
fn check_growth(name: &str, answer: &Answer) {
    let programs = [4, 6, 8]
        .map(|levels| Program::built(&whole(&answer.fold(IN_SOME_ARMS, &tree(levels)), "")));
    let [small, middle, large] = programs.each_ref().map(Program::object_size);
    assert!(
        large - middle <= 2 * (middle - small),
        "{name}: {small}, {middle}, {large}"
    );
    programs[2].ends(name, &[Some(107), Some(107)]);
}

#[test]
fn an_answer_by_another_name_is_written_once() {
    check_growth("alias", &ALIAS);
}

#[test]
fn an_answer_that_is_a_pair_is_written_once() {
    check_growth("pair", &PAIR);
}

#[test]
fn an_answer_of_a_family_is_written_once() {
    check_growth("family", &FAMILY);
}

#[test]
fn an_answer_of_a_library_type_is_written_once() {
    check_growth("Prod", &PROD);
    check_growth("Option", &OPTION);
}

/// The type of an answer adds its parts to the object, and no second copy of a result. With
/// one at each read these programs of six levels were up to 20 times as large.
#[track_caller]
fn check_reads(name: &str, arm: &str, ends: [i32; 2]) {
    let [number, others @ ..] = [
        ("Int", &INT),
        ("pair", &PAIR),
        ("record", &RECORD),
        ("list", &LIST),
        ("alias", &ALIAS),
    ]
    .map(|(answer, form)| {
        let program = Program::built(&whole(&form.fold(arm, &tree(6)), ""));
        program.ends(&format!("{name}, {answer}"), &ends.map(Some));
        (answer, program.object_size())
    });
    for (answer, size) in others {
        assert!(size <= 2 * number.1, "{name}, {answer}: {size}, {number:?}");
    }
}

#[test]
fn a_result_of_any_data_that_some_arms_read_is_written_once() {
    check_reads("some arms", IN_SOME_ARMS, [107, 107]);
}

#[test]
fn a_result_of_any_data_that_two_arguments_may_read_is_written_once() {
    let arm = "add_int (match leq_int k 1 { True ↦ 0; False ↦ $p })
      (match leq_int 6 k { True ↦ 0; False ↦ $p })";
    check_reads("two arguments", arm, [192, 129]);
}

#[test]
fn a_result_of_any_data_that_is_read_under_a_call_is_written_once() {
    let arm = "add_int k (match leq_int k 0 { True ↦ 0; False ↦
      match leq_int $p 9 { True ↦ 9; False ↦ $p } })";
    check_reads("under a call", arm, [124, 141]);
}

#[test]
fn a_result_of_any_data_that_is_read_under_a_let_is_written_once() {
    let arm = "let w : Int = add_int k 1 in match leq_int k 1 { True ↦ add_int w $p; False ↦
      match leq_int w 3 { True ↦ 7; False ↦ add_int $p w } }";
    check_reads("under a let", arm, [122, 129]);
}

/// Two of three nodes read both parts of their child's result. A run that computed the child
/// for each of them would double the work with each level, and would reach the limit of its
/// memory long before the 16th.
#[test]
fn both_parts_of_a_result_are_computed_once() {
    let arm = |second: &str| {
        "match leq_int k 1 { True ↦ add_int $p $q; False ↦ match leq_int k 2 {
           True ↦ match leq_int $q $p { True ↦ $p; False ↦ $q }; False ↦
             match leq_int k 3 { True ↦ 7; False ↦ $q } } }"
            .replace("$q", second)
    };
    let keys = || (0..16).map(|level| level % 3);
    for (name, answer, second) in [
        ("pair", &PAIR, "($whole).2"),
        ("record", &RECORD, "($whole : R).rb"),
    ] {
        let arm = arm(second);
        let program = Program::built(&whole(
            &answer.fold(&arm, &chain("(add_int a 2)", keys())),
            "",
        ));
        program.ends(name, &[Some(142), Some(110)]);
        let program = Program::built(&whole(&answer.fold(&arm, &chain("a", keys())), ""));
        program.ends(&format!("{name}, a zero in the leaf"), &[None, Some(110)]);
    }
}

/// The same, where a proof that names the result stands in front of the reads.
#[test]
fn a_proof_in_a_let_does_not_hide_the_reads_behind_it() {
    let number = "mod_int (match leq_int k 1 { True ↦ add_int $p ($whole).1.2; False ↦
      match leq_int k 2 { True ↦ add_int ($whole).1.2 $p; False ↦ 7 } }) 97";
    let arm = format!(
        "let q : Holds True = about $p in
           ((({number}, k) : (_ : Int) × Int), q) : (n : (_ : Int) × Int) × Holds True"
    );
    let tree = chain("(add_int a 2)", (0..16).map(|level| level % 3));
    let fold = PROVED_PAIR.with_arm(PROOFS, "", &arm, &tree);
    Program::built(&whole(&fold, "")).ends("16 levels", &[Some(147), Some(110)]);
}

/// The leaf holds the number of operands, so without one it faults if it is read.
#[test]
fn a_proof_in_a_pair_reads_no_result() {
    let with = |x: &str, proof: &str| format!("(({x}, {proof}) : (n : Int) × Holds True)");
    let twice = "about (add_int $p $p)";
    for (name, arm, ends) in [
        ("named once", with("k", "about $p"), [Some(102), Some(103)]),
        ("named twice", with("k", twice), [Some(102), Some(103)]),
        (
            "in an arm",
            format!(
                "match leq_int k 2 {{ True ↦ {}; False ↦ {} }}",
                with("k", twice),
                with("add_int $p $p", "about $p")
            ),
            [Some(102), Some(104)],
        ),
        (
            "in a let",
            format!("let q : Holds True = {twice} in {}", with("k", "q")),
            [Some(102), Some(103)],
        ),
        (
            "beside a number that reads it",
            with("mod_int (add_int $p $p) 97", twice),
            [None, Some(146)],
        ),
    ] {
        let fold = PROVED.with_arm(PROOFS, "", &arm, &chain("a", 1..3));
        Program::built(&whole(&fold, "")).ends(name, &ends);
    }
}

/// `total` has its children in a pair, so the folds of this program do not become functions
/// that call themselves, and a result is bound in front of a match with results of its own.
/// The result of the leaf with the zero stands in such a match, but only for a proof.
/// LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER may find another way for these folds;
/// the ends stay.
#[test]
fn a_proof_reads_no_result_where_results_are_bound_in_front() {
    let proof = "about (match d { Nil ↦ (recursive result for p).1;
      Cons q _ ↦ (recursive result for q).1 })";
    for (name, ty, of, proof) in [
        ("a proof", "Holds True", "about 1", proof.to_owned()),
        (
            "a function that answers one",
            "((m : Nat) → Holds True)",
            "λm. about 1",
            format!("λm. {proof}"),
        ),
    ] {
        let text = format!(
            "{PROOFS}
data B = End Int | Two (List B) (List B)
fn ends (xs : List Bytes) : List B = match xs {{ Nil ↦ Nil B; Cons _ r ↦ Cons B (End 5) (ends r) }}
fn sum (t : B) : (n : Int) × {ty} = match t {{
  End k ↦ ((div_int 60 k, {of}) : (n : Int) × {ty});
  Two c d ↦ match c {{ Nil ↦ ((1, {of}) : (n : Int) × {ty});
    Cons p _ ↦ ((7, {proof}) : (n : Int) × {ty}) }} }}
data P = Dot Int | Pairs (Option ((x : P) × P)) (List P)
fn dots (xs : List Bytes) : List P = match xs {{ Nil ↦ Nil P; Cons _ r ↦ Cons P (Dot 5) (dots r) }}
fn total (t : P) : Int = match t {{ Dot k ↦ div_int 60 k; Pairs c d ↦ match c {{ None ↦ 1;
  Some p ↦ match d {{ Nil ↦ (recursive result for p).1; Cons q rest ↦
    add_int (add_int (recursive result for p).2 (recursive result for q)) (recursive result for rest) }} }} }}
fn answer (xs : List Bytes) (_ : Int) : Int = add_int
  (sum (Two (Cons B (End 0) (Nil B)) (ends xs))).1
  (total (Pairs (Some ((x : P) × P) (Dot 4, Dot 3)) (dots xs)))"
        );
        let ends = [Some(122), Some(154), Some(186), Some(218)];
        Program::built(&whole(&text, "operands")).ends(name, &ends);
    }
}

/// Written at each read, neither program of six levels had an object after 12 s.
#[test]
fn a_result_may_be_a_match_that_answers_a_pair_or_hold_another_fold() {
    let arm = format!(
        "match leq_int k 1 {{ True ↦ $whole; False ↦ match leq_int k 2 {{ True ↦ {};
           False ↦ match leq_int k 3 {{ True ↦ {}; False ↦ $whole }} }} }}",
        PAIR.made("add_int $p 1"),
        PAIR.made("7"),
    );
    let program = Program::built(&whole(&PAIR.with_arm("", "", &arm, &tree(6)), ""));
    program.ends("the child's whole pair", &[Some(107), Some(107)]);

    let number = "data N = Z | S (Option N)
fn number (xs : List Bytes) : N = match xs { Nil ↦ Z; Cons _ rest ↦ S (Some N (number rest)) }
fn length (n : N) : Int = match n { Z ↦ 0; S o ↦ match o { None ↦ 0;
  Some m ↦ add_int 1 (recursive result for m) } }";
    let arm = format!("mod_int (add_int (length n) ({IN_SOME_ARMS})) 97");
    let fold = INT.with_arm(
        number,
        "(n : N)",
        &arm,
        &chain("(add_int a 2)", (0..6).map(|k| k % 3)),
    );
    let program = Program::built(&whole(&fold, "(number operands)"));
    program.ends("a fold over data of the run", &[Some(132), Some(108)]);
}

/// What the fold gets from a function that recurs is known only when the program runs.
#[test]
fn a_result_may_read_a_pair_from_outside_the_fold() {
    for (name, ty, made, taken) in [
        (
            "pair",
            "((_ : Int) × Int)",
            "((0, 60) : (_ : Int) × Int)",
            "z.2",
        ),
        (
            "list of pairs",
            "(List ((_ : Int) × Int))",
            "Cons ((_ : Int) × Int) ((0, 60) : (_ : Int) × Int) (Nil ((_ : Int) × Int))",
            "(match z { Nil ↦ 1; Cons v _ ↦ v.2 })",
        ),
    ] {
        let declarations = format!(
            "fn given (xs : List Bytes) : {ty} = match xs {{ Nil ↦ {made}; Cons _ r ↦ given r }}"
        );
        for (form, answer) in [("Int", &INT), ("pair", &PAIR)] {
            let arm = answer.made(&format!("mod_int (add_int {taken} ({IN_SOME_ARMS})) 97"));
            let fold = answer.with_arm(&declarations, &format!("(z : {ty})"), &arm, &tree(6));
            let program = Program::built(&whole(&fold, "(given operands)"));
            program.ends(&format!("{name}, {form}"), &[Some(190), Some(153)]);
        }
    }
}

/// Programs whose fold answers a pair with a second part that nobody reads, computed with
/// `second` from the key `k`.
fn with_unread(declarations: &str, second: &str) -> String {
    let pair = |x: &str| format!("(({x}, {second}) : (_ : Int) × Int)");
    let arm = PAIR.reads(&pair(IN_SOME_ARMS));
    whole(
        &format!(
            "{declarations}
fn cost (xs : List Bytes) (t : T) : (_ : Int) × Int = match t {{ Leaf k ↦ {};
  Node k c ↦ match c {{ Nil ↦ ((0, k) : (_ : Int) × Int); Cons p more ↦ {arm} }} }}
fn answer (xs : List Bytes) (a : Int) : Int = (cost xs {}).1",
            pair("div_int 60 k"),
            tree(3)
        ),
        "operands",
    )
}

/// Native code has no match whose type another match computes. Such a result stays written
/// at each read, where the part that nobody reads goes away.
#[test]
fn an_unread_part_that_no_definition_can_hold_still_builds() {
    let chosen = "fn Sel (b : Bool) : Type = match b { True ↦ Int; False ↦ Bytes }
fn size (b : Bool) : Sel b → Int = match b { True ↦ λx. x; False ↦ λx. bytes_length x }";
    for (name, declarations, second) in [
        (
            "a chosen type",
            r#"fn made (b : Bool) : Sel b = match b { True ↦ 3; False ↦ b"ab" }"#,
            "size (leq_int k 1) (made (leq_int k 1))",
        ),
        (
            "a pair with a chosen type",
            r#"fn made (b : Bool) : (c : Bool) × Sel c = match b {
  True ↦ ((True, 3) : (c : Bool) × Sel c); False ↦ ((False, b"ab") : (c : Bool) × Sel c) }"#,
            "(let w : (c : Bool) × Sel c = made (leq_int k 1) in size w.1 w.2)",
        ),
    ] {
        let program = Program::built(&with_unread(&format!("{chosen}\n{declarations}"), second));
        program.ends(name, &[Some(131), Some(107)]);
    }
}

/// A part that nobody reads is compiled with the rest. This one takes an octet at a place
/// that the program computes.
#[test]
fn an_unread_part_that_reads_an_octet_builds() {
    let second = r#"(match bytes_at b"abcd" (mod_int k 4) { None ↦ 0; Some _ ↦ 1 })"#;
    let program = Program::built(&with_unread("", second));
    program.ends("bytes_at", &[Some(131), Some(107)]);
}

/// Native code has no form for a recursive function that answers a function after another
/// recursion has run to its end. So the result that holds it is no function of its own in
/// the end, but written at each read, where the part that nobody reads goes away
/// (LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK).
#[test]
fn an_unread_part_that_native_code_has_no_form_for_still_builds() {
    let adds =
        "fn nat (xs : List Bytes) : Nat = match xs { Nil ↦ Suc Zero; Cons _ r ↦ Suc (nat r) }
fn size (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ add_int 1 (size m) }
fn adds (n : Nat) : Int → Int = match n {
  Zero ↦ λq. q; Suc m ↦ let s : Int = size m in λq. (adds m) (add_int q s) }";
    let program = Program::built(&with_unread(adds, "adds (nat xs) k"));
    program.ends("adds", &[Some(131), Some(107)]);
}

/// A run that reads the first part of a result computes the second one too.
#[test]
fn a_second_part_that_faults_is_seen_though_nobody_reads_it() {
    for (name, ty, pair, first) in [
        (
            "pair",
            "((_ : Int) × Int)",
            "(($x, $y) : (_ : Int) × Int)",
            "$r.1",
        ),
        ("family", "W", "(MkW $x $y)", "(low $r)"),
    ] {
        let made = |x: &str, y: &str| pair.replace("$x", x).replace("$y", y);
        let arm = made(&format!("({IN_SOME_ARMS})"), "(div_int 60 k)")
            .replace("$p", &first.replace("$r", "(recursive result for p)"));
        for levels in [1, 4] {
            let tree = chain("a", (0..levels).map(|level| (level + 1) % 3));
            let fold = format!(
                "fn cost (t : T) : {ty} = match t {{ Leaf k ↦ {}; Node k c ↦ match c {{
  Nil ↦ {}; Cons p more ↦ {arm} }} }}
fn answer (a : Int) : Int = {}",
                made("k", "(div_int 60 k)"),
                made("0", "k"),
                first.replace("$r", &format!("(cost {tree})"))
            );
            let one = if levels == 1 { 102 } else { 108 };
            Program::built(&whole(&fold, "")).ends(name, &[None, Some(one)]);
        }
    }
}

/// A statement about the number that stands beside it.
const ABOUT_ITSELF: Answer = Answer {
    ty: "((n : Int) × Equal Int n n)",
    made: "(($x, itself ($x)) : (n : Int) × Equal Int n n)",
    taken: "$r.1",
};
const ITSELF: &str = "theorem itself (x : Int) : Equal Int x x = Refl";

/// A number, a proof, a number and a proof.
const TWO_PROOFS: Answer = Answer {
    ty: "((_ : Int) × ((_ : Holds True) × ((_ : Int) × Holds True)))",
    made: "(($x, (about k, (k, about k)))
      : (_ : Int) × ((_ : Holds True) × ((_ : Int) × Holds True)))",
    taken: "$r.1",
};

/// Nothing of a proof is compiled, so it must not cost the build a factor with each level.
/// Each of these had no program when a proof kept the proofs of the levels below it, and the
/// last had none when the kernel met the number in one spelling and its proof in another.
#[test]
fn a_proof_that_names_a_result_does_not_grow_the_build_with_each_level() {
    let number = format!("mod_int ({IN_SOME_ARMS}) 97");
    let six = "about (add_int $p (add_int $p (add_int $p (add_int $p (add_int $p $p)))))";
    let proved = |proof: &str| format!("(({number}, {proof}) : (_ : Int) × Holds True)");
    let twice = format!(
        "(({number}, ({six}, (k, {six})))
           : (_ : Int) × ((_ : Holds True) × ((_ : Int) × Holds True)))"
    );
    for (name, answer, declarations, arm) in [
        ("six times", &PROVED, PROOFS, proved(six)),
        ("six times in two proofs", &TWO_PROOFS, PROOFS, twice),
        (
            "about the number",
            &ABOUT_ITSELF,
            ITSELF,
            ABOUT_ITSELF.made(&number),
        ),
    ] {
        let fold = answer.with_arm(declarations, "", &arm, &tree(8));
        Program::built(&whole(&fold, "")).ends(name, &[Some(107), Some(107)]);
    }
}

/// The type written around a pair is what gives a function in it its type (Architect
/// evt_102hgf8y6vqer): a question about the function alone, without the pair, has no answer.
#[test]
fn a_function_taken_out_of_a_written_pair_still_has_its_type() {
    let ops = "record Ops { plus : Int → Int, k : Int }";
    for (name, declaration, function) in [
        (
            "pair",
            "",
            "((λx. add_int x a, 7) : (_ : Int → Int) × Int).1",
        ),
        (
            "record",
            ops,
            "({ plus = λx. add_int x a, k = 7 } : Ops).plus",
        ),
    ] {
        let functions = format!("{declaration}\nfn answer (a : Int) : Int = ({function}) 4");
        Program::built(&whole(&functions, "")).ends(name, &[Some(104), Some(105)]);
    }
}

/// A short proof is a proof that was checked: one that does not fit is refused as before.
#[test]
fn a_wrong_proof_beside_a_result_is_refused() {
    let number = format!("mod_int ({IN_SOME_ARMS}) 97");
    for (proof, builds) in [
        (format!("itself ({number})"), true),
        ("itself k".into(), false),
    ] {
        let arm = format!("(({number}, {proof}) : (n : Int) × Equal Int n n)");
        let fold = ABOUT_ITSELF.with_arm(ITSELF, "", &arm, &tree(2));
        let (_, output) = native_build(&whole(&fold, ""));
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), builds, "{proof}: {error}");
        assert_eq!(error.contains("mismatch"), !builds, "{proof}: {error}");
    }
}
