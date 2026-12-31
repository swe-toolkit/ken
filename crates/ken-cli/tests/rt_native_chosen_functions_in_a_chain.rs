//! LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN: a function that a body makes and uses more
//! than once is compiled once, so a chain of functions that each use the one before gives
//! a native program that grows with its text.
//!
//! **Promise classes.** That the native program answers, or faults, as `ken run` does is a
//! durable invariant (`spec/40-runtime/42-evaluation.md` §2), and so is that these programs
//! build. The sizes of two object files are compared with each other and pin no count. The
//! limits on processor time and memory are none of the build's promises: they only end a
//! build that would otherwise not end.
//!
//! **MEASURED:** the exit status in both lanes against a model of the chain in this file,
//! for arguments that switch every option off, some on, and all on; that each build stays
//! within [`SECONDS`] and [`KIBIBYTES`]; and the sizes of object files. **CLAIMED:** no
//! step of the build writes such a function out at each use. That each choice is made once
//! is held by `rt_native_function_built_once`. **GAP:** a function is still written at each
//! use if it takes a function, answers anything but a number or bytes, can fault, reads or
//! gets a recursive result, or calls back into the recursive function around it. A chosen
//! function that is handed on by its name and used nowhere else is refused, and so is one
//! that a walk calls with a recursive result. Which of two faults comes first is seen only
//! by an argument that would not end.
//!
//! LANG-NATIVE-DEFINED-FUNCTION-MOVES-ITS-ARGUMENT: the arguments of such a function are
//! computed when and as often as `ken run` computes them (`42-evaluation.md` §2 and §3.4).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The processor time and the address space that one build may take. With the functions
/// written out, 16 of them need minutes and more memory than this.
const SECONDS: u32 = 60;

/// The processor time that one run of a native program may take. Each needs a small part
/// of a second.
const RUN_SECONDS: u32 = 20;
const KIBIBYTES: u32 = 4_000_000;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// A program that exits with `answer n` modulo 200, where `n` is the length of its
/// argument.
fn program(declarations: &str, answer: &str) -> String {
    format!(
        "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn sum (xs : List Int) : Int = match xs {{ Nil ↦ (0 : Int); Cons x r ↦ add_int x (sum r) }}

fn map (f : Int → Int) (xs : List Int) : List Int =
  match xs {{ Nil ↦ Nil Int; Cons x r ↦ Cons Int (f x) (map f r) }}

const three : List Int =
  Cons Int (1 : Int) (Cons Int (2 : Int) (Cons Int (3 : Int) (Nil Int)))

fn count (left : Nat) (sum : Int) : Int =
  match left {{ Zero ↦ sum; Suc less ↦ count less (add_int sum (1 : Int)) }}

{declarations}

fn answer (n : Int) : Int =
  {answer}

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

/// How a run ends: with a status, or, for `None`, because it divides by zero.
fn end(output: &Output, fault: i32, message: &str) -> Option<i32> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.code() == Some(fault) && stderr.contains(message) {
        return None;
    }
    assert!(
        output.status.code().is_some() && stderr.is_empty(),
        "{output:?}"
    );
    output.status.code()
}

/// The program builds, and for a text of each of the `lengths` both lanes end as `model`
/// says. Returns the size of its object file.
#[track_caller]
fn answers(
    declarations: &str,
    answer: &str,
    lengths: &[i64],
    model: impl Fn(i64) -> Option<i64>,
) -> u64 {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let built = build(folder.path(), &program(declarations, answer));
    assert!(built.status.success(), "{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    for length in lengths {
        let argument = "x".repeat(*length as usize);
        let interpreted = Command::new(KEN)
            .arg("run")
            .arg(folder.path().join("program.ken"))
            .args(["--", &argument])
            .output()
            .unwrap();
        let native = Command::new("sh")
            .args(["-c", r#"ulimit -t "$0"; exec "$@""#])
            .arg(RUN_SECONDS.to_string())
            .args([executable.trim(), &argument])
            .output()
            .unwrap();
        let expected = model(*length).map(|answer| answer.rem_euclid(200) as i32);
        assert_eq!(
            [
                end(&native, 1, "ken native trap: "),
                end(&interpreted, 101, "_int has zero divisor"),
            ],
            [expected; 2],
            "a text of {length}: native, then interpreter"
        );
    }
    let object = Path::new(executable.trim()).with_file_name("ken-entrypoint.o");
    std::fs::metadata(object).unwrap().len()
}

/// A link of a chain: what the function answers if its option is on, and if it is off.
/// `F(..)` calls the function before it with an argument, `#` is the number of the link.
/// The model beside each says the same: `before` is the function before, `i` the number.
struct Link {
    on: &'static str,
    off: &'static str,
    model: fn(before: &dyn Fn(i64) -> i64, on: bool, i: i64, y: i64) -> i64,
}

/// One arm hands the function before on by its name.
const HANDED_ON: Link = Link {
    on: "add_int F(y) #",
    off: "",
    model: |before, on, i, y| if on { before(y) + i } else { before(y) },
};

/// Each arm is a function that calls the one before, with another argument.
const IN_BOTH_ARMS: Link = Link {
    on: "add_int F((add_int y (1 : Int))) #",
    off: "F(y)",
    model: |before, on, i, y| if on { before(y + 1) + i } else { before(y) },
};

const TWO_CALLS: Link = Link {
    on: "mod_int (add_int F(y) F((1 : Int))) (1000 : Int)",
    off: "mod_int (add_int F(y) #) (1000 : Int)",
    model: |before, on, i, y| (before(y) + if on { before(1) } else { i }).rem_euclid(1000),
};

impl Link {
    /// `let g0 = first in let g1 = .. in .. `, where option `i` is on if `option i` is.
    fn chain(&self, names: usize, first: &str, option: impl Fn(usize) -> String) -> String {
        let mut text = format!("let g0 : Int → Int = {first} in\n  ");
        for i in 1..=names {
            let arm = |body: &str| match body {
                "" => format!("g{}", i - 1),
                body => format!("λy. {body}")
                    .replace("F(", &format!("(g{} ", i - 1))
                    .replace('#', &format!("({i} : Int)")),
            };
            text += &format!(
                "let g{i} : Int → Int = match {} {{ True ↦ {}; False ↦ {} }} in\n  ",
                option(i),
                arm(self.on),
                arm(self.off),
            );
        }
        text
    }

    /// The last function of the chain at `y`, if the first `on` options are on.
    fn last(&self, names: i64, on: i64, first: &dyn Fn(i64) -> i64, y: i64) -> i64 {
        if names == 0 {
            return first(y);
        }
        let before = |y| self.last(names - 1, on, first, y);
        (self.model)(&before, names <= on, names, y)
    }
}

/// Option `i` is on for a text of at least `i`.
fn by_length(i: usize) -> String {
    format!("leq_int ({i} : Int) n")
}

const OVER_THREE: &str = "sum (map (λx. LAST x) three)";

/// Builds the chain with `names` functions and runs it with every option off, half of
/// them on, and all on. Returns the size of the object file.
#[track_caller]
fn chain(link: &Link, names: usize) -> u64 {
    let last = names as i64;
    let body = link.chain(names, "λy. y", by_length) + &over_three(names);
    answers("", &body, &[0, last / 2, last], |n| {
        Some((1..=3).map(|x| link.last(last, n, &|y| y, x)).sum())
    })
}

fn over_three(names: usize) -> String {
    OVER_THREE.replace("LAST", &format!("g{names}"))
}

/// Twice the names give less than two and a half times the object. Written out, each name
/// more doubles it.
#[track_caller]
fn grows_with_the_text(eight: u64, sixteen: u64) {
    assert!(
        2 * sixteen < 5 * eight,
        "8 names: {eight}, 16 names: {sixteen}"
    );
}

#[test]
fn a_chain_in_which_an_arm_hands_the_function_before_on() {
    grows_with_the_text(chain(&HANDED_ON, 8), chain(&HANDED_ON, 16));
}

#[test]
fn forty_functions_in_a_chain() {
    chain(&HANDED_ON, 40);
}

#[test]
fn a_chain_with_a_function_in_both_arms() {
    grows_with_the_text(chain(&IN_BOTH_ARMS, 8), chain(&IN_BOTH_ARMS, 16));
}

#[test]
fn a_chain_with_two_calls_in_an_arm() {
    chain(&TWO_CALLS, 8);
}

/// The same without an option: the function before is called twice.
#[test]
fn a_chain_without_a_choice() {
    let built = |names: i64| {
        let mut text = "let g0 : Int → Int = λy. add_int y n in\n  ".to_string();
        for i in 1..=names {
            let last = i - 1;
            text += &format!(
                "let g{i} : Int → Int = λy. mod_int (add_int (g{last} y) (add_int (g{last} (1 : Int)) ({i} : Int))) (1000 : Int) in\n  "
            );
        }
        // What the last function answers, for `y` from 1 to 3.
        let model = move |n: i64| {
            let first = [1, 2, 3].map(|y| y + n);
            let last = (1..=names).fold(first, |before, i| {
                before.map(|value| (value + before[0] + i).rem_euclid(1000))
            });
            Some(last.iter().sum())
        };
        answers("", &(text + &over_three(names as usize)), &[0, 5], model)
    };
    grows_with_the_text(built(8), built(16));
}

/// The whole chain stands in an arm, beside a number that native code has no form for. The
/// chain names that number, but nothing reads it, so the choice around it must not keep it.
#[test]
fn a_chain_in_an_arm_beside_a_value_that_nothing_reads() {
    let built = |names: usize| {
        let option = |i: usize| format!("leq_int ({i} : Int) (count (Suc (Suc Zero)) n)");
        let functions = IN_BOTH_ARMS.chain(names, "λy. add_int y ((n, w).1)", option);
        let choose = format!(
            "fn choose (n : Int) : Int → Int = match leq_int n (6 : Int) {{
  True ↦ (let w : Int64 = int_to_int64_raw n in
  {functions}λx. add_int x (g{names} x));
  False ↦ λx. x }}"
        );
        answers(
            &choose,
            "let f : Int → Int = choose n in sum (map (λx. f x) three)",
            &[0, 6, 7],
            |n| {
                let last = |x| IN_BOTH_ARMS.last(names as i64, n + 2, &|y| y + n, x);
                let chosen = |x| if n <= 6 { x + last(x) } else { x };
                Some((1..=3).map(chosen).sum())
            },
        )
    };
    grows_with_the_text(built(8), built(16));
}

/// `map` gets the last function by its name, which native code takes as a written `λ` only.
#[test]
fn a_function_that_is_handed_on_by_its_name() {
    let body =
        HANDED_ON.chain(8, "λy. y", by_length) + "add_int (g8 (5 : Int)) (sum (map g8 three))";
    answers("", &body, &[0, 4, 8], |n| {
        Some(
            [5, 1, 2, 3]
                .iter()
                .map(|x| HANDED_ON.last(8, n, &|y| y, *x))
                .sum(),
        )
    });
}

/// Each function of the chain can divide by zero, so it keeps its place at each use.
#[test]
fn a_chain_of_functions_that_divide_by_their_argument() {
    let first = "λy. div_int (60 : Int) (mul_int (sub_int y n) (sub_int y n))";
    let body = HANDED_ON.chain(4, first, by_length) + &over_three(4);
    answers("", &body, &[0, 2, 4, 5], |n| {
        let divide = |y: i64| 60 / ((y - n) * (y - n));
        let faults = (1..=3).contains(&n);
        (!faults).then(|| (1..=3).map(|x| HANDED_ON.last(4, n, &divide, x)).sum())
    });
}

/// Nothing reads the first call of the last function, and it faults all the same.
#[test]
fn a_call_that_nothing_reads_of_a_function_that_divides() {
    let body = HANDED_ON.chain(4, "λy. div_int (60 : Int) y", by_length)
        + "let unread : Int = g4 n in add_int (g4 (1 : Int)) (g4 (2 : Int))";
    answers("", &body, &[0, 2, 4], |n| {
        let last = |x| HANDED_ON.last(4, n, &|y| 60 / y, x);
        (n != 0).then(|| last(1) + last(2))
    });
}

/// `g` reads the recursive result in an arm that no call takes. As an argument the result
/// would be computed at each of the two calls, and thirty levels would not end.
#[test]
fn a_function_that_reads_a_recursive_result_only_in_an_arm_not_taken() {
    let declarations = "
data Rose = Node Int (List Rose)

fn deep (left : Nat) (n : Int) (t : Rose) : Rose = match left {
  Zero ↦ t; Suc less ↦ deep less n (Node n (Cons Rose t (Nil Rose))) }

fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc less ↦ Suc (plus less b) }

const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

fn total (t : Rose) : Int = match t { Node x kids ↦ match kids {
  Nil ↦ x;
  Cons k rest ↦
    let g : Int → Int = λy. match leq_int y (100 : Int) {
      True ↦ mod_int (add_int (mul_int y (3 : Int)) (add_int (mul_int x (5 : Int))
        (add_int (mul_int y (7 : Int)) (add_int (mul_int y y) (add_int (mul_int x y)
        (add_int (mul_int x y) (add_int (mul_int x x) (mul_int y x)))))))) (1000 : Int);
      False ↦ mod_int (add_int y (recursive result for k)) (1000 : Int) } in
    mod_int (add_int (g x) (g (add_int x (1 : Int)))) (1000 : Int) } }";
    fn total(levels: i64, x: i64) -> i64 {
        if levels == 0 {
            return x;
        }
        let g = |y: i64| match y <= 100 {
            true => (y * 3 + x * 5 + y * 7 + y * y + 3 * x * y + x * x) % 1000,
            false => (y + total(levels - 1, x)) % 1000,
        };
        (g(x) + g(x + 1)) % 1000
    }
    let answer = "total (deep (plus ten (plus ten ten)) n (Node n (Nil Rose)))";
    answers(declarations, answer, &[1, 6], |n| Some(total(30, n)));
}

/// The program divides beside the chain, so it is asked what can fault.
#[test]
fn a_chain_beside_a_division() {
    let body = format!(
        "let q : Int = part (60 : Int) (sub_int n (2 : Int)) in
  {}add_int q {}",
        HANDED_ON.chain(16, "λy. y", by_length),
        format!("({})", over_three(16)),
    );
    let part = "fn part (a : Int) (b : Int) : Int = div_int a b";
    answers(part, &body, &[2, 8, 16], |n| {
        let chain = (1..=3)
            .map(|x| HANDED_ON.last(16, n, &|y| y, x))
            .sum::<i64>();
        (n != 2).then(|| 60 / (n - 2) + chain)
    });
}

/// `g` answers a function that divides, after one argument of two. Nothing reads what `k`
/// computes with it, and it faults all the same.
#[test]
fn a_bound_function_that_answers_one_that_divides() {
    let declarations = "
fn pick (x : Int) : Int → Int = match leq_int x (1 : Int) {
  True ↦ (λy. div_int (60 : Int) y); False ↦ (λy. y) }

fn h (left : Nat) (n : Int) : Int = match left {
  Zero ↦ (let g : Int → Int → Int = λx. pick x in g n (sub_int n (1 : Int)));
  Suc less ↦ h less n }

fn k (left : Nat) (n : Int) : Int = match left {
  Zero ↦ (let unread : Int = h (Suc Zero) n in n); Suc less ↦ k less n }";
    answers(declarations, "k (Suc Zero) n", &[1, 4], |n| {
        (n != 1).then_some(n)
    });
}

/// A function of two numbers with more nodes than native code writes at each use.
const LARGE: &str = "(mod_int (add_int (mul_int y (3 : Int)) (add_int (mul_int n (5 : Int))
      (add_int (mul_int y (7 : Int)) (add_int (mul_int y y) (add_int (mul_int n y)
      (add_int (mul_int y n) (add_int (mul_int n n) (mul_int y n)))))))) (1009 : Int))";

fn large(y: i64, n: i64) -> i64 {
    (y * 3 + n * 5 + y * 7 + y * y + 3 * n * y + n * n) % 1009
}

/// `g` gets one argument of two, which divides by zero for an empty text. Whether and
/// where the function that this gives is called, it divides once, in its place.
#[track_caller]
fn divides_at_once(uses: &str, model: impl Fn(&dyn Fn(i64, i64) -> i64, i64) -> i64) {
    let body = format!(
        "let g : Int → Int → Int = λy. λz. match leq_int y (3 : Int) {{
    True ↦ {LARGE}; False ↦ add_int z y }} in
  {uses}"
    );
    answers("data Fn = MkFn (Int → Int)", &body, &[0, 1, 2, 7], |n| {
        let g = |y, z| if y <= 3 { large(y, n) } else { z + y };
        (n != 0).then(|| model(&g, n))
    });
}

const TWICE: &str = "add_int (g (1 : Int) n) (g (2 : Int) n)";

#[test]
fn a_given_argument_divides_where_nothing_calls_the_function() {
    divides_at_once(
        &format!("let h : Int → Int = g (div_int (60 : Int) n) in {TWICE}"),
        |g, n| g(1, n) + g(2, n),
    );
}

#[test]
fn a_given_argument_divides_where_one_arm_calls_the_function() {
    divides_at_once(
        &format!(
            "let h : Int → Int = g (div_int (60 : Int) n) in
  match leq_int n (1 : Int) {{ True ↦ {TWICE}; False ↦ h (4 : Int) }}"
        ),
        |g, n| match n <= 1 {
            true => g(1, n) + g(2, n),
            false => g(60 / n, 4),
        },
    );
}

#[test]
fn a_given_argument_divides_where_the_function_stands_in_data() {
    divides_at_once(
        "let r : Fn = MkFn (g (div_int (60 : Int) n)) in add_int (g (1 : Int) n)
  (match leq_int n (1 : Int) { True ↦ g (2 : Int) n; False ↦ match r { MkFn f ↦ f (3 : Int) } })",
        |g, n| g(1, n) + if n <= 1 { g(2, n) } else { g(60 / n, 3) },
    );
}

#[test]
fn a_given_argument_divides_where_a_walk_gets_the_function_and_no_element() {
    divides_at_once(
        &format!("add_int ({TWICE}) (sum (map (g (div_int (60 : Int) n)) (Nil Int)))"),
        |g, n| g(1, n) + g(2, n),
    );
}

/// The function stands in an arm of a chosen one, which nothing calls.
#[test]
fn a_given_argument_divides_in_an_arm_of_a_chosen_function() {
    let body = format!(
        "let g : Int → Int → Int = λy. λz. add_int z {LARGE} in
  let h : Int → Int = match leq_int n (3 : Int) {{
    True ↦ g (div_int (60 : Int) n); False ↦ g n }} in
  {TWICE}"
    );
    answers("", &body, &[0, 3, 5], |n| {
        (n != 0).then(|| 2 * n + large(1, n) + large(2, n))
    });
}

/// The function is made under a `λ`, once for each element, and nothing calls it.
#[test]
fn a_given_argument_divides_inside_a_function() {
    divides_at_once(
        &format!(
            "let k : Int → Int = λu. (let h : Int → Int = g (div_int (60 : Int) u) in u) in
  add_int ({TWICE}) (sum (map k (Cons Int n (Nil Int))))"
        ),
        |g, n| g(1, n) + g(2, n) + n,
    );
}

/// Two functions in a chain, and the second one gets the argument.
#[test]
fn a_given_argument_divides_for_a_function_that_calls_another() {
    divides_at_once(
        &format!(
            "let k : Int → Int → Int = λy. λz. add_int (g y z) (add_int (g z y) {LARGE}) in
  let h : Int → Int = k (div_int (60 : Int) n) in add_int (k (1 : Int) n) (k (2 : Int) n)"
        ),
        |g, n| {
            let k = |y, z| g(y, z) + g(z, y) + large(y, n);
            k(1, n) + k(2, n)
        },
    );
}

/// `g` gets two arguments of three. For an empty text the first one divides by zero, and
/// the second would run for longer than any limit: the first one is computed first.
#[test]
fn given_arguments_are_computed_in_their_order() {
    let declarations = "
fn long (left : Nat) (n : Int) : Int = match left {
  Zero ↦ n; Suc less ↦ long less (long less (add_int n (1 : Int))) }

fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc less ↦ Suc (plus less b) }

const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

fn levels (n : Int) : Nat = match leq_int n (0 : Int) {
  True ↦ plus ten (plus ten (plus ten (plus ten ten))); False ↦ Suc (Suc Zero) }";
    let body = format!(
        "let g : Int → Int → Int → Int = λy. λw. λz. add_int (add_int w z) {LARGE} in
  let h : Int → Int = g (div_int (60 : Int) n) (long (levels n) n) in
  add_int (g (1 : Int) n n) (add_int (h (1 : Int)) (h (2 : Int)))"
    );
    answers(declarations, &body, &[0, 3], |n| {
        // Two levels add one three times.
        let g = |y, w, z| w + z + large(y, n);
        (n != 0).then(|| g(1, n, n) + g(60 / n, n + 3, 1) + g(60 / n, n + 3, 2))
    });
}

/// Trees of thirty levels in which each level gives `g` the recursive result twice. `g`
/// reads it in an arm that no call takes, so native code never computes it.
#[track_caller]
fn never_computes_the_result(sum: &str, model: fn(g: &dyn Fn(i64) -> i64, x: i64) -> i64) {
    never_computes_it(["Int", "r"], sum, model);
}

/// The second argument of `g` is a `ty`, of which `read` takes a number.
#[track_caller]
fn never_computes_it(
    [ty, read]: [&str; 2],
    sum: &str,
    model: fn(g: &dyn Fn(i64) -> i64, x: i64) -> i64,
) {
    let declarations = format!(
        "
data Two = MkTwo Int Int

fn one (t : Two) : Int = match t {{ MkTwo a b ↦ a }}

fn twice (n : Int) : Int = add_int n n

data Rose = Node Int (List Rose)

fn deep (left : Nat) (n : Int) (t : Rose) : Rose = match left {{
  Zero ↦ t; Suc less ↦ deep less n (Node n (Cons Rose t (Nil Rose))) }}

fn plus (a : Nat) (b : Nat) : Nat = match a {{ Zero ↦ b; Suc less ↦ Suc (plus less b) }}

const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

fn total (t : Rose) : Int = match t {{ Node n kids ↦ match kids {{
  Nil ↦ n;
  Cons k rest ↦
    let g : Int → {ty} → Int = λy. λr. match leq_int y (100 : Int) {{
      True ↦ {LARGE}; False ↦ mod_int (add_int y {read}) (1000 : Int) }} in
    mod_int ({sum}) (100 : Int) }} }}"
    );
    let answer = "total (deep (plus ten (plus ten ten)) n (Node n (Nil Rose)))";
    answers(&declarations, answer, &[1, 6], |n| {
        Some(model(&|y| large(y, n), n) % 100)
    });
}

#[test]
fn a_recursive_result_is_an_argument_of_two_calls() {
    never_computes_the_result(
        "add_int (g n (recursive result for k)) (g (add_int n (1 : Int)) (recursive result for k))",
        |g, x| g(x) + g(x + 1),
    );
}

#[test]
fn a_recursive_result_stands_in_an_argument_of_two_calls() {
    never_computes_the_result(
        "add_int (g n (add_int n (recursive result for k)))
      (g (add_int n (1 : Int)) (recursive result for k))",
        |g, x| g(x) + g(x + 1),
    );
}

#[test]
fn a_recursive_result_goes_through_a_call_into_an_argument() {
    never_computes_the_result(
        "add_int (g n (twice (recursive result for k)))
      (g (add_int n (1 : Int)) (twice (recursive result for k)))",
        |g, x| g(x) + g(x + 1),
    );
}

/// Both functions become definitions, and the second one hands the result on.
#[test]
fn a_recursive_result_goes_through_a_second_function() {
    never_computes_the_result(
        &format!(
            "let h : Int → Int → Int = λy. λr. add_int (g y r)
      (add_int (g (add_int y (1 : Int)) r) {LARGE}) in
    add_int (h n (recursive result for k)) (g (add_int n (1 : Int)) (recursive result for k))"
        ),
        |g, x| 2 * g(x) + 2 * g(x + 1),
    );
}

#[test]
fn a_recursive_result_stands_in_one_arm_of_an_argument() {
    never_computes_the_result(
        "add_int
      (g n (match leq_int n (3 : Int) { True ↦ (recursive result for k); False ↦ n }))
      (g (add_int n (1 : Int))
        (match leq_int n (3 : Int) { True ↦ (recursive result for k); False ↦ n }))",
        |g, x| g(x) + g(x + 1),
    );
}

#[test]
fn a_recursive_result_stands_in_a_constructor_that_is_an_argument() {
    never_computes_it(
        ["Two", "(one r)"],
        "add_int (g n (MkTwo (recursive result for k) n))
      (g (add_int n (1 : Int)) (MkTwo (recursive result for k) n))",
        |g, x| g(x) + g(x + 1),
    );
}

/// A choice between many functions is a large function when it is kept as data, and a
/// small one when it is written out. The function that holds it is compiled once all the
/// same, so a second call adds a call.
#[test]
fn a_choice_between_many_functions_is_compiled_once() {
    const FUNCTIONS: i64 = 32;
    let end = |i: i64| format!("MkH (λx. add_int x (mul_int n ({i} : Int)))");
    let pick = (0..FUNCTIONS - 1)
        .rev()
        .fold(end(FUNCTIONS - 1), |rest, i| {
            format!(
                "match leq_int n ({i} : Int) {{ True ↦ {}; False ↦ {rest} }}",
                end(i)
            )
        });
    let declarations = format!(
        "
data Handler = MkH (Int → Int)

fn run (h : Handler) (x : Int) : Int = match h {{ MkH f ↦ f x }}

fn pick (n : Int) : Handler = {pick}

fn over (n : Int) : Int = let h : Handler = pick n in sum (map (λx. run h x) three)"
    );
    let over = |n: i64| (1..=3).map(|x| x + n * n.min(FUNCTIONS - 1)).sum::<i64>();
    let once = answers(&declarations, "over n", &[3, 40], |n| Some(over(n)));
    let twice = answers(
        &declarations,
        "add_int (over n) (over (add_int n (1 : Int)))",
        &[3, 40],
        |n| Some(over(n) + over(n + 1)),
    );
    assert!(2 * twice < 3 * once, "one call: {once}, two calls: {twice}");
}
