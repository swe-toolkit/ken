//! LANG-NATIVE-LIBRARY-DATA-VALUES: text, lists and types of its own cross the boundary
//! of a separately compiled library.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.3, 3.1, 3.2,
//! 4, 6 and 7.4, and `47-erasure-runtime-ir.md` section 1.
//!
//! **Promise classes.** That a program answers the same with a library, with the
//! library's source and under `ken run`, and that each changed file is refused by the
//! check that is for it, are durable invariants. The refused companion versions and the
//! names of the admitted types are normative compatibility vectors.
//!
//! **MEASURED:** exit status and standard output of the linked program, of the build from
//! source and of `ken run`; the two words of a carrier, read by a C function that stands
//! between program and library; and each refusal. **CLAIMED:** a value has one meaning in
//! two objects that were compiled apart. **GAP:** the listed programs and inputs.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::process::{Command, Output, Stdio};

use native_library::*;
use sha2::{Digest, Sha256};

/// The program of `folder` under `ken run`.
fn ken_run(folder: &Folder, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(folder.path("main.ken"))
        .arg("--")
        .args(arguments)
        .env(VARIABLE.0, VARIABLE.1)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// `both_answer`, and `ken run` answers the same.
#[track_caller]
fn all_answer(
    libraries: &[(&str, &str, &[&str])],
    program: &str,
    rows: &[(&[&str], &str)],
) -> (Folder, Vec<Library>) {
    let (separate, built) = both_answer(libraries, &[], program, rows);
    let sources = libraries.iter().map(|(module, text, _)| (*module, *text));
    let single = Folder::new(&sources.collect::<Vec<_>>());
    single.write_program(program);
    for (arguments, expected) in rows {
        let run = ken_run(&single, arguments);
        assert!(run.status.success(), "ken run, {arguments:?}: {run:?}");
        let answers = String::from_utf8(run.stdout).unwrap();
        assert_eq!(&answers, expected, "ken run, {arguments:?}");
    }
    (separate, built)
}

const ENTRIES: &str = r#"pub data Entry = MkEntry Int String
export MkEntry
pub fn entries (n : Int) : List Entry =
  Cons Entry (MkEntry (mul_int n (4000000000000000000 : Int)) "a text")
    (Cons Entry (MkEntry n "ä") (Nil Entry))
pub fn total (xs : List Entry) : Int = match xs {
  Nil ↦ (0 : Int);
  Cons entry rest ↦ match entry {
    MkEntry n text ↦ add_int (add_int n (bytes_length (bytes_encode text))) (total rest) } }
"#;

/// `total` in the program itself, so that both sides read the same nodes.
const OWN_TOTAL: &str = "
fn own (xs : List Entry) : Int = match xs {
  Nil ↦ (0 : Int);
  Cons entry rest ↦ match entry {
    MkEntry n text ↦ add_int (add_int n (bytes_length (bytes_encode text))) (own rest) } }
";

/// §7.4, a list of records with a large integer and a text each. The library makes it and
/// the program reads it, and the other way round, with nodes of both in one list. An
/// empty list is a list like any other.
///
/// The control stands between the two: it calls another build of the library and lets
/// the answer pass only if it is one word and a zero.
#[test]
fn a_list_of_records_crosses_as_one_word() {
    let program = format!(
        "import L (Entry, MkEntry, entries, total)
{OWN_TOTAL}
fn answer (n : Int) : Int = match leq_int n (0 : Int) {{
  True ↦ add_int (total (Nil Entry)) (own (Nil Entry));
  False ↦ add_int (own (entries n)) (total (Cons Entry (MkEntry n \"abc\") (entries n))) }}
"
    );
    all_answer(
        &[("L", ENTRIES, &["entries", "total"])],
        &program,
        &[(&["5", "0"], "40000000000000000034\n0\n")],
    );

    let program = format!(
        "import L (Entry, MkEntry, entries)\n{OWN_TOTAL}\nfn answer (n : Int) : Int = own (entries n)\n"
    );
    let (separate, libraries) = both_answer(
        &[("L", ENTRIES, &["entries"])],
        &[],
        &program,
        &[(&["5"], "20000000000000000013\n")],
    );
    let more = ENTRIES.replace("(MkEntry n ", "(MkEntry (add_int n (7 : Int)) ");
    let other = Library::new("L", &more, &["entries"], &[]);
    let its_name = &other.companion().exports[0].native_name;
    let control = linked_with(
        &separate,
        &libraries[0].companion().exports[0].native_name,
        &format!("uint64_t {its_name}(const void *, const uint64_t *, uint64_t *);"),
        &format!(
            "result[1] = 7;
uint64_t status = {its_name}(services, args, result);
return status != 0 || result[0] == 0 || result[1] != 0;"
        ),
        Some(other.archive_path()),
    );
    assert_eq!(run(&control, &["5"]).stdout, b"20000000000000000020\n");
}

/// A large table of the library that two exports read. It is compiled once, as a declaration
/// that is no export.
#[test]
fn a_table_that_two_exports_read_stays_in_the_library() {
    let rows = (0..20).rev().fold("Nil Row".to_string(), |rest, at| {
        format!("Cons Row (MkRow ({at} : Int) \"text {at:02}\") ({rest})")
    });
    let library = format!(
        "data Row = MkRow Int String
const table : List Row = {rows}
fn find (rows : List Row) (key : Int) : Int = match rows {{ Nil ↦ (3 : Int);
  Cons row rest ↦ match row {{ MkRow n text ↦ match eq_int n key {{
    True ↦ bytes_length (bytes_encode text); False ↦ add_int (1 : Int) (find rest key) }} }} }}
pub fn first_way (key : Int) : Int = find table key
pub fn second_way (key : Int) : Int =
  add_int (find table key) (find table (add_int key (5 : Int)))
"
    );
    all_answer(
        &[("L", &library, &["first_way", "second_way"])],
        "import L (first_way, second_way)
fn answer (n : Int) : Int = add_int (mul_int (first_way n) (100 : Int)) (second_way n)
",
        &[(&["0", "3", "17", "40"], "719\n1025\n2447\n2346\n")],
    );
}

/// §4.3: a second word that is not zero traps, where the program reads an answer and
/// where the library reads an argument.
#[test]
fn a_boundary_word_with_something_beside_it_traps() {
    let program = "import L (same)\n\nfn output (words : List Bytes) : Bytes = same b\"text\\n\"\n";
    let library = "pub fn same (b : Bytes) : Bytes = b\n";
    let (separate, libraries) =
        both_answer(&[("L", library, &["same"])], &[], program, &[(&[], "text\n")]);
    let other = "pub fn same (b : Bytes) : Bytes = bytes_concat b b\n";
    let other = Library::new("L", other, &["same"], &[]);
    let its_name = &other.companion().exports[0].native_name;
    for (argument, answer, output) in [
        (0, 0, &b"text\ntext\n"[..]),
        (1, 0, b""),
        (0, 1, b""),
    ] {
        let control = linked_with(
            &separate,
            &libraries[0].companion().exports[0].native_name,
            &format!("uint64_t {its_name}(const void *, const uint64_t *, uint64_t *);"),
            &format!(
                "uint64_t own[2] = {{args[0], {argument}}};
uint64_t status = {its_name}(services, own, result);
result[1] += {answer};
return status;"
            ),
            Some(other.archive_path()),
        );
        let run = run(&control, &[]);
        assert_eq!(run.stdout, output, "{argument} {answer}");
        assert_eq!(run.status.success(), !output.is_empty(), "{argument} {answer}");
    }
}

/// AC-2. The arguments and the environment of the program reach the library as the
/// process input holds them; what the program puts in front of them is a node.
#[test]
fn a_library_reads_the_input_of_the_program() {
    let library = "pub fn joined (words : List Bytes) : Bytes = match words {
  Nil ↦ b\".\"; Cons word rest ↦ bytes_concat word (bytes_concat b\",\" (joined rest)) }
pub fn after (words : List Bytes) : List Bytes = match words { Nil ↦ Nil Bytes; Cons _ rest ↦ rest }
fn same (a : List UInt8) (b : List UInt8) : Bool = match a {
  Nil ↦ match b { Nil ↦ True; Cons _ _ ↦ False };
  Cons x more ↦ match b {
    Nil ↦ False;
    Cons y others ↦ match eq_int (uint8_to_int x) (uint8_to_int y) {
      True ↦ same more others; False ↦ False } } }
pub fn value (name : Bytes) (variables : List (Prod Bytes Bytes)) : Option Bytes = match variables {
  Nil ↦ None Bytes;
  Cons variable rest ↦ match variable { MkProd key set ↦
    match same (bytes_to_list key) (bytes_to_list name) { True ↦ Some Bytes set; False ↦ value name rest } } }
pub fn count (input : ProcessInput) : Int = match input { MkProcessInput words _ _ ↦
  match words { Nil ↦ (0 : Int); Cons word _ ↦ bytes_length word } }
";
    let program = "import L (joined, after, value, count)

fn all (input : ProcessInput) : Bytes = match input { MkProcessInput words variables _ ↦
  bytes_concat (joined words) (bytes_concat (joined (after words))
    (bytes_concat (joined (Cons Bytes b\"own\" (after (after words))))
      (bytes_concat (match eq_int (count input) (3 : Int) { True ↦ b\"three \"; False ↦ b\"\" })
        (match value b\"KEN_LIBRARY_ROW\" variables { None ↦ b\"none\"; Some set ↦ set })))) }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (all input)))
    (λ_. host_pure FullAccess ExitCode ExitCode.Success)
";
    all_answer(
        &[("L", library, &["joined", "after", "value", "count"])],
        program,
        &[
            (&["one", "", "three"], "one,,three,.,three,.own,three,.three is set"),
            (&[], "..own,.is set"),
        ],
    );
}

const SHAPES: &str = "pub data Shape = Dot | Box Int Int | Named String Shape
export Dot
export Box
pub data Turn = Left | Ahead | Right
export Left
export Ahead
export Right
pub data Only = MkOnly
export MkOnly
data Kept = Keep Int | Lost
pub fn area (s : Shape) : Int = match s {
  Dot ↦ (0 : Int); Box w h ↦ mul_int w h; Named _ shape ↦ area shape }
pub fn named (n : Int) : Shape = Named \"x\" (Box n (2 : Int))
pub fn next (t : Turn) : Turn = match t { Left ↦ Ahead; Ahead ↦ Right; Right ↦ Left }
pub fn only (n : Int) : Only = MkOnly
pub fn is_only (o : Only) : Int = match o { MkOnly ↦ (1 : Int) }
pub fn keep (s : Shape) : Kept = Keep (area s)
pub fn kept (k : Kept) : Int = match k { Keep n ↦ n; Lost ↦ (0 : Int) }
";

const SHAPE_NAMES: [&str; 7] = ["area", "named", "next", "only", "is_only", "keep", "kept"];

/// AC-3. The program names the library's public types and constructors, in a match and to
/// build a value, and holds a value of a type that it cannot name. What it cannot name is
/// the same as from source.
#[test]
fn a_program_names_what_the_library_makes_public() {
    let program = "import L (Shape, Dot, Box, Turn, Left, Ahead, Right, MkOnly,
  area, named, next, only, is_only, keep, kept)

fn number_of (t : Turn) : Int = match t { Left ↦ (1 : Int); Ahead ↦ (2 : Int); Right ↦ (3 : Int) }
fn mine (n : Int) : Int = match only n { MkOnly ↦ is_only MkOnly }
fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a
fn answer (n : Int) : Int =
  place (place (place (place (place (number_of (next Left)) (number_of (next (next (next Right)))))
    (area (Box n (3 : Int)))) (area (named n))) (kept (keep (named n)))) (mine n)
";
    let (_, libraries) = all_answer(
        &[("L", SHAPES, &SHAPE_NAMES)],
        program,
        &[(&["2"], "236441\n")],
    );
    let companion = libraries[0].companion();
    let listed = companion.types.iter().map(|(name, _)| name.as_str());
    let listed = listed.collect::<Vec<_>>();
    let public = ["Ahead", "Box", "Dot", "Left", "MkOnly", "Only", "Right", "Shape", "Turn"];
    assert_eq!(listed, public);

    let message = |folder: Folder, program: &str, libraries: &[_]| {
        let output = folder.build(program, libraries);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let error = String::from_utf8(output.stderr).unwrap();
        error.replace(&folder.path("").display().to_string(), "")
    };
    for hidden in ["Kept", "Keep", "Named"] {
        let program = format!("import L ({hidden})\n\nfn answer (n : Int) : Int = n\n");
        let from_source = message(Folder::new(&[("L", SHAPES)]), &program, &[]);
        assert!(from_source.contains(hidden), "{from_source}");
        let linked = message(Folder::new(&[]), &program, &[libraries[0].pinned()]);
        assert_eq!(linked, from_source);
    }
}

/// §2.3 and `33 §4.3`: a module may publish one declaration under two names. The builder
/// lists both with one symbol, which only §2.2's other collections forbid, and a program
/// may use either name for the other.
#[test]
fn a_type_and_a_constructor_may_have_two_names() {
    let library = "pub data Turn = Left | Right
export Turn as Way
export Left
export Left as Port
export Right
pub fn next (t : Turn) : Turn = match t { Left ↦ Right; Right ↦ Left }
pub fn first (n : Int) : Turn = Left
";
    let program = "import L (Turn, Way, Left, Port, Right, next, first)

fn by_way (t : Way) : Int = match t { Port ↦ (1 : Int); Right ↦ (2 : Int) }
fn by_turn (t : Turn) : Int = match t { Left ↦ (3 : Int); Right ↦ (4 : Int) }
fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a
fn answer (n : Int) : Int = place (place (place
  (by_way (first n)) (by_way (next Left))) (by_turn (next Port))) (by_turn (next (next Port)))
";
    let (_, libraries) = all_answer(
        &[("L", library, &["next", "first"])],
        program,
        &[(&["0"], "1243\n")],
    );
    let companion = libraries[0].companion();
    let of = |name: &str| {
        let entry = companion.types.iter().find(|(listed, _)| listed == name);
        &entry.unwrap_or_else(|| panic!("{name} is not listed")).1
    };
    assert_eq!(of("Turn"), of("Way"));
    assert_eq!(of("Left"), of("Port"));
    assert_eq!(companion.types.len(), 5);
}

/// §2.3 and §7.4: two libraries may spell a type alike. Each type keeps its own
/// constructors, and one is no value of the other.
#[test]
fn types_of_two_libraries_stay_apart() {
    let one = "pub data T = A Int | B\nexport A\nexport B
pub fn make (n : Int) : T = match leq_int n (0 : Int) { True ↦ B; False ↦ A n }
pub fn same (t : T) : T = t
";
    let other = "pub data T = B | A Int\nexport A\nexport B
pub fn make (n : Int) : T = match leq_int n (0 : Int) { True ↦ A (7 : Int); False ↦ B }
pub fn same (t : T) : T = t
";
    let names: &[&str] = &["make", "same"];
    let libraries = [("L", one, names), ("M", other, names)];
    let program = |crossed: &str| {
        format!(
            "import L\nimport M

fn l (t : L.T) : Int = match t {{ L.A n ↦ n; L.B ↦ (0 : Int) }}
fn m (t : M.T) : Int = match t {{ M.A n ↦ n; M.B ↦ (0 : Int) }}
fn answer (n : Int) : Int = add_int
  (mul_int (100 : Int) (add_int (l (L.same (L.make n))) (m (M.same (M.A (3 : Int))))))
  (m ({crossed}))
"
        )
    };
    let rows: &[(&[&str], &str)] = &[(&["5", "0"], "800\n307\n")];
    let (_, built) = all_answer(&libraries, &program("M.same (M.make n)"), rows);
    let message = |folder: Folder, libraries: &[_]| {
        let output = folder.build(&program("M.same (L.make n)"), libraries);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    };
    let linked = message(Folder::new(&[]), &[built[0].pinned(), built[1].pinned()]);
    let from_source = message(Folder::new(&[("L", one), ("M", other)]), &[]);
    for error in [linked, from_source] {
        assert!(error.contains("TypeMismatch") || error.contains("E0004"), "{error}");
    }
}

/// §7.4: a type of the prelude is one type on both sides, in each of its forms: a `Nat`
/// that is a number and one that is a node, a `Result` of a primitive and a built one.
#[test]
fn a_type_of_the_prelude_is_one_type() {
    let library = "pub fn parse (b : Bytes) : Option Int = match eq_int (bytes_length b) (0 : Int) {
  True ↦ None Int; False ↦ Some Int (bytes_length b) }
pub fn decode (b : Bytes) : Result Utf8Error String = bytes_decode b
pub fn length (r : Result Utf8Error String) : Int = match r {
  Err _ ↦ (0 : Int); Ok s ↦ bytes_length (bytes_encode s) }
pub fn turned (r : Result Int Bytes) : Result Bytes Int = match r { Err n ↦ Ok Bytes Int n; Ok b ↦ Err Bytes Int b }
pub fn less (n : Nat) : Nat = match n { Zero ↦ Zero; Suc m ↦ m }
pub fn depth (n : Nat) : Int = match n { Zero ↦ (0 : Int); Suc m ↦ add_int (1 : Int) (depth m) }
pub fn nothing (n : Int) : Unit = MkUnit
pub fn letters (s : String) : List Char = string_to_list_char s
pub fn first (cs : List Char) : Char = match cs { Nil ↦ 'x'; Cons c _ ↦ c }
pub fn octet (n : UInt8) : UInt8 = n
";
    let program = "import L (parse, decode, length, turned, less, depth, nothing, letters, first, octet)

fn digit (n : Int) : Bytes =
  list_to_bytes (Cons UInt8 (octet (int_to_uint8_raw (add_int n (48 : Int)))) (Nil UInt8))
fn count (words : List Bytes) : Nat = match words { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn mine (n : Nat) : Int = match n { Zero ↦ (0 : Int); Suc m ↦ add_int (1 : Int) (mine m) }
fn join (parts : List Bytes) : Bytes = match parts { Nil ↦ b\" \"; Cons part rest ↦ bytes_concat part (join rest) }
fn is_h (c : Char) : Bytes = match eq_int c.1 (104 : Int) { True ↦ b\"h\"; False ↦ b\"-\" }
fn each (word : Bytes) (n : Nat) : Bytes = join (Cons Bytes
  (match parse word { None ↦ b\"none\"; Some n ↦ digit n }) (Cons Bytes
  (match decode word { Err _ ↦ b\"bad\"; Ok s ↦ bytes_encode s }) (Cons Bytes
  (digit (length (bytes_decode word))) (Cons Bytes
  (match turned (Ok Int Bytes word) { Err b ↦ b; Ok n ↦ digit n }) (Cons Bytes
  (match turned (Err Int Bytes (6 : Int)) { Err b ↦ b; Ok n ↦ digit n }) (Cons Bytes
  (digit (depth n)) (Cons Bytes (digit (mine (less n))) (Cons Bytes
  (digit (depth (less (Suc (Suc Zero))))) (Cons Bytes
  (match nothing (0 : Int) { MkUnit ↦ b\"u\" }) (Cons Bytes
  (is_h (first (letters \"hé\"))) (Nil Bytes)))))))))))
fn output (words : List Bytes) : Bytes = match words {
  Nil ↦ b\"\\n\"; Cons word rest ↦ bytes_concat (each word (count words)) (output rest) }
";
    let names = [
        "parse", "decode", "length", "turned", "less", "depth", "nothing", "letters", "first",
        "octet",
    ];
    all_answer(
        &[("L", library, &names)],
        program,
        &[(
            &["abc", "", "hé"],
            "3abc3abc6321uh none06211uh 3hé3hé6101uh \n",
        )],
    );
}

/// §4.2. The slot of a proof stays, so the field behind it is read in its place. An
/// index is not stored, and the field that gives it is. A pair with a proof is its other
/// part.
#[test]
fn both_sides_leave_out_the_same_proofs() {
    let library = "pub data Checked : Type where {
  MkChecked : (n : Int) -> (_ : Equal Int n n) -> (m : Int) -> Checked }
export MkChecked
pub data Vec (a : Type) : (n : Nat) -> Type where {
  VNil : Vec a Zero; VCons : (m : Nat) -> (_ : a) -> (_ : Vec a m) -> Vec a (Suc m) }
export VNil
export VCons
theorem same (n : Int) : Equal Int n n = Refl
pub fn difference (c : Checked) : Int = match c { MkChecked a _ b ↦ sub_int a b }
pub fn checked (n : Int) : Checked = MkChecked n (same n) (1 : Int)
pub fn total (n : Nat) (v : Vec Int n) : Int = match v {
  VNil ↦ (0 : Int); VCons m x rest ↦ add_int x (total m rest) }
pub fn one (n : Int) : Vec Int (Suc Zero) = VCons Int Zero n (VNil Int)
pub fn value (p : (n : Int) × Equal Int n n) : Int = p.1
pub fn with_proof (n : Int) : (m : Int) × Equal Int m m = (n, same n)
pub fn behind_proof (n : Int) : (_ : Equal Int n n) × Int = (same n, n)
pub fn swapped (p : (_ : Int) × Int) : (_ : Int) × Int = (p.2, p.1)
";
    let program = "import L (MkChecked, Vec, VNil, VCons,
  difference, checked, total, one, value, with_proof, behind_proof, swapped)

theorem own (n : Int) : Equal Int n n = Refl
fn mine (n : Nat) (v : Vec Int n) : Int = match v { VNil ↦ (0 : Int); VCons m x rest ↦ add_int x (mine m rest) }
fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a
fn answer (n : Int) : Int = place (place (place (place (place (place (place
  (difference (MkChecked n (own n) (2 : Int)))
  (match checked n { MkChecked a _ b ↦ add_int a b }))
  (total (Suc (Suc Zero)) (VCons Int (Suc Zero) n (one (4 : Int)))))
  (mine (Suc Zero) (one n)))
  (value (n, own n))) (with_proof n).1) (behind_proof n).2) (swapped (n, (8 : Int))).1
";
    let names = [
        "difference", "checked", "total", "one", "value", "with_proof", "behind_proof", "swapped",
    ];
    all_answer(&[("L", library, &names)], program, &[(&["5"], "36955558\n")]);
}

/// §4.1: a pair is admitted under the name that a `def` or a record gives it, and built
/// in an arm of a match, by a call and as the argument of one. A `Char` is a pair with a
/// proof and so its number.
#[test]
fn a_pair_crosses_under_any_name_and_from_any_place() {
    let library = "def Two = (_ : Int) × Int
pub record Point { x : Int, y : Int, z : Int }
pub record Line { from : Int, to : Two }
pub fn two (n : Int) : Two = match leq_int n (3 : Int) { True ↦ (n, (1 : Int)); False ↦ ((2 : Int), n) }
pub fn sum (p : Two) : Int = add_int p.1 p.2
pub fn point (n : Int) : Point = { x = n, y = (2 : Int), z = (3 : Int) }
pub fn line (n : Int) : Line = { from = n, to = (n, (4 : Int)) }
pub fn width (l : Line) : Int = sub_int l.to.2 l.from
pub fn turn (n : Nat) (p : Two) : Two = match n { Zero ↦ p; Suc m ↦ turn m (p.2, p.1) }
pub fn first (cs : List Char) : Char = match cs { Nil ↦ 'x'; Cons c _ ↦ c }
";
    let program = "import L (two, sum, line, width, turn, first)

fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a
fn answer (n : Int) : Int = place (place (place (place (place
  ((two n).1) (sum (two n))) (sum (n, (4 : Int)))) (width (line n)))
  ((turn (Suc (Suc (Suc Zero))) ((6 : Int), (7 : Int))).1))
  (sub_int (first (string_to_list_char \"hé\")).1 (100 : Int))
";
    let names = ["two", "sum", "point", "line", "width", "turn", "first"];
    all_answer(
        &[("L", library, &names)],
        program,
        &[(&["3", "5"], "347174\n278974\n")],
    );
}

/// A class is a pair for the kernel, but its values are stored under the names of its
/// fields. Behind a bare name it must not be taken for a pair: the native build answers as
/// `ken run`, or refuses.
#[test]
fn a_class_behind_a_bare_name_is_no_pair() {
    let program = "class Meas a { size : a → Int; name : a → Int }
instance Meas Int { size = λx. add_int x (1 : Int); name = λx. x }
def D = Meas Int
fn size_of (d : Meas Int) (x : Int) : Int = d.size x
fn go (n : Nat) (d : D) (x : Int) : Int = match n { Zero ↦ size_of d x; Suc m ↦ go m d (add_int x (1 : Int)) }
fn start (n : Nat) (x : Int) : Int where (d : Meas Int) = go n d x
fn answer (n : Int) : Int = start (Suc (Suc Zero)) n
";
    let folder = Folder::new(&[]);
    folder.write_program(program);
    let interpreted = ken_run(&folder, &["1"]);
    assert_eq!(interpreted.stdout, b"4\n", "{interpreted:?}");
    let built = folder.build(program, &[]);
    if built.status.success() {
        assert_eq!(folder.run(&["1"]).stdout, b"4\n");
    } else {
        let error = String::from_utf8(built.stderr).unwrap();
        assert!(error.contains("E0075"), "{error}");
    }
}

/// A loop of the program releases what each round made. A list and a text that come from
/// the library in one round are those that it gets in the next one.
#[test]
fn a_loop_passes_the_answer_of_one_round_to_the_next() {
    let library = "fn put (n : Int) (left : List Int) : List Int = match left {
  Nil ↦ Cons Int n (Nil Int); Cons x rest ↦ Cons Int x (put n rest) }
pub fn turn (xs : List Int) : List Int = match xs { Nil ↦ Nil Int; Cons x rest ↦ put (add_int x (1 : Int)) rest }
";
    let program = "import L (turn)

fn go (left : Nat) (xs : List Int) : List Int = match left { Zero ↦ xs; Suc less ↦ go less (turn xs) }
fn sum (xs : List Int) : Int = match xs { Nil ↦ (0 : Int); Cons x rest ↦ add_int x (sum rest) }
fn answer (n : Int) : Int = sum (go (twice (twice (twice (twice eighty))))
  (Cons Int n (Cons Int (9223372036854775807 : Int) (Cons Int (0 : Int) (Nil Int)))))
";
    all_answer(
        &[("L", library, &["turn"])],
        program,
        &[(&["3"], "9223372036854777090\n")],
    );
}

/// Three constructors, and what the order of them is in another build.
fn turns(order: &str) -> String {
    format!(
        "pub data Turn = {order}
export Left
export Ahead
export Right
pub fn second (n : Int) : Turn = Ahead
pub fn next (t : Turn) : Turn = match t {{ Left ↦ Ahead; Ahead ↦ Right; Right ↦ Left }}
"
    )
}

const TURN_NAMES: [&str; 2] = ["second", "next"];

const CALLS_SECOND: &str = "import L (Turn, Left, Ahead, Right, second, next)

fn number_of (t : Turn) : Int = match t { Left ↦ (1 : Int); Ahead ↦ (2 : Int); Right ↦ (3 : Int) }
fn answer (n : Int) : Int = add_int (mul_int (10 : Int) (number_of (second n))) (number_of (next (next Left)))
";

/// `CALLS_SECOND` with this library is refused with every one of `parts`.
#[track_caller]
fn second_refused(library: &Library, parts: &[&str]) {
    let folder = Folder::new(&[]);
    let output = folder.build(CALLS_SECOND, &[library.pinned()]);
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{error}");
    for part in ["E0093"].iter().chain(parts) {
        assert!(error.contains(part), "{part}: {error}");
    }
    assert!(!folder.path("out").exists());
}

/// §3.2 and §7.4, the control for constructor numbers: types that stand in front of the
/// library's own type change nothing for a program that stays the same.
#[test]
fn the_order_of_other_types_does_not_matter() {
    let plain = turns("Left | Ahead | Right");
    let behind = format!("data One = A | B | C\ndata Two = D Int | E One\n{plain}");
    for library in [plain, behind] {
        all_answer(
            &[("L", &library, &TURN_NAMES)],
            CALLS_SECOND,
            &[(&["1"], "23\n")],
        );
    }
}

/// AC-4. Two builds that differ in the order of the constructors. Only the third file is
/// one that the comparison of type strings alone can refuse: its parts have the digests
/// that the companion gives, and the request expects this companion.
#[test]
fn another_order_of_the_constructors_is_refused() {
    let build = |order| Library::new("L", &turns(order), &TURN_NAMES, &[]);
    let (old, new) = (build("Left | Ahead | Right"), build("Right | Left | Ahead"));
    let files = ["L.second.kenexport", "L.next.kenexport"];

    let mut mixed = build("Right | Left | Ahead");
    mixed.hash = old.hash.clone();
    second_refused(&mixed, &["companion mismatch"]);

    let mixed = build("Right | Left | Ahead");
    std::fs::copy(old.path(files[0]), mixed.path(files[0])).unwrap();
    second_refused(&mixed, &["saved export refused", "not the expected one"]);

    let mut mixed = build("Right | Left | Ahead");
    let mut companion = mixed.companion();
    for export in &mut companion.exports {
        let old = old.companion();
        let same = old.exports.iter().find(|same| same.symbol == export.symbol);
        export.saved_export_digest = same.unwrap().saved_export_digest.clone();
    }
    for file in files {
        std::fs::copy(old.path(file), mixed.path(file)).unwrap();
    }
    mixed.rewrite(&companion);
    second_refused(&mixed, &["shape mismatch", "another shape"]);

    for library in [&old, &new] {
        let folder = Folder::new(&[]);
        let output = folder.build(CALLS_SECOND, &[library.pinned()]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(folder.run(&["1"]).stdout, b"23\n");
    }
}

/// The payload of a declaration in the groups of a saved export.
fn payload_in<'a>(saved: &'a [u8], kind: &str, symbol: &[u8]) -> &'a [u8] {
    let mut head = Vec::new();
    put(&mut head, kind);
    head.extend(symbol);
    let mut places = saved.windows(head.len()).enumerate();
    let (at, _) = places.find(|(_, part)| *part == &head[..]).unwrap();
    let length = u64::from_be_bytes(saved[at - 8..at].try_into().unwrap()) as usize;
    &saved[at..at + length]
}

fn symbol_of(namespace: &str, components: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, "symbol");
    put(&mut out, namespace);
    out.extend((components.len() as u64).to_be_bytes());
    components.iter().for_each(|component| put(&mut out, component));
    out
}

fn components(symbol: &[u8]) -> Vec<String> {
    let mut reader = Reader(symbol);
    (reader.text(), reader.text());
    (0..reader.number()).map(|_| reader.text()).collect()
}

/// §3.1, by its text alone. The payload of the declaration is the one that the saved
/// export holds, and `Turn` reaches nothing else.
#[test]
fn a_type_string_covers_the_declaration() {
    let library = "pub data Turn = Left | Ahead | Right
pub fn next (t : Turn) : Turn = match t { Left ↦ Ahead; Ahead ↦ Right; Right ↦ Left }
pub fn with (p : (_ : Int) × Turn) : UInt8 = int_to_uint8_raw p.1
pub fn letter (s : String) (n : UInt64) : Char = 'x'
";
    let library = Library::new("L", library, &["next", "with", "letter"], &[]);
    let companion = library.companion();
    let [(name, turn)] = &companion.types[..] else {
        panic!("one type is public")
    };
    assert_eq!(name, "Turn");

    let saved = std::fs::read(library.path("L.next.kenexport")).unwrap();
    let payload = payload_in(&saved, "inductive", turn);

    let string = |ty: &dyn Fn(&mut Vec<u8>)| {
        let mut out = Vec::new();
        put(&mut out, "KenLibraryTypeShape");
        out.extend(0u64.to_be_bytes());
        ty(&mut out);
        out.extend(1u64.to_be_bytes());
        out.extend(turn);
        out.extend(Sha256::digest(payload));
        format!("data:{}", hexadecimal(&Sha256::digest(&out)))
    };
    let data = |out: &mut Vec<u8>| {
        put(out, "data");
        out.extend(turn);
        out.extend(0u64.to_be_bytes());
    };
    let of_turn = string(&data);
    let of_pair = string(&|out| {
        ["pair", "value", "prim", "Int", "value"].map(|word| put(out, word));
        data(out);
    });
    let shapes = companion.exports.iter().map(|export| &export.shape);
    let mut shapes = shapes.cloned().collect::<Vec<_>>();
    shapes.sort();
    let mut expected = [
        vec![of_turn.clone(), of_turn],
        vec![of_pair, "UInt8".to_string()],
        // A `Char` stands for its first part.
        ["String", "UInt64", "Int"].map(String::from).to_vec(),
    ];
    expected.sort();
    assert_eq!(shapes, expected);
}

/// The declarations of one family in a saved export, as pairs of a symbol and the digest
/// of its payload: the family and then its support families.
fn family_in(saved: &[u8], family: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let payload = |reader: &mut Reader| {
        let length = reader.number();
        let payload = reader.raw(length);
        let mut head = Reader(payload);
        assert_eq!(head.text(), "inductive");
        (head.symbol(), Sha256::digest(payload).to_vec())
    };
    let host = payload_in(saved, "inductive", family);
    let at = host.as_ptr() as usize - saved.as_ptr() as usize;
    let reader = &mut Reader(&saved[at - 8..]);
    let mut found = vec![payload(reader)];
    for _ in 0..reader.number() {
        (reader.number(), reader.text());
        found.push(payload(reader));
    }
    found
}

/// A declaration of the prelude, with the digest that the saved export gives.
fn prelude_in(saved: &[u8], name: &str) -> (Vec<u8>, Vec<u8>) {
    let symbol = symbol_of("decl", &["prelude", name]);
    let mut entry = symbol.clone();
    entry.extend(32u64.to_be_bytes());
    let mut places = saved.windows(entry.len()).enumerate();
    let (at, _) = places.find(|(_, part)| *part == &entry[..]).unwrap();
    let at = at + entry.len();
    (symbol, saved[at..at + 32].to_vec())
}

/// §3.1: a type string counts the generated support families of the type parameter, the
/// prelude's types and the constant that is an index, not the literal in that constant,
/// and nothing that only the body of the export reaches.
#[test]
fn a_type_string_counts_what_the_family_reaches() {
    let text = |body: &str| {
        format!(
            "const plain : String = \"plain\"
pub data Mark (a : Type) : (s : String) -> Type where {{
  Plain : (_ : a) -> Mark a plain; Other : (s : String) -> (_ : Int) -> Mark a s }}
data Apart = One | Two
fn helper (a : Apart) : Int = match a {{ One ↦ (1 : Int); Two ↦ (0 : Int) }}
pub fn f (s : String) (m : Mark Bool s) : Int = {body}
"
        )
    };
    let build = |body: &str| Library::new("L", &text(body), &["f"], &[]);
    let mut library = build("(0 : Int)");
    let built = library.companion();
    let shape = built.exports[0].shape.clone();
    assert_eq!(build("helper Two").companion().exports[0].shape, shape);

    let mark = &built.types.iter().find(|(name, _)| name == "Mark").unwrap().1;
    let saved = std::fs::read(library.path("L.f.kenexport")).unwrap();
    let mut reached = vec![prelude_in(&saved, "Int"), prelude_in(&saved, "String")];
    let own = family_in(&saved, mark);
    let support = own[1].0.clone();
    let plain = symbol_of("decl", &["source", "plain"]);
    reached.push((plain.clone(), Sha256::digest(payload_in(&saved, "transparent", &plain)).to_vec()));
    reached.extend(own);
    // The order of 46 section 1.3: by components, a prefix first.
    reached.sort_by_key(|(symbol, _)| components(symbol));
    let string = |reached: &[(Vec<u8>, Vec<u8>)]| {
        let mut out = Vec::new();
        put(&mut out, "KenLibraryTypeShape");
        out.extend(0u64.to_be_bytes());
        put(&mut out, "data");
        out.extend(mark);
        out.extend(1u64.to_be_bytes());
        ["type", "prim", "Bool"].map(|word| put(&mut out, word));
        out.extend((reached.len() as u64).to_be_bytes());
        for (symbol, digest) in reached {
            out.extend(symbol);
            out.extend(digest);
        }
        format!("data:{}", hexadecimal(&Sha256::digest(&out)))
    };
    assert_eq!(shape, ["String".to_string(), string(&reached), "Int".to_string()]);

    let mut without_support = reached.clone();
    let support = without_support.iter().position(|entry| entry.0 == support);
    without_support.remove(support.unwrap());
    let mut with_literal = reached.clone();
    let literal = symbol_of("prim", &["literal", "decl:prelude::String", "706c61696e"]);
    assert!(saved.windows(literal.len()).any(|part| part == &literal[..]));
    with_literal.push((literal, vec![0; 32]));
    for wrong in [without_support, with_literal] {
        let mut companion = built.clone();
        companion.exports[0].shape[1] = string(&wrong);
        library.rewrite(&companion);
        refused(&library, &["shape mismatch", "another shape"]);
    }
}

/// §6, step 1: a library of the profile before this one.
#[test]
fn a_library_of_the_old_profile_is_refused() {
    let mut library = Library::new("L", &turns("Left | Ahead | Right"), &TURN_NAMES, &[]);
    let built = library.companion();
    let profile = b"ken-library-static-v1";
    let at = built.head.windows(profile.len()).position(|part| part == profile);
    let last = at.unwrap() + profile.len() - 1;
    let mut old = built.clone();
    old.head[last] = b'0';
    library.rewrite(&old);
    second_refused(&library, &["invalid companion", "ken-library-static-v0"]);

    // Version 1 had no type table.
    let version = 8 + "KenNativeLibraryCompanion".len() + 7;
    let mut old = built.clone();
    old.head[version] = 1;
    old.types.clear();
    library.rewrite(&old);
    second_refused(&library, &["invalid companion", "version 1"]);

    // The hash in a companion of version 2 did not cover the constants.
    let mut old = built.clone();
    old.head[version] = 2;
    library.rewrite(&old);
    second_refused(&library, &["invalid companion", "version 2"]);

    // Version 3 had no field table.
    let mut old = built.clone();
    old.head[version] = 3;
    library.rewrite(&old);
    second_refused(&library, &["invalid companion", "version 3"]);
}

/// §6, step 4, for the type table. Every companion is expected by the request, and all
/// else in it is true.
#[test]
fn a_type_table_that_is_not_true_is_refused() {
    let text = format!("{}pub data Other = Apart\nexport Apart\n", turns("Left | Ahead | Right"));
    let mut library = Library::new("L", &text, &TURN_NAMES, &[]);
    let built = library.companion();
    let names = built.types.iter().map(|(name, _)| name.as_str());
    // `Other` is public, but no export reaches it.
    assert_eq!(names.collect::<Vec<_>>(), ["Ahead", "Left", "Right", "Turn"]);
    let turn = built.types[3].1.clone();
    assert_eq!(symbol_of("decl", &["source", "Turn"]), turn);
    for (name, symbol, reason) in [
        ("Turn", turn.clone(), "stands twice"),
        ("next", turn.clone(), "stands twice"),
        ("Zzz", symbol_of("decl", &["source", "Other"]), "no type or constructor"),
        ("Zzz", symbol_of("decl", &["source", "next"]), "no type or constructor"),
        ("Zzz", symbol_of("decl", &["prelude", "Bohl"]), "the prelude gives no program"),
    ] {
        let mut companion = built.clone();
        companion.types.push((name.to_string(), symbol));
        companion.types.sort();
        library.rewrite(&companion);
        second_refused(&library, &["unsupported export shape", "type table", reason]);
    }

    // The hash is that of the sorted table, so the order in the file is not refused as
    // such: two entries of one name are what is wrong with the second table.
    let twice = ("Turn".to_string(), symbol_of("ctor", &["source", "Turn", "Left"]));
    let mut double = built.clone();
    double.types.push(twice);
    double.types.sort();
    for (sorted, refused) in [(built.clone(), false), (double, true)] {
        library.rewrite(&sorted);
        let octets = sorted.octets();
        let mut other = sorted.clone();
        other.types.reverse();
        let mut file = other.octets();
        assert_ne!(file, octets);
        let hash = file.len() - 32;
        file[hash..].copy_from_slice(&octets[hash..]);
        std::fs::write(library.companion_path(), &file).unwrap();
        if refused {
            second_refused(&library, &["unsupported export shape", "stands twice"]);
        } else {
            let output = Folder::new(&[]).build(CALLS_SECOND, &[library.pinned()]);
            assert!(output.status.success(), "{output:?}");
        }
    }

    // Without the names the program cannot write its match.
    let mut companion = built.clone();
    companion.types.clear();
    library.rewrite(&companion);
    let output = Folder::new(&[]).build(CALLS_SECOND, &[library.pinned()]);
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success() && !error.contains("E0093"), "{error}");
}

/// §4.1 and step 4: the saved export of a function that the builder of a library refuses.
#[test]
fn a_program_refuses_a_shape_that_no_library_has() {
    let one = "pub data F = MkF Int\npub fn f (x : F) : Int = (0 : Int)\n";
    let control = Library::new("L", one, &["f"], &[]);
    let program = "import L (f)\n\nfn answer (n : Int) : Int = n\n";
    let output = Folder::new(&[]).build(program, &[control.pinned()]);
    assert!(output.status.success(), "{output:?}");
    for (text, reason) in [
        ("data F = MkF (Int → Int)\npub fn f (x : F) : Int = (0 : Int)\n", "is a function"),
        ("pub fn f (x : Float) : Int = (0 : Int)\n", "is of type Float"),
        ("pub fn f (x : ExitCode) : Int = (0 : Int)\n", "exit code"),
        (
            "const Two (a : Type) : Type = (_ : a) × a\npub fn f (x : Two Int) : Int = x.1\n",
            "a pair behind a name with arguments",
        ),
    ] {
        let mut listed = Library::new("L", one, &["f"], &[]);
        let folder = Folder::new(&[]);
        folder.write("save.ken", text);
        let saved = saved_export(&folder.path("save.ken"), "f");
        std::fs::write(listed.path("L.f.kenexport"), &saved).unwrap();
        let mut companion = listed.companion();
        companion.exports[0].saved_export_digest = Sha256::digest(&saved).to_vec();
        companion.types.clear();
        listed.rewrite(&companion);
        let output = folder.build(program, &[listed.pinned()]);
        let error = String::from_utf8(output.stderr).unwrap();
        for part in ["E0093", "unsupported export shape", reason] {
            assert!(error.contains(part), "{part}: {error}");
        }
    }
}

/// LANG-CHECKED-CORE-HASH-COVERS-TEXT-CONSTANTS, AC-1: a constant in the function, in
/// another declaration of the module and in a module that it imports.
#[test]
fn a_library_with_another_constant_has_other_native_names() {
    let own = |word: &str| {
        format!("pub fn f (n : Int) : Int = add_int n (bytes_length (bytes_encode \"{word}\"))\n")
    };
    let beside = |value: &str| format!("pub fn f (n : Int) : Int = n\nconst k : Decimal = {value}\n");
    let importing = "import H (g)\n\npub fn f (n : Int) : Int = g n\n".to_string();
    let g = |word: &str| own(word).replace("fn f", "fn g");
    let name = |text: &str, modules: &[(&str, &str)]| {
        let library = Library::new("L", text, &["f"], modules);
        library.companion().exports[0].native_name.clone()
    };
    assert_ne!(name(&own("one"), &[]), name(&own("three"), &[]));
    assert_ne!(name(&beside("1.5d"), &[]), name(&beside("2.5d"), &[]));
    assert_ne!(name(&importing, &[("H", &g("one"))]), name(&importing, &[("H", &g("three"))]));
    let remark = format!("-- a remark\n\n{}", own("one"));
    assert_eq!(name(&own("one"), &[]), name(&remark, &[]));
}

/// The same, AC-2: two libraries of one module path are each valid alone, and together
/// they are refused by name before anything is linked, in both orders.
#[test]
fn two_libraries_of_one_module_path_are_refused() {
    let library = |word: &str| {
        let text = format!(
            "pub fn f (n : Int) : Int = add_int n (bytes_length (bytes_encode \"{word}\"))\n"
        );
        Library::new("L", &text, &["f"], &[])
    };
    let (one, three) = (library("one"), library("three"));
    for (library, answer) in [(&one, "10\n"), (&three, "12\n")] {
        let folder = Folder::new(&[]);
        let output = folder.build(CALLS_F, &[library.pinned()]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(folder.run(&["7"]).stdout, answer.as_bytes());
    }
    for pins in [[one.pinned(), three.pinned()], [three.pinned(), one.pinned()]] {
        let folder = Folder::new(&[]);
        let output = folder.build(CALLS_F, &pins);
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{error}");
        for part in ["E0093", "module path `L`", "another library cannot claim it"] {
            assert!(error.contains(part), "{part}: {error}");
        }
        assert!(!folder.path("out").exists());
    }
}

/// LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK. An export hands a choice between two
/// functions on and calls it too. One of them chooses again between its arguments. Native
/// code has no code for that choice as data, so the export gets its other form, as a
/// program does.
#[test]
fn an_export_that_is_refused_in_one_form_is_tried_in_another() {
    let library = "
fn plus (a : Int) (b : Int) : Int = add_int a b
fn other (a : Int) : Int → Int = match leq_int a (1 : Int) {
  True ↦ λb. add_int b (5 : Int); False ↦ λb. mul_int b (2 : Int) }
fn full (f : Int → Int → Int) (x : Int) (n : Nat) : Int = match n {
  Zero ↦ f x (1 : Int); Suc m ↦ full f x m }
pub fn picked (i : Int) : Int =
  let g : Int → Int → Int = (match leq_int i (1 : Int) { True ↦ plus; False ↦ other }) in
  add_int (full g i (Suc Zero)) (g i (2 : Int))
";
    let program = "import L (picked)\n\nfn answer (n : Int) : Int = picked n\n";
    all_answer(
        &[("L", library, &["picked"])],
        program,
        &[(&["0", "1", "5"], "3\n5\n6\n")],
    );
}
