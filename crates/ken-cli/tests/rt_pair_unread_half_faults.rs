//! RT-PAIR-UNREAD-HALF-FAULT-SKIPPED: a written pair is strict, so taking one
//! half of it faults when the other half does (`spec/40-runtime/42-evaluation.md`
//! §2 and §3.2), in `ken run` and in the native program.
//!
//! One program holds every way of writing the pair and picks one by the length
//! of its second argument. The divisor is the length of the first, so the same
//! binary shows the fault and, with divisor 2, the ordinary answer. A constant
//! has its divisor written out, so it has a row for each.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What a shape does with divisor 0. With divisor 2 every shape answers 5.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Zero {
    /// It faults, and the interpreter names this operation.
    Faults(&'static str),
    /// The divisor is written out and is not 0, so it answers.
    Answers,
}
use Zero::{Answers, Faults};

/// Each shape as an expression over `d`, the divisor.
const SHAPES: [(&str, Zero); 24] = [
    // In place, by each half, and nested on either side.
    ("(div_int 6 d, 5).2", Faults("div_int")),
    ("(5, div_int 6 d).1", Faults("div_int")),
    ("((div_int 6 d, 3), 5).2", Faults("div_int")),
    ("(5, (div_int 6 d, 3)).1", Faults("div_int")),
    ("((div_int 6 d, 5), 3).1.2", Faults("div_int")),
    ("((5, 3), div_int 6 d).1.1", Faults("div_int")),
    ("(3, (div_int 6 d, 5)).2.2", Faults("div_int")),
    ("(div_int 6 d, (3, 5)).2.2", Faults("div_int")),
    // Both halves fault: the first one in reading order is the answer.
    (
        "(div_int 6 d, add_int 5 (mod_int 6 d)).2",
        Faults("div_int"),
    ),
    (
        "(add_int 5 (mod_int 6 d), div_int 6 d).1",
        Faults("mod_int"),
    ),
    ("((5, mod_int 6 d), div_int 6 d).1.1", Faults("mod_int")),
    // Through a function that only projects, a binding, and a constructor.
    ("second (div_int 6 d, 5)", Faults("div_int")),
    (
        "let p : (a : Int) \u{d7} Int = (div_int 6 d, 5) in p.2",
        Faults("div_int"),
    ),
    (
        "match MkBox (div_int 6 d, 5) { MkBox p |-> p.2 }",
        Faults("div_int"),
    ),
    // Constants with a zero divisor, then the same with 2.
    ("first_bad.2", Faults("div_int")),
    ("second_bad.1", Faults("div_int")),
    ("nested_bad.2.2", Faults("div_int")),
    ("match first_bad { (x, y) |-> y }", Faults("div_int")),
    // In a constant too, the first of two faults is the answer.
    ("order_bad.1.1", Faults("mod_int")),
    ("order_bad.2", Faults("mod_int")),
    ("first_good.2", Answers),
    ("second_good.1", Answers),
    ("nested_good.2.2", Answers),
    ("order_good.1.1", Answers),
];

fn program() -> String {
    let mut text = String::from(
        "program capabilities FS ReadOnly

import Capability.Process.Exit (host_pure)

data Box = MkBox ((a : Int) \u{d7} Int)
fn second (p : (a : Int) \u{d7} Int) : Int = p.2
",
    );
    for (name, divisor) in [("bad", 0), ("good", 2)] {
        text += &format!(
            "const first_{name} : (a : Int) \u{d7} Int = (div_int 6 {divisor}, 5)
const second_{name} : (a : Int) \u{d7} Int = (5, div_int 6 {divisor})
const nested_{name} : (a : Int) \u{d7} ((b : Int) \u{d7} Int) = (3, (div_int 6 {divisor}, 5))
const order_{name} : (p : (a : Int) \u{d7} Int) \u{d7} Int = ((5, mod_int 6 {divisor}), div_int 6 {divisor})
"
        );
    }
    let mut chosen = "0".to_owned();
    for (at, (shape, _)) in SHAPES.iter().enumerate().rev() {
        text += &format!("fn shape_{at} (d : Int) : Int = {shape}\n");
        chosen = format!("match eq_int k {at} {{ True |-> shape_{at} d; False |-> {chosen} }}");
    }
    text + &format!(
        "fn choose (k : Int) (d : Int) : Int = {chosen}

proc main (input : ProcessInput) (caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ |-> match arguments {{
    Nil |-> host_pure ReadOnly ExitCode (ExitCode.Failure 9);
    Cons divisor rest |-> match rest {{
      Nil |-> host_pure ReadOnly ExitCode (ExitCode.Failure 9);
      Cons shape _ |-> host_pure ReadOnly ExitCode (ExitCode.Failure
        (int_to_uint8_raw (choose (bytes_length shape) (bytes_length divisor)))) }} }} }}
"
    )
}

fn run(mut command: Command, divisor: usize, shape: usize) -> Output {
    command.args(["a".repeat(divisor), "a".repeat(shape)]);
    command.output().unwrap()
}

/// Promise class: durable invariant.
///
/// MEASURED: for each shape and each lane, whether the program faults with
/// divisor 0 and answers 5 with divisor 2, and for the interpreter which
/// operation it names. CLAIMED: no lane skips a half that nobody reads, and the
/// first half is the one that faults first. THE GAP: the native trap does not
/// name the operation, so only the interpreter shows the order.
#[test]
fn a_fault_in_the_half_that_is_not_read_counts() {
    // Inside the checkout, so the program resolves the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("pairs.ken");
    std::fs::write(&source, program()).unwrap();
    let profile = directory.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let built = Command::new(ken)
        .arg("native-build")
        .args([&source, &directory.path().join("native"), &profile])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let artifact = String::from_utf8(built.stdout).unwrap();
    let artifact = Path::new(artifact.trim());

    let jobs: Vec<_> = (0..SHAPES.len())
        .flat_map(|shape| [(shape, 0), (shape, 2)])
        .collect();
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                while let Some(&(shape, divisor)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (text, with_zero) = SHAPES[shape];
                    // A constant's divisor is written out: both of its rows
                    // are the same.
                    let expected = match with_zero {
                        Faults(operation) if divisor == 0 || text.contains("_bad") => {
                            Some(operation)
                        }
                        _ => None,
                    };
                    let mut interpreter = Command::new(ken);
                    interpreter.arg("run").arg(&source).arg("--");
                    let interpreted = run(interpreter, divisor, shape);
                    let compiled = run(Command::new(artifact), divisor, shape);
                    let said = String::from_utf8_lossy(&interpreted.stderr);
                    let trapped = !compiled.status.success()
                        && String::from_utf8_lossy(&compiled.stderr).contains("ken native trap");
                    let codes = (interpreted.status.code(), compiled.status.code());
                    let right = match expected {
                        Some(operation) => {
                            said.contains(&format!("{operation} has zero divisor")) && trapped
                        }
                        None => codes == (Some(5), Some(5)),
                    };
                    if !right {
                        wrong.lock().unwrap().push(format!(
                            "{text}, divisor {divisor}, expected {expected:?}: (ken run, native) \
                             gave {codes:?}, native trapped: {trapped}, ken run said {said:?}"
                        ));
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}
