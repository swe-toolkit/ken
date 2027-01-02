//! LANG-NATIVE-LINES-TAKEN-WITH-THE-PLAN-OF-SORT: a program makes a plan, which is data with
//! functions in it, out of an order that exists only when it runs. It hands the plan to a loop
//! that performs. `examples/sort` is such a program.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer) and §3 (a
//! function is strict in its argument, so what it computes before the next one stays there).
//!
//! Durable invariant for every row. MEASURED: the native build succeeds, and both lanes write
//! the same and end with the stated exit code for no argument up to three; where something
//! divides by zero, both stop. CLAIMED: a function that is written as a call which waits for
//! more arguments is as good for a plan as a `λ`, also if a match picks one of several, and
//! nothing that it computes before its next argument is lost or moved. THE GAP: the listed
//! plans. A plan that is written where a function is called, and used once, is not among them:
//! nothing binds it, and the build refuses. That no second try is needed is a unit row,
//! `a_plan_of_waiting_calls_is_built_at_once`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// `sort` in small: how a line is read, the comparator, a flag, and how a line is marked. The
/// comparator is made of two others. `start` has the loop compare up to one argument, and
/// collect more.
const SHARED: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)

data Entry = MkEntry Int Int
data Plan = MkPlan (Int → Entry) (Entry → Entry → Bool) Bool (Int → Int)
data Seen = Collected (List Entry) | Checks Bool Int
fn entry_of (n : Int) (x : Int) : Entry = MkEntry (add_int n x) x
fn then_by (p : Entry → Entry → Bool) (q : Entry → Entry → Bool) (a : Entry) (b : Entry) : Bool =
  match p a b { False ↦ False; True ↦ match p b a { True ↦ q a b; False ↦ True } }
fn first_leq (n : Int) (a : Entry) (b : Entry) : Bool =
  match a { MkEntry x _ ↦ match b { MkEntry y _ ↦ leq_int (add_int x n) y } }
fn second_leq (a : Entry) (b : Entry) : Bool =
  match a { MkEntry _ x ↦ match b { MkEntry _ y ↦ leq_int y x } }
fn entry_leq (n : Int) : Entry → Entry → Bool = then_by (first_leq n) second_leq
fn same (x : Int) : Int = x
fn size (xs : List Entry) : Int = match xs { Nil ↦ 0; Cons e r ↦ match e { MkEntry a b ↦ add_int a (size r) } }
fn value (s : Seen) : Int = match s { Collected es ↦ size es; Checks ok n ↦ match ok { True ↦ n; False ↦ add_int 100 n } }
fn lens (xs : List Bytes) : List Int = match xs { Nil ↦ Nil Int; Cons x r ↦ Cons Int (bytes_length x) (lens r) }
fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ r ↦ add_int 1 (count r) }
fn start (xs : List Bytes) : Seen = match leq_int (count xs) 1 { True ↦ Checks True 0; False ↦ Collected (Nil Entry) }
proc turns (step : Seen → HostIO FullAccess Seen) (k : Nat) (s : Seen) : HostIO FullAccess Seen visits [FS, Console] = match k {
  Zero ↦ host_pure FullAccess Seen s; Suc m ↦ host_bind FullAccess Seen Seen (step s) (λt. turns step m t) }
proc say (b : Bytes) : HostIO FullAccess Unit visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b)) (λ_. host_pure FullAccess Unit MkUnit)
";

/// What `sort` does with a line: it reads it, or compares it with the one before.
const COMPARES: &str = "match le (read n) (read line) { True ↦ ok; False ↦ unique }";

fn loops(checks: &str) -> String {
    format!(
        "
fn take_line (plan : Plan) (seen : Seen) (line : Int) : Seen = match plan {{ MkPlan read le unique mark ↦ match seen {{
  Collected entries ↦ Collected (Cons Entry (read (mark line)) entries);
  Checks ok n ↦ Checks ({checks}) line }} }}
fn take_lines (plan : Plan) (seen : Seen) (lines : List Int) : Seen =
  match lines {{ Nil ↦ seen; Cons line more ↦ take_lines plan (take_line plan seen line) more }}
proc chunk (plan : Plan) (a : List Int) (s : Seen) : HostIO FullAccess Seen visits [FS, Console] =
  host_bind FullAccess Unit Seen (say b\".\") (λ_. host_pure FullAccess Seen (take_lines plan s a))
"
    )
}

/// The order of the run is the first of a list, which a loop makes of the arguments `a`. So
/// the build does not know it.
fn orders(data: &str, without: &str, with: &str) -> String {
    format!(
        "
data Order = {data}
fn orders (a : List Bytes) : List Order = match a {{
  Nil ↦ Cons Order ({without}) (Nil Order); Cons x r ↦ Cons Order ({with}) (orders r) }}
"
    )
}

/// Two turns of `step`, which may name the `order`.
fn main_with(step: &str) -> String {
    format!(
        "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput a _ _ ↦ match orders a {{
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons order _ ↦ host_bind FullAccess Seen ExitCode (turns ({step}) (Suc (Suc Zero)) (start a))
      (λs. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 1 (value s))))) }} }}
"
    )
}

/// How a run ends, and what it wrote. `None` stands for a division by zero: the interpreter
/// names it, and native code says that it stops.
fn end(output: &Output, fault: i32, message: &str) -> (Option<i32>, Vec<u8>) {
    let said = String::from_utf8_lossy(&output.stderr);
    let stops = output.status.code() == Some(fault) && said.contains(message);
    assert!(
        stops || output.status.code().is_some() && said.is_empty(),
        "{output:?}"
    );
    let code = output.status.code().filter(|_| !stops);
    (code, output.stdout.clone())
}

/// The program builds, and both lanes write the same and end as `codes` says.
#[track_caller]
fn ends(program: &str, codes: [Option<i32>; 4]) {
    // Under the workspace: `ken run` looks for the catalog above the program.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let [source, native, profile] =
        ["program.ken", "native", "profile.json"].map(|name| folder.path().join(name));
    std::fs::write(&source, program).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([&source, &native, &profile])
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let run = |command: &mut Command, arguments: &[&str]| command.args(arguments).output().unwrap();
    for (count, code) in codes.into_iter().enumerate() {
        let arguments = &["a", "bb", "ccc"][..count];
        let starter: &Path = &native.join("ken-starter");
        let compiled = run(&mut Command::new(starter), arguments);
        let interpreted = run(
            Command::new(KEN).arg("run").arg(&source).arg("--"),
            arguments,
        );
        let compiled = end(&compiled, 1, "ken native trap");
        let interpreted = end(&interpreted, 101, "zero divisor");
        assert_eq!(compiled.0, code, "{count} arguments, native");
        assert_eq!(interpreted, compiled, "{count} arguments");
    }
}

const PLANNED: &str = "chunk (plan_of order (leq_int (count a) 2)) (lens a)";

/// AC-2. The form of `sort`: a match on the order makes the functions, each a name that waits
/// for more arguments.
#[test]
fn a_plan_of_calls_that_wait() {
    let program = [
        SHARED,
        &loops(COMPARES),
        &orders(
            "MkOrder Int Int",
            "MkOrder 5 6",
            "MkOrder (bytes_length x) 2",
        ),
        "fn plan_of (order : Order) (unique : Bool) : Plan =
  match order { MkOrder a b ↦ MkPlan (entry_of a) (entry_leq b) unique same }",
        &main_with(PLANNED),
    ]
    .concat();
    ends(&program, [Some(1), Some(2), Some(11), Some(19)]);
}

/// One function of the plan is picked by a flag, as `sort --debug` does, from two names with
/// different arguments.
#[test]
fn a_function_of_the_plan_is_picked() {
    let program = [
        SHARED,
        &loops(COMPARES),
        &orders(
            "MkOrder Int Int",
            "MkOrder 5 6",
            "MkOrder (bytes_length x) 2",
        ),
        "fn marked (a : Int) (b : Int) (x : Int) : Int = add_int (mul_int a 2) (add_int b x)
fn plain (n : Int) (x : Int) : Int = add_int n x
fn plan_of (order : Order) (unique : Bool) : Plan = match order { MkOrder a b ↦
  MkPlan (entry_of a) (entry_leq b) unique (match unique { True ↦ marked a b; False ↦ plain 3 }) }",
        &main_with(PLANNED),
    ]
    .concat();
    ends(&program, [Some(1), Some(2), Some(27), Some(37)]);
}

/// The order has two constructors, and each makes the functions of its own numbers.
#[test]
fn an_order_of_two_constructors() {
    let program = [
        SHARED,
        &loops(COMPARES),
        &orders(
            "MkOrder Int Int | Plain Int",
            "MkOrder 5 6",
            "match leq_int (bytes_length x) 1 { True ↦ MkOrder 3 2; False ↦ Plain 9 }",
        ),
        "fn plan_of (order : Order) (unique : Bool) : Plan = match order {
  MkOrder a b ↦ MkPlan (entry_of a) (entry_leq b) unique same; Plain c ↦ MkPlan (entry_of c) (entry_leq c) False same }",
        &main_with(PLANNED),
    ]
    .concat();
    ends(&program, [Some(1), Some(2), Some(19), Some(31)]);
}

/// A function that performs stands beside one that answers.
#[test]
fn a_plan_with_an_action() {
    let program = [
        SHARED,
        &orders("MkOrder Int Int", "MkOrder 5 6", "MkOrder (bytes_length x) 2"),
        "data Tool = MkTool (Int → HostIO FullAccess Unit) (Int → Entry)
proc speak (n : Int) (m : Int) : HostIO FullAccess Unit visits [FS, Console] =
  match leq_int n m { True ↦ say b\"y\"; False ↦ say b\"n\" }
proc use_tool (tool : Tool) (s : Seen) : HostIO FullAccess Seen visits [FS, Console] = match tool { MkTool act read ↦
  host_bind FullAccess Unit Seen (act (value s)) (λ_. host_pure FullAccess Seen
    (match read (value s) { MkEntry x y ↦ Checks True (add_int x 1) })) }",
        &main_with("use_tool (match order { MkOrder a b ↦ MkTool (speak a) (entry_of b) })"),
    ]
    .concat();
    ends(&program, [Some(15), Some(7), Some(7), Some(7)]);
}

/// SOURCE: §3. What a function of the plan computes before one of its arguments. The first
/// divides after its first argument, and nobody gives it the second. The second divides before
/// it has any, in a plan whose other functions divide nothing. Both divide by zero without an
/// argument.
#[test]
fn a_fault_is_not_lost() {
    let between = [
        SHARED,
        &loops("let g : Entry → Bool = le (read n) in ok"),
        &orders("MkOrder Int Int", "MkOrder 6 0", "MkOrder (bytes_length x) 2"),
        "fn half (n : Int) (p : Entry) : Entry → Bool =
  let c : Int = div_int 100 n in λq. match p { MkEntry x _ ↦ match q { MkEntry y _ ↦ leq_int (add_int x c) y } }
fn plan_of (order : Order) (unique : Bool) : Plan =
  match order { MkOrder a b ↦ MkPlan (entry_of a) (half b) unique same }",
        &main_with("chunk (plan_of order True) (Cons Int 1 (lens a))"),
    ]
    .concat();
    ends(&between, [None, Some(2), Some(15), Some(23)]);

    let in_front = [
        SHARED,
        &loops(COMPARES),
        &orders("MkOrder Int Int", "MkOrder 0 6", "MkOrder (add_int 9 (bytes_length x)) 2"),
        "fn risky (n : Int) : Int → Entry = let c : Int = div_int 100 n in λx. MkEntry (add_int c x) x
fn plan_of (order : Order) (unique : Bool) : Plan =
  match order { MkOrder a b ↦ MkPlan (risky a) (entry_leq b) unique same }",
        &main_with(PLANNED),
    ]
    .concat();
    ends(&in_front, [None, Some(2), Some(47), Some(73)]);
}
