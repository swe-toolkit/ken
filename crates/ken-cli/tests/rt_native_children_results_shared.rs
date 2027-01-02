//! RT-NATIVE-CHILDREN-RESULTS-SHARED: a fold computes the result of each child once at most
//! in a native program, also if the arm reaches the child through a container that it
//! matches twice, or through a pair.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_75sy58jara0xp.
//!
//! **Promise classes.** That both lanes agree at a depth where doubled work does not end is a
//! durable invariant, and so is that a fault stays where `ken run` has it. Each status is a
//! normative compatibility vector: what the interpreter answers.
//!
//! **MEASURED:** how both lanes end, for 30 levels and more. A native program may use
//! [`SECONDS`] of processor time and the nodes of `PROFILE`; one that doubles its work at
//! each level needs about a thousand million calls. **CLAIMED:** a container that one run can
//! match more than once is opened once, and then, as in a pair, each child's result is bound
//! for itself: a result that can fault only where every run reads it.
//!
//! **THE GAP:** a result that can fault and is read under more than one condition is still
//! computed at each read, in a container or not, and so is one that the turns of an inner fold
//! read. Such a fold doubles its work at each level. One with the turns can also be refused
//! (N0003), if the number of turns is known only at run time. To avoid that, name the result
//! inside each arm of the decisions that reads it, as
//! [`a_result_that_can_fault_is_named_where_it_is_read`] does.
//!
//! A container is also left closed if the arm would grow to more than four times its size, if
//! a match on it has a type that names what is matched, if what a match on it answers is
//! projected or called at once, or if the matches stand in a function. A container inside a
//! pair is not opened either, but no fold can read a child's result there: the elaborator
//! refuses to name it (E0016).
#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The slowest of these programs uses a few milliseconds.
const SECONDS: libc::rlim_t = 10;

/// The program ends with 10 more than `total words (grow (words + 30) words)`, below 180,
/// where `words` is the number of its arguments.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput a _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw
    (add_int 10 (mod_int (total (num (count a)) (grow (plus (count a) thirty) (num (count a)))) 180)))) }
";

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc l ↦ Suc (plus l b) }
fn num (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (num m) }
const five : Nat = Suc (Suc (Suc (Suc (Suc Zero))))
const thirty : Nat = plus five (plus five (plus five (plus five (plus five five))))
";

/// A node has a number and a list of children. A tree that grew has one at each level.
const ROSE: &str = "
data R = N Int (List R)
fn grow (l : Nat) (n : Int) : R = match l { Zero ↦ N n (Nil R); Suc m ↦ N n (Cons R (grow m n) (Nil R)) }
";

/// What a run ends with: its status, or a division by zero.
type End = Option<i32>;

const FAULT: End = None;

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Built {
    #[track_caller]
    fn new(definitions: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, format!("{HEAD}{definitions}{MAIN}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{error}{definitions}");
        Self { directory, source }
    }

    fn object(&self) -> Vec<u8> {
        std::fs::read(self.directory.path().join("artifact/ken-entrypoint.o")).unwrap()
    }

    /// Both lanes end as `expected` says for this many words.
    #[track_caller]
    fn ends(&self, name: &str, words: usize, expected: End) {
        let words = vec!["x"; words];
        let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreted.arg("run").arg(&self.source).arg("--");
        let mut native = Command::new(self.directory.path().join("artifact/ken-starter"));
        let limit = libc::rlimit {
            rlim_cur: SECONDS,
            rlim_max: SECONDS,
        };
        // SAFETY: `setrlimit` may be called between fork and exec.
        unsafe {
            native.pre_exec(move || match libc::setrlimit(libc::RLIMIT_CPU, &limit) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
        for (lane, mut command, fault) in [
            ("ken run", interpreted, "div_int has zero divisor"),
            ("native", native, "ken native trap: division by zero"),
        ] {
            let output = command.args(&words).output().unwrap();
            let error = String::from_utf8_lossy(&output.stderr);
            let end = match error.contains(fault) {
                true => FAULT,
                false => output.status.code().or(Some(-1)),
            };
            let count = words.len();
            assert_eq!(end, expected, "{name}, {lane}, {count} words: {error}");
        }
    }
}

/// `total`, whose arm for a node with number `x` and children `kids` is `arm`.
fn total(arm: &str) -> String {
    format!("fn total (z : Int) (t : R) : Int = match t {{ N x kids ↦ {arm} }}\n")
}

/// A match on the list `kids`: `none` for no child, and the result of the first one.
fn first_of(kids: &str, none: &str) -> String {
    format!("(match {kids} {{ Nil ↦ {none}; Cons k _ ↦ recursive result for k }})")
}

/// The sum of two such matches, with `none` in the first.
fn twice(kids: &str, none: &str) -> String {
    format!("(add_int {} {})", first_of(kids, none), first_of(kids, "1"))
}

#[track_caller]
fn all_end(rows: &[(&str, &str, [(usize, End); 3])]) {
    for (name, definitions, ends) in rows {
        let built = Built::new(definitions);
        for (words, expected) in ends {
            built.ends(name, *words, *expected);
        }
    }
}

/// A container that is matched twice: with a leaf that cannot fault, with one that divides by
/// its number, the rest of the list, a list in a list, and two and eight lists beside each
/// other, of which the first has the children.
#[test]
fn a_container_that_is_matched_twice_is_opened_once() {
    let one = format!(
        "{ROSE}{}",
        total(&format!("mod_int {} 1000", twice("kids", "x")))
    );
    let divides = format!(
        "{ROSE}{}",
        total(&format!("mod_int {} 1000", twice("kids", "div_int 60 x")))
    );
    let rest = format!(
        "{}{}",
        ROSE.replace(
            "(Cons R (grow m n) (Nil R))",
            "(Cons R (N 1 (Nil R)) (Cons R (grow m n) (Nil R)))"
        ),
        total(&format!(
            "match kids {{ Nil ↦ x; Cons k rest ↦ mod_int (add_int (recursive result for k) {}) 1000 }}",
            twice("rest", "0")
        ))
    );
    let in_a_list = format!(
        "
data R = E Int | N (List (List R))
fn grow (l : Nat) (n : Int) : R = match l {{ Zero ↦ E n;
  Suc m ↦ N (Cons (List R) (Cons R (grow m n) (Nil R)) (Nil (List R))) }}
fn total (z : Int) (t : R) : Int = match t {{ E x ↦ x; N o ↦ match o {{ Nil ↦ 0;
  Cons c _ ↦ mod_int {} 1000 }} }}
",
        twice("c", "2")
    );
    let beside = |lists: usize| {
        let names: Vec<_> = (0..lists).map(|at| format!("c{at}")).collect();
        let sum = names.iter().fold("x".to_string(), |sum, list| {
            format!("(add_int {sum} {})", twice(list, "x"))
        });
        format!(
            "
data R = N Int {}
fn grow (l : Nat) (n : Int) : R = match l {{ Zero ↦ N n {nils};
  Suc m ↦ N n (Cons R (grow m n) (Nil R)) {} }}
fn total (z : Int) (t : R) : Int = match t {{ N x {} ↦ mod_int {sum} 1000 }}
",
            "(List R) ".repeat(lists),
            "(Nil R) ".repeat(lists - 1),
            names.join(" "),
            nils = "(Nil R) ".repeat(lists),
        )
    };
    all_end(&[
        (
            "a list",
            &one,
            [(0, Some(114)), (1, Some(126)), (3, Some(18))],
        ),
        (
            "a leaf that divides",
            &divides,
            [(0, FAULT), (1, Some(178)), (3, Some(82))],
        ),
        (
            "the rest of a list",
            &rest,
            [(0, Some(113)), (1, Some(125)), (3, Some(17))],
        ),
        (
            "a list in a list",
            &in_a_list,
            [(0, Some(10)), (1, Some(118)), (3, Some(66))],
        ),
        (
            "two lists",
            &beside(2),
            [(0, Some(121)), (1, Some(11)), (3, Some(119))],
        ),
        (
            "eight lists",
            &beside(8),
            [(0, Some(183)), (1, Some(11)), (3, Some(51))],
        ),
    ]);
}

/// Two and three containers in a node, each matched twice, and a child's result that is read
/// once inside the match on another container. Native code has no such fold, so it becomes a
/// function (Architect evt_7xf05d0tke40p). That was refused when the match in front of one container
/// had a type that named the results in another.
#[test]
fn containers_that_are_matched_inside_each_other_are_opened_too() {
    let result = |child: &str| format!("(recursive result for {child})");
    let (k, p, q) = (result("k"), result("p"), result("q"));
    let total = |names: &str, arm: &str| {
        format!(
            "fn total (z : Int) (t : R) : Int = match t {{ E v ↦ v; N x {names} ↦ mod_int ({arm}) 97 }}\n"
        )
    };
    let tree = |fields: &str, node: &str| {
        format!(
            "
data Bx a = One a | Two a a
data R = E Int | N Int {fields}
fn grow (l : Nat) (n : Int) : R = match l {{ Zero ↦ E n; Suc m ↦ N n (Two R (grow m n) (E 2)) {node} }}
"
        )
    };
    let inside = format!("match a {{ One p ↦ add_int {k} {p}; Two p _ ↦ {p} }}");
    let other = format!("(match a {{ One p ↦ {p}; Two _ q ↦ {q} }})");
    let of_list = |some: &str| format!("(match c {{ Nil ↦ x; Cons k _ ↦ {some} }})");
    let of_box = |some: &str| format!("(match c {{ One _ ↦ x; Two k _ ↦ {some} }})");
    let of_third = |one: &str, two: &str| format!("(match e {{ One p ↦ {one}; Two p q ↦ {two} }})");

    let two = tree("(Bx R) (List R)", "(Cons R (E 3) (Nil R))")
        + &total(
            "a c",
            &format!(
                "add_int {} (add_int {other} {})",
                of_list(&inside),
                of_list(&k)
            ),
        );
    let through = |arm: String| format!("(square {arm})");
    let squared = tree("(Bx R) (List R)", "(Cons R (E 3) (Nil R))")
        + "fn square (z : Int) : Int = add_int (mul_int z z) z\n"
        + &total(
            "a c",
            &format!(
                "add_int {} (add_int {} {})",
                through(of_list(&inside)),
                through(other.clone()),
                through(of_list(&k)),
            ),
        );
    let alike = tree("(Bx R) (Bx R)", "(Two R (E 3) (E 4))")
        + &total(
            "a c",
            &format!(
                "add_int {} (add_int {other} {})",
                of_box(&inside),
                of_box(&k)
            ),
        );
    let three = tree(
        "(Bx R) (List R) (Bx R)",
        "(Cons R (E 3) (Nil R)) (Two R (E 4) (E 5))",
    ) + &total(
        "a c e",
        &format!(
            "add_int {} (add_int {} (add_int {} {}))",
            of_list(&inside),
            of_third(&p, &format!("add_int {p} {other}")),
            of_list(&k),
            of_third(&p, &q),
        ),
    );
    all_end(&[
        ("two", &two, [(0, Some(63)), (1, Some(69)), (3, Some(81))]),
        (
            "two, and a function that reads its argument twice",
            &squared,
            [(0, Some(56)), (1, Some(56)), (3, Some(61))],
        ),
        (
            "two of one type",
            &alike,
            [(0, Some(63)), (1, Some(69)), (3, Some(81))],
        ),
        (
            "three",
            &three,
            [(0, Some(42)), (1, Some(57)), (3, Some(87))],
        ),
    ]);
}

/// A fold for two numbers at once, which matches its children in each half of the pair. Its
/// leaf divides by its number, or does not.
#[test]
fn a_container_is_opened_in_front_of_a_pair() {
    let fold = |leaf: &str| {
        format!(
            "{ROSE}
fn sides (t : R) : (_ : Int) × Int = match t {{ N x kids ↦
  (match kids {{ Nil ↦ {leaf}; Cons k _ ↦ mod_int (add_int (recursive result for k).1 (recursive result for k).2) 1000 }},
   match kids {{ Nil ↦ 1; Cons k _ ↦ mod_int (add_int (recursive result for k).1 x) 1000 }}) }}
fn total (z : Int) (t : R) : Int = add_int (sides t).1 (sides t).2
"
        )
    };
    let (harmless, divides) = (fold("x"), fold("div_int 60 x"));
    all_end(&[
        (
            "two numbers",
            &harmless,
            [(0, Some(99)), (1, Some(34)), (3, Some(64))],
        ),
        (
            "two numbers and a fault",
            &divides,
            [(0, FAULT), (1, Some(36)), (3, Some(149))],
        ),
    ]);
}

/// Each match on the children answers a pair, and one half of it is taken at once. A pair
/// written in that place would have no type. So the list stays closed, and the program
/// builds as it always did. The tree is small: this fold still doubles its work.
#[test]
fn a_match_whose_answer_is_taken_apart_stays_where_it_is() {
    let program = format!(
        "{}
fn grow (_ : Nat) (n : Int) : R = small five n
{}",
        ROSE.replace("grow", "small"),
        total(
            "mod_int (add_int
    (let p : (_ : Int) × Int = match kids { Nil ↦ (x, 1); Cons k _ ↦ (recursive result for k, x) } in p.1)
    (let r : (_ : Int) × Int = match kids { Nil ↦ (x, 1); Cons k _ ↦ (z, recursive result for k) } in r.2)) 1000"
        )
    );
    all_end(&[(
        "one half of each",
        &program,
        [(0, Some(42)), (1, Some(74)), (3, Some(138))],
    )]);
}

/// A built-in pair in a field: one of two children is read twice, the pair of their results
/// is given to a function that calls itself and is read in part, and the answer for the one
/// child in a pair is a pair.
#[test]
fn each_result_in_a_pair_is_computed_once() {
    let two = |read: &str| {
        format!(
            "
data R = Tip Int | Fork (List ((x : R) × R))
fn grow (l : Nat) (n : Int) : R = match l {{ Zero ↦ Tip n;
  Suc m ↦ Fork (Cons ((x : R) × R) (grow m n, Tip 3) (Nil ((x : R) × R))) }}
fn both (n : Nat) (q : (_ : Int) × Int) : Int = match n {{ Zero ↦ add_int q.1 q.2; Suc m ↦ add_int (both m q) 1 }}
fn total (z : Int) (t : R) : Int = match t {{ Tip k ↦ k; Fork c ↦ match c {{ Nil ↦ 0;
  Cons p _ ↦ mod_int {read} 1000 }} }}
"
        )
    };
    let first = two("(add_int (recursive result for p).1 (add_int (recursive result for p).1 (recursive result for p).2))");
    let whole = two("(add_int (both five (recursive result for p)) (recursive result for p).1)");
    let pair = "
data R = Tip Int | Fork (List ((n : Int) × R))
fn grow (l : Nat) (n : Int) : R = match l { Zero ↦ Tip n;
  Suc m ↦ Fork (Cons ((n : Int) × R) (5, grow m n) (Nil ((n : Int) × R))) }
fn sides (t : R) : (_ : Int) × Int = match t { Tip k ↦ (k, k); Fork c ↦ match c { Nil ↦ (0, 0);
  Cons p _ ↦ (add_int (recursive result for p).2 1, (recursive result for p).1) } }
fn total (z : Int) (t : R) : Int = add_int (sides t).1 (sides t).2
";
    all_end(&[
        (
            "the first of two children twice",
            &first,
            [(0, Some(119)), (1, Some(59)), (3, Some(19))],
        ),
        (
            "the whole pair and a part",
            &whole,
            [(0, Some(54)), (1, Some(114)), (3, Some(154))],
        ),
        (
            "a pair as the answer",
            pair,
            [(0, Some(40)), (1, Some(43)), (3, Some(49))],
        ),
    ]);
}

/// The last node has two children. The first one divides by zero, and is read only if it has
/// no sibling. So no run sees that fault, although the list is matched twice. In the second
/// program the sibling divides by zero too, and every run reads it. In the third the children
/// are matched behind a decision, in the last behind another division.
#[test]
fn a_fault_in_an_opened_container_stays_where_it_is_read() {
    let last = |sibling: &str| {
        ROSE.replace(
            "Zero ↦ N n (Nil R)",
            &format!("Zero ↦ N 7 (Cons R (N 0 (Nil R)) (Cons R (N {sibling} (Nil R)) (Nil R)))"),
        )
    };
    let only_child = |none: &str| {
        format!(
            "(match kids {{ Nil ↦ {none}; Cons k r ↦ match r {{
    Nil ↦ recursive result for k; Cons q _ ↦ recursive result for q }} }})"
        )
    };
    let arm = total(&format!(
        "mod_int (add_int {} {}) 1000",
        only_child("div_int 60 x"),
        only_child("1")
    ));
    let (not_read, read) = (last("5") + &arm, last("0") + &arm);
    let sum = twice("kids", "div_int 60 (sub_int 4 x)");
    let guarded = total(&format!(
        "match leq_int z 2 {{ True ↦ 5; False ↦ mod_int {sum} 1000 }}"
    ));
    let behind = total(&format!(
        "mod_int (add_int (div_int 60 (sub_int 3 z)) {}) 1000",
        twice("kids", "div_int 60 x")
    ));
    let (guarded, behind) = (format!("{ROSE}{guarded}"), format!("{ROSE}{behind}"));
    all_end(&[
        (
            "a child that is not read",
            &not_read,
            [(0, Some(74)), (1, Some(138)), (3, Some(42))],
        ),
        (
            "a child that is read",
            &read,
            [(0, FAULT), (1, FAULT), (3, FAULT)],
        ),
        (
            "behind a decision",
            &guarded,
            [(2, Some(15)), (3, Some(122)), (4, FAULT)],
        ),
        (
            "behind a division",
            &behind,
            [(0, FAULT), (2, Some(106)), (3, FAULT)],
        ),
    ]);
}

/// The fold of the gap, written so that it does not double its work: the decision comes
/// first, and the arm that reads the result names it.
#[test]
fn a_result_that_can_fault_is_named_where_it_is_read() {
    let named = format!(
        "{ROSE}{}",
        total(
            "match kids { Nil ↦ div_int 60 x; Cons k _ ↦ match leq_int z 5 { False ↦ 1;
    True ↦ let v : Int = recursive result for k in
      mod_int (add_int (match leq_int z 3 { True ↦ v; False ↦ 0 }) v) 97 } }"
        )
    );
    all_end(&[("named", &named, [(0, FAULT), (3, Some(52)), (6, Some(11))])]);
}

/// The children are matched in the turns of an inner fold. Such a program was refused.
#[test]
fn a_container_that_is_matched_in_each_turn_is_opened_in_front_of_the_turns() {
    let program = format!(
        "{ROSE}fn it (n : Nat) (f : Int → Int) (a : Int) : Int = match n {{ Zero ↦ a; Suc m ↦ it m f (f a) }}
{}",
        total(&format!(
            "it (Suc (Suc Zero)) (λa. mod_int (add_int a {}) 1000) z",
            first_of("kids", "x")
        ))
    );
    all_end(&[(
        "in each turn",
        &program,
        [(0, Some(10)), (1, Some(61)), (3, Some(111))],
    )]);
}
