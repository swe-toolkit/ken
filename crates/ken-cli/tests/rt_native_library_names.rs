//! LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES: a program names the records and the other
//! types of a separately compiled library, and reads a field by its name.
//! LANG-NATIVE-LIBRARY-EXPORT-TYPE-NAMED-AS-A-FUNCTION: also if the type of the export that
//! answers the record is a name for a function type.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 3, 6
//! and 7.2, and `33-declarations.md` sections 2 and 4.
//!
//! **Promise classes.** That a program answers the same, or is refused with the same
//! words, with a library and with the library's source, and that a field table which is
//! not the library's is refused before anything is linked, are durable invariants. The
//! octets of the two tables are a normative compatibility vector, which the support
//! module writes from the text of section 2.2 alone.
//!
//! **MEASURED:** standard output of the linked program, of the build from source and of
//! `ken run`; the text of each refusal; the two tables of a companion; and the names that
//! the builder says it leaves out. **CLAIMED:** a field has one name on both sides of the
//! boundary. **GAP:** the listed programs. The names of a module inside a library that is
//! no catalog module lack the library's own name in a message.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::process::Command;

use native_library::*;

const LIBRARY: &str = "record Hidden { a : Int, b : Int }
data Shut = Sealed Int | Open
pub data Half = Left2 Int | Right2 Int
export Left2
pub record Point { x : Int, y : Int }
pub record Line { from : Point, to : Point }
pub record Meter { value : Int }
pub data Held = Hold Point
export Hold
pub def Points = List Point
pub def Pair2 = (_ : Int) × Int
pub def Second = Point
pub const Opt (a : Type) : Type = Result String a
pub def Op = Int → Int
pub def Take = Point → Int

pub fn hide (n : Int) : Hidden = { a = n, b = (2 : Int) }
pub fn seen (h : Hidden) : Int = sub_int h.a h.b
pub fn shut (n : Int) : Shut = Sealed n
pub fn half (n : Int) : Half = Left2 n
pub fn point (n : Int) : Point = { x = n, y = (2 : Int) }
pub fn differ (p : Point) : Int = sub_int p.x p.y
pub fn line (n : Int) : Line =
  { from = { x = n, y = (1 : Int) }, to = { x = (3 : Int), y = (4 : Int) } }
pub fn meter (n : Int) : Meter = { value = n }
pub fn held (n : Int) : Held = Hold (point n)
pub fn points (n : Int) : Points = Cons Point (point n) (Nil Point)
pub fn both (n : Int) : Pair2 = (n, (2 : Int))
pub fn second (n : Int) : Second = point n
pub fn opt (n : Int) : Opt Int = Ok String Int n
pub const next : Op = λn. add_int n (1 : Int)
pub const width : Take = λp. sub_int p.x p.y
";

const EXPORTS: [&str; 14] = [
    "hide", "seen", "shut", "half", "point", "differ", "line", "meter", "held", "points", "both",
    "second", "opt", "next",
];

/// The program with the library's source, under `ken run` and linked with the library.
#[track_caller]
fn all_answer(library: &str, exports: &[&str], program: &str, rows: &[(&[&str], &str)]) -> Library {
    let (_, mut built) = both_answer(&[("L", library, exports)], &[], program, rows);
    let single = Folder::new(&[("L", library)]);
    single.write_program(program);
    for (arguments, expected) in rows {
        let run = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(single.path("main.ken"))
            .arg("--")
            .args(*arguments)
            .output()
            .unwrap();
        assert!(run.status.success(), "ken run, {arguments:?}: {run:?}");
        assert_eq!(
            &String::from_utf8(run.stdout).unwrap(),
            expected,
            "{arguments:?}"
        );
    }
    built.remove(0)
}

/// What a refused build says, without the name of its folder.
#[track_caller]
fn refusal(folder: &Folder, program: &str, libraries: &[(std::path::PathBuf, String)]) -> String {
    let output = folder.build(program, libraries);
    assert_eq!(output.status.code(), Some(1), "{program}: {output:?}");
    assert!(!folder.path("out").exists());
    let error = String::from_utf8(output.stderr).unwrap();
    error.replace(&folder.path("").display().to_string(), "")
}

/// AC-1. The fields of a record, of a record in a record, in a data type and in a list,
/// and the one field of a record that crosses as this field alone. The values are made by
/// the library and by the program.
#[test]
fn a_program_reads_the_fields_of_the_librarys_records() {
    let program = "import L (Point, Line, Meter, Held, Hold,
  point, differ, line, meter, held, points)

fn first (ps : List Point) : Int = match ps { Nil ↦ (0 : Int); Cons p rest ↦ add_int p.x p.y }
fn moved (p : Point) : Point = { p | y = (1 : Int) }
fn in_held (h : Held) : Int = match h { Hold p ↦ sub_int p.y p.x }
fn place (left : Int) (a : Int) : Int = add_int (mul_int left (100 : Int)) a
fn answer (n : Int) : Int = place (place (place (place (place (place
  (sub_int (point n).x (point n).y)
  (differ { x = (9 : Int), y = n }))
  (differ (moved (line n).from)))
  (add_int (mul_int (line n).to.x (10 : Int)) (line n).to.y))
  (add_int (meter n).value ({ value = (3 : Int) } : Meter).value))
  (first (points n)))
  (add_int (in_held (held n)) (in_held (Hold { x = (1 : Int), y = (20 : Int) })))
";
    let rows: &[(&[&str], &str)] = &[(&["5", "8"], "3040434080716\n6010734111013\n")];
    all_answer(LIBRARY, &EXPORTS, program, rows);
}

/// AC-1. A pair, a list, a data type with a parameter and a function under the names that
/// the library gives them; the last two stand for the whole type of an export, which no
/// argument and no answer has.
#[test]
fn a_program_names_the_librarys_type_definitions() {
    let program = "import L (Pair2, Points, Opt, Op, Take, Point, both, points, opt, next, width)

fn of_pair (p : Pair2) : Int = sub_int p.1 p.2
fn count (ps : Points) : Int = match ps { Nil ↦ (0 : Int); Cons p rest ↦ (1 : Int) }
fn of_opt (o : Opt Int) : Int = match o { Ok k ↦ k; Err _ ↦ (0 : Int) }
fn again (f : Op) (n : Int) : Int = f (f n)
fn on_two (f : Take) (n : Int) : Int =
  add_int (f { x = n, y = (1 : Int) }) (f { x = (5 : Int), y = n })
fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a
fn answer (n : Int) : Int = place (place (place (place
  (of_pair (both n)) (count (points n))) (of_opt (opt n))) (again next n)) (on_two width n)
";
    let exports = [&EXPORTS[..], &["width"]].concat();
    let library = all_answer(
        LIBRARY,
        &exports,
        program,
        &[(&["5", "7"], "31574\n51794\n")],
    );
    let companion = library.companion();
    let types = companion.types.iter().map(|(name, _)| name.as_str());
    assert_eq!(
        types.collect::<Vec<_>>(),
        [
            "Half", "Held", "Hold", "Left2", "Line", "Meter", "Op", "Opt", "Pair2", "Point",
            "Points", "Second", "Take",
        ]
    );
    let of = |record: &str| symbol(&["source", record]);
    let fields = |names: &[&str]| {
        names
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        companion.records,
        [
            (of("Line"), fields(&["from", "to"])),
            (of("Meter"), fields(&["value"])),
            (of("Point"), fields(&["x", "y"])),
            (of("Hidden"), fields(&["a", "b"])),
        ]
    );
}

fn symbol(components: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    ["symbol", "decl"].map(|part| put(&mut out, part));
    out.extend((components.len() as u64).to_be_bytes());
    components.iter().for_each(|part| put(&mut out, part));
    out
}

/// LANG-NATIVE-LIBRARY-EXPORT-TYPE-NAMED-AS-A-FUNCTION, AC-1 and AC-3. An export whose
/// type is a name for a function type that answers a record or a pair: a name, a name for
/// a name, one with a parameter, one with two in the other order, one that stands for
/// another without its argument; and a name that is itself the answer, of a function type
/// or of a `fn`. The program's own `M` has the fields of the library's in another order.
#[test]
fn an_exports_type_is_a_name_for_a_function_type() {
    let library = "pub record M { a : Int, b : Int }
pub record Three { x : Int, y : Int, z : Int }
pub def Handler = Int → M
pub def Again = Handler
pub def Pairs = Int → ((_ : Int) × Int)
pub def Threes = Int → Three
pub const To (a : Type) : Type = Int → a
pub const Swap (b : Type) (a : Type) : Type = a → b
pub const Bare : Type → Type = To

pub fn hide (n : Int) : M = { a = n, b = (2 : Int) }
pub const direct : Handler = hide
pub const lambda : Handler = λn. hide n
pub const again : Again = λn. hide n
pub const pairs : Pairs = λn. (n, (3 : Int))
pub const threes : Threes = λn. { x = n, y = (4 : Int), z = (1 : Int) }
pub const with_one : To M = λn. hide n
pub const with_two : Swap M Int = λn. hide n
pub const bare : Bare M = λn. hide n
pub const nested : To (To M) = λa b. { a = a, b = b }
pub const turned : Int → Handler = λa b. { a = b, b = a }
pub fn named (a : Int) : Handler = λb. { a = a, b = b }
";
    let parts = [
        ("direct", "(two (direct n).a (direct n).b)"),
        ("lambda", "(two (lambda (next n)).a (lambda (next n)).b)"),
        ("again", "(two (again n).a (again n).b)"),
        ("pairs", "(two (pairs n).1 (pairs n).2)"),
        (
            "threes",
            "(two (two (threes n).x (threes n).y) (threes n).z)",
        ),
        ("with_one", "(two (with_one n).a (with_one n).b)"),
        ("with_two", "(two (with_two n).a (with_two n).b)"),
        ("bare", "(two (bare n).a (bare n).b)"),
        ("nested", "(two (nested n 7).a (nested n 7).b)"),
        ("turned", "(two (turned n 7).a (turned n 7).b)"),
        ("named", "(two (named n 8).a (named n 8).b)"),
    ];
    let exports = parts.map(|(export, _)| export);
    let answer = parts.iter().fold(
        "(two (own n).a (own n).b)".to_string(),
        |left, (_, part)| format!("(add_int (mul_int {left} (1000 : Int)) {part})"),
    );
    let program = format!(
        "import L ({})

record M {{ b : Int, a : Int }}
fn own (n : Int) : M = {{ b = (6 : Int), a = n }}
fn next (n : Int) : Int = add_int n (1 : Int)
fn two (left : Int) (right : Int) : Int = add_int (mul_int left (10 : Int)) right
fn answer (n : Int) : Int = {answer}
",
        exports.join(", ")
    );
    let rows: &[(&[&str], &str)] = &[
        (&["5"], "56052062052053541052052052057075058\n"),
        (&["1"], "16012022012013141012012012017071018\n"),
    ];
    all_answer(library, &exports, &program, rows);
}

/// AC-3. As from source, a program reads the fields of a record that it cannot name, and
/// makes one where the type is known.
#[test]
fn a_private_record_has_fields_and_no_name() {
    let program = "import L (hide, seen)

fn answer (n : Int) : Int = add_int
  (mul_int (100 : Int) (sub_int (hide n).a (hide n).b)) (seen { a = n, b = (4 : Int) })
";
    let library = all_answer(LIBRARY, &["hide", "seen"], program, &[(&["7"], "503\n")]);
    assert!(library.companion().types.is_empty());
}

/// AC-3 and AC-4: what a program may not do is refused with the words of a build from
/// source: a name that is private, a constructor that is not exported and an arm that is
/// missing for it, a field that does not exist, and a field of a record's second name.
#[test]
fn a_refusal_says_the_same_as_from_source() {
    let library = Library::new("L", LIBRARY, &EXPORTS, &[]);
    for (imports, answer, part) in [
        ("Hidden, hide", "(hide n).a", "L.Hidden"),
        ("hide", "let h : L.Hidden = hide n in h.a", "L.Hidden"),
        ("hide", "(hide n).c", "\"c\""),
        ("Meter", "({ valu = n } : Meter).value", "L.Meter.valu"),
        ("Second, second", "(second n).x", "named-field owner"),
        (
            "Half, Left2, half",
            "match half n { Left2 k ↦ k }",
            "\"L.Right2\"",
        ),
        (
            "Half, Left2, half",
            "match half n { Left2 k ↦ k; Right2 k ↦ k }",
            "\"Right2\"",
        ),
        ("shut", "match shut n { }", "\"L.Sealed\""),
    ] {
        let program = format!("import L ({imports})\n\nfn answer (n : Int) : Int = {answer}\n");
        let from_source = refusal(&Folder::new(&[("L", LIBRARY)]), &program, &[]);
        assert!(from_source.contains(part), "{from_source}");
        assert_eq!(
            refusal(&Folder::new(&[]), &program, &[library.pinned()]),
            from_source
        );
    }
}

/// AC-4. The library and the program each have the catalog module `M`, and its types are
/// not the same in both. Each keeps its own names.
#[test]
fn a_module_of_both_sides_keeps_its_names_on_each() {
    let module = "pub record Pt { x : Int, y : Int }
pub data Sig = On Int | Off Int
pub fn pt (n : Int) : Pt = { x = n, y = (2 : Int) }
pub fn sig (n : Int) : Sig = On n
";
    let text = "import M (Pt, Sig, pt, sig)
pub fn point (n : Int) : Pt = pt n
pub fn signal (n : Int) : Sig = sig n
";
    let modules = [("M", module)];
    let head = "import L (point, signal)\nimport M (pt)\n\nfn answer (n : Int) : Int = ";
    let answer = format!("{head}add_int (mul_int (point n).x (10 : Int)) (pt n).y\n");
    let libraries: [(&str, &str, &[&str]); 1] = [("L", text, &["point", "signal"])];
    let (_, built) = both_answer(&libraries, &modules, &answer, &[(&["5"], "52\n")]);
    for (answer, part) in [
        ("match signal n { }", "\"M.On\""),
        ("({ (point n) | z = n }).x", ""),
        ("(point n).z", "\"z\""),
    ] {
        let program = format!("{head}{answer}\n");
        let from_source = refusal(&Folder::new(&[modules[0], ("L", text)]), &program, &[]);
        assert!(from_source.contains(part), "{from_source}");
        let linked = refusal(&Folder::new(&modules), &program, &[built[0].pinned()]);
        assert_eq!(linked, from_source);
    }
}

/// AC-2, §6 and §7.2. Every companion is expected by the request, and all else in it is
/// true.
#[test]
fn a_field_table_that_is_not_the_librarys_is_refused() {
    let mut library = Library::new("L", LIBRARY, &["point", "meter", "both"], &[]);
    let built = library.companion();
    let mut derived = built.clone();
    derived.derive_native_names();
    for (own, export) in built.exports.iter().zip(&derived.exports) {
        assert_eq!(own.native_name, export.native_name);
    }
    let [meter, point] = &built.records[..] else {
        panic!("{:?}", built.records)
    };
    assert_eq!(
        [&meter.0, &point.0],
        [&symbol(&["source", "Meter"]), &symbol(&["source", "Point"])]
    );
    let entry = |record: &(Vec<u8>, Vec<String>), fields: &[&str]| {
        (
            record.0.clone(),
            fields
                .iter()
                .map(|field| field.to_string())
                .collect::<Vec<_>>(),
        )
    };
    let exchanged = [meter.clone(), entry(point, &["y", "x"])];
    let hidden = (symbol(&["source", "Line"]), entry(point, &["from", "to"]).1);
    let pair = (symbol(&["source", "Pair2"]), entry(point, &["one"]).1);
    let nil = (symbol(&["prelude", "RecordNil"]), Vec::new());
    let native_name = ["ABI", "a native name is not the one of its export"];
    let table = |reason| ["unsupported export shape", reason];
    for (what, records, derive, parts) in [
        (
            "two names exchanged",
            exchanged.to_vec(),
            false,
            native_name,
        ),
        (
            "another name",
            vec![entry(meter, &["length"]), point.clone()],
            false,
            native_name,
        ),
        ("an entry left out", vec![point.clone()], false, native_name),
        ("no entry", vec![], false, native_name),
        (
            "exchanged in the names too",
            exchanged.to_vec(),
            true,
            ["ABI", "ken_lib_v1_"],
        ),
        (
            "one name too many",
            vec![meter.clone(), entry(point, &["x", "y", "z"])],
            true,
            table("another number of fields"),
        ),
        (
            "a name twice",
            vec![meter.clone(), entry(point, &["x", "x"])],
            true,
            table("two fields have one name"),
        ),
        (
            "a record that is not reached",
            vec![hidden, meter.clone(), point.clone()],
            true,
            table("no export of the library reaches it"),
        ),
        (
            "a pair",
            vec![meter.clone(), pair, point.clone()],
            true,
            table("it is no record"),
        ),
        (
            "a name of the prelude",
            vec![meter.clone(), point.clone(), nil],
            true,
            table("no export of the library reaches it"),
        ),
        (
            "not ascending",
            vec![point.clone(), meter.clone()],
            true,
            ["invalid companion", "not in ascending order"],
        ),
        (
            "an entry twice",
            vec![meter.clone(), meter.clone(), point.clone()],
            true,
            ["invalid companion", "not in ascending order"],
        ),
    ] {
        let mut companion = built.clone();
        companion.records = records;
        if derive {
            companion.derive_native_names();
        }
        library.rewrite(&companion);
        let program = "import L (point)\n\nfn answer (n : Int) : Int = (point n).x\n";
        let error = refusal(&Folder::new(&[]), program, &[library.pinned()]);
        for part in ["E0093"].iter().chain(&parts) {
            assert!(error.contains(part), "{what}, {part}: {error}");
        }
    }
    library.rewrite(&built);
    let program = "import L (point)\n\nfn answer (n : Int) : Int = (point n).x\n";
    let output = Folder::new(&[]).build(program, &[library.pinned()]);
    assert!(output.status.success(), "{output:?}");
}

/// AC-5: two libraries that differ in the names or the order of fields alone have other
/// native names, also if no export meets the record or the class.
#[test]
fn a_library_with_other_field_names_has_other_native_names() {
    let name = |text: &str, export: &str| {
        let library = Library::new("L", text, &[export], &[]);
        library.companion().exports[0].native_name.clone()
    };
    let record = |[one, other]: [&str; 2]| {
        format!(
            "pub record P {{ {one} : Int, {other} : Int }}
pub data D = MkD P
pub fn p (n : Int) : P = {{ {one} = n, {other} = 0 }}
pub fn d (n : Int) : D = MkD (p n)
pub fn f (n : Int) : Int = n
"
        )
    };
    let class = |[one, other]: [&str; 2]| {
        format!(
            "class Two a {{ {one} : a; {other} : a }}
instance Two Int {{ {one} = 1; {other} = 2 }}
pub fn f (n : Int) : Int = n
"
        )
    };
    let [as_first, exchanged, renamed] = [["x", "y"], ["y", "x"], ["x", "z"]];
    for export in ["p", "d", "f"] {
        let first = name(&record(as_first), export);
        assert_ne!(first, name(&record(exchanged), export), "{export}");
    }
    let first = name(&record(as_first), "p");
    assert_ne!(first, name(&record(renamed), "p"));
    assert_ne!(name(&class(as_first), "f"), name(&class(exchanged), "f"));
}

/// §2.3: a type that holds a function with effects has its name in the program, and the
/// program that calls the function without the effect is refused as from source.
#[test]
fn a_type_with_effects_has_its_name_and_its_effects() {
    let library = "pub def Act = Int ->[Console] Int
pub data Box = MkBox (Int ->[Console] Int)
export MkBox
pub record Run { go : Int ->[Console] Int }
fn never (a : Act) (n : Int) : Int = n
fn unopened (b : Box) (n : Int) : Int = n
fn past (h : Act → Int → Int) (n : Int) : Int = n
fn by (h : Box → Int → Int) (n : Int) : Int = n
fn unrun (r : Run) (n : Int) : Int = n
fn beside (h : Run → Int → Int) (n : Int) : Int = n
pub data At : Int → Type where { MkAt : (n : Int) → Int → At n }
pub fn act (n : Int) : At (past never n) = MkAt (past never n) n
pub fn box (n : Int) : At (by unopened n) = MkAt (by unopened n) n
pub fn ran (n : Int) : At (beside unrun n) = MkAt (beside unrun n) n
";
    let built = Library::new("L", library, &["act", "box", "ran"], &[]);
    let companion = built.companion();
    let types = companion.types.iter().map(|(name, _)| name.as_str());
    assert_eq!(types.collect::<Vec<_>>(), ["Act", "At", "Box", "MkBox", "Run"]);
    let run = (symbol(&["source", "Run"]), vec!["go".to_string()]);
    assert_eq!(companion.records, [run]);
    for (imports, function) in [
        ("Act", "(k : Act) (n : Int) : Int = k n"),
        (
            "Box, MkBox",
            "(b : Box) (n : Int) : Int = match b { MkBox k ↦ k n }",
        ),
        ("Run", "(r : Run) (n : Int) : Int = r.go n"),
    ] {
        let program = format!(
            "import L ({imports})\n\nfn hidden {function}\nfn answer (n : Int) : Int = n\n"
        );
        let from_source = refusal(&Folder::new(&[("L", library)]), &program, &[]);
        assert!(from_source.contains("E0038") && from_source.contains("effect escape"));
        let linked = refusal(&Folder::new(&[]), &program, &[built.pinned()]);
        assert_eq!(linked, from_source);
    }
}

/// §2.3: the build says which public types a program cannot name, and why. A class that
/// the type of an export reaches is named like any type, and another one is reported.
#[test]
fn the_builder_names_the_types_that_it_leaves_out() {
    let text = "pub class Tagged a { tag : Int ; other : Int }
pub class Aside a { aside : a }
instance Tagged Bool { tag = 3 ; other = 4 }
pub fn step (t : Tagged Bool) : Int = add_int t.tag (1 : Int)
pub def Act = Int ->[Console] Int
fn never (a : Act) (n : Int) : Int = n
fn past (h : Act → Int → Int) (n : Int) : Int = n
pub record Apart { u : Int }
pub data Far = MkFar Int
export MkFar
pub def Step = Int → Int
pub data At : Int → Type where { MkAt : (n : Int) → Int → At n }
pub fn at (n : Int) : At (step Tagged_instance_Bool) = MkAt (step Tagged_instance_Bool) n
pub fn act (n : Int) : At (past never n) = MkAt (past never n) n
";
    let folder = Folder::new(&[]);
    folder.write("L.ken", text);
    let paths = ["L.ken", "lib"].map(|name| folder.path(name));
    let built = folder
        .ken()
        .args(["--library", "at", "act"])
        .args(paths)
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let unreached = "no export has it in its type";
    let expected = [
        ("Apart", unreached),
        ("Aside", unreached),
        ("Far", unreached),
        ("Step", unreached),
    ]
    .map(|(name, why)| format!("note: a program that imports L cannot name {name}: {why}\n"));
    // The native planner writes lines of its own there.
    let stderr = String::from_utf8(built.stderr).unwrap();
    let notes = stderr
        .split_inclusive('\n')
        .filter(|line| line.starts_with("note: "));
    assert_eq!(notes.collect::<String>(), expected.concat());
    // The library brings the instance too, since the type of `at` has it. The shorter name
    // of an export comes first.
    let files = String::from_utf8(built.stdout).unwrap();
    let files = files.lines().filter_map(|line| line.rsplit_once('/'));
    let files = files.map(|(_, file)| file).collect::<Vec<_>>();
    let exports =
        ["L.at", "L.act", "L.Tagged_instance_Bool"].map(|name| format!("{name}.kenexport"));
    let [at, act, instance] = &exports;
    assert_eq!(files, ["libL.a", "L.kenlib", at, act, instance]);
    let companion = Companion::read(&std::fs::read(folder.path("lib/L.kenlib")).unwrap());
    let types = companion.types.iter().map(|(name, _)| name.as_str());
    assert_eq!(types.collect::<Vec<_>>(), ["Act", "At", "Tagged"]);
    assert!(companion.records.is_empty(), "a class is no record");
}

/// §2.3: the type table has no introduction of a proposition, whoever declares it. For one
/// that the library passes on, the builder also says where a program finds it.
#[test]
fn the_builder_names_the_introductions_that_a_library_lacks() {
    let there = "pub prop Fits (n : Int) : Omega where { intro : Fits n }\n";
    let text = "import Some.Fits (Fits)
export Some.Fits (Fits as Suits)
pub prop Own (n : Int) : Omega where { own : Own n }
pub fn f (n : Int) (_ : Fits n) (_ : Own n) : Int = n
";
    let folder = Folder::new(&[("Some/Fits", there)]);
    let built = Library::attempt(&folder, "L", text, &["f"], &[]);
    let stderr = String::from_utf8(built.stderr).unwrap();
    assert!(built.status.success(), "{stderr}");
    let notes = stderr.lines().filter(|line| line.contains("cannot use"));
    let expected = [
        "note: a program that imports L cannot use Own.own",
        "note: a program that imports L cannot use Suits.intro; it can import Some.Fits, which \
         declares it",
    ];
    assert_eq!(notes.collect::<Vec<_>>(), expected);
}
