//! A value rebuilt from the fields of a value that is chosen between two
//! constants, after a call that opens and closes a buffer or a file. Each
//! program runs through the interpreter and as a native binary.
//!
//! SOURCE: `spec/40-runtime/45-native-backend.md` §4 (native code does what the
//! interpreter does) and `spec/40-runtime/42-evaluation.md` §2 (a `match`
//! evaluates the arm it selects).
//!
//! Durable invariant for every row. MEASURED: for each list of operands, the
//! program writes the stated text and ends with the stated code, under `ken run`
//! and natively. CLAIMED: the cell that holds the rebuilt value and the cell around
//! it are planned with owners that fit, so the program does not stop at the
//! store. THE GAP: an exit code tells apart only the answers that a row states;
//! which region a cell is in is the business of the planner's own unit rows.
//!
//! Before the package these programs built without a message and ended with
//! "ken native trap: malformed borrowed process input". The rows that say
//! "right before" show parity only.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The program of the finding. `go` answers 5 whatever is chosen.
const PLAIN: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Resource (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)

data Hold = MkHold (Option Int) Bool

fn size (list : List Bytes) : Int = match list { Nil ↦ 0; Cons _ rest ↦ add_int 1 (size rest) }

proc after_it (cap : Cap FullAccess) (x : Int) : HostIO FullAccess Int visits [FS] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Int Int)) Int
    (withBuffer FullAccess Int Int 8 (λ_. host_pure FullAccess (ResourceBodyResult Int Int) (ResourceBodyOk Int Int 5)))
    (λ_. host_pure FullAccess Int x)

proc go (cap : Cap FullAccess) (words : List Bytes) (x : Int) (one : Hold) (two : Hold) : HostIO FullAccess Int visits [FS] =
  match words { Nil ↦ host_pure FullAccess Int 5; Cons _ _ ↦
    host_bind FullAccess Hold Int
      (host_bind FullAccess Int Hold (after_it cap x) (λz.
        host_pure FullAccess Hold (match (match leq_int z 1 { True ↦ one; False ↦ two }) { MkHold p q ↦ MkHold p False })))
      (λ_. host_pure FullAccess Int 5) }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦ match input { MkProcessInput words _ _ ↦
    host_bind FullAccess Int ExitCode (go cap words (size words) (MkHold (None Int) False) (MkHold (Some Int 1) True))
      (λlast. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (mod_int last 256)))) } }
"#;

/// Changes of [`PLAIN`]: each text stands in the program exactly once.
type Change = (&'static str, &'static str);

/// The step after the rebuilt value reads it: `None` answers 6, `Some 1` 11.
const READS: Change = (
    "(λ_. host_pure FullAccess Int 5) }\n\nproc main",
    "(λh. host_pure FullAccess Int (match h { MkHold p _ ↦ match p { None ↦ 6; Some k ↦ add_int 10 k } })) }\n\nproc main",
);

/// Both constants hold a number, and the step after it adds the number to `x`.
const NUMBERS: [Change; 3] = [
    ("MkHold (Option Int) Bool", "MkHold Int Bool"),
    (
        "(MkHold (None Int) False) (MkHold (Some Int 1) True)",
        "(MkHold 20 False) (MkHold 40 True)",
    ),
    (
        "(λ_. host_pure FullAccess Int 5) }\n\nproc main",
        "(λh. host_pure FullAccess Int (match h { MkHold p _ ↦ add_int x p })) }\n\nproc main",
    ),
];

/// `go` runs once for each word and takes its last answer. One answer in three
/// chooses the first constant.
const ROUNDS: [Change; 6] = [
    NUMBERS[0],
    (NUMBERS[1].0, "(MkHold 1 False) (MkHold 4 True)"),
    NUMBERS[2],
    ("leq_int z 1", "leq_int (mod_int z 3) 0"),
    (
        "proc main",
        "fn count (list : List Bytes) : Nat = match list { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

proc rounds (left : Nat) (cap : Cap FullAccess) (words : List Bytes) (x : Int) : HostIO FullAccess Int visits [FS] =
  match left { Zero ↦ host_pure FullAccess Int x; Suc rest ↦
    host_bind FullAccess Int Int (go cap words x (MkHold 1 False) (MkHold 4 True)) (λk. rounds rest cap words k) }

proc main",
    ),
    ("(go cap words (size words) (MkHold 1 False) (MkHold 4 True))\n      (λlast", "(rounds (count words) cap words 0)\n      (λlast"),
];

/// `after_it` opens and closes the program's own file in place of a buffer.
const FILE: [Change; 4] = [
    ("ResourceBracketResult, withBuffer)", "ResourceBracketResult, withResource)"),
    ("Result ResourceError (", "Result FileError ("),
    ("withBuffer FullAccess Int Int 8 (", "withResource FullAccess Int Int cap (bytes_encode \"program.ken\") ResourceOpenMode.ResourceRead ("),
    // An open that fails would answer without the file, so it ends the program apart.
    ("(λ_. host_pure FullAccess Int x)", "(λopened. host_pure FullAccess Int (match opened { Ok _ ↦ x; Err _ ↦ 90 }))"),
];

fn changed(program: &str, changes: &[Change]) -> String {
    let mut source = program.to_string();
    for (from, to) in changes {
        assert_eq!(source.matches(from).count(), 1, "{from}\nin {source}");
        source = source.replacen(from, to, 1);
    }
    source
}

/// Builds `source`, and compares both lanes with the text and the exit code of
/// each case.
fn agrees(source: &str, cases: &[(&[&str], &str, i32)]) {
    // Inside the checkout, so the program finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), source).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([path("program.ken"), path("native")])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{source}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    for (operands, written, code) in cases {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(path("program.ken")).arg("--");
        for (lane, mut command) in [
            ("ken run", run),
            ("native", Command::new(path("native/ken-starter"))),
        ] {
            let output = command
                .args(*operands)
                .current_dir(directory.path())
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert_eq!(
                (
                    String::from_utf8_lossy(&output.stdout).as_ref(),
                    String::from_utf8_lossy(&output.stderr).as_ref(),
                    output.status.code()
                ),
                (*written, "", Some(*code)),
                "{lane}, {} operands: {source}",
                operands.len()
            );
        }
    }
}

/// Without a word, and with one and two words, which choose apart.
fn for_words(changes: &[Change], [none, one, two]: [i32; 3]) {
    agrees(
        &changed(PLAIN, changes),
        &[(&[], "", none), (&["w"], "", one), (&["w", "w"], "", two)],
    );
}

fn for_rounds(changes: &[Change]) {
    // Every third round adds 1, the others 4: 9 after three rounds, and
    // 334 + 4 * 666 = 2998 after a thousand.
    agrees(
        &changed(PLAIN, changes),
        &[(&["w"; 3], "", 9), (&["w"; 1000], "", 2998 % 256)],
    );
}

#[test]
fn a_rebuilt_value_that_no_step_reads() {
    for_words(&[], [5, 5, 5]);
}

#[test]
fn the_next_step_reads_the_rebuilt_value() {
    for_words(&[READS], [5, 6, 11]);
}

#[test]
fn the_constants_hold_numbers() {
    for_words(&NUMBERS, [5, 21, 42]);
}

#[test]
fn both_fields_are_kept() {
    for_words(
        &[
            READS,
            ("MkHold p q ↦ MkHold p False", "MkHold p q ↦ MkHold p q"),
        ],
        [5, 6, 11],
    );
}

#[test]
fn a_pure_function_rebuilds_the_value() {
    for_words(
        &[
            READS,
            (
                "(match (match leq_int z 1 { True ↦ one; False ↦ two }) { MkHold p q ↦ MkHold p False })",
                "(change (match leq_int z 1 { True ↦ one; False ↦ two }))",
            ),
            ("proc go", "fn change (h : Hold) : Hold = match h { MkHold p _ ↦ MkHold p False }\n\nproc go"),
        ],
        [5, 6, 11],
    );
}

#[test]
fn a_rebuilt_option() {
    for_words(
        &[
            ("data Hold = MkHold (Option Int) Bool", "const Hold : Type = Option Int"),
            ("{ MkHold p q ↦ MkHold p False }", "{ None ↦ None Int; Some k ↦ Some Int k }"),
            ("(MkHold (None Int) False) (MkHold (Some Int 1) True)", "(Some Int 3) (Some Int 1)"),
            (READS.0, "(λh. host_pure FullAccess Int (match h { None ↦ 6; Some k ↦ add_int 10 k })) }\n\nproc main"),
        ],
        [5, 13, 11],
    );
}

#[test]
fn the_words_choose() {
    for_words(
        &[
            READS,
            (
                "match leq_int z 1 { True ↦ one; False ↦ two }",
                "match words { Nil ↦ one; Cons _ rest ↦ match rest { Nil ↦ one; Cons _ _ ↦ two } }",
            ),
        ],
        [5, 6, 11],
    );
}

#[test]
fn an_option_around_the_whole() {
    for_words(
        &[
            READS,
            ("match words { Nil ↦ host_pure FullAccess Int 5; Cons _ _ ↦", "match first words { None ↦ host_pure FullAccess Int 5; Some _ ↦"),
            ("proc go", "fn first (list : List Bytes) : Option Int = match list { Nil ↦ None Int; Cons w _ ↦ Some Int (bytes_length w) }\n\nproc go"),
        ],
        [5, 6, 11],
    );
}

#[test]
fn a_loop_around_the_buffer() {
    for_rounds(&ROUNDS);
}

#[test]
fn a_file_in_place_of_the_buffer() {
    let [names, error, open, after] = FILE;
    for_words(&[READS, names, error, open, after], [5, 6, 11]);
}

#[test]
fn a_loop_around_the_file() {
    for_rounds(&[ROUNDS.as_slice(), FILE.as_slice()].concat());
}

#[test]
fn a_rebuilt_tree() {
    for_words(
        &[
            ("data Hold = MkHold (Option Int) Bool", "data Hold = Tip Int | Fork Hold Hold

fn weight (tree : Hold) : Int = match tree { Tip n ↦ n; Fork a b ↦ add_int (weight a) (mul_int 2 (weight b)) }"),
            ("{ MkHold p q ↦ MkHold p False }", "{ Tip n ↦ Tip n; Fork a b ↦ Fork b (Fork a (Tip 7)) }"),
            ("(MkHold (None Int) False) (MkHold (Some Int 1) True)", "(Fork (Tip 1) (Tip 2)) (Fork (Fork (Tip 3) (Tip 4)) (Tip 5))"),
            (READS.0, "(λh. host_pure FullAccess Int (weight h)) }\n\nproc main"),
        ],
        [5, 32, 55],
    );
}

#[test]
fn a_rebuilt_value_inside_a_second_one() {
    for_words(
        &[
            ("data Hold = MkHold (Option Int) Bool", "data Hold = MkHold (Option Int) Bool

data Pair2 = MkPair2 Int Hold

fn points (h : Hold) : Int =
  match h { MkHold o b ↦ add_int (match o { None ↦ 1; Some k ↦ add_int 2 k }) (match b { True ↦ 10; False ↦ 20 }) }"),
            ("(one : Hold) (two : Hold)", "(one : Pair2) (two : Pair2)"),
            ("host_bind FullAccess Hold Int\n", "host_bind FullAccess (Option Hold) Int\n"),
            ("(host_bind FullAccess Int Hold (after_it cap x)", "(host_bind FullAccess Int (Option Hold) (after_it cap x)"),
            (
                "host_pure FullAccess Hold (match (match leq_int z 1 { True ↦ one; False ↦ two }) { MkHold p q ↦ MkHold p False })",
                "host_pure FullAccess (Option Hold) (Some Hold (match (match leq_int z 1 { True ↦ one; False ↦ two }) {
          MkPair2 n h ↦ match h { MkHold o b ↦ MkHold o b } }))",
            ),
            (READS.0, "(λr. host_pure FullAccess Int (match r { None ↦ 1; Some h ↦ points h })) }\n\nproc main"),
            ("(MkHold (None Int) False) (MkHold (Some Int 1) True)", "(MkPair2 3 (MkHold (Some Int 9) True)) (MkPair2 4 (MkHold (None Int) False))"),
        ],
        [5, 21, 21],
    );
}

/// Right before: a value from the run puts both cells into the invocation.
#[test]
fn one_value_comes_from_the_run() {
    for_words(
        &[
            READS,
            (
                "(MkHold (Some Int 1) True)",
                "(MkHold (Some Int (size words)) True)",
            ),
        ],
        [5, 6, 12],
    );
}

/// Right before: the new value holds a number of its own.
#[test]
fn the_new_value_holds_a_computed_number() {
    for_words(
        &[
            READS,
            (
                "MkHold p q ↦ MkHold p False",
                "MkHold p q ↦ MkHold (Some Int (add_int z 1)) q",
            ),
        ],
        [5, 12, 13],
    );
}

/// A test of a number that the run gives stands around the whole.
#[test]
fn a_number_test_around_the_whole() {
    for_words(
        &[
            READS,
            (
                "match words { Nil ↦ host_pure FullAccess Int 5; Cons _ _ ↦",
                "match leq_int x 0 { True ↦ host_pure FullAccess Int 5; False ↦",
            ),
        ],
        [5, 6, 11],
    );
}

/// Right before: no bracket runs before the choice.
#[test]
fn no_bracket_before_the_choice() {
    for_words(
        &[
            READS,
            (
                "(host_bind FullAccess Int Hold (after_it cap x)",
                "(host_bind FullAccess Int Hold (host_pure FullAccess Int x)",
            ),
        ],
        [5, 6, 11],
    );
}

/// A list ends in one of two constant tails, after a step that answers with a
/// constant in one arm and a computed number in the other. This program was
/// once refused with N0003, and smaller ones with the same parts were not.
const TAILS: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure, host_bind, host_console)
import Capability.Console.Text (write)

fn l2i (l : List UInt8) : Int = match l { Nil ↦ 4; Cons b r ↦ bytes_length (list_to_bytes (Cons UInt8 b r)) }
fn mkl (n : Int) : List UInt8 = match eq_int (mod_int n 3) 0 { True ↦ Nil UInt8; False ↦ Cons UInt8 (int_to_uint8_raw (add_int 40 (mod_int n 50))) (match eq_int (mod_int n 3) 1 { True ↦ Nil UInt8; False ↦ Cons UInt8 (int_to_uint8_raw 47) (Nil UInt8) }) }

proc tell (o : Int) (n : Int) : HostIO FullAccess Int visits [FS, Console] = host_bind FullAccess (Result IOError Unit) Int (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (list_to_bytes (Cons UInt8 (int_to_uint8_raw o) (Nil UInt8))))) (λw. host_pure FullAccess Int n)
const k1 : (a : Int) × Int = (7, 6)
data D0 = M00 (List UInt8) | M01
fn mkD0 (n : Int) : D0 = match eq_int (mod_int n 2) 0 { True ↦ M00 (mkl (add_int n 2)); False ↦ M01 }
fn fD00h (p : D0) (n : Int) : Int → Int = match p { M00 v1 ↦ λv2. (add_int v2 (l2i v1)); M01 ↦ λv2. v2 }
fn fD00 (p : D0) (n : Int) : Int = fD00h p n 5
proc hD00 (p : D0) (n : Int) : HostIO FullAccess Int visits [FS, Console] = match p { M00 v1 ↦ tell (fD00 (mkD0 n) n) 8; M01 ↦ (host_pure FullAccess Int 1) }
data D1 = M10 Int | M11 Int
fn mkD1 (n : Int) : D1 = match eq_int (mod_int n 2) 0 { True ↦ M10 n; False ↦ M11 (add_int n 2) }
proc hD10 (p : D1) (n : Int) : HostIO FullAccess Int visits [FS, Console] = match p { M10 v5 ↦ (host_pure FullAccess Int k1.2); M11 v6 ↦ (host_pure FullAccess Int v6) }
fn oct (n : Int) : UInt8 = int_to_uint8_raw (mod_int n 251)
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput arguments _ _ ↦ match arguments { Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure 9); Cons first _ ↦
    let n : Int = bytes_length first in
    host_bind FullAccess Int ExitCode (host_bind FullAccess Int Int (hD10 (mkD1 n) 3) (λr. hD00 (mkD0 n) r)) (λr. host_pure FullAccess ExitCode (ExitCode.Failure (oct r))) } }
"#;

/// One octet of input ends with 1. Two write the length of the list plus 5, and
/// end with 8.
fn tails(changes: &[Change], written: &str) {
    agrees(
        &changed(TAILS, changes),
        &[(&["a"], "", 1), (&["ab"], written, 8)],
    );
}

#[test]
fn a_list_ends_in_one_of_two_constants() {
    tails(&[], "\u{7}");
}

/// Built before: both tails are `Nil`.
#[test]
fn a_list_ends_in_one_constant() {
    tails(
        &[("Cons UInt8 (int_to_uint8_raw 47) (Nil UInt8)", "Nil UInt8")],
        "\u{6}",
    );
}

/// Built before: the step before it answers with a computed number in both arms.
#[test]
fn a_list_ends_in_one_of_two_constants_after_a_computed_answer() {
    tails(
        &[("host_pure FullAccess Int k1.2", "host_pure FullAccess Int v5")],
        "\u{6}",
    );
}
