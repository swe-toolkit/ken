//! RT-NATIVE-A-CHILD-NOBODY-READS-IS-COMPUTED: a native fold computes the result of a child
//! only if this run reads it, and then once.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_2dz1jwmx0p3nk.
//!
//! **Promise classes.** That both lanes end alike, in the time of a run that does not double,
//! and that a program does not double with each such result, are durable invariants. Each status
//! is a normative compatibility vector.
//!
//! **MEASURED:** how both lanes end for trees of 40 levels whose two children are one tree, with
//! a small and a large number in the tests; a native program may use [`SECONDS`] of processor
//! time, and one that computes a child that nobody reads, or one child twice, needs about 2^40
//! calls. And the size of an object with one and with four such results. **CLAIMED:** the work
//! follows what the run reads, where no place in the arm serves every run. **THE GAP:** a
//! result is still computed unread if its reads stand in a function or in a match with results
//! of its own, if the tests around them depend on a result that not every run reads, if the
//! question gets too large, or if its type has no value that is written out without running
//! anything, as `Bytes`. A result that can fault is not computed unread, but where not every run
//! reads it, it is computed once for each read.
#![cfg(target_os = "linux")]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};

/// Each of these programs uses a few milliseconds.
const SECONDS: libc::rlim_t = 10;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))
const forty : Nat = plus ten (plus ten (plus ten ten))
fn total (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (total r) }
";

/// Both children of a node are one tree, so that a fold that runs each of them doubles.
const TWO: &str = "data Two a = Nn | MkTwo a a
data R = E Int | N Int (Two R)
fn grow (v : Int) (l : Nat) : R = match l { Zero ↦ E 3;
  Suc m ↦ let t : R = grow v m in N v (MkTwo R t t) }
";

/// The number in each node is 5 without an operand and 2,000 with one.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput words _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw
    (add_int 10 (mod_int (answer (match words { Nil ↦ 5; Cons _ _ ↦ 2000 })) 100)))) }
";

/// What a program ends with if it divides by zero.
const FAULT: i32 = -1;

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
    command.stdin(Stdio::null()).output().unwrap()
}

/// The size of the object of a program whose `answer` is made by `functions`. Both lanes end
/// with `ends` for the small and the large number.
#[track_caller]
fn ends(functions: &str, ends: [i32; 2]) -> u64 {
    let folder = Folder::with_catalog(&[]);
    folder.write("main.ken", &format!("{HEAD}{functions}{MAIN}"));
    let mut build = folder.ken();
    build.args(["main.ken", "out"].map(|name| folder.path(name)));
    build.arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE));
    let built = build.output().unwrap();
    let error = String::from_utf8_lossy(&built.stderr);
    assert!(
        built.status.success(),
        "{}: {error}{functions}",
        built.status
    );
    for (operands, end) in [&[][..], &["large"]].into_iter().zip(ends) {
        let mut source = Command::new(env!("CARGO_BIN_EXE_ken"));
        source.arg("run").arg(folder.path("main.ken")).arg("--");
        source.args(operands);
        let mut native = Command::new(folder.path("out/ken-starter"));
        native.args(operands);
        for (lane, run, fault, says) in [
            ("ken run", source.output().unwrap(), 101, "zero divisor"),
            ("native", limited(native), 1, "division by zero"),
        ] {
            let error = String::from_utf8_lossy(&run.stderr);
            let faults = end == FAULT;
            let expected = if faults { fault } else { end };
            let status = run.status;
            assert_eq!(
                status.code(),
                Some(expected),
                "{lane}, {operands:?}: {status} {error}{functions}"
            );
            assert_eq!(error.contains(says), faults, "{lane}: {error}");
        }
    }
    std::fs::metadata(object_of(&folder)).unwrap().len()
}

/// A fold over [`TWO`] that answers a number, with this `arm` for two children `a` and `b` of a
/// node with the number `x`, and this `leaf` for the number `v`.
fn fold(leaf: &str, arm: &str) -> String {
    format!(
        "{TWO}fn fold (t : R) : Int = match t {{ E v ↦ {leaf}; N x c ↦ {arm} }}
fn answer (v : Int) : Int = fold (grow v forty)"
    )
}

/// `arm` for two children, in a match on them.
fn opened(arm: &str) -> String {
    format!("match c {{ Nn ↦ 0; MkTwo a b ↦ {arm} }}")
}

/// AC-1. The small number never reads `b`. The children are matched twice or once, and the
/// result has a name or not.
#[test]
fn a_child_that_this_run_never_reads_is_not_computed() {
    let first = opened(
        "match leq_int x 1000 { True ↦ recursive result for a; False ↦ recursive result for b }",
    );
    let second =
        opened("match leq_int x 1000 { True ↦ 0; False ↦ mod_int (recursive result for b) 5 }");
    let twice = format!("mod_int (add_int ({first}) ({second})) 1000");
    let once = |read: &str| {
        opened(&format!(
            "match leq_int x 1000 {{ True ↦ recursive result for a; False ↦ {read} }}"
        ))
    };
    let unnamed = once("mod_int (add_int (recursive result for b) (recursive result for b)) 7");
    let named = once("let w : Int = recursive result for b in mod_int (add_int w w) 7");
    ends(&fold("v", &twice), [13, 13]);
    ends(&fold("v", &unnamed), [13, 16]);
    ends(&fold("v", &named), [13, 16]);
    // A result that can fault is not computed here either. The large number would compute it
    // once for each of two reads, so both runs take the small one.
    for arm in [twice, unnamed, named] {
        let small = fold("div_int 9 v", &arm).replace("grow v forty", "grow 5 forty");
        ends(&small, [13, 13]);
    }
}

/// No place in the arm serves both runs: the small number reads `b` nowhere, and the large one
/// in both arguments. In a list of answers too.
#[test]
fn a_child_that_two_arguments_may_read_is_computed_once_if_at_all() {
    let sum = |read: &str| {
        format!(
            "add_int (match leq_int x 1000 {{ True ↦ {}; False ↦ mod_int {} 7 }})
      (match leq_int x 500 {{ True ↦ 0; False ↦ mod_int {} 5 }})",
            read.replace('?', "a"),
            read.replace('?', "b"),
            read.replace('?', "b")
        )
    };
    let number = sum("(recursive result for ?)");
    ends(&fold("v", &opened(&number)), [13, 14]);
    let list = sum("(total (recursive result for ?))");
    ends(
        &format!(
            "{TWO}fn fold (t : R) : List Int = match t {{ E v ↦ Cons Int v (Nil Int); N x c ↦ match c {{
  Nn ↦ Nil Int; MkTwo a b ↦ Cons Int ({list}) (Nil Int) }} }}
fn answer (v : Int) : Int = total (fold (grow v forty))"
        ),
        [13, 14],
    );
}

/// What decides is the result of the other child, which every run reads; a list in the node; and
/// two results that each ask for themselves.
#[test]
fn what_decides_whether_a_child_is_read() {
    let other = "match leq_int (recursive result for a) x { True ↦ 2;
  False ↦ add_int (mod_int (recursive result for b) 7) (mod_int (recursive result for b) 5) }";
    ends(&fold("v", &opened(other)), [12, 12]);
    let two = "add_int (match leq_int x 500 { True ↦ mod_int (recursive result for a) 9;
    False ↦ mod_int (recursive result for b) 7 })
  (add_int (match leq_int x 700 { True ↦ mod_int (recursive result for a) 4; False ↦ 1 })
    (match leq_int x 500 { True ↦ 2; False ↦ mod_int (recursive result for b) 5 }))";
    ends(&fold("v", &opened(two)), [18, 13]);
    let by_list = |large: &str, small: &str| {
        format!(
            "(match xs {{ Nil ↦ 1; Cons h s ↦ match s {{ Cons _ _ ↦ 4;
  Nil ↦ match leq_int 1000 h {{ True ↦ {large}; False ↦ {small} }} }} }})"
        )
    };
    let first = by_list(
        "mod_int (recursive result for b) 7",
        "recursive result for a",
    );
    let second = by_list("mod_int (recursive result for b) 5", "3");
    ends(
        &format!(
            "data Two a = Nn | MkTwo a a
data R = E Int | N (List Int) (Two R)
fn grow (v : Int) (l : Nat) : R = match l {{ Zero ↦ E 3;
  Suc m ↦ let t : R = grow v m in N (Cons Int v (Nil Int)) (MkTwo R t t) }}
fn fold (t : R) : Int = match t {{ E v ↦ v; N xs c ↦ {} }}
fn answer (v : Int) : Int = fold (grow v forty)",
            opened(&format!("add_int {first} {second}"))
        ),
        [33, 14],
    );
}

/// Every run reads `b` in the test, and some read it again. There is nothing to ask then: a
/// question made from that test would not see the read in the test itself. Random folds found
/// this where a container is matched on both sides of another match.
#[test]
fn a_result_that_its_own_test_reads_is_read_by_every_run() {
    let by_size = |small: &str, large: &str| {
        format!("match leq_int x 1000 {{ True ↦ {small}; False ↦ {large} }}")
    };
    let own = opened(
        "mod_int (match leq_int (recursive result for b) 4 { True ↦ recursive result for b;
  False ↦ 6 }) 1000",
    );
    let sum = opened("mod_int (add_int (recursive result for a) 1) 1000");
    ends(&fold("v", &by_size(&own, &sum)), [13, 53]);
    ends(&fold("v", &by_size(&sum, &own)), [53, 13]);
}

/// The results of two children in a pair are asked for each by itself.
#[test]
fn one_child_of_a_pair_is_read_by_some_runs() {
    ends(
        "data R = Tip Int | Fork Int (List ((x : R) × R))
fn grow (v : Int) (l : Nat) : R = match l { Zero ↦ Tip 3;
  Suc m ↦ let t : R = grow v m in Fork v (Cons ((x : R) × R) (t, t) (Nil ((x : R) × R))) }
fn fold (t : R) : Int = match t { Tip v ↦ v; Fork x c ↦ match c { Nil ↦ 0; Cons p _ ↦
  add_int (match leq_int x 1000 { True ↦ (recursive result for p).1;
      False ↦ mod_int (recursive result for p).2 7 })
    (match leq_int x 500 { True ↦ 0; False ↦ mod_int (recursive result for p).2 5 }) } }
fn answer (v : Int) : Int = fold (grow v forty)",
        [13, 14],
    );
}

/// A test that divides is met only by a run that gets to it. And where no question can be asked,
/// the program is what it was: a result that is read in the turns of another fold, and one of a
/// type without a value that is written out.
#[test]
fn a_test_that_faults_and_results_that_are_computed_as_before() {
    let test = "(match leq_int x 1000 { True ↦ False;
  False ↦ leq_int (div_int 9 (sub_int x 2000)) 3 })";
    let arm = format!(
        "add_int (match {test} {{ True ↦ mod_int (recursive result for b) 7; False ↦ recursive result for a }})
  (match {test} {{ True ↦ mod_int (recursive result for b) 5; False ↦ 1 }})"
    );
    ends(&fold("v", &opened(&arm)), [53, FAULT]);
    ends(
        "data R = N Int (List R)
fn grow (l : Nat) (n : Int) : R = match l { Zero ↦ N n (Nil R);
  Suc m ↦ N n (Cons R (grow m n) (Nil R)) }
fn it (n : Nat) (f : Int → Int) (a : Int) : Int = match n { Zero ↦ a; Suc m ↦ it m f (f a) }
fn fold (z : Int) (t : R) : Int = match t { N x kids ↦ match kids { Nil ↦ x; Cons k _ ↦
  it (Suc (Suc Zero)) (λa. mod_int (add_int a (recursive result for k)) 1000) z } }
fn answer (v : Int) : Int = fold v (grow forty 50)",
        [85, 10],
    );
    ends(
        "data Two a = Nn | MkTwo a a
data R = E Bytes | N Int (Two R)
fn grow (v : Int) (l : Nat) : R = match l { Zero ↦ E b\"abc\";
  Suc m ↦ let t : R = grow v m in N v (MkTwo R t t) }
fn shorter (b : Bytes) : Bytes = match leq_int (bytes_length b) 4 { True ↦ b; False ↦ b\"x\" }
fn fold (t : R) : Bytes = match t { E v ↦ v; N x c ↦ match c { Nn ↦ b\"\"; MkTwo a b ↦ bytes_concat
  (match leq_int x 1000 { True ↦ recursive result for a; False ↦ shorter (recursive result for b) })
  (match leq_int x 500 { True ↦ b\"\"; False ↦ shorter (recursive result for b) }) } }
fn answer (v : Int) : Int = bytes_length (fold (grow v ten))",
        [13, 18],
    );
}

/// The first `count` of four children are read by the large number only, each of them twice.
fn asked(count: usize) -> String {
    let sum = ["a", "b", "k", "m"][..count]
        .iter()
        .fold("x".to_string(), |sum, child| {
            format!(
                "(add_int {sum} (add_int
  (match leq_int x 1000 {{ True ↦ 1; False ↦ mod_int (recursive result for {child}) 7 }})
  (match leq_int x 500 {{ True ↦ 2; False ↦ mod_int (recursive result for {child}) 5 }})))"
            )
        });
    format!(
        "data Four a = Nn | MkFour a a a a
data R = E Int | N Int (Four R)
fn grow (v : Int) (l : Nat) : R = match l {{ Zero ↦ E 3;
  Suc m ↦ let t : R = grow v m in N v (MkFour R t t t t) }}
fn fold (t : R) : Int = match t {{ E v ↦ v; N x c ↦ match c {{ Nn ↦ 0;
  MkFour a b k m ↦ mod_int {sum} 1000 }} }}
fn answer (v : Int) : Int = fold (grow v (Suc (Suc Zero)))"
    )
}

/// Three more results that are asked for add less than the whole program with one.
#[test]
fn a_program_does_not_double_with_each_result_that_is_asked_for() {
    let one = ends(&asked(1), [18, 17]);
    let four = ends(&asked(4), [27, 38]);
    assert!(four < 2 * one, "{one}, then {four}");
}
