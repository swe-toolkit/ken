//! LANG-NATIVE-LIBRARY-REQUIRES-AND-TYPES-ALONE: a compiled library exports functions
//! with a `requires` clause, and types without a function that mentions them.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 4.1, 6,
//! 7.2 and 7.3, and `spec/20-verification/22-obligations.md` section 2.3.
//!
//! **Promise classes.** That a program has the same open obligations and the same answer
//! with a library and with the library's source, and that a companion which misstates a
//! premise or a type never lets a call pass without its proof, are durable invariants. The
//! octets of an entry are a normative compatibility vector, which the support module
//! writes from the text of section 2.2 alone.
//!
//! **MEASURED:** the open obligations that both builds print, without the kernel's numbers
//! in them; the output of both programs; the text of each refusal; the tables of a
//! companion. **CLAIMED:** a library hides no premise and no type. **GAP:** the listed
//! programs. A companion that leaves a premise out is admitted; its program must give the
//! proof itself.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;

const PREMISES: &str = "pub const zero : Int = 0
pub fn small (n : Int) (x : Int) : Int
  requires Equal Bool (leq_int n x) True
  = n
pub fn two (x : Int) (h : Equal Bool (leq_int zero x) True) : Int
  requires Equal Bool (leq_int x 9) True
  = x
pub fn both (x : Int) : Int
  requires Equal Bool (leq_int zero x) True
  requires Equal Bool (leq_int x 9) True
  = x
pub const seven : Int
  requires Equal Bool True True
  = 7
pub fn row (n : Int) : Type
  requires Equal Bool (leq_int zero n) True
  = Int
";

const WITH_PREMISES: [&str; 6] = ["zero", "small", "two", "both", "seven", "row"];

const TYPES: &str = "pub def Num = Int
pub data Shape = Dot | Box Int Int
export Dot
export Box
pub data Shut = MkShut Int
pub record Point { left : Int, right : Int }
pub data Tree a = Leaf | Node (Tree a) a (Tree a)
export Leaf
export Node
pub fn Row (n : Int) : Type = match leq_int n 0 { True ↦ Int ; False ↦ Bytes }
pub fn Good (x : Int) : Omega = Equal Bool (leq_int 0 x) True
";

const ALL_TYPES: [&str; 7] = ["Num", "Shape", "Shut", "Point", "Tree", "Row", "Good"];

/// The open obligations of a build, without the numbers that its kernel gave.
fn open(output: &std::process::Output) -> Vec<String> {
    let text = String::from_utf8(output.stderr.clone()).unwrap();
    let lines = text.lines().filter(|line| line.starts_with("unknown "));
    let without_numbers = |line: &str| {
        let mut kept = String::new();
        let mut in_number = false;
        for c in line.chars() {
            in_number = c.is_ascii_digit() && (in_number || kept.ends_with('g'));
            if !in_number {
                kept.push(c);
            }
        }
        kept
    };
    lines.map(without_numbers).collect()
}

/// Both builds of `program` leave the same obligations open, `count` of them, and answer
/// `expected` for the argument 4.
#[track_caller]
fn as_from_source(library: &Library, text: &str, program: &str, count: usize, expected: &str) {
    let linked = Folder::new(&[]);
    let single = Folder::new(&[("L", text)]);
    let [with_library, from_source] = [
        linked.build(program, &[library.pinned()]),
        single.build(program, &[]),
    ];
    assert!(from_source.status.success(), "{program}: {from_source:?}");
    assert!(with_library.status.success(), "{program}: {with_library:?}");
    assert_eq!(open(&with_library), open(&from_source), "{program}");
    assert_eq!(
        open(&with_library).len(),
        count,
        "{program}: {with_library:?}"
    );
    for folder in [linked, single] {
        let run = folder.run(&["4"]);
        assert_eq!(
            run.stdout,
            format!("{expected}\n").as_bytes(),
            "{program}: {run:?}"
        );
    }
}

/// AC-1. A premise that nothing proves, that a parameter proves and that a match on its
/// condition proves; a function with an ordinary proof argument beside the premise, one
/// with two premises, a constant, and a definition that is a type.
#[test]
fn a_call_has_the_open_obligations_that_it_has_from_source() {
    let library = Library::new("L", PREMISES, &WITH_PREMISES, &[]);
    for (program, count, expected) in [
        (
            "import L (small)\nfn answer (n : Int) : Int = small 3 5",
            1,
            "3",
        ),
        (
            "import L (small)
const five : Int = 5
fn f (a : Int) (h : Equal Bool (leq_int a five) True) : Int = small a five
fn answer (n : Int) : Int = add_int n 1",
            0,
            "5",
        ),
        (
            "import L (small)
fn answer (n : Int) : Int = match leq_int n 5 { True ↦ small n 5; False ↦ 0 }",
            0,
            "4",
        ),
        (
            "import L (two, zero)
fn f (a : Int) (h : Equal Bool (leq_int zero a) True) : Int = two a h
fn answer (n : Int) : Int = n",
            1,
            "4",
        ),
        (
            "import L (both)\nfn answer (n : Int) : Int = both n",
            2,
            "4",
        ),
        (
            "import L (seven)\nfn answer (n : Int) : Int = add_int n seven",
            1,
            "11",
        ),
        (
            "import L (row)\nconst used : Type = row 5\nfn answer (n : Int) : Int = n",
            1,
            "4",
        ),
    ] {
        as_from_source(&library, PREMISES, program, count, expected);
    }
}

/// AC-3. A library of types has no code.
#[test]
fn a_program_uses_the_types_of_a_library_without_a_function() {
    let library = Library::new("L", TYPES, &ALL_TYPES, &[]);
    let companion = library.companion();
    assert!(companion.exports.is_empty());
    assert_eq!(companion.checked.len(), ALL_TYPES.len());
    let names = companion.types.iter().map(|(name, _)| name.as_str());
    let expected = [
        "Box", "Dot", "Good", "Leaf", "Node", "Num", "Point", "Row", "Shape", "Shut", "Tree",
    ];
    assert_eq!(names.collect::<Vec<_>>(), expected);
    let archive = std::fs::read(library.archive_path()).unwrap();
    let archive = object::read::archive::ArchiveFile::parse(&*archive).unwrap();
    assert_eq!(archive.members().count(), 0);

    let program = "import L (Num, Shape, Dot, Box, Shut, Point, Tree, Leaf, Node, Row, Good)
fn next (n : Num) : Int = add_int n 1
fn size (s : Shape) : Int = match s { Dot ↦ 1; Box a b ↦ add_int a b }
fn kept (s : Shut) (n : Int) : Int = n
fn right (p : Point) : Int = p.right
fn point (n : Int) : Point = { left = 3, right = n }
fn sum (t : Tree Int) : Int = match t { Leaf ↦ 0; Node a n b ↦ add_int (sum a) (add_int n (sum b)) }
const none : Int = 0
fn row (r : Row none) : Int = 3
fn good (x : Int) (h : Good x) : Int = x
fn answer (n : Int) : Int = add_int (next n) (add_int (size (Box n 3)) (add_int (size Dot)
  (add_int (right (point n)) (sum (Node Int (Leaf Int) n
    (Node Int (Leaf Int) 100 (Leaf Int)))))))";
    // 5 + 7 + 1 + 4 + 104.
    as_from_source(&library, TYPES, program, 0, "121");

    // Its constructor is not exported.
    let program = "import L (Shut, MkShut)\nfn answer (n : Int) : Int = n";
    for (folder, libraries) in [
        (Folder::new(&[]), vec![library.pinned()]),
        (Folder::new(&[("L", TYPES)]), vec![]),
    ] {
        let output = folder.build(program, &libraries);
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(
            error.contains("E0012") && error.contains("L.MkShut"),
            "{error}"
        );
    }
}

/// A type beside a function that the archive holds: the program makes the value, and the
/// trust report tells the two apart.
#[test]
fn an_exported_type_crosses_to_an_exported_function() {
    let text = "pub data Shape = Dot | Box Int Int
export Dot
export Box
pub fn area (s : Shape) : Int = match s { Dot ↦ 0; Box a b ↦ mul_int a b }
";
    let library = Library::new("L", text, &["Shape", "area"], &[]);
    let program = "import L (Shape, Dot, Box, area)
fn answer (n : Int) : Int = add_int (area (Box n 3)) (area Dot)";
    as_from_source(&library, text, program, 0, "12");

    let folder = Folder::new(&[]);
    let output = folder.build(program, &[library.pinned()]);
    assert!(output.status.success(), "{output:?}");
    let report = std::fs::read_to_string(folder.path("out/library-trust.txt")).unwrap();
    let after = |symbol: &str| {
        let mut lines = report.lines();
        lines.find(|line| line.contains(&format!("L::{symbol}: admitted")));
        lines.next().unwrap_or_default().trim().to_string()
    };
    assert_eq!(after("Shape"), "a type, it has no code", "{report}");
    assert!(
        report.contains("L::area: linked from the library"),
        "{report}"
    );
    assert!(!report.contains("compiled here"), "{report}");
}

/// A library that is a module of the catalog exports its own types, and nothing else. A
/// second library was built from the source of that module, and a module of the program
/// imports it. All have one type, whichever library comes first.
#[test]
fn the_exported_types_of_a_module_are_shared() {
    let shapes = "export Dot, Box
pub data Shape = Dot | Box Int Int
pub record Point { left : Int, right : Int }
";
    let built = Folder::new(&[("Some/Shapes", shapes)]);
    let made = built
        .ken()
        .args(["--library", "Shape", "Point"])
        .args(["catalog/packages/Some/Shapes.ken", "lib"].map(|name| built.path(name)))
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let lines = String::from_utf8(made.stdout).unwrap();
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();
    let types = (built.path("lib/Some.Shapes.kenlib"), hash);
    let companion = Companion::read(&std::fs::read(&types.0).unwrap());
    for name in ["Shape", "Point"] {
        let of_module = &companion.declarations[entry(&companion, name, "module")].content;
        assert!(of_module.ends_with(b"Some.Shapes"), "{name}");
    }

    let measure = "import Some.Shapes (Shape, Dot, Box, Point)
pub fn area (s : Shape) : Int = match s { Dot ↦ 0; Box a b ↦ mul_int a b }
pub fn across (p : Point) : Int = sub_int p.right p.left
";
    let modules = [("Some/Shapes", shapes)];
    let measure = Library::new("Measure", measure, &["area", "across"], &modules);
    let measure = measure.pinned();
    let turn = "import Some.Shapes (Shape, Dot, Box)
pub fn turn (s : Shape) : Shape = match s { Dot ↦ Dot; Box a b ↦ Box b (add_int a 1) }
";
    let folder = Folder::new(&[("Some/Shapes", shapes), ("Some/Turn", turn)]);
    let program = "import Some.Shapes (Shape, Dot, Box, Point)
import Some.Turn (turn)
import Measure (area, across)
fn point (n : Int) : Point = { left = 1, right = n }
fn answer (n : Int) : Int = add_int (area (turn (Box n 3))) (across (point n))";
    for order in [[&types, &measure], [&measure, &types]] {
        let output = folder.build(program, &order.map(Clone::clone));
        assert!(output.status.success(), "{output:?}");
        // 3 * 5 and 4 - 1.
        assert_eq!(folder.run(&["4"]).stdout, b"18\n");
        std::fs::remove_dir_all(folder.path("out")).unwrap();
    }
}

/// The type of a premise is that of an ordinary proof argument, so two modules that differ
/// only in this have the same checked declarations. A library that was built with one is
/// refused in a program that has the other.
#[test]
fn a_shared_definition_has_the_premises_that_the_program_has() {
    let zero = "Equal Bool (leq_int zero n) True";
    let nine = "Equal Bool (leq_int n nine) True";
    let same = format!("pub fn Same (n : Int) (h : {zero}) (k : {nine}) : Type = Pos n");
    let modules = [
        format!(
            "pub fn Pos (n : Int) : Type\n  requires {zero}\n  requires {nine}\n  = Int\n{same}\n"
        ),
        format!("pub fn Pos (n : Int) (h : {zero}) : Type\n  requires {nine}\n  = Int\n{same} h\n"),
        format!("pub fn Pos (n : Int) (h : {zero}) (k : {nine}) : Type = Int\n{same} h k\n"),
    ]
    .map(|text| format!("pub const zero : Int = 0\npub const nine : Int = 9\n{text}"));
    let library = format!(
        "import Some.Pos (Same, zero, nine)
pub fn good (n : Int) (h : {zero}) (k : {nine}) (s : Same n h k) : Int = n\n"
    );
    let program = format!(
        "import T (good)\nimport Some.Pos (Same, zero, nine)
fn used (n : Int) (h : {zero}) (k : {nine}) (s : Same n h k) : Int = good n h k s
fn answer (n : Int) : Int = n"
    );
    for (place, theirs) in modules.iter().enumerate() {
        let library = Library::new("T", &library, &["good"], &[("Some/Pos", theirs)]);
        for (own_place, own) in modules.iter().enumerate() {
            let folder = Folder::new(&[("Some/Pos", own)]);
            let output = folder.build(&program, &[library.pinned()]);
            let error = String::from_utf8(output.stderr).unwrap();
            if place == own_place {
                assert_eq!(output.status.code(), Some(0), "{theirs}: {error}");
                continue;
            }
            assert_eq!(output.status.code(), Some(1), "{theirs}\n{own}: {error}");
            let reason =
                "good: the library was built with another Some.Pos.Pos than this program has";
            for part in ["E0093", SHAPE, reason] {
                assert!(error.contains(part), "{theirs}\n{own}: {error}");
            }
        }
    }
}

/// The entry of a kind for a name.
fn entry(companion: &Companion, name: &str, kind: &str) -> usize {
    let mut last = (name.len() as u64).to_be_bytes().to_vec();
    last.extend(name.as_bytes());
    let mut entries = companion.declarations.iter();
    let found = entries.position(|entry| entry.symbol.ends_with(&last) && entry.kind == kind);
    found.unwrap()
}

fn numbers(parameters: u64, premises: u64) -> Vec<u8> {
    [parameters, premises].map(u64::to_be_bytes).concat()
}

type Change = Box<dyn Fn(&mut Companion)>;

/// Each companion has its own hash as the pin.
#[track_caller]
fn refused_after(library: &mut Library, changes: Vec<(Change, [&str; 2])>) {
    let whole = library.companion();
    let program = "import L\nfn answer (n : Int) : Int = n";
    for (change, parts) in changes {
        let mut changed = whole.clone();
        change(&mut changed);
        library.rewrite(&changed);
        let folder = Folder::new(&[]);
        let output = folder.build(program, &[library.pinned()]);
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{parts:?}: {error}");
        for part in ["E0093"].iter().chain(&parts) {
            assert!(error.contains(part), "{part}: {error}");
        }
        assert!(!folder.path("out").exists());
    }
    library.rewrite(&whole);
}

const SHAPE: &str = "unsupported export shape or shape mismatch";

/// AC-2. The numbers of a premise.
#[test]
fn no_companion_lets_a_call_pass_without_its_proof() {
    let mut library = Library::new("L", PREMISES, &WITH_PREMISES, &[]);
    let whole = library.companion();
    let stated = |name: &str| {
        whole.declarations[entry(&whole, name, "requires")]
            .content
            .clone()
    };
    assert_eq!(stated("small"), numbers(2, 1));
    assert_eq!(stated("two"), numbers(2, 1));
    assert_eq!(stated("both"), numbers(1, 2));
    assert_eq!(stated("seven"), numbers(0, 1));
    assert_eq!(stated("row"), numbers(1, 1));
    assert!(!whole.declarations.iter().any(|entry| {
        entry.kind == "requires" && String::from_utf8_lossy(&entry.symbol).contains("zero")
    }));

    let says = |name: &'static str, content: Vec<u8>| -> Change {
        Box::new(move |companion| {
            let entry = entry(companion, name, "requires");
            companion.declarations[entry].content = content.clone();
        })
    };
    let changes = vec![
        (
            says("small", numbers(1, 1)),
            [SHAPE, "small: argument 2 is not a proof"],
        ),
        (
            says("small", numbers(3, 1)),
            [
                SHAPE,
                "small: its type takes fewer arguments than its premises say",
            ],
        ),
        (
            says("small", numbers(u64::MAX, u64::MAX)),
            [
                SHAPE,
                "small: its type takes fewer arguments than its premises say",
            ],
        ),
        (
            says("small", numbers(2, 0)),
            [
                "invalid companion",
                "an entry says that there is no premise",
            ],
        ),
        (
            says("small", [numbers(2, 1), vec![0]].concat()),
            [
                "invalid companion",
                "1 octets follow the content of an entry",
            ],
        ),
        (
            Box::new(|companion: &mut Companion| {
                let at = entry(companion, "zero", "effects");
                let mut more = companion.declarations[at].clone();
                more.symbol.pop();
                more.symbol.push(b'p');
                (more.kind, more.content) = ("requires".into(), numbers(0, 1));
                companion.declarations.insert(at + 1, more);
            }) as Change,
            [SHAPE, "zerp: no export is it or has it in its type"],
        ),
    ];
    refused_after(&mut library, changes);

    // Without the entry the kernel asks for the proof.
    let mut changed = whole.clone();
    changed
        .declarations
        .remove(entry(&whole, "small", "requires"));
    library.rewrite(&changed);
    let folder = Folder::new(&[]);
    let program = "import L (small)\nfn answer (n : Int) : Int = small 3 5";
    let output = folder.build(program, &[library.pinned()]);
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(error.contains("K0004"), "{error}");

    // With an ordinary proof counted as a premise, the call has one line more.
    let mut changed = whole.clone();
    says("two", numbers(1, 2))(&mut changed);
    library.rewrite(&changed);
    let folder = Folder::new(&[]);
    let program = "import L (two)\nfn answer (n : Int) : Int = two n";
    let output = folder.build(program, &[library.pinned()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(open(&output).len(), 2, "{output:?}");
}

/// Section 6, step 4: an exported type has its own name for its own symbol.
#[test]
fn an_exported_type_stands_in_the_type_table() {
    let mut library = Library::new("L", TYPES, &ALL_TYPES, &[]);
    let without: Change = Box::new(|companion| companion.types.retain(|(name, _)| name != "Shape"));
    let exchanged: Change = Box::new(|companion| {
        let of = |name: &str| companion.types.iter().position(|ty| ty.0 == name).unwrap();
        let (num, shape) = (of("Num"), of("Shape"));
        companion.types[num].1 = companion.types[shape].1.clone();
    });
    refused_after(
        &mut library,
        vec![
            (without, [SHAPE, "it does not have the exported type Shape"]),
            (exchanged, [SHAPE, "it does not have the exported type Num"]),
        ],
    );
}

/// Section 4.1. What the builder refuses, and what it only reports.
#[test]
fn the_builder_tells_which_types_are_no_exports() {
    let build = |text: &str, export: &str| {
        let folder = Folder::new(&[]);
        folder.write("L.ken", text);
        let paths = ["L.ken", "out"].map(|name| folder.path(name));
        let output = folder
            .ken()
            .args(["--library", export])
            .args(paths)
            .output()
            .unwrap();
        (
            output.status.code(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    for (text, export, reason) in [
        (
            "pub data Dep = MkDep Int",
            "MkDep",
            "the source does not declare it",
        ),
        (
            "class Shows a { shows : a → Int }\ninstance Shows Int { shows = λn. n }\n",
            "Shows",
            "it is not declared `pub`",
        ),
    ] {
        let (code, error) = build(text, export);
        assert_eq!(code, Some(1), "{text}: {error}");
        assert!(
            error.contains("E0092") && error.contains(reason),
            "{text}: {error}"
        );
    }
    // The name of a class is also that of each of its instances.
    let class = "pub class Shows a { shows : a → Int; other : Int }
instance Shows Int { shows = λn. n; other = 1 }
pub data Dep = MkDep (Shows Int)
pub def Of = Shows Int
";
    for export in ["Shows", "Dep", "Of"] {
        let (code, notes) = build(class, export);
        assert_eq!(code, Some(0), "{export}: {notes}");
        assert!(!notes.contains("compiles it"), "{notes}");
    }
    let text = "pub prop Proof (a : Type) : Omega where { intro : Proof a }\n";
    let (code, notes) = build(text, "Proof");
    assert_eq!(code, Some(0), "{notes}");
    let expected = "note: a program that imports L cannot use Proof.intro";
    assert!(notes.lines().any(|line| line == expected), "{notes}");
    assert!(!notes.contains("compiles it"), "{notes}");
}
