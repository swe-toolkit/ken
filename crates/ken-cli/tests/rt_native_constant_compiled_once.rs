//! RT-NATIVE-A-TABLE-IS-COMPILED-WHERE-IT-IS-USED: a large constant that is data is compiled
//! once, and each use of it costs about a call. Before, its whole text was compiled at each
//! place, and a second use of 40 rows added 524,288 octets to a program.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.2 and §3.3; Architect evt_7bq1pds5yj08s.
//!
//! **Promise classes.** That both lanes end alike, that a use does not add the constant again,
//! and that a constant which computes is compiled as if it were written in place are durable
//! invariants. Each status is a normative compatibility vector: what the interpreter answers.
//!
//! **MEASURED:** how both lanes end, what they print, the size of a program, and whether its
//! object is that of the program with the constant's text in place of its name. **CLAIMED:** a
//! constant is compiled once if it is large and nothing but constructors, literals and
//! primitives that cannot fault. So no run computes more than before and no fault moves. What
//! the build decides because it knows the constant stays decided. **THE GAP:** the constant
//! is built again at each use, as before, and one that holds a pair is still written in place.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const HEAD: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)

data Row = MkRow (List Int) Bytes Bool
data Config = MkConfig Int Bool (List Int)
fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ r ↦ add_int 1 (count r) }
fn nat (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (nat r) }
fn has (names : List Int) (key : Int) : Bool = match names {
  Nil ↦ False; Cons n r ↦ if eq_int n key then True else has r key }
fn find (rows : List Row) (key : Int) : Int = match rows { Nil ↦ 3;
  Cons row rest ↦ match row { MkRow ns s _ ↦
    if has ns key then bytes_length s else add_int 1 (find rest key) } }
fn sum (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (sum r) }
fn limit (c : Config) : Int = match c { MkConfig l _ _ ↦ l }
fn numbers (c : Config) : List Int = match c { MkConfig _ _ xs ↦ xs }
fn times (n : Nat) (f : Int → Int) (x : Int) : Int = match n { Zero ↦ x; Suc m ↦ times m f (f x) }
fn turns (n : Nat) (k : Int) : Int = match n { Zero ↦ k; Suc m ↦ turns m (add_int k 7) }
proc say (b : Bytes) : HostIO FullAccess Unit visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b))
    (λ_. host_pure FullAccess Unit MkUnit)
"#;

/// A table of so many rows. The first key in row 7 is `seventh`.
fn table(rows: usize, seventh: &str) -> String {
    (0..rows).rev().fold("Nil Row".to_string(), |rest, at| {
        let key = match at {
            7 => seventh.to_string(),
            _ => (at + 1).to_string(),
        };
        let second = at + 100;
        format!(
            "Cons Row (MkRow (Cons Int {key} (Cons Int {second} (Nil Int))) b\"text {at:02}\" False)
  ({rest})"
        )
    })
}

/// A number, a choice and a list of 50 numbers.
fn config() -> String {
    let numbers = (0..50).rev();
    let list = numbers.fold("Nil Int".to_string(), |rest, n| {
        format!("Cons Int {n} ({rest})")
    });
    format!("MkConfig 3 True ({list})")
}

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

/// What a run prints and ends with. `None` is a division by zero.
type End = (&'static str, Option<i32>);

impl Program {
    /// The program that ends with 20 more than `answer`, where `a` is the list of its
    /// arguments, after it has done `first`, if that is an action.
    #[track_caller]
    fn new(definitions: &str, first: &str, answer: &str) -> Self {
        Self::attempt(definitions, first, answer)
            .unwrap_or_else(|error| panic!("{error}{definitions}"))
    }

    /// The same, or why it is refused.
    fn attempt(definitions: &str, first: &str, answer: &str) -> Result<Self, String> {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        let end = format!(
            "host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw
    (add_int 20 (mod_int ({answer}) 200))))"
        );
        let run = match first {
            "" => end,
            first => format!("host_bind FullAccess Unit ExitCode ({first}) (λ_. {end})"),
        };
        let text = format!(
            "{HEAD}{definitions}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput a _ _ ↦ {run} }}
"
        );
        std::fs::write(&source, &text).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        Ok(Self { directory, source })
    }

    fn native(&self) -> PathBuf {
        self.directory.path().join("artifact/ken-starter")
    }

    fn size(&self) -> u64 {
        std::fs::metadata(self.native()).unwrap().len()
    }

    fn object(&self) -> Vec<u8> {
        std::fs::read(self.directory.path().join("artifact/ken-entrypoint.o")).unwrap()
    }

    /// Both lanes end like this for 0, 1, 2 and so on arguments.
    #[track_caller]
    fn ends(&self, name: &str, ends: &[End]) {
        for (words, (printed, status)) in ends.iter().enumerate() {
            let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
            interpreted.arg("run").arg(&self.source).arg("--");
            for (lane, mut command, fault) in [
                ("ken run", interpreted, "div_int has zero divisor"),
                (
                    "native",
                    Command::new(self.native()),
                    "ken native trap: division by zero",
                ),
            ] {
                let command = command.args(vec!["x"; words]).stdin(Stdio::null());
                let Output {
                    status: ended,
                    stdout,
                    stderr,
                } = command.output().unwrap();
                let error = String::from_utf8_lossy(&stderr);
                let end = match error.contains(fault) {
                    true => None,
                    false => ended.code().or(Some(-1)),
                };
                assert_eq!(end, *status, "{name}, {lane}, {words} arguments: {error}");
                let stdout = String::from_utf8_lossy(&stdout);
                assert_eq!(&stdout, printed, "{name}, {lane}, {words} arguments");
            }
        }
    }
}

/// The program where `NAME` in the other parts is a constant of this type and text, and the
/// program where that text stands in each place.
#[track_caller]
fn named_and_in_place(
    (ty, text): (&str, &str),
    definitions: &str,
    first: &str,
    answer: &str,
) -> [Program; 2] {
    let constant = format!("const named : {ty} =\n  {text}\n");
    let in_place = format!("(({text}) : {ty})");
    [(constant.as_str(), "named"), ("", &in_place)].map(|(constant, name)| {
        let [definitions, first, answer] =
            [definitions, first, answer].map(|part| part.replace("NAME", name));
        Program::new(&format!("{constant}{definitions}"), first.as_str(), &answer)
    })
}

/// Functions that each search the table once.
#[test]
fn each_further_use_of_a_table_costs_about_a_call() {
    let rows = table(40, "8");
    let uses = |count: usize| {
        let finds = |name: &str| {
            (0..count).fold("0".to_string(), |sum, at| {
                format!("add_int (find{at} {name} (add_int {at} (count a))) ({sum})")
            })
        };
        let functions: String = (0..count)
            .map(|at| {
                format!(
                    "fn find{at} (rows : List Row) (key : Int) : Int = match rows {{ Nil ↦ {at};
  Cons row rest ↦ match row {{ MkRow ns s _ ↦
    if has ns key then bytes_length s else add_int 1 (find{at} rest key) }} }}\n"
                )
            })
            .collect();
        let constant = format!("const table : List Row =\n  {rows}\n");
        let one_in_place = (count == 1).then(|| {
            let in_place = finds(&format!("(({rows}) : List Row)"));
            Program::new(&functions, "", &in_place).size()
        });
        let program = Program::new(&format!("{constant}{functions}"), "", &finds("table"));
        (program, one_in_place)
    };
    let [(one, in_place), (two, _), (three, _)] = [1, 2, 3].map(uses);
    one.ends("one use", &[("", Some(60)), ("", Some(27)), ("", Some(28))]);
    two.ends(
        "two uses",
        &[("", Some(67)), ("", Some(35)), ("", Some(37))],
    );
    three.ends(
        "three uses",
        &[("", Some(75)), ("", Some(44)), ("", Some(47))],
    );
    let [one, two, three] = [one, two, three].map(|program| program.size());
    assert!(one <= in_place.unwrap(), "{one}, in place {in_place:?}");
    assert!(two <= one + 50_000, "{one}, {two}");
    assert!(three <= two + 50_000, "{two}, {three}");
}

/// A match on the constant, and a primitive that is given a part of it: each chooses between
/// two ways, and the program has only one of them. So it is no larger than with the text in
/// place.
#[test]
fn what_the_build_decides_by_a_constant_stays_decided() {
    let first = "fn first (rows : List Row) : Int = match rows { Nil ↦ find rows 1;
  Cons row _ ↦ match row { MkRow ns s _ ↦ match ns { Nil ↦ 2; Cons n _ ↦ add_int n (bytes_length s) } } }\n";
    let pick = "fn pick (k : Int) : Int = if eq_int (limit NAME) 3 then add_int 4 k
  else find (Cons Row (MkRow (numbers NAME) b\"x\" True) (Nil Row)) k\n";
    let rows = table(20, "8");
    for (name, constant, definitions, answer, ends) in [
        (
            "a match",
            ("List Row", rows.as_str()),
            first,
            "add_int (first NAME) (count a)",
            [("", Some(28)), ("", Some(29))],
        ),
        (
            "a primitive",
            ("Config", config().as_str()),
            pick,
            "add_int (pick (count a)) (sum (numbers NAME))",
            [("", Some(49)), ("", Some(50))],
        ),
    ] {
        let [named, in_place] = named_and_in_place(constant, definitions, "", answer);
        named.ends(name, &ends);
        assert!(
            named.object() == in_place.object(),
            "{name}: another object"
        );
    }
}

/// The seventh row calls a function, or divides by zero. Such a constant is no finished value,
/// so it is written in place. The fault shows where the table is used and no run sees another
/// order.
#[test]
fn a_constant_that_computes_is_written_in_place() {
    let calls = table(12, "(turns (Suc (Suc Zero)) 0)");
    let faults = table(12, "(div_int 1 0)");
    let four = "fn four (rows : List Row) (k : Int) : Int = add_int (find rows k) (add_int
  (find rows (add_int k 1)) (add_int (find rows (add_int k 2)) (find rows (add_int k 3))))\n";
    let ignore = "fn ignore (_ : List Row) (x : Int) : Int = x\n";
    let first = "say b\"first\"";
    for (name, rows, definitions, first, answer, ends) in [
        (
            "a call",
            &calls,
            four,
            "",
            "four NAME (count a)",
            [("", Some(59)), ("", Some(54))],
        ),
        (
            "a fault after an action",
            &faults,
            "",
            first,
            "find NAME (count a)",
            [("first", None), ("first", None)],
        ),
        (
            "a fault in an argument that is not read",
            &faults,
            ignore,
            first,
            "ignore NAME (count a)",
            [("first", None), ("first", None)],
        ),
        (
            "a fault that one run does not reach",
            &faults,
            "",
            "",
            "if leq_int (count a) 0 then 5 else add_int (find NAME 1) (find NAME 2)",
            [("", Some(25)), ("", None)],
        ),
    ] {
        let constant = ("List Row", rows.as_str());
        let [named, in_place] = named_and_in_place(constant, definitions, first, answer);
        named.ends(name, &ends);
        assert!(
            named.object() == in_place.object(),
            "{name}: another object"
        );
    }
}

/// The texts of nine rows.
const TEXTS: &str = "text 00text 01text 02text 03text 04text 05text 06text 07text 08";

/// A table that a run chooses, one that decides which function is applied, one that a type
/// depends on, one that a fold makes a function of, and one whose rows a program acts on.
#[test]
fn a_constant_answers_the_same_wherever_it_is_handed() {
    let long = table(12, "8");
    let tables = format!(
        "const long : List Row = {long}\nconst short : List Row = {}\nconst config : Config = {}\n",
        table(9, "8"),
        config()
    );
    for (name, definitions, first, answer, ends) in [
        (
            "chosen",
            "fn pick (b : Bool) : List Row = match b { True ↦ long; False ↦ short }
fn adds (rows : List Row) : Int → Int = match rows { Nil ↦ (λx. x);
  Cons r _ ↦ match r { MkRow _ s _ ↦ (λx. add_int x (bytes_length s)) } }\n",
            "",
            "add_int (times (nat a) (adds (pick (leq_int (count a) 1))) 1)
  (add_int (find long 2) (find short 20))",
            [("", Some(41)), ("", Some(48)), ("", Some(55))],
        ),
        (
            "a function chosen by it",
            "fn apply (c : Config) (n : Int) : Int = match c { MkConfig l b xs ↦
  let f : Int → Int = (match b { True ↦ (λx. add_int x l); False ↦ (λx. mul_int x l) }) in
    add_int (f n) (add_int (f (f n)) (sum xs)) }\n",
            "",
            "add_int (apply config (count a)) (apply config 4)",
            [("", Some(96)), ("", Some(98)), ("", Some(100))],
        ),
        (
            "a type that depends on it",
            "fn Cell (c : Config) : Type = match c { MkConfig _ b _ ↦ match b { True ↦ Int; False ↦ Bytes } }
fn cell (k : Int) : Cell config = add_int k 1
fn taken (x : Cell config) : Int = x\n",
            "",
            "add_int (taken (cell (count a))) (sum (numbers config))",
            [("", Some(46)), ("", Some(47)), ("", Some(48))],
        ),
        (
            "a function made of it",
            "fn chain (xs : List Int) : Int → Int = match xs { Nil ↦ (λx. x);
  Cons y r ↦ (λx. chain r (mod_int (add_int (mul_int x 3) y) 1000)) }\n",
            "",
            "add_int (times (nat a) (chain (numbers config)) 2) (sum (numbers config))",
            [("", Some(47)), ("", Some(80)), ("", Some(97))],
        ),
        (
            "an action for each row",
            "proc all (rows : List Row) : HostIO FullAccess Unit visits [Console] = match rows {
  Nil ↦ host_pure FullAccess Unit MkUnit; Cons r rest ↦ match r { MkRow _ s _ ↦
    host_bind FullAccess Unit Unit (say s) (λ_. all rest) } }\n",
            "all short",
            "find short (count a)",
            [
                (TEXTS, Some(32)),
                (TEXTS, Some(27)),
                (TEXTS, Some(28)),
            ],
        ),
    ] {
        Program::new(&format!("{tables}{definitions}"), first, answer).ends(name, &ends);
    }
}

/// Transition sentinel (Architect evt_1jqe1cg22z82f, runtime-qa evt_1rrw018yy95zh). A table
/// with a number that overflows its width builds if the build sees that nobody reads that
/// number, and is refused otherwise: native code has no arithmetic of a fixed width. So no
/// constant that is compiled once can hold such an overflow. This row turns red when native
/// code learns `add_int8`. Then `Reach::of_primitives` has to be asked again which of its
/// primitives end a run.
#[test]
fn a_table_with_an_overflow_builds_only_if_nobody_reads_that() {
    let overflow = "(int8_to_int (add_int8 (100 : Int8) (100 : Int8)))";
    let list = (1..=40)
        .rev()
        .fold(format!("Cons Int {overflow} (Nil Int)"), |rest, n| {
            format!("Cons Int {n} ({rest})")
        });
    let definitions = format!(
        "const big : List Int = {list}
fn first (l : List Int) : Int = match l {{ Nil ↦ 0; Cons a _ ↦ a }}
fn second (l : List Int) : Int = match l {{ Nil ↦ 0; Cons _ r ↦ first r }}\n"
    );
    let answer = "if leq_int (count a) 0 then first big else add_int (first big) (second big)";
    let ends = [("", Some(21)), ("", Some(23))];
    Program::new(&definitions, "", answer).ends("not read", &ends);

    let refused = Program::attempt(&definitions, "", "sum big").err();
    let refused = refused.expect("a number that overflows is read");
    // That primitive, and none that its numbers or its answer go through.
    let reason = "primitive add_int8 is not in the supported native set";
    assert!(refused.contains(reason), "{refused}");
}
