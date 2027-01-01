//! RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED: a program stores an action, counts it, and
//! then performs another one (Architect `evt_77x267n8m127p`).
//!
//! The stored action is built, because it is a value. Its steps were built with the rest
//! of the action behind them, and the native program took that rest for something else:
//! for an answer, or for a record. It then ended in a trap. A stored step is now built
//! without its rest.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native program
//! (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: each program is run with
//! no argument, with one and with two. `ken run` gives the stated output and exit status,
//! and the native program the same, with the same standard error. CLAIMED: an action that
//! is only stored changes nothing about the actions that are performed. THE GAP: the
//! action is stored in a `List`, and the resource is a buffer or a directory. Every rest is
//! built as before if the plan cannot follow each performed action to its construction. No
//! program is known that builds then and traps.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// `opened` writes `in` while a buffer is open and answers its argument, `quiet` only
/// answers it. `last` writes `3` and exits with its argument.
const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (withDirectory)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError,
    ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult, withBuffer)

const Act : Type = HostIO FullAccess Int

const Body : Type = ResourceBodyResult Int Int

const Settled : Type = ResourceBracketResult Int Int

const Buffered : Type = Result ResourceError Settled

const Entered : Type = Result FileError Settled

data Seen = MkSeen Bool Int

fn plus (a : Int) (b : Int) : Int = add_int a b

fn part (n : Int) : Int = div_int 100 n

fn settled (s : Settled) : Int =
  match s {
    ResourceBracketOk n ↦ n;
    ResourceBracketBodyError _ ↦ (101 : Int);
    ResourceBracketReleaseError _ ↦ (104 : Int);
    ResourceBracketBodyAndReleaseError _ _ ↦ (105 : Int)
  }

fn buffered (b : Buffered) : Int = match b { Err _ ↦ (102 : Int); Ok s ↦ settled s }

fn entered (d : Entered) : Int = match d { Err _ ↦ (103 : Int); Ok s ↦ settled s }

fn many (xs : List Act) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (many rest) }

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

fn size (n : Nat) : Int = match n { Zero ↦ (0 : Int); Suc m ↦ plus (size m) (1 : Int) }

fn seen (xs : List Bytes) : Seen =
  match xs { Nil ↦ MkSeen True 0; Cons _ rest ↦ MkSeen False (size (count rest)) }

fn look (xs : List Act) : Int =
  match xs {
    Nil ↦ (0 : Int);
    Cons act _ ↦ match act { ITree.Ret _ ↦ (1 : Int); ITree.Vis _ _ ↦ (2 : Int) }
  }

fn first (xs : List Act) (other : Act) : Act = match xs { Nil ↦ other; Cons act _ ↦ act }

data Box = MkBox Act Int

fn nth (n : Nat) (a : Act) (b : Act) : Act = match n { Zero ↦ a; Suc m ↦ nth m b a }

fn boxed (n : Nat) (act : Act) : Box =
  match n { Zero ↦ MkBox act (1 : Int); Suc m ↦ boxed m act }

fn out_of (b : Box) : Act = match b { MkBox act _ ↦ act }

proc pure (n : Int) : HostIO FullAccess Int visits [FS, Console] = host_pure FullAccess Int n

proc exit (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))

proc gives (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_pure FullAccess Body (ResourceBodyOk Int Int n)

proc say (s : String) : HostIO FullAccess Unit visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode s)))
    (λ_. host_pure FullAccess Unit MkUnit)

proc told (s : String) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Unit Int (say s) (λ_. pure n)

proc body (s : String) (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Unit Body (say s) (λ_. gives n)

proc buffer (act : HostIO FullAccess Body) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Buffered Int (withBuffer FullAccess Int Int (8 : Int) (λ_. act))
    (λb. pure (buffered b))

proc opened (n : Int) : HostIO FullAccess Int visits [FS, Console] = buffer (body "in\n" n)

proc quiet (n : Int) : HostIO FullAccess Int visits [FS, Console] = buffer (gives n)

proc within (cap : Cap FullAccess) (act : HostIO FullAccess Body)
    : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Entered Int (withDirectory FullAccess Int Int cap b"folder" (λ_. act))
    (λd. pure (entered d))

proc last (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Unit ExitCode (say "3\n") (λ_. exit n)

proc go (n : Nat) (act : Act) : HostIO FullAccess Int visits [FS, Console] =
  match n { Zero ↦ act; Suc m ↦ go m act }

proc late (n : Nat) (act : Act) : HostIO FullAccess Act visits [FS, Console] =
  match n { Zero ↦ host_pure FullAccess Act act; Suc m ↦ host_bind FullAccess Unit Act (say "t") (λ_. late m act) }

proc joined (n : Nat) (act : Act) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Act Int (late n act) (λgiven. given)
"#;

/// A program that performs `all`, which sees the arguments as `args`.
fn program(all: &str) -> String {
    format!(
        "{PRELUDE}
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {{ ProgramCaps.MkProgramCaps cap ↦
    match input {{ MkProcessInput args _ _ ↦ {all} }} }}
"
    )
}

/// Counts a list that holds `stored`, then performs `performed` and exits with its answer.
fn stored_then(stored: &str, performed: &str) -> String {
    format!(
        "match many (Cons Act {stored} (Nil Act)) {{
           Zero ↦ exit (9 : Int); Suc _ ↦ host_bind FullAccess Int ExitCode {performed} last }}"
    )
}

/// `none` without an argument, `some` with one or more, which sees the rest as `more`.
fn on_args(none: &str, some: &str) -> String {
    format!("(match args {{ Nil ↦ {none}; Cons _ more ↦ {some} }})")
}

/// `one` with one argument, `two` with two. It stands in `some` of `on_args`.
fn on_more(one: &str, two: &str) -> String {
    format!("(match more {{ Nil ↦ {one}; Cons _ _ ↦ {two} }})")
}

/// The choice of `on_args`, made on the answer of a function.
fn on_seen(none: &str, some: &str) -> String {
    format!("(match seen args {{ MkSeen e _ ↦ match e {{ True ↦ {none}; False ↦ {some} }} }})")
}

/// Performs `action` and adds ten to its answer.
fn plus_ten(action: &str) -> String {
    format!("(host_bind FullAccess Int Int {action} (λb. pure (plus b (10 : Int))))")
}

/// Performs `action`, adds ten to its answer and writes `k`.
fn plus_ten_told(action: &str) -> String {
    format!(r#"(host_bind FullAccess Int Int {action} (λb. told "k\n" (plus b (10 : Int))))"#)
}

const ONE: &str = "(pure (1 : Int))";
const TWO: &str = "(pure (2 : Int))";
const TOLD_ONE: &str = r#"(told "o\n" (1 : Int))"#;
const TOLD_TWO: &str = r#"(told "m\n" (2 : Int))"#;
const OPENED: &str = "(opened (5 : Int))";

/// The exit status, stdout and stderr of a program.
type Done = (Option<i32>, String, String);

/// The arguments of the three runs.
const ARGUMENTS: [&[&str]; 3] = [&[], &["a"], &["a", "bb"]];

struct Built {
    folder: tempfile::TempDir,
    /// The executable, or nothing if the build was refused.
    executable: Option<String>,
    said: String,
}

impl Built {
    fn new(all: &str) -> Self {
        // Inside the package, so that the catalog is found.
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let at = |name: &str| folder.path().join(name);
        std::fs::write(at("program.ken"), program(all)).unwrap();
        std::fs::write(at("profile.json"), PROFILE).unwrap();
        std::fs::create_dir(at("folder")).unwrap();
        std::fs::create_dir(at("artifact")).unwrap();
        let output = Command::new(KEN)
            .args(["native-build", "program.ken", "artifact", "profile.json"])
            .current_dir(folder.path())
            .output()
            .unwrap();
        let printed = String::from_utf8(output.stdout).unwrap();
        let executable = output.status.success().then(|| printed.trim().to_string());
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        Self {
            folder,
            executable,
            said,
        }
    }

    fn run(&self, mut command: Command, arguments: &[&str]) -> Done {
        let done = command
            .args(arguments)
            .current_dir(self.folder.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (done.status.code(), text(&done.stdout), text(&done.stderr))
    }

    /// Checks that `ken run` gives the output and exit status in `expected`, one pair for
    /// each of `ARGUMENTS`.
    #[track_caller]
    fn interpreted(&self, expected: [(&str, i32); 3]) -> [Done; 3] {
        let runs = ARGUMENTS.map(|arguments| {
            let mut command = Command::new(KEN);
            command.args(["run", "program.ken", "--"]);
            self.run(command, arguments)
        });
        let stated =
            expected.map(|(stdout, status)| (Some(status), stdout.to_string(), String::new()));
        assert_eq!(runs, stated);
        runs
    }
}

#[track_caller]
fn assert_same(all: &str, expected: [(&str, i32); 3]) {
    let built = Built::new(all);
    let interpreted = built.interpreted(expected);
    let executable = built
        .executable
        .as_ref()
        .unwrap_or_else(|| panic!("{}", built.said));
    let native = ARGUMENTS.map(|arguments| built.run(Command::new(executable), arguments));
    assert_eq!(native, interpreted);
}

/// The program is valid and the build is refused.
#[track_caller]
fn assert_refused(all: &str, expected: [(&str, i32); 3]) {
    let built = Built::new(all);
    built.interpreted(expected);
    assert_eq!(built.executable, None, "{}", built.said);
    let left = std::fs::read_dir(built.folder.path().join("artifact")).unwrap();
    assert_eq!(left.count(), 0);
}

// The stored action has one bind around a choice with a bracket in an arm.

#[test]
fn a_bind_around_a_choice_of_a_bracket() {
    let stored = plus_ten(&on_args(ONE, OPENED));
    let two = on_args(TOLD_ONE, &plus_ten(&on_more(TWO, OPENED)));
    let opened = ("in\n3\n", 5);
    for (performed, expected) in [
        (on_args(ONE, OPENED), [("3\n", 1), opened, opened]),
        (on_args(TOLD_ONE, OPENED), [("o\n3\n", 1), opened, opened]),
        (two, [("o\n3\n", 1), ("3\n", 12), ("in\n3\n", 15)]),
    ] {
        assert_same(&stored_then(&stored, &performed), expected);
    }
}

#[test]
fn a_bind_around_a_choice_of_a_bind_around_a_choice_of_a_bracket() {
    let stored = plus_ten(&on_args(ONE, &plus_ten(&on_more(TWO, OPENED))));
    let two = on_args(TOLD_ONE, &plus_ten(&on_more(TWO, OPENED)));
    let opened = ("in\n3\n", 5);
    for (performed, expected) in [
        (on_args(TOLD_ONE, OPENED), [("o\n3\n", 1), opened, opened]),
        (two, [("o\n3\n", 1), ("3\n", 12), ("in\n3\n", 15)]),
    ] {
        assert_same(&stored_then(&stored, &performed), expected);
    }
}

// The same action is stored in a bind and performed. The choice is made on the answer of a
// function.

#[test]
fn the_arms_of_a_choice_on_the_answer_of_a_function() {
    let (ten, told) = (plus_ten(OPENED), plus_ten_told(OPENED));
    let pure = ("3\n", 1);
    for (none, some, expected) in [
        (&*ten, &*told, [("in\n3\n", 15), ("in\nk\n3\n", 15)]),
        (ONE, &ten, [pure, ("in\n3\n", 15)]),
        (ONE, &told, [pure, ("in\nk\n3\n", 15)]),
        (ONE, OPENED, [pure, ("in\n3\n", 5)]),
        (TOLD_TWO, &ten, [("m\n3\n", 2), ("in\n3\n", 15)]),
        (TOLD_TWO, OPENED, [("m\n3\n", 2), ("in\n3\n", 5)]),
    ] {
        let chosen = on_seen(none, some);
        let [none, some] = expected;
        assert_same(
            &stored_then(&plus_ten(&chosen), &chosen),
            [none, some, some],
        );
    }
}

#[test]
fn a_choice_on_the_arguments_is_stored_and_one_on_an_answer_performed() {
    for (some, expected) in [
        (plus_ten(OPENED), ("in\n3\n", 15)),
        (plus_ten_told(OPENED), ("in\nk\n3\n", 15)),
        (OPENED.to_string(), ("in\n3\n", 5)),
    ] {
        let stored = plus_ten(&on_args(ONE, &some));
        let all = stored_then(&stored, &on_seen(ONE, &some));
        assert_same(&all, [("3\n", 1), expected, expected]);
    }
}

#[test]
fn a_choice_with_a_choice_in_an_arm() {
    let told = on_args(ONE, &plus_ten_told(&on_more(TWO, OPENED)));
    let expected = [("3\n", 1), ("k\n3\n", 12), ("in\nk\n3\n", 15)];
    assert_same(&stored_then(&plus_ten(&told), &told), expected);
    let stored = on_args(ONE, &plus_ten(&on_more(TWO, OPENED)));
    assert_same(&stored_then(&stored, &told), expected);
}

#[test]
fn a_directory_is_open_in_the_stored_action() {
    let quiet = "(within cap (gives (5 : Int)))";
    let writing = r#"(within cap (body "in\n" (5 : Int)))"#;
    for (within, some) in [(quiet, ("3\n", 5)), (writing, ("in\n3\n", 5))] {
        let chosen = on_args(ONE, within);
        let stored = plus_ten(&chosen);
        assert_same(&stored_then(&stored, &chosen), [("3\n", 1), some, some]);
        assert_same(&stored_then(&stored, within), [some, some, some]);
    }
}

/// A `match` looks at the stored step, but not at its rest.
#[test]
fn a_match_on_the_stored_step() {
    let chosen = on_args(ONE, "(quiet (5 : Int))");
    let all = format!(
        "host_bind FullAccess Int ExitCode {chosen}
           (λn. last (plus n (look (Cons Act {} (Nil Act)))))",
        plus_ten(&chosen)
    );
    assert_same(&all, [("3\n", 2), ("3\n", 7), ("3\n", 7)]);
}

/// The build was refused: the function behind the stored step could not be stored.
#[test]
fn the_rest_of_the_stored_step_calls_a_division() {
    let told = r#"(told "s\n" (5 : Int))"#;
    let stored = format!("(host_bind FullAccess Int Int {told} (λ_. pure (part (size (count args)))))");
    let all = stored_then(&stored, &on_args(ONE, told));
    assert_same(&all, [("3\n", 1), ("s\n3\n", 5), ("s\n3\n", 5)]);
}

// A function that takes an action and performs it after some calls of itself.

const TOLD: &str = r#"(told "x\n" (5 : Int))"#;
const QUIET: &str = "(quiet (6 : Int))";

/// Performs `action`, which answers with an action, and then that one.
fn and_its_answer(action: &str) -> String {
    format!("(host_bind FullAccess Act Int {action} (λgiven. given))")
}

/// Hands `action` on and performs it.
fn handed_on(action: &str) -> String {
    format!("(go (count args) {action})")
}

/// The stored action has one bind around a choice of a bracket.
#[test]
fn a_function_that_hands_on_an_action_performs_a_choice() {
    let chosen = on_args(ONE, OPENED);
    let opened = ("in\n3\n", 5);
    let all = stored_then(&plus_ten(&chosen), &handed_on(&chosen));
    assert_same(&all, [("3\n", 1), opened, opened]);
}

/// The performed action writes `x` and answers with the choice, which is then performed.
#[test]
fn a_performed_action_answers_with_an_action() {
    let chosen = on_args(ONE, OPENED);
    let answer = and_its_answer(&format!(
        r#"(host_bind FullAccess Unit Act (say "x") (λ_. host_pure FullAccess Act {chosen}))"#
    ));
    let opened = ("xin\n3\n", 5);
    for performed in [handed_on(&answer), answer] {
        let all = stored_then(&plus_ten(&chosen), &performed);
        assert_same(&all, [("x3\n", 1), opened, opened]);
    }
}

/// Stores the one action and the other, then performs `performed`.
fn both_stored_then(performed: &str) -> String {
    format!(
        "match many (Cons Act {TOLD} (Cons Act {QUIET} (Nil Act))) {{
           Zero ↦ exit (9 : Int); Suc _ ↦ {performed} }}"
    )
}

fn finished(action: &str) -> String {
    format!("host_bind FullAccess Int ExitCode {action} last")
}

// Right before, too.
#[test]
fn a_function_that_hands_on_an_action() {
    let quiet = ("3\n", 6);
    let first = format!("(go (count args) (first (Cons Act {QUIET} (Nil Act)) {TOLD}))");
    assert_same(&both_stored_then(&finished(&first)), [quiet; 3]);
    let chosen = format!("(go (count args) {})", on_args(TOLD, QUIET));
    let all = both_stored_then(&finished(&chosen));
    assert_same(&all, [("x\n3\n", 5), quiet, quiet]);
    let second = format!(
        "host_bind FullAccess Int ExitCode {TOLD}
           (λ_. host_bind FullAccess Int ExitCode (go (count args) (first (Nil Act) {QUIET})) exit)"
    );
    assert_same(&both_stored_then(&second), [("x\n", 6); 3]);
}

// The plan does not see that a function performs an action if its answers are only its own
// parameters and calls, or only what a performed action has given it. That is safe because
// the build refuses an action that is not known there. Whoever makes one of these build
// must show that it is right (Architect `evt_77x267n8m127p`, section 2, and
// `evt_7qvchcw56bz06`).

#[test]
fn an_action_out_of_data_that_a_function_hands_on_is_refused() {
    let choice = on_args(
        &format!("(Cons Act {TOLD} (Nil Act))"),
        &format!("(Cons Act {QUIET} (Nil Act))"),
    );
    let (told, quiet) = (("x\n3\n", 5), ("3\n", 6));
    for (action, expected) in [
        (
            format!("(nth (count args) {TOLD} {QUIET})"),
            [told, quiet, told],
        ),
        (
            format!("(go (count args) (nth (count args) {TOLD} {QUIET}))"),
            [told, quiet, told],
        ),
        (
            format!("(go (count args) (out_of (boxed (count args) {QUIET})))"),
            [quiet; 3],
        ),
        (format!("(first {choice} {TOLD})"), [told, quiet, quiet]),
    ] {
        assert_refused(&both_stored_then(&finished(&action)), expected);
    }
}

#[test]
fn an_answer_of_a_recursive_function_that_is_performed_is_refused() {
    let chosen = on_args(ONE, OPENED);
    let late = and_its_answer(&format!("(late (count args) {chosen})"));
    let joined = format!("(joined (count args) {chosen})");
    for performed in [handed_on(&late), late, handed_on(&joined), joined] {
        let all = stored_then(&plus_ten(&chosen), &performed);
        assert_refused(&all, [("3\n", 1), ("tin\n3\n", 5), ("ttin\n3\n", 5)]);
    }
}
