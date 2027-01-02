//! LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME: a program stores functions while it runs,
//! in a list or in another data type, and calls them later. Each program runs through the
//! interpreter and as a linked native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer) and §3 (a
//! constructor is strict in its fields, and a function in its argument).
//!
//! Durable invariant for every row but those of `still_refused`. MEASURED: the native build
//! succeeds, and both lanes end with the stated exit code for no argument up to three, or write
//! the same; where something divides by zero, both stop, and the same program answers for
//! another number. CLAIMED: native code calls the function that was stored, with the values
//! that it had then, and computes each thing once and where the interpreter does. THE GAP: the
//! listed types and places. That a stored value is the function that stood in its place is also
//! checked by the kernel in each build. The whole of `tee` stands in `cat_coreutils_tee.rs`.
//!
//! `still_refused` holds transition sentinels, with a promise of their own: the build refuses
//! and makes no wrong program. Each names its boundary and what retires it.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::PathBuf;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)

fn count (xs : List Bytes) : Int = match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int 1 (count r) }
fn nat (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (nat r) }
fn all (os : List (Int → Int)) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ all r (f s) }
const no : List (Int → Int) = Nil (Int → Int)
";

/// Exits with the answer to the arguments of the program.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput args _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer args))) }
";

/// The time for one build. One that runs the program would never end.
const BUILD_SECONDS: &str = "140";

struct Program {
    folder: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    fn new(declarations: &str) -> Self {
        Self::of(&format!("{HEAD}{declarations}{MAIN}"))
    }

    fn of(text: &str) -> Self {
        // Under the workspace: `ken run` looks for the catalog above the program.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = folder.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        Self { folder, source }
    }

    /// The native program, or why the build refuses.
    fn built(&self) -> Result<PathBuf, String> {
        let [profile, native] =
            ["profile.json", "native"].map(|name| self.folder.path().join(name));
        std::fs::write(&profile, PROFILE).unwrap();
        let built = Command::new("timeout")
            .args([BUILD_SECONDS, env!("CARGO_BIN_EXE_ken"), "native-build"])
            .args([&self.source, &native, &profile])
            .output()
            .unwrap();
        match built.status.code() {
            Some(0) => Ok(native.join("ken-starter")),
            Some(1) => Err(String::from_utf8_lossy(&built.stderr).into_owned()),
            _ => panic!("the build ended otherwise: {built:?}"),
        }
    }

    /// Both lanes with these many arguments, the interpreter first.
    fn run(&self, native: &PathBuf, arguments: usize) -> [Output; 2] {
        let arguments = ["a", "bb", "ccc"].into_iter().take(arguments);
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(&self.source).arg("--");
        [run, Command::new(native)].map(|mut lane| lane.args(arguments.clone()).output().unwrap())
    }

    /// Both lanes end with the code given for 0, 1, … arguments, and say nothing. `None`
    /// stands for a division by zero. The interpreter names it, and native code says that it
    /// stops. So a row with a fault also has a number of arguments with which the same
    /// program divides by another number and answers.
    #[track_caller]
    fn ends(&self, name: &str, codes: [Option<i32>; 4]) {
        assert!(codes.iter().any(Option::is_some), "{name} never answers");
        let native = self
            .built()
            .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        for (arguments, code) in codes.into_iter().enumerate() {
            let faults = [(101, "zero divisor"), (1, "ken native trap")];
            for (ended, (fault, text)) in self.run(&native, arguments).iter().zip(faults) {
                let (code, text) = code.map_or((fault, text), |code| (code, ""));
                let said = String::from_utf8_lossy(&ended.stderr);
                let name = format!("{name}, {arguments}: {ended:?}");
                assert_eq!(ended.status.code(), Some(code), "{name}");
                assert_eq!(said.is_empty(), text.is_empty(), "{name}");
                assert!(said.contains(text), "{name}");
            }
        }
    }

    #[track_caller]
    fn answers(&self, name: &str, codes: [i32; 4]) {
        self.ends(name, codes.map(Some));
    }
}

/// AC-1. The length of the list is not known before the run, and each function has numbers of
/// its own. SOURCE for the first two: `w_list` and `w_pure` of the frame.
#[test]
fn a_list_that_the_run_makes() {
    for (name, declarations, codes) in [
        (
            "functions",
            "fn outs (xs : List Bytes) (d : Int) : List (Int → Int) = match xs {
  Nil ↦ no; Cons x r ↦ Cons (Int → Int) (λt. add_int (bytes_length x) (add_int d t)) (outs r (add_int d 1)) }
fn answer (args : List Bytes) : Int = all (outs args 5) 2",
            [2, 8, 16, 26],
        ),
        (
            "a function beside a number",
            "data Out = MkOut Int (Int → Int)
fn outs (xs : List Bytes) (d : Int) : List Out = match xs {
  Nil ↦ Nil Out; Cons x r ↦ Cons Out (MkOut 1 (λt. add_int (bytes_length x) (add_int d t))) (outs r (add_int d 1)) }
fn every (os : List Out) (n : Int) : Int = match os { Nil ↦ n; Cons (MkOut k f) r ↦ every r (add_int k (f n)) }
fn answer (args : List Bytes) : Int = every (outs args 5) 2",
            [2, 9, 18, 29],
        ),
        (
            "the type under a name",
            "const Op : Type = Int → Int
fn outs (xs : List Bytes) : List Op = match xs { Nil ↦ Nil Op; Cons x r ↦ Cons Op (λt. add_int t 3) (outs r) }
fn answer (args : List Bytes) : Int = all (outs args) 1",
            [1, 4, 7, 10],
        ),
        (
            "a list in a list",
            "fn outs (xs : List Bytes) (d : Int) : List (Prod Int (List (Int → Int))) = match xs {
  Nil ↦ Nil (Prod Int (List (Int → Int)));
  Cons x r ↦ Cons (Prod Int (List (Int → Int)))
    (MkProd Int (List (Int → Int)) d (Cons (Int → Int) (λt. add_int t d) no)) (outs r (add_int d 1)) }
fn every (os : List (Prod Int (List (Int → Int)))) (s : Int) : Int = match os {
  Nil ↦ s; Cons p r ↦ match p { MkProd k fs ↦ every r (add_int k (all fs s)) } }
fn answer (args : List Bytes) : Int = every (outs args 1) 1",
            [1, 3, 7, 13],
        ),
        (
            "in a pair in an option, and in a record",
            "record Slot { run : Int → Int, tag : Int }
def Held = Option (Pair Int (Int → Int))
fn outs (k : Nat) (n : Int) : List Held = match k {
  Zero ↦ Nil Held;
  Suc m ↦ Cons Held (Some (Pair Int (Int → Int)) (mk_pair Int (Int → Int) n (λt. add_int t n))) (outs m (add_int n 1)) }
fn every (os : List Held) (s : Int) : Int = match os {
  Nil ↦ s; Cons o r ↦ match o { None ↦ every r s; Some p ↦ every r (mul_int (p.2 s) p.1) } }
fn slots (k : Nat) (n : Int) : List Slot = match k {
  Zero ↦ Nil Slot; Suc m ↦ Cons Slot { run = λt. mul_int t n, tag = n } (slots m (add_int n 1)) }
fn each (os : List Slot) (s : Int) : Int = match os { Nil ↦ s; Cons o r ↦ each r (add_int (o.run s) o.tag) }
fn answer (args : List Bytes) : Int = add_int (every (outs (nat args) 1) 3) (each (slots (nat args) 2) 1)",
            [4, 8, 27, 109],
        ),
        (
            "beside a law about the function",
            "data Fun : Type where { MkFun : (f : Int → Int) → ((x : Int) → Equal Int (f x) (f x)) → Fun }
theorem same (f : Int → Int) (x : Int) : Equal Int (f x) (f x) = Refl
fn outs (k : Nat) (n : Int) : List Fun = match k { Zero ↦ Nil Fun;
  Suc m ↦ Cons Fun (MkFun (λt. add_int t n) (same (λt. add_int t n))) (outs m (add_int n 1)) }
fn every (os : List Fun) (s : Int) : Int = match os { Nil ↦ s; Cons o r ↦ match o { MkFun f _ ↦ every r (f s) } }
fn answer (args : List Bytes) : Int = every (outs (nat args) 1) 3",
            [3, 4, 6, 9],
        ),
    ] {
        Program::new(declarations).answers(name, codes);
    }
}

/// AC-1. The same where a value is handed through a loop: a list that is written in the
/// program, a command with subcommands, and one of two constructors.
#[test]
fn a_value_that_a_loop_is_handed() {
    let chain = "data Chain = MkChain (List Chain) (Int → Int)
const none : List Chain = Nil Chain
const two : List Int = Cons Int 4 (Cons Int 2 (Nil Int))";
    for (name, declarations, codes) in [
        (
            "a list that nobody reads",
            "fn run (fs : List (Int → Int)) (s : Int) (w : List Bytes) : Int = match w { Nil ↦ s; Cons _ r ↦ run fs (add_int 1 s) r }
fn answer (args : List Bytes) : Int = run (Cons (Int → Int) (λx. mul_int x (count args)) no) 7 args".to_string(),
            [7, 8, 9, 10],
        ),
        (
            "a command with a subcommand",
            format!("{chain}
fn run (b : Chain) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ s; Cons x r ↦ match b {{ MkChain _ f ↦ run b (add_int x (f s)) r }} }}
fn answer (args : List Bytes) : Int =
  run (MkChain (Cons Chain (MkChain none (λx. x)) none) (λx. mul_int x (add_int (count args) 2))) 1 two"),
            [14, 23, 34, 47],
        ),
        (
            "a subcommand by its place",
            format!("{chain}
fn at (k : Int) (cs : List Chain) (other : Chain) : Chain = match cs {{
  Nil ↦ other; Cons c r ↦ match leq_int k 0 {{ True ↦ c; False ↦ at (sub_int k 1) r other }} }}
fn sub (b : Chain) (k : Int) (s : Int) : Int = match b {{ MkChain cs _ ↦ match at k cs b {{ MkChain _ g ↦ g s }} }}
fn answer (args : List Bytes) : Int = sub (MkChain (Cons Chain (MkChain none (λx. add_int x 10))
  (Cons Chain (MkChain none (λx. mul_int x 7)) none)) (λx. mul_int x (add_int (count args) 2))) (count args) 3"),
            [13, 21, 12, 15],
        ),
        (
            "a function or a number",
            "data Either = Fn (Int → Int) | Num Int
fn runs (h : Either) (x : Int) : Int = match h { Fn g ↦ g x; Num b ↦ add_int b x }
fn walk (k : Nat) (h : Either) (x : Int) : Int = match k { Zero ↦ x; Suc m ↦ walk m h (runs h x) }
fn answer (args : List Bytes) : Int = let n : Int = count args in
  walk (Suc (Suc Zero)) (match leq_int n 1 { True ↦ Fn (λx. add_int (mul_int x 2) n); False ↦ Num n }) 3".to_string(),
            [12, 15, 7, 9],
        ),
    ] {
        Program::new(&declarations).answers(name, codes);
    }
}

/// AC-1. How a function comes to its place: chosen by a match, under a name, as a parameter of
/// a loop and of its callers, out of a polymorphic function, and inside another one.
#[test]
fn a_function_that_comes_from_somewhere_else() {
    for (name, declarations, codes) in [
        (
            "a match chooses",
            "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦
  Cons (Int → Int) (match leq_int n 1 { True ↦ λt. add_int t n; False ↦ λt. mul_int t n }) (outs m (add_int n 1)) }
fn answer (args : List Bytes) : Int = all (outs (nat args) 1) 3",
            [3, 4, 8, 24],
        ),
        (
            "a name, also inside the next one",
            "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦
  let d : Int = mul_int n 2 in let f : Int → Int = λt. add_int t d in
  Cons (Int → Int) f (Cons (Int → Int) (λt. f (f t)) (outs m (add_int n 1))) }
fn answer (args : List Bytes) : Int = all (outs (nat args) 1) 3",
            [3, 9, 21, 39],
        ),
        (
            "a parameter",
            "fn fill (f : Int → Int) (k : Nat) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦ Cons (Int → Int) f (fill f m) }
fn both (f : Int → Int) (g : Int → Int) (k : Nat) : Int = add_int (all (fill f k) 1) (all (fill g k) 2)
fn answer (args : List Bytes) : Int = both (λt. add_int t (count args)) (λt. mul_int t 2) (nat args)",
            [3, 6, 13, 26],
        ),
        (
            "a polymorphic function",
            "fn turned (a : Type) (xs : List a) (to : List a) : List a = match xs { Nil ↦ to; Cons x r ↦ turned a r (Cons a x to) }
fn outs (k : Nat) (n : Int) : List (Int → Int) = match k {
  Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int (mul_int t 2) n) (outs m (add_int n 1)) }
fn answer (args : List Bytes) : Int =
  all (turned (Int → Int) (outs (nat args) 1) (Cons (Int → Int) (λt. sub_int t 1) no)) 3",
            [2, 6, 16, 40],
        ),
        (
            "a function that uses a stored one of another type",
            "def Two = Int → Int → Int
fn fs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int t n) (fs m (add_int n 1)) }
fn gs (os : List (Int → Int)) : List Two = match os { Nil ↦ Nil Two; Cons f r ↦ Cons Two (λa b. add_int (f a) b) (gs r) }
fn run (os : List Two) (s : Int) : Int = match os { Nil ↦ s; Cons g r ↦ run r (g s 2) }
fn answer (args : List Bytes) : Int = run (gs (fs (nat args) 1)) 3",
            [3, 6, 10, 15],
        ),
        (
            "the same type as a parameter that is not stored",
            "fn map (f : Int → Int) (ys : List Int) : List Int = match ys { Nil ↦ Nil Int; Cons y r ↦ Cons Int (f y) (map f r) }
fn sum (w : List Int) : Int = match w { Nil ↦ 0; Cons x r ↦ add_int x (sum r) }
fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int t n) (outs m (add_int n 1)) }
fn answer (args : List Bytes) : Int =
  add_int (all (outs (nat args) 1) 3) (sum (map (λy. mul_int y (count args)) (Cons Int 2 (Cons Int 3 (Nil Int)))))",
            [3, 9, 16, 24],
        ),
    ] {
        Program::new(declarations).answers(name, codes);
    }
}

/// A choice with a function in it, whose type names that function in `Tagged f`.
const CHOICE: &str = "
data Tagged (f : Int → Int) : Type where { MkTagged : Int → Tagged f }
data Cert : Type where { MkCert : (f : Int → Int) → List Int → Tagged f → Cert }
fn sizes (xs : List Bytes) : List Int = match xs { Nil ↦ Nil Int; Cons x r ↦ Cons Int (bytes_length x) (sizes r) }
fn total (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (total r) }
fn at (xs : List Int) (i : Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ match leq_int i 0 { True ↦ x; False ↦ at r (sub_int i 1) } }
fn last (xs : List Int) : Option (List Int) = match xs { Nil ↦ None (List Int); Cons x r ↦ match r { Nil ↦ Some (List Int) (Cons Int x (Nil Int)); Cons _ _ ↦ last r } }
fn check (f : Int → Int) (xs : List Int) : Option (Tagged f) = match xs {
  Nil ↦ Some (Tagged f) (MkTagged f (f 1)); Cons x r ↦ match leq_int 3 x { True ↦ None (Tagged f); False ↦ check f r } }
fn worth (f : Int → Int) (t : Tagged f) : Int = match t { MkTagged n ↦ add_int n (f 0) }
fn make (xs : List Int) : Option Cert = match last xs { None ↦ None Cert; Some c ↦
  let f = at c in match check f xs { None ↦ None Cert; Some t ↦ Some Cert (MkCert f c t) } }
";

/// Uses the choice and a list `outs` of functions.
const CHOICE_BESIDE_LIST: &str = "
fn answer (args : List Bytes) : Int = let xs : List Int = sizes args in add_int (every (outs xs 1) 2)
  (match make xs { None ↦ 5; Some k ↦ match k { MkCert f ys t ↦ add_int (worth f t) (total ys) } })
";

const LIST_OF_ANOTHER_TYPE: &str = "
def Two = Int → Int → Int
fn outs (xs : List Int) (d : Int) : List Two = match xs { Nil ↦ Nil Two;
  Cons x r ↦ Cons Two (λa b. add_int (add_int a b) (add_int x d)) (outs r (add_int d 1)) }
fn every (os : List Two) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ every r (f s 1) }
";

/// AC-4. A list of functions beside a choice whose type names its function, `Tagged f`. The
/// choice needs LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER, and the list needs
/// this package: with one of the two alone the build refuses. The functions of the list have
/// another type than the chosen one; with the same type the program is in `still_refused`.
#[test]
fn a_list_beside_a_choice_that_names_its_function() {
    Program::new(&format!(
        "{LIST_OF_ANOTHER_TYPE}{CHOICE}{CHOICE_BESIDE_LIST}"
    ))
    .answers("answers", [7, 7, 14, 22]);

    // The same choice, in front of procedures. What the build finds out about these, it has to
    // find out in the program with the stored functions too.
    let program = Program::of(&format!(
        "{HEAD}{SAY}{LIST_OF_ANOTHER_TYPE}{CHOICE}
proc leave (n : Int) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess Unit ExitCode (say ConsoleStream.Stdout b\"none\" b\"\")
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n)))
proc go (xs : List Int) : HostIO FullAccess ExitCode visits [Console] = match make xs {{
  None ↦ leave (add_int 5 (every (outs xs 1) 2));
  Some k ↦ match k {{ MkCert f ys t ↦ leave (add_int (every (outs xs 1) 2) (add_int (worth f t) (total ys))) }} }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦ go (sizes args) }}
"
    ));
    let native = program
        .built()
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    for (arguments, code) in [7, 7, 14, 22].into_iter().enumerate() {
        for ended in program.run(&native, arguments) {
            assert_eq!(ended.status.code(), Some(code), "{arguments}: {ended:?}");
            assert_eq!(String::from_utf8_lossy(&ended.stdout), "none\n");
            assert!(ended.stderr.is_empty(), "{arguments}: {ended:?}");
        }
    }
}

/// A function that is too large to be stored, in a value that is taken apart at once: it is
/// gone before the program runs. So its type is left out, and the list beside it is stored
/// all the same.
#[test]
fn a_list_beside_a_large_function_that_is_gone() {
    let large = (2..=71).fold("a".to_string(), |rest, k| {
        format!("add_int (mul_int ({rest}) {k}) b")
    });
    Program::new(&format!(
        "def Two = Int → Int → Int
data Box = MkBox Two
fn open (b : Box) (n : Int) : Int = match b {{ MkBox f ↦ f n 2 }}
fn outs (k : Nat) (n : Int) : List (Int → Int) = match k {{ Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int t n) (outs m (add_int n 1)) }}
fn answer (args : List Bytes) : Int = let n : Int = count args in
  add_int (all (outs (nat args) n) 1) (open (MkBox (λa b. mod_int ({large}) 97)) n)"
    ))
    .answers("a list and a box", [51, 65, 82, 102]);
}

/// The same with a name for the large function, which the run picks (`evt_5vdc8hj01362b`). Its
/// value could be bound as data only if it were not too large. The build then goes back to
/// the form without the bound name, and the list is stored all the same.
#[test]
fn a_list_beside_a_large_function_with_a_name_that_is_gone() {
    let large = (2..62).fold("k a".to_string(), |rest, k| {
        format!("mod_int (add_int (mul_int ({rest}) {k}) b) 97")
    });
    Program::new(&format!(
        "def Two = Int → Int → Int
fn ones (xs : List Bytes) (n : Int) : List (Int → Int) = match xs {{ Nil ↦ no; Cons _ r ↦
  Cons (Int → Int) (λx. add_int x n) (Cons (Int → Int) (λx. mul_int x 2) (ones r (add_int n 1))) }}
fn first (os : List Two) (s : Int) : Int = match os {{ Nil ↦ s; Cons h _ ↦ h s 2 }}
fn run (os : List (Int → Int)) (s : Int) : Int = match os {{ Nil ↦ s; Cons k r ↦
  let g : Two = match leq_int s 9 {{ True ↦ λa b. {large}; False ↦ λa b. k (sub_int a b) }} in
  run r (mod_int (first (Cons Two g (Nil Two)) s) 90) }}
fn answer (args : List Bytes) : Int = run (ones args 1) 2"
    ))
    .answers("a list and a name", [2, 66, 38, 74]);
}

/// A stored function that holds one which computes between its two arguments
/// (`evt_5vdc8hj01362b`). In the first program it holds a function by its name. The two texts of
/// the check differ there, so the type is not split, and that is no fault of the build: the row
/// watches it only in a build with debug assertions. In the second program the run picks the
/// function, and it has a name. Without the split types, that name still has to be data.
#[test]
fn a_stored_function_that_holds_one_of_two_arguments() {
    let holds = |made: &str| {
        format!(
            "def Two = Int → Int → Int
def Asks = Bool → Int
fn late (a : Int) : Int → Int = let v : Int = div_int 100 (add_int a 1) in λb. add_int v b
fn more (q : Int) (a : Int) : Int → Int = let v : Int = mul_int q a in λb. add_int v b
fn h (k : Two) (t : Bool) : Int = match t {{ True ↦ k 3 1; False ↦ k 1 2 }}
fn twos (xs : List Bytes) (n : Int) : List Two = match xs {{ Nil ↦ Nil Two; Cons _ r ↦
  Cons Two late (Cons Two (λa b. add_int a (add_int b n)) (twos r (add_int n 1))) }}
fn two (os : List Two) (s : Int) : Int = match os {{ Nil ↦ s; Cons f r ↦ two r (f 2 s) }}
fn asks (xs : List Bytes) (n : Int) : List Asks = match xs {{ Nil ↦ Nil Asks; Cons _ r ↦
  {made} (asks r (add_int n 1)) }}
fn one (fs : List Asks) (s : Int) : Int = match fs {{
  Nil ↦ s; Cons f r ↦ one r (mod_int (add_int (f (leq_int s 4)) (f True)) 90) }}
fn answer (args : List Bytes) : Int = add_int (mod_int (two (twos args 1) 2) 90) (one (asks args 1) 3)"
        )
    };
    Program::new(&holds("Cons Asks (h late)")).answers("by its name", [5, 90, 153, 101]);
    let picked =
        "let k : Two = match leq_int n 1 { True ↦ late; False ↦ more n } in Cons Asks (h k)";
    Program::new(&holds(picked)).answers("picked", [5, 90, 86, 38]);
}

const SAY: &str = "
proc say (to : ConsoleStream) (a : Bytes) (b : Bytes) : HostIO FullAccess Unit visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit) (write to (bytes_concat a (bytes_concat b b\"\\n\"))))
    (λ_. host_pure FullAccess Unit MkUnit)
";

/// AC-1. Functions that write, from two places in the text, in the order of the list.
#[test]
fn functions_that_perform() {
    let program = Program::of(&format!(
        "{HEAD}{SAY}
def Writes = Bytes → HostIO FullAccess Unit
proc each (os : List Writes) (c : Bytes) : HostIO FullAccess Unit visits [FS, Console] = match os {{
  Nil ↦ host_pure FullAccess Unit MkUnit; Cons f r ↦ host_bind FullAccess Unit Unit (f c) (λ_. each r c) }}
proc go (xs : List Bytes) (os : List Writes) : HostIO FullAccess Unit visits [FS, Console] = match xs {{
  Nil ↦ each (Cons Writes (λc. say ConsoleStream.Stdout b\"end \" c) os) b\"x\";
  Cons x r ↦ go r (Cons Writes (say ConsoleStream.Stderr x) os) }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦
    host_bind FullAccess Unit ExitCode (go args (Nil Writes)) (λ_. host_pure FullAccess ExitCode ExitCode.Success) }}
"
    ));
    let native = program
        .built()
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    for (arguments, said) in ["", "ax\n", "bbx\nax\n", "cccx\nbbx\nax\n"]
        .into_iter()
        .enumerate()
    {
        for ended in program.run(&native, arguments) {
            assert!(ended.status.success(), "{arguments}: {ended:?}");
            assert_eq!(
                String::from_utf8_lossy(&ended.stdout),
                "end x\n",
                "{arguments}"
            );
            assert_eq!(String::from_utf8_lossy(&ended.stderr), said, "{arguments}");
        }
    }
}

/// AC-1. Functions of an action, which drop it, perform it twice and perform it once. Giving
/// the action to the function performs nothing.
#[test]
fn functions_of_an_action() {
    let program = Program::of(&format!(
        "{HEAD}{SAY}
def Act = HostIO FullAccess Unit
def Wrap = Act → Act
const done : Act = host_pure FullAccess Unit MkUnit
fn wraps (xs : List Bytes) : List Wrap = match xs {{
  Nil ↦ Cons Wrap (λa. a) (Nil Wrap);
  Cons x r ↦ Cons Wrap (λa. done) (Cons Wrap (λa. host_bind FullAccess Unit Unit a (λ_. a)) (wraps r)) }}
proc each (os : List Wrap) (c : Bytes) : HostIO FullAccess Unit visits [FS, Console] = match os {{
  Nil ↦ host_pure FullAccess Unit MkUnit;
  Cons f r ↦ host_bind FullAccess Unit Unit (f (say ConsoleStream.Stdout c b\"\")) (λ_. each r (bytes_concat b\"y\" c)) }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦
    host_bind FullAccess Unit ExitCode (each (wraps args) b\"x\") (λ_. host_pure FullAccess ExitCode ExitCode.Success) }}
"
    ));
    let native = program
        .built()
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    for (arguments, said) in ["x\n", "yx\nyx\nyyx\n", "yx\nyx\nyyyx\nyyyx\nyyyyx\n"]
        .into_iter()
        .enumerate()
    {
        for ended in program.run(&native, arguments) {
            assert!(ended.status.success(), "{arguments}: {ended:?}");
            assert_eq!(String::from_utf8_lossy(&ended.stdout), said, "{arguments}");
            assert!(ended.stderr.is_empty(), "{arguments}: {ended:?}");
        }
    }
}

/// AC-2. What a function computes before its next argument stays where it is: when the value
/// is stored, also if nobody calls it, and when it gets the argument in front of it, also if
/// its answer is dropped. An argument is computed though the function does not read it.
///
/// The last six: a stored function is handed to a parameter that is not stored. Finding it
/// divides by the number of arguments, and for none or one nobody calls it. The kernel's
/// check in the build cannot see a fault that got lost there, so these rows are what does.
/// Two of them have a name with an argument that is computed, which is computed once.
#[test]
fn a_fault_is_not_lost_or_moved() {
    let found = |declarations: &str, function: &str| {
        format!(
            "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k {{ Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int t n) (outs m (add_int n 1)) }}
fn pick (a : Type) (d : a) (xs : List a) (n : Int) : a = match leq_int (div_int 100 n) 3 {{
  True ↦ d; False ↦ match xs {{ Nil ↦ d; Cons x r ↦ x }} }}
fn maybe (f : Int → Int) (n : Int) : Int = match leq_int n 1 {{ True ↦ 5; False ↦ f 2 }}
{declarations}
fn answer (args : List Bytes) : Int = let n : Int = count args in {function}"
        )
    };
    let picked = "pick (Int → Int) (λt. add_int t 1) (outs (nat args) n) n";
    let as_argument = found("", &format!("maybe ({picked}) n"));
    let under_a_name = found("", &format!("let g : Int → Int = {picked} in maybe g n"));
    let out_of_a_pair = found(
        "fn mk (os : List (Int → Int)) (n : Int) : Pair (Int → Int) Int = match os {
  Nil ↦ mk_pair (Int → Int) Int (λt. add_int t 9) (div_int 100 n); Cons f r ↦ mk_pair (Int → Int) Int f (div_int 100 n) }",
        "maybe (mk (outs (nat args) n) n).1 n",
    );
    // `g` is used in a stored function of its own type, so it is no stored function itself.
    let of_its_own_type = |argument: &str| {
        found(
            &format!(
                "fn more (k : Nat) (n : Int) : List (Int → Int) = match k {{ Zero ↦ no; Suc m ↦
  let g : Int → Int = add_int ({argument}) in Cons (Int → Int) (λx. g (g x)) (more m n) }}"
            ),
            "let os : List (Int → Int) = more (Suc (nat args)) n in match leq_int n 1 { True ↦ 5; False ↦ all os 1 }",
        )
    };
    let (divided, added) = (
        of_its_own_type("div_int 20 n"),
        of_its_own_type("add_int 7 n"),
    );
    // No type of `Int → Bool` is stored, as `p` in `λb. p b` is one itself.
    let beside_another_type = found(
        "def Test = Int → Bool
fn mk (a : Int) (n : Int) : Pair (Int → Int) Int = mk_pair (Int → Int) Int (λt. add_int t 1) (div_int 100 n)
fn size (xs : List Test) : Int = match xs { Nil ↦ 0; Cons _ r ↦ add_int 1 (size r) }
fn fill (p : Test) (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no;
  Suc m ↦ Cons (Int → Int) (mk (size (Cons Test (λb. p b) (Nil Test))) n).1 (fill p m n) }",
        "let os : List (Int → Int) = fill (λb. leq_int b n) (Suc (nat args)) n in
  match leq_int n 1 { True ↦ 5; False ↦ all os 1 }",
    );
    for (name, declarations, codes) in [
        (
            "between two arguments, with the answer dropped",
            "def Two = Int → Int → Int
fn late (a : Int) : Int → Int = let v : Int = div_int 100 a in λb. add_int v b
fn outs (k : Nat) : List Two = match k { Zero ↦ Nil Two; Suc m ↦ Cons Two late (outs m) }
fn every (os : List Two) (n : Int) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ let h : Int → Int = f n in every r n (add_int s 7) }
fn answer (args : List Bytes) : Int = every (outs (Suc (Suc Zero))) (count args) 1",
            [None, Some(15), Some(15), Some(15)],
        ),
        (
            "in an argument of a name, and nobody calls it",
            "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦ Cons (Int → Int) (add_int (div_int 100 n)) (outs m n) }
fn first (os : List (Int → Int)) (skip : Bool) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ first r True (match skip { True ↦ s; False ↦ f s }) }
fn answer (args : List Bytes) : Int = first (outs (Suc (Suc Zero)) (count args)) (leq_int (count args) 1) 1",
            [None, Some(1), Some(51), Some(34)],
        ),
        (
            "in front of the function, and nobody calls it",
            "fn late (a : Int) : Int → Int = let v : Int = div_int 100 a in λb. add_int v b
fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦ Cons (Int → Int) (late n) (outs m n) }
fn size (os : List (Int → Int)) : Int = match os { Nil ↦ 0; Cons _ r ↦ add_int 1 (size r) }
fn answer (args : List Bytes) : Int = size (outs (Suc (Suc Zero)) (count args))",
            [None, Some(2), Some(2), Some(2)],
        ),
        (
            "in an argument that is not read",
            "def Two = Int → Int → Int
fn outs (k : Nat) : List Two = match k { Zero ↦ Nil Two; Suc m ↦ Cons Two (λa b. a) (outs m) }
fn every (os : List Two) (n : Int) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ every r n (f s (div_int 12 n)) }
fn answer (args : List Bytes) : Int = every (outs (Suc Zero)) (count args) 5",
            [None, Some(5), Some(5), Some(5)],
        ),
        (
            "a stored function as an argument",
            &as_argument,
            [None, Some(5), Some(4), Some(5)],
        ),
        (
            "a stored function under a name",
            &under_a_name,
            [None, Some(5), Some(4), Some(5)],
        ),
        (
            "a stored function out of a pair",
            &out_of_a_pair,
            [None, Some(5), Some(4), Some(5)],
        ),
        (
            "a name with an argument that is computed, in a function of its type",
            &divided,
            [None, Some(5), Some(61), Some(49)],
        ),
        (
            "the same with an argument that cannot fault",
            &added,
            [Some(5), Some(5), Some(55), Some(81)],
        ),
        (
            "out of a pair, beside a type that cannot be stored",
            &beside_another_type,
            [None, Some(5), Some(4), Some(5)],
        ),
    ] {
        Program::new(declarations).ends(name, codes);
    }
}

/// An argument is written once, however many functions the type has: six calls inside each
/// other with three functions would otherwise hold 3^6 copies of the innermost. MEASURED: the
/// object, 115,576 octets when this was written, and 3.9 MB with the arguments in the arms.
#[test]
fn calls_inside_each_other_stay_small() {
    let program = Program::new(
        "fn nest (os : List (Int → Int)) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ nest r (f (f (f (f (f (f s)))))) }
fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦
  Cons (Int → Int) (λt. add_int t n) (Cons (Int → Int) (λt. sub_int t 1) (Cons (Int → Int) (λt. mul_int t n) (outs m (add_int n 1)))) }
fn answer (args : List Bytes) : Int = add_int 50 (nest (outs (nat args) 1) 7)",
    );
    let native = program
        .built()
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let object = native.with_file_name("ken-entrypoint.o");
    let size = std::fs::metadata(object).unwrap().len();
    assert!(size < 250_000, "{size} octets");
    for arguments in 0..2 {
        for ended in program.run(&native, arguments) {
            assert_eq!(ended.status.code(), Some(57), "{arguments}: {ended:?}");
        }
    }
}

/// LANG-NATIVE-A-STORED-FUNCTION-AND-WHAT-IT-COMPUTES, AC-1. The build runs nothing of what a
/// stored function computes: 2^40 steps in the first program, which nobody calls for. The
/// second has 18 functions that each call the one before it twice. MEASURED: the build ends
/// within [`BUILD_SECONDS`], which is far more than it needs (2 s with an optimised compiler),
/// and both lanes answer.
#[test]
fn what_a_stored_function_computes_is_not_run_by_the_build() {
    let deep = (0..40).fold("Zero".to_string(), |n, _| format!("(Suc {n})"));
    let slow = format!(
        "fn slow (n : Nat) : Int = match n {{ Zero ↦ 1; Suc m ↦ add_int (slow m) (slow m) }}
const deep : Nat = {deep}
fn outs (xs : List Bytes) (n : Int) : List (Int → Int) = match xs {{ Nil ↦ no; Cons _ r ↦
  Cons (Int → Int) (λt. add_int (slow deep) (add_int t n)) (outs r (add_int n 1)) }}
fn size (os : List (Int → Int)) : Int = match os {{ Nil ↦ 7; Cons _ r ↦ add_int 1 (size r) }}
fn answer (args : List Bytes) : Int = let os : List (Int → Int) = outs args 1 in
  match leq_int (count args) 3 {{ True ↦ size os; False ↦ all os 1 }}"
    );
    let chain = (1..=18).fold(
        "fn d0 (n : Int) : Int = add_int n 1\n".to_string(),
        |d, k| d + &format!("fn d{k} (n : Int) : Int = d{0} (d{0} n)\n", k - 1),
    );
    let chain = chain
        + "fn outs (xs : List Bytes) (n : Int) : List (Int → Int) = match xs { Nil ↦ no; Cons _ r ↦
  Cons (Int → Int) (λt. add_int (d18 n) (add_int t n)) (outs r (add_int n 1)) }
fn answer (args : List Bytes) : Int = mod_int (all (outs args 1) 1) 200";
    for (name, declarations, codes) in [
        ("2^40 steps", slow, [7, 8, 9, 10]),
        ("a chain of functions", chain, [1, 147, 95, 45]),
    ] {
        Program::new(&declarations).answers(name, codes);
    }
}

/// The same package, AC-2. One function of the type computes between two of its arguments, and
/// the later argument is computed too: in front of a match, in a call of the same function, and
/// behind the work of a function of three arguments. In the fourth the ends stand in a match.
/// In the last two, an end uses a function of the type that the end has itself, so the type
/// cannot be split; the last of them is refused.
#[test]
fn an_argument_behind_work_of_the_function_is_computed() {
    let late = |argument: &str| {
        format!(
            "def Two = Int → Int → Int
fn late (a : Int) : Int → Int = let v : Int = div_int 100 (add_int a 1) in λb. add_int v b
fn outs (xs : List Bytes) (n : Int) : List Two = match xs {{ Nil ↦ Nil Two; Cons _ r ↦
  Cons Two late (Cons Two (λa b. add_int a (add_int b n)) (outs r (add_int n 1))) }}
fn every (os : List Two) (s : Int) : Int = match os {{ Nil ↦ s; Cons f r ↦ every r ({argument}) }}
fn answer (args : List Bytes) : Int = mod_int (every (outs args 1) 2) 200"
        )
    };
    let three = "def Three = Int → Int → Int → Int
fn f0 (a : Int) : Int → Int → Int = let v : Int = div_int 100 (sub_int a 3) in
  λb. let w : Int = div_int 50 (sub_int b 4) in λc. add_int v (add_int w c)
fn f1 (a : Int) (b : Int) (c : Int) : Int = add_int a (add_int b c)
fn outs (xs : List Bytes) : List Three = match xs {
  Nil ↦ Nil Three; Cons _ r ↦ Cons Three f0 (Cons Three f1 (outs r)) }
fn every (os : List Three) (n : Int) (s : Int) : Int = match os {
  Nil ↦ s; Cons f r ↦ every r n (f (add_int n 1) (f 5 n s) (f 6 s (add_int s 1))) }
fn answer (args : List Bytes) : Int =
  mod_int (add_int 1000 (every (outs args) (count args) 2)) 200"
        .to_string();
    let in_a_match = "def Two = Int → Int → Int
fn g (a : Int) : Int → Int = match leq_int a 2 {
  True ↦ λb. add_int a b; False ↦ let v : Int = div_int 60 (sub_int a 4) in λb. mul_int v b }
fn outs (xs : List Bytes) (n : Int) : List Two = match xs { Nil ↦ Nil Two; Cons _ r ↦
  Cons Two g (Cons Two (λa b. add_int a (add_int b n)) (outs r (add_int n 1))) }
fn every (os : List Two) (n : Int) (s : Int) : Int = match os {
  Nil ↦ s; Cons f r ↦ every r n (f (add_int n 1) (f n s)) }
fn answer (args : List Bytes) : Int = mod_int (every (outs args 1) (count args) 2) 200"
        .to_string();
    let handed = "def Two = Int → Int → Int
fn h (k : Int → Int) (a : Int) : Int → Int = let v : Int = div_int 100 (add_int a 1) in λb. add_int v (k b)
fn outs (xs : List Bytes) (n : Int) : List Two = match xs { Nil ↦ Nil Two; Cons _ r ↦
  let k : Int → Int = λx. add_int x n in
  Cons Two (h k) (Cons Two (λa b. add_int a b) (outs r (add_int n 1))) }
fn every (os : List Two) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ every r (f 2 s) }
fn answer (args : List Bytes) : Int = mod_int (every (outs args 1) 2) 200"
        .to_string();
    let not_split = "def Two = Int → Int → Int
fn ones (xs : List Bytes) (n : Int) : List (Int → Int) = match xs {
  Nil ↦ no; Cons _ r ↦ Cons (Int → Int) (λx. add_int x n) (ones r (add_int n 1)) }
fn two (fs : List (Int → Int)) : List Two = match fs { Nil ↦ Nil Two; Cons k r ↦
  Cons Two (λa. let v : Int = div_int 100 (add_int a 1) in λb. add_int v (k b))
    (Cons Two (λa b. add_int a b) (two r)) }
fn every (os : List Two) (s : Int) : Int = match os { Nil ↦ s; Cons f r ↦ every r (f 2 s) }
fn answer (args : List Bytes) : Int = mod_int (every (two (ones args 1)) 2) 200"
        .to_string();
    for (name, declarations, codes) in [
        (
            "a sum",
            late("f 2 (add_int s 1)"),
            [Some(2), Some(40), Some(79), Some(119)],
        ),
        (
            "a call of the same function",
            late("f 2 (f 1 s)"),
            [Some(2), Some(90), Some(180), Some(72)],
        ),
        (
            "three arguments",
            three,
            [Some(2), Some(151), None, Some(177)],
        ),
        (
            "ends in a match",
            in_a_match,
            [Some(2), Some(10), Some(69), None],
        ),
        (
            "a function that is handed a stored one",
            handed,
            [Some(2), Some(38), Some(75), Some(113)],
        ),
        (
            "an end that uses a function of its own type",
            not_split,
            [Some(2), Some(38), Some(75), Some(113)],
        ),
    ] {
        Program::new(&declarations).ends(name, codes);
    }
}

/// The same package, AC-3. Three functions, each of which computes between its two arguments,
/// and calls of them in each other's second argument, 2, 4 and 6 deep. MEASURED: the objects.
/// CLAIMED: each call adds the same, and not a copy of what stands in it for every function.
#[test]
fn calls_in_a_later_argument_stay_small() {
    calls_in_each_other("that cannot fault", "mul_int 3 (add_int a 1)");
}

/// The same with work that can fault, so that no argument may be computed before it.
#[test]
fn calls_behind_a_division_stay_small() {
    calls_in_each_other("that divides", "div_int 100 (add_int a 1)");
}

#[track_caller]
fn calls_in_each_other(name: &str, work: &str) {
    let sizes = [2, 4, 6].map(|depth| {
        let call = (1..=depth).fold("s".to_string(), |s, k| format!("f {k} ({s})"));
        let functions = (1..=3).map(|k| {
            let work = work.replace("a 1", &format!("a {k}"));
            format!("fn f{k} (a : Int) : Int → Int = let v : Int = {work} in λb. add_int v b\n")
        });
        let program = Program::new(&format!(
            "def Two = Int → Int → Int
{}fn outs (xs : List Bytes) : List Two = match xs {{
  Nil ↦ Nil Two; Cons _ r ↦ Cons Two f1 (Cons Two f2 (Cons Two f3 (outs r))) }}
fn every (os : List Two) (s : Int) : Int = match os {{ Nil ↦ s; Cons f r ↦ every r ({call}) }}
fn answer (args : List Bytes) : Int = mod_int (every (outs args) 2) 200",
            functions.collect::<String>()
        ));
        let native = program
            .built()
            .unwrap_or_else(|refusal| panic!("{name}, {depth}: {refusal}"));
        for arguments in 0..3 {
            let [run, native] = program.run(&native, arguments);
            assert!(run.stderr.is_empty(), "{name}, {depth}: {run:?}");
            assert_eq!(run.status.code(), native.status.code(), "{name}, {depth}");
        }
        let object = native.with_file_name("ken-entrypoint.o");
        std::fs::metadata(object).unwrap().len()
    });
    let [first, second] = [sizes[1] - sizes[0], sizes[2] - sizes[1]];
    assert!(second < first + first / 4, "{name}: {sizes:?}");
}

/// The same package, AC-4. A function that the run chooses or computes has a name before it is
/// stored: once, twice, by a call, where the choice divides, and where the name is called and
/// handed on besides. That the value is computed once is a unit row of the rewrite.
#[test]
fn a_function_under_a_name_is_stored() {
    let make = |value: &str, stored: &str| {
        format!(
            "fn sign (a : Int) : Int → Int = match leq_int a 1 {{ True ↦ λx. add_int x a; False ↦ λx. sub_int x a }}
fn twice (f : Int → Int) (x : Int) : Int = add_int (f x) (f 1)
fn outs (xs : List Bytes) (n : Int) : List (Int → Int) = match xs {{ Nil ↦ no; Cons _ r ↦
  let g : Int → Int = {value} in {stored} }}
fn walk (os : List (Int → Int)) (s : Int) : Int = match os {{
  Nil ↦ s; Cons f r ↦ walk r (mod_int (f (add_int s 1)) 100) }}
fn answer (args : List Bytes) : Int = add_int 1 (walk (outs args 1) 2)"
        )
    };
    let chosen = "match leq_int n 1 { True ↦ λy. mul_int y 3; False ↦ λy. add_int y n }";
    let divides = "match leq_int n 2 { True ↦ λy. add_int y n;
    False ↦ (let v : Int = div_int 10 (sub_int n 3) in λy. mul_int y v) }";
    let once = "Cons (Int → Int) g (outs r (add_int n 1))";
    let twice = "Cons (Int → Int) g (Cons (Int → Int) g (outs r (add_int n 1)))";
    let used = "let k : Int = add_int (g n) (twice g 2) in
    Cons (Int → Int) g (Cons (Int → Int) (λz. add_int z k) (outs r (add_int n 1)))";
    for (name, value, stored, codes) in [
        (
            "once",
            chosen,
            once,
            [Some(3), Some(10), Some(13), Some(17)],
        ),
        (
            "twice",
            chosen,
            twice,
            [Some(3), Some(31), Some(37), Some(45)],
        ),
        (
            "a call",
            "sign n",
            once,
            [Some(3), Some(5), Some(4), Some(2)],
        ),
        (
            "a choice that divides",
            divides,
            twice,
            [Some(3), Some(7), Some(13), None],
        ),
        (
            "called too",
            chosen,
            used,
            [Some(3), Some(23), Some(38), Some(58)],
        ),
    ] {
        Program::new(&make(value, stored)).ends(name, codes);
    }
}

/// `count` function types behind a first one. The functions of each call one of the type
/// before it twice, and each call holds all functions of its type.
fn types_in_a_row(count: usize) -> String {
    let types = (0..=count).map(|k| format!("data A{k} = Mk{k} Int\ndef F{k} = A{k} → Int\n"));
    let mut declarations = types.collect::<String>()
        + "fn of0 (xs : List Bytes) (n : Int) : List F0 = match xs { Nil ↦ Nil F0; Cons x r ↦
  Cons F0 (λa. match a { Mk0 v ↦ add_int v n }) (Cons F0 (λa. match a { Mk0 v ↦ sub_int v n }) (of0 r (add_int n 1))) }";
    for k in 1..=count {
        let of = k - 1;
        declarations += &format!(
            "
fn of{k} (os : List F{of}) : List F{k} = match os {{ Nil ↦ Nil F{k}; Cons f r ↦
  Cons F{k} (λa. match a {{ Mk{k} v ↦ add_int (f (Mk{of} v)) (f (Mk{of} 1)) }}) (Cons F{k} (λa. f (Mk{of} 2)) (Nil F{k})) }}"
        );
    }
    let all = (1..=count).fold("of0 args 1".to_string(), |list, k| {
        format!("of{k} ({list})")
    });
    declarations
        + &format!(
            "
fn end (os : List F{count}) (s : Int) : Int = match os {{ Nil ↦ s; Cons f r ↦ end r (f (Mk{count} s)) }}
fn answer (args : List Bytes) : Int = end ({all}) 3"
        )
}

/// The same program with two types and with eight: the first builds. The second would double
/// with each type, so it stands in `still_refused`.
#[test]
fn functions_that_call_each_other_through_two_types() {
    Program::new(&types_in_a_row(2)).answers("two types", [3, 5, 5, 5]);
}

/// Transition sentinels, not a promise that these forms stay out: each says which boundary
/// it stands at and what retires it. Their promise is that the build refuses, so that no
/// wrong program is made. All of them run in the interpreter.
mod still_refused {
    use super::*;

    #[track_caller]
    fn refused(name: &str, declarations: &str, codes: [i32; 2]) {
        let program = Program::new(declarations);
        for (arguments, code) in codes.into_iter().enumerate() {
            let nothing = PathBuf::from("/bin/true");
            let [run, _] = program.run(&nothing, arguments);
            assert_eq!(
                run.status.code(),
                Some(code),
                "{name}, {arguments}: {run:?}"
            );
        }
        let refusal = program.built().expect_err(name);
        assert!(refusal.contains("error[N0001]"), "{name}: {refusal}");
    }

    /// Boundary: a stored function that uses a stored function of its own type needs a call
    /// that calls itself. Retired by a package that makes such a call a definition.
    #[test]
    fn a_function_that_uses_one_of_its_own_type() {
        refused(
            "twice",
            "fn outs (xs : List Bytes) (f : Int → Int) : List (Int → Int) = match xs {
  Nil ↦ Cons (Int → Int) f no; Cons _ r ↦ Cons (Int → Int) (λt. f (add_int t 1)) (outs r f) }
fn twice (fs : List (Int → Int)) : List (Int → Int) = match fs { Nil ↦ no; Cons f r ↦ Cons (Int → Int) (λt. f (f t)) (twice r) }
fn answer (args : List Bytes) : Int = all (twice (outs args (λt. mul_int t 2))) 3",
            [12, 72],
        );
    }

    /// Boundary: a stored function calls the loop that calls it. The call is written into the
    /// loop, and then the kernel sees no end of it. Retired with the one above.
    #[test]
    fn a_function_that_calls_its_loop() {
        refused(
            "the loop over an empty list",
            "fn outs (k : Nat) (n : Int) : List (Int → Int) = match k { Zero ↦ no; Suc m ↦ Cons (Int → Int) (λt. add_int (all no t) n) (outs m (add_int n 1)) }
fn answer (args : List Bytes) : Int = all (outs (nat args) 1) 3",
            [3, 4],
        );
    }

    /// Boundary: a value of a type that names a type variable. What the function uses has to be
    /// known where its family is made. Retired by a build that makes one for each such type.
    #[test]
    fn a_function_that_uses_a_value_of_any_type() {
        refused(
            "a type variable",
            "fn outs (a : Type) (by : a → Int) (xs : List a) : List (Int → Int) = match xs {
  Nil ↦ no; Cons x r ↦ Cons (Int → Int) (λt. add_int t (by x)) (outs a by r) }
fn answer (args : List Bytes) : Int = all (outs Bytes (λb. bytes_length b) args) 3",
            [3, 4],
        );
    }
    /// Boundary: eight function types, the functions of each of which call one of the type
    /// before it twice. Each call holds all functions of its type, so the program would double
    /// with each type. With more than `MOST_NODES` for one type it is not written again; where
    /// that limit lies is a unit row of the rewrite. Retired by a package that makes such a
    /// call a definition.
    #[test]
    fn functions_that_call_each_other_through_eight_types() {
        refused("eight types", &types_in_a_row(8), [3, 1]);
    }

    /// Boundary: the chosen function has to stay a function, as the type `Tagged f` beside it
    /// names it, and those in the list have to be data. A function type is stored or not, at
    /// all its places, so the list stays as it is too. Retired by a build that stores the
    /// functions of some places alone, or data types that name a stored function.
    #[test]
    fn a_list_and_a_choice_of_one_function_type() {
        let list = "
fn outs (xs : List Int) (d : Int) : List (Int → Int) = match xs { Nil ↦ no;
  Cons x r ↦ Cons (Int → Int) (λa. add_int a (add_int x d)) (outs r (add_int d 1)) }
fn every (os : List (Int → Int)) (s : Int) : Int = all os s";
        let program = format!("{list}{CHOICE}{CHOICE_BESIDE_LIST}");
        refused("one type", &program, [7, 6]);
    }
}
