//! LANG-NATIVE-LETS-THAT-USE-EACH-OTHER: names that use the names before them are
//! compiled in a time that grows with the length of the text, not with the text that
//! writing each name out at each use would make.
//!
//! **Promise classes.** That the native program answers as `ken run` does is a durable
//! invariant (`spec/40-runtime/42-evaluation.md` §2), and so is that these programs
//! build. The limits on processor time and memory are none of the build's promises:
//! they only end a build that would otherwise not end.
//!
//! **MEASURED:** the exit status in both lanes, for a text of one octet and of six, and
//! that each build stays within [`SECONDS`] and [`KIBIBYTES`]; in one row, the sizes of
//! two object files against each other. **CLAIMED:** no step of the build writes out
//! names, or the fields of pairs and records, that use earlier ones; and a function is
//! not copied into its callers because its names make it look small. **GAP:** a name for
//! a function that is chosen at run time is still written at each use, in the native
//! program too.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The processor time and the address space that one build may take. With the names
/// written out, 40 of them need more than 100 million nodes.
const SECONDS: u32 = 60;
const KIBIBYTES: u32 = 4_000_000;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// A program that exits with `answer n` modulo 200, where `n` is the length of its
/// argument.
fn program(declarations: &str, answer: &str) -> String {
    format!(
        "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

{declarations}

fn answer (n : Int) : Int = {answer}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons text _ ↦ host_pure FullAccess ExitCode
      (ExitCode.Failure (int_to_uint8_raw (mod_int (answer (bytes_length text)) (200 : Int)))) }} }}
"
    )
}

/// Builds the program in `folder`.
fn build(folder: &Path, text: &str) -> Output {
    let [source, artifact, profile] =
        ["program.ken", "artifact", "profile.json"].map(|name| folder.join(name));
    std::fs::write(&source, text).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifact).unwrap();
    Command::new("sh")
        .args([
            "-c",
            r#"ulimit -c 0; ulimit -t "$0"; ulimit -v "$1"; shift; exec "$@""#,
        ])
        .args([SECONDS, KIBIBYTES].map(|limit| limit.to_string()))
        .args([KEN, "native-build"])
        .args([source, artifact, profile])
        .output()
        .unwrap()
}

/// The program builds, and answers `one` for a text of one octet and `six` for one of
/// six, as `ken run` does. Returns the size of its object file.
#[track_caller]
fn answers(declarations: &str, answer: &str, [one, six]: [i32; 2]) -> u64 {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let built = build(folder.path(), &program(declarations, answer));
    assert!(built.status.success(), "{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    for (argument, expected) in [("x", one), ("xxxxxx", six)] {
        let interpreted = Command::new(KEN)
            .arg("run")
            .arg(folder.path().join("program.ken"))
            .args(["--", argument])
            .status()
            .unwrap();
        let native = Command::new(executable.trim())
            .arg(argument)
            .status()
            .unwrap();
        assert_eq!(
            (native.code(), interpreted.code()),
            (Some(expected), Some(expected)),
            "{argument}: native, then interpreter"
        );
    }
    let object = Path::new(executable.trim()).with_file_name("ken-entrypoint.o");
    std::fs::metadata(object).unwrap().len()
}

/// `let v0 = n in let v1 = n + 1 in let v2 = .. in .. v(count - 1)`, where `link` makes
/// the value of a name from its number and the two names before it.
fn names(count: usize, link: impl Fn(usize, &str, &str) -> String) -> String {
    let mut text = "let v0 : Int = n in let v1 : Int = add_int n (1 : Int) in ".to_string();
    for i in 2..count {
        let value = link(i, &format!("v{}", i - 1), &format!("v{}", i - 2));
        text += &format!("{value} in ");
    }
    text + &format!("v{}", count - 1)
}

/// Each name is the sum of the two before it.
fn sums(count: usize) -> String {
    names(count, |i, a, b| format!("let v{i} : Int = add_int {a} {b}"))
}

#[test]
fn names_that_use_the_two_names_before_them() {
    answers("", &sums(40), [141, 116]);
}

#[test]
fn two_hundred_names_that_use_the_two_names_before_them() {
    answers("", &sums(200), [26, 51]);
}

#[test]
fn names_that_use_the_name_before_them_twice() {
    let doubled = names(40, |i, a, _| {
        format!("let v{i} : Int = mod_int (add_int {a} {a}) (999 : Int)")
    });
    answers("", &doubled, [8, 28]);
}

/// The function is measured, and so is the one that calls it: neither may write the
/// names out.
#[test]
fn a_function_with_such_names_that_another_calls_twice() {
    let long = format!("fn long (n : Int) : Int = {}", sums(40));
    answers(
        &long,
        "add_int (long n) (long (add_int n (3 : Int)))",
        [147, 97],
    );
}

#[test]
fn such_names_in_the_arms_of_a_match() {
    let (few, many) = (sums(39), sums(40));
    answers(
        "",
        &format!("match leq_int n (3 : Int) {{ True ↦ {few}; False ↦ {many} }}"),
        [155, 116],
    );
}

/// `count` values, each made from both halves of the one before, read once each. `make`
/// writes a value of type `ty`, and `first` and `second` read its halves.
fn halves(
    count: usize,
    ty: &str,
    make: impl Fn(&str, &str) -> String,
    [first, second]: [&str; 2],
) -> String {
    let mut text = format!("let o0 : {ty} = {} in ", make("n", "add_int n (1 : Int)"));
    for i in 1..count {
        let last = i - 1;
        let value = make(
            &format!("add_int (o{last}.{second}) (1 : Int)"),
            &format!("add_int (o{last}.{first}) (2 : Int)"),
        );
        text += &format!("let o{i} : {ty} = {value} in ");
    }
    let last = count - 1;
    text + &format!("add_int (o{last}.{first}) (o{last}.{second})")
}

fn pairs(count: usize) -> String {
    halves(
        count,
        "(_ : Int) × Int",
        |a, b| format!("({a}, {b})"),
        ["1", "2"],
    )
}

#[test]
fn pairs_made_from_the_pair_before_them() {
    answers("", &pairs(20), [60, 70]);
}

#[test]
fn a_hundred_pairs_made_from_the_pair_before_them() {
    answers("", &pairs(100), [100, 110]);
}

#[test]
fn records_made_from_the_record_before_them() {
    let records = halves(
        20,
        "Both",
        |a, b| format!("({{ few = {a}, wide = {b} }} : Both)"),
        ["few", "wide"],
    );
    answers("record Both { few : Int, wide : Int }", &records, [60, 70]);
}

/// A record, a `Bool` with a `match` on it, and `Bytes` stand among the numbers. Each of
/// them is read twice.
#[test]
fn names_of_other_types_among_them() {
    let mixed = names(40, |i, a, b| {
        match i % 4 {
        0 => format!(
            "let r{i} : Both = ({{ few = add_int {a} (1 : Int), wide = add_int {a} {b} }} : Both) in
  let v{i} : Int = add_int r{i}.few r{i}.wide"
        ),
        1 => format!(
            "let t{i} : Bool = leq_int {a} {b} in
  let v{i} : Int = match t{i} {{ True ↦ add_int {a} {b}; False ↦ match t{i} {{ True ↦ {b}; False ↦ {a} }} }}"
        ),
        2 => format!(
            "let y{i} : Bytes = match leq_int {a} {b} {{ True ↦ b\"ab\"; False ↦ b\"abc\" }} in
  let v{i} : Int = add_int (bytes_length y{i}) (add_int (bytes_length y{i}) {a})"
        ),
        _ => format!("let v{i} : Int = mod_int (add_int {a} {b}) (1000 : Int)"),
    }
    });
    answers("record Both { few : Int, wide : Int }", &mixed, [110, 160]);
}

/// `small` has two matches and names what they answer. It is compiled once, so twelve
/// more calls add calls, and not twelve more copies of its body.
#[test]
fn a_small_function_with_names_is_not_copied_into_each_call() {
    let small = "
fn small (n : Int) : Int =
  let a : Int = match leq_int n (3 : Int) {
    True ↦ add_int n (5 : Int); False ↦ mod_int (mul_int n (7 : Int)) (50 : Int) } in
  let b : Int = match leq_int a (9 : Int) { True ↦ add_int a a; False ↦ a } in
  mod_int (add_int b (add_int a b)) (97 : Int)";
    let calls = |count: usize| "small (".repeat(count) + "n" + &")".repeat(count);
    let twelve = answers(small, &calls(12), [30, 75]);
    let more = answers(small, &calls(24), [30, 75]);
    assert!(
        2 * more < 3 * twelve,
        "12 calls: {twelve}, 24 calls: {more}"
    );
}

/// The function has eighteen names and an argument that it chooses by. Native code takes
/// each of these choices only if it knows the argument, or keeps the choice as data.
#[test]
fn a_function_with_such_names_that_chooses_by_an_argument() {
    let named = names(18, |i, a, b| {
        format!("let v{i} : Int = mod_int (add_int {a} {b}) (1000 : Int)")
    });
    // The names stand around the choice.
    let named = named.strip_suffix("v17").unwrap();
    let function =
        "let f : Int → Int = match k { True ↦ λx. add_int x v17; False ↦ λx. x } in f v17";
    let pair = "(match k { True ↦ ((v17, v3) : (_ : Int) × Int); False ↦ ((v2, v17) : (_ : Int) × Int) }).1";
    let option = "match k { None ↦ v17; Some y ↦ add_int y v17 }";
    let twice = |[first, second]: [&str; 2]| {
        format!("add_int (big ({first}) n) (big ({second}) (add_int n (1 : Int)))")
    };
    let few = "leq_int n (3 : Int)";
    for (ty, choice, answer, expected) in [
        ("Bool", function, "big True n".to_string(), [162, 2]),
        ("Bool", function, format!("big ({few}) n"), [162, 101]),
        ("Bool", pair, twice([few, few]), [146, 28]),
        (
            "Option Int",
            option,
            twice(["None Int", "Some Int n"]),
            [147, 192],
        ),
    ] {
        let big = format!("fn big (k : {ty}) (n : Int) : Int = {named}{choice}");
        answers(&big, &answer, expected);
    }
}

/// `heavy` counts, in a loop inside a loop. Its body ends in the call of a recursive
/// function, and 81 numbers are added up with it.
const HEAVY: &str = "
fn count (left : Nat) (sum : Int) : Int = match left {
  Zero ↦ sum; Suc less ↦ count less (add_int sum (1 : Int)) }

fn outer (left : Nat) (inner : Nat) (sum : Int) : Int = match left {
  Zero ↦ sum; Suc less ↦ outer less inner (count inner sum) }

fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc less ↦ Suc (plus less b) }

fn twice (n : Nat) : Nat = plus n n

fn big (n : Nat) : Nat = twice (twice (twice (twice (twice n))))

fn sum (xs : List Int) : Int = match xs { Nil ↦ (5 : Int); Cons x r ↦ add_int x (sum r) }

fn map (f : Int → Int) (xs : List Int) : List Int =
  match xs { Nil ↦ Nil Int; Cons x r ↦ Cons Int (f x) (map f r) }

fn ones (n : Nat) : List Int = match n { Zero ↦ Nil Int; Suc m ↦ Cons Int (1 : Int) (ones m) }

const eighty : Nat = twice (twice (twice (twice (Suc (Suc (Suc (Suc (Suc Zero))))))))
";

/// The function that is handed on calls `heavy`, which is compiled once. That is not
/// taken for a host computation: `heavy` answers a number. `answer` ends in a call too, or
/// nothing would ask whether what it hands on performs one.
#[test]
fn a_function_that_calls_one_that_ends_in_a_call_is_handed_on() {
    let number = "
fn heavy (n : Int) : Int =
  let k = (match leq_int n (1000 : Int) { True ↦ twice (twice (big (Suc Zero))); False ↦ Zero })
  in outer k k n";
    let choice = "
data Handler = MkH (Int → Int)

fn heavy (n : Int) : Int = let k = big (big (Suc Zero)) in outer (big (Suc Zero)) k n

fn pick (n : Int) : Handler = match leq_int (heavy n) (3 : Int) {
  True ↦ MkH (λx. x); False ↦ MkH (λx. add_int x n) }

fn run (h : Handler) (x : Int) : Int = match h { MkH f ↦ f x }

fn make (n : Int) : Int → Int = let h : Handler = pick n in λb. run h b";
    for (heavy, handed_on, expected) in [
        (number, "(λb. add_int (heavy n) b)", [71, 76]),
        (choice, "(make n)", [167, 172]),
    ] {
        answers(
            &format!("{HEAVY}{heavy}"),
            &format!("sum (map {handed_on} (ones (Suc eighty)))"),
            expected,
        );
    }
}
