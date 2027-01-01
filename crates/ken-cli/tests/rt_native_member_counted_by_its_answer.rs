//! LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO: a recursive function whose body ends in
//! calls of other recursive functions counts as one that does input or output only if its
//! answer may be a computation. Each program runs through the interpreter and as a linked
//! native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer).
//!
//! Durable invariant for every row but those of `still_refused`. MEASURED: the native build
//! succeeds, and both lanes end with the stated exit code and output for no argument up to
//! three; where a division by zero is the end, both stop there after the same output.
//! CLAIMED: a function with a plain answer may stand in an argument of another recursive
//! function, whatever its arms call. THE GAP: the listed types of answers. A function that
//! answers a type parameter is refused; see the sentinel.
//!
//! `still_refused` holds transition sentinels, with a promise of their own: the build refuses
//! and makes no wrong program. Each names its boundary and what retires it.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::PathBuf;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// `second` answers its first value after an even number of steps, the other one after an odd
/// number. `walk n` prints `n` lines.
const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Data.Collections.Derived (list_append, map)

fn size (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (size r) }
fn code (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw (add_int 20 n))
fn plus (n : Nat) (k : Int) : Int = match n { Zero ↦ k; Suc m ↦ plus m (add_int k 1) }
fn second (a : Type) (n : Nat) (x : a) (y : a) : a =
  match n { Zero ↦ x; Suc m ↦ second a m y x }
proc say (t : String) : HostIO FullAccess Unit visits [FS, Console] =
  host_console FullAccess Unit (print_line t)
proc walk (n : Nat) : HostIO FullAccess ExitCode visits [FS, Console] = match n {
  Zero ↦ host_pure FullAccess ExitCode (code 5);
  Suc m ↦ host_bind FullAccess Unit ExitCode (say "w") (λ_. walk m) }
"#;

const DONE: &str = "host_pure FullAccess ExitCode (code (go (size args) 1))";

struct Program {
    folder: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    /// `body` is the computation of `main`; `args` are the arguments of the program.
    fn new(declarations: &str, body: &str) -> Self {
        // Under the workspace: `ken run` looks for the catalog above the program.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = folder.path().join("program.ken");
        let main = format!(
            "proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦ {body} }}\n"
        );
        std::fs::write(&source, format!("{HEAD}{declarations}\n{main}")).unwrap();
        Self { folder, source }
    }

    /// The native program, or why the build refuses.
    fn built(&self) -> Result<PathBuf, String> {
        let [profile, native] =
            ["profile.json", "native"].map(|name| self.folder.path().join(name));
        std::fs::write(&profile, PROFILE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([&self.source, &native, &profile])
            .output()
            .unwrap();
        match built.status.code() {
            Some(0) => Ok(native.join("ken-starter")),
            Some(1) => Err(String::from_utf8_lossy(&built.stderr).into_owned()),
            _ => panic!("the build ended otherwise: {built:?}"),
        }
    }

    fn interpreted(&self, arguments: usize) -> Output {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(&self.source).arg("--");
        run.args(vec!["a"; arguments]).output().unwrap()
    }

    /// Both lanes write `output` and end with the code given for 0, 1, … arguments. `None`
    /// stands for a division by zero. The interpreter names it. Native code says "malformed
    /// borrowed process input" for that and for other faults, until
    /// RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC lands.
    #[track_caller]
    fn ends(&self, name: &str, output: &str, codes: [Option<i32>; 4]) {
        let native = self
            .built()
            .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        for (arguments, code) in codes.into_iter().enumerate() {
            let native = Command::new(&native)
                .args(vec!["a"; arguments])
                .output()
                .unwrap();
            let lanes = [
                (self.interpreted(arguments), 101, "zero divisor"),
                (native, 1, "ken native trap"),
            ];
            for (ended, fault, text) in lanes {
                let (code, text) = code.map_or((fault, text), |code| (code, ""));
                let said = String::from_utf8_lossy(&ended.stderr);
                assert!(
                    ended.status.code() == Some(code)
                        && ended.stdout == output.as_bytes()
                        && said.is_empty() == text.is_empty()
                        && said.contains(text),
                    "{name}, {arguments}: {ended:?}"
                );
            }
        }
    }

    #[track_caller]
    fn answers(&self, name: &str, codes: [i32; 4]) {
        self.ends(name, "", codes.map(Some));
    }
}

/// AC-1. `passes` answers a list, and its own call stands under a match in either list that
/// it joins. With n arguments the list has n + n * n elements.
#[test]
fn a_list_joined_with_a_shorter_one() {
    let own = "(match rounds { Nil ↦ Nil Bytes; Cons _ fewer ↦ passes fewer xs })";
    for (name, joined) in [
        ("the second list", format!("xs {own}")),
        ("the first list", format!("{own} xs")),
    ] {
        Program::new(
            &format!(
                "fn passes (rounds : List Bytes) (xs : List Bytes) : List Bytes =
  list_append Bytes {joined}
fn go (n : Nat) (k : Int) : Int = plus n k"
            ),
            "host_pure FullAccess ExitCode (code (go (size (passes args args)) 0))",
        )
        .answers(name, [20, 22, 26, 32]);
    }
}

/// AC-1b. Every arm of `merge` ends in a call, and it is handed on as a function.
#[test]
fn a_merge_that_maps_the_rest() {
    Program::new(
        "fn nums (n : Nat) : List Int = match n { Zero ↦ Nil Int; Suc m ↦ Cons Int 7 (nums m) }
fn total (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (total r) }
fn into (x : Int) (xt : List Int) (more : List Int → List Int) (ys : List Int) : List Int =
  match ys {
    Nil ↦ Cons Int x xt;
    Cons y yt ↦ match leq_int x y {
      True ↦ Cons Int x (more (Cons Int y yt));
      False ↦ Cons Int y (into x xt more yt) } }
fn merge (xs : List Int) (ys : List Int) : List Int = match xs {
  Nil ↦ map Int Int (λy. add_int y 1) ys;
  Cons x xt ↦ into x xt (merge xt) ys }
fn go (n : Nat) (k : Int) : Int = total (merge (nums n) (Cons Int 8 (nums n)))",
        DONE,
    )
    .answers("merge", [29, 44, 59, 74]);
}

/// AC-1. A number, and an effect before a fault: the call is made where the interpreter
/// makes it.
#[test]
fn a_number_and_a_fault_after_an_effect() {
    let go = |last: &str| {
        format!(
            "fn go (n : Nat) (k : Int) : Int =
  plus n (match n {{ Zero ↦ {last}; Suc m ↦ go m (add_int k 1) }})"
        )
    };
    Program::new(&go("k"), DONE).answers("a number", [21, 23, 26, 30]);
    Program::new(
        &go("div_int 6 (sub_int k 3)"),
        &format!("host_bind FullAccess Unit ExitCode (say \"before\") (λ_. {DONE})"),
    )
    .ends("a fault", "before\n", [Some(17), Some(15), None, Some(32)]);
}

/// The answer is a pair or a record. Two parts are no computation, even if one of them holds
/// an action that nobody performs. A record with one field is stored as that field, and a
/// character as its number.
#[test]
fn an_answer_with_parts() {
    let by_steps = |ty: &str, last: &str, next: &str, other: &str| {
        format!(
            "fn mix (n : Nat) (a : {ty}) (b : {ty}) : {ty} = match n {{ Zero ↦ a; Suc m ↦ mix m b a }}
fn at (n : Nat) (k : Int) : {ty} = mix n (match n {{ Zero ↦ {last}; Suc m ↦ {next} }}) {other}"
        )
    };
    let next = "at m (add_int k 1)";
    for (name, declarations, codes) in [
        (
            "a pair",
            by_steps("(_ : Int) × Int", "(k, 2)", next, "(3, 4)")
                + "\nfn go (n : Nat) (k : Int) : Int = add_int ((at n k).1) (mul_int 5 ((at n k).2))",
            [31, 43, 43, 43],
        ),
        (
            "a record with two fields",
            "record Two { one : Int, other : Int }\n".to_owned()
                + &by_steps(
                    "Two",
                    "({ one = k, other = 2 } : Two)",
                    next,
                    "({ one = 3, other = 4 } : Two)",
                )
                + "\nfn go (n : Nat) (k : Int) : Int = add_int (at n k).one (mul_int 5 (at n k).other)",
            [31, 43, 43, 43],
        ),
        (
            "a record with one field",
            "record Num { val : Int }\n".to_owned()
                + &by_steps("Num", "({ val = k } : Num)", next, "({ val = 9 } : Num)")
                + "\nfn go (n : Nat) (k : Int) : Int = (at n k).val",
            [21, 29, 29, 29],
        ),
        (
            "a character",
            "fn mix (n : Nat) (a : Char) (b : Char) : Char = match n { Zero ↦ a; Suc m ↦ mix m b a }
fn at (n : Nat) (c : Char) : Char = mix n (match n { Zero ↦ c; Suc m ↦ at m 'b' }) 'c'
fn go (n : Nat) (k : Int) : Int = match at n 'a' { 'a' ↦ k; 'b' ↦ 2; _ ↦ 3 }"
                .to_owned(),
            [21, 23, 23, 23],
        ),
    ] {
        Program::new(&declarations, DONE).answers(name, codes);
    }
    Program::new(
        "record Held { act : HostIO FullAccess Int, tag : Int }
fn pick (n : Nat) (a : Held) (b : Held) : Held = match n { Zero ↦ a; Suc m ↦ pick m b a }
fn at (n : Nat) (a : Held) : Held = pick n a (match n { Zero ↦ a; Suc m ↦ at m a })",
        "host_pure FullAccess ExitCode
    (code ((at (size args) ({ act = host_pure FullAccess Int 3, tag = 4 } : Held)).tag))",
    )
    .answers("a record with an action", [24, 24, 24, 24]);
}

/// The type of the answer is a name for `Int`, or a function computes it.
#[test]
fn an_answer_whose_type_unfolds_to_a_number() {
    for (name, declaration, ty) in [
        ("a name", "const Num : Type = Int", "Num"),
        (
            "computed",
            "fn Pick (b : Bool) : Type = match b { True ↦ HostIO FullAccess ExitCode; False ↦ Int }",
            "Pick False",
        ),
    ] {
        Program::new(
            &format!(
                "{declaration}
fn go (n : Nat) (k : Int) : {ty} = plus n (match n {{ Zero ↦ k; Suc m ↦ go m (add_int k 1) }})"
            ),
            DONE,
        )
        .answers(name, [21, 23, 26, 30]);
    }
}

/// `go` answers a number and hands on a computation that nobody performs. It built before.
#[test]
fn an_unused_parameter_that_is_a_computation() {
    Program::new(
        "fn go (n : Nat) (act : HostIO FullAccess ExitCode) (k : Int) : Int =
  match n { Zero ↦ plus (Suc Zero) k; Suc m ↦ go m act (add_int k 1) }",
        "host_pure FullAccess ExitCode (code (go (size args) (walk (Suc Zero)) 1))",
    )
    .answers("unused", [22, 23, 24, 25]);
}

/// AC-2. Transition sentinels. The first three boundaries stand because a native call of a
/// function that performs runs where it is made; a package that lets native code hand on such
/// a call without performing it retires them. The last stands because the type of the answer
/// is known only at each call; a package that decides it there retires it.
#[test]
fn still_refused() {
    let second = |own: &str| {
        format!(
            "second (HostIO FullAccess ExitCode) (size args)
    (match (size args) {{ Zero ↦ host_pure FullAccess ExitCode (code 1); Suc m ↦ {own} m }})
    (host_pure FullAccess ExitCode (code 2))"
        )
    };
    let as_data = "[host_computation_as_data]";
    let in_argument = "[host_computation_argument]";
    for (boundary, declarations, body, lane) in [
        // If no function counted as performing, `w` would be written for a value that is
        // dropped.
        (
            "a performing call under a match",
            "",
            second("walk"),
            as_data,
        ),
        (
            "the answer's type is computed to be a computation",
            "fn Pick (b : Bool) : Type = match b { True ↦ HostIO FullAccess ExitCode; False ↦ Int }
proc go (n : Nat) : Pick True visits [FS, Console] =
  match n { Zero ↦ walk (Suc Zero); Suc m ↦ go m }",
            second("go"),
            as_data,
        ),
        (
            "a record whose only field is a computation",
            "record Held { act : HostIO FullAccess Int }
fn pick (n : Nat) (a : Held) (b : Held) : Held = match n { Zero ↦ a; Suc m ↦ pick m b a }
fn mk (n : Nat) : Held =
  match n { Zero ↦ ({ act = host_pure FullAccess Int 5 } : Held); Suc m ↦ mk m }
fn go (n : Nat) : Held = pick n (mk n) (match n { Zero ↦ mk n; Suc m ↦ go m })",
            "host_bind FullAccess Int ExitCode (go (size args)).act
    (λv. host_pure FullAccess ExitCode (code v))"
                .to_owned(),
            in_argument,
        ),
        (
            "the answer has the type of a parameter",
            "fn pick (a : Type) (n : Nat) (x : a) (y : a) : a =
  second a n (match n { Zero ↦ x; Suc m ↦ pick a m y x }) y
fn go (n : Nat) (k : Int) : Int = pick Int n k 2",
            DONE.to_owned(),
            in_argument,
        ),
    ] {
        match Program::new(declarations, &body).built() {
            Ok(_) => panic!("{boundary}: the build makes a program"),
            Err(refusal) => assert!(refusal.contains(lane), "{boundary}: {refusal}"),
        }
    }
}
