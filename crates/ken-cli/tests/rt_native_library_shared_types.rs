//! LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES: a program and a compiled library that both
//! import a type from the catalog have one type.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 3.2, 6
//! and 7.4, and the cases of
//! `conformance/runtime/seed-native-library-shared-catalog-types.md`.
//!
//! **Promise classes.** That a program answers the same with a library and with the
//! library's source, that a library built with another declaration of the module is
//! refused before anything is linked, and that two types with one name in two sources stay
//! two, are durable invariants. The octets of an entry of the kind `module` are a normative
//! compatibility vector, which the support module writes from the text of section 2.2
//! alone.
//!
//! **MEASURED:** standard output of the linked program and of the build from source; the
//! text of each refusal; the declaration table of a companion. **CLAIMED:** the program has
//! one declaration of what a file module declares, whoever brings it, and never takes two
//! different ones for the same. **GAP:** the listed modules. That the program and the
//! library have one constructor number for such a type is in
//! `rt_native_constructor_numbers`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::path::PathBuf;

use native_library::*;

/// The constructors have the same fields. Without their names nothing tells the module
/// from one with the two exchanged.
const KIND: &str = "export One, Two
pub data Kind = One Int | Two Int
";

const POINT: &str = "pub record Point { x : Int, y : Int }\n";

const READS_KIND: &str = "import Some.Kind (Kind, One, Two)
pub fn good (k : Kind) : Int = match k { One n ↦ n; Two n ↦ mul_int n (10 : Int) }
";

const MAKES_KIND: &str = "import Some.Kind (Kind, One, Two)
pub fn make (n : Int) : Kind = match leq_int n (5 : Int) { True ↦ One n; False ↦ Two n }
";

const READS_POINT: &str = "import Some.Point (Point)
pub fn good (p : Point) : Int = sub_int p.x p.y
";

/// What a refused build says, without the name of its folder.
#[track_caller]
fn refusal(folder: &Folder, program: &str, libraries: &[(PathBuf, String)]) -> String {
    let output = folder.build(program, libraries);
    assert_eq!(output.status.code(), Some(1), "{program}: {output:?}");
    assert!(!folder.path("out").exists());
    let error = String::from_utf8(output.stderr).unwrap();
    error.replace(&folder.path("").display().to_string(), "")
}

#[track_caller]
fn has(error: &str, parts: &[&str]) {
    for part in parts {
        assert!(error.contains(part), "{part}: {error}");
    }
}

#[track_caller]
fn answers(folder: &Folder, program: &str, libraries: &[(PathBuf, String)], expected: &str) {
    let output = folder.build(program, libraries);
    assert!(output.status.success(), "{program}: {output:?}");
    let run = folder.run(&["3", "8"]);
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{run:?}");
}

const READS_VALIDATION: &str = "import Data.Sums.Validation (Validation, Valid, Invalid)
pub fn good (v : Validation Int Int) : Int =
  match v { Valid n ↦ n; Invalid e ↦ mul_int e (10 : Int) }
";

const MAKES_VALIDATION: &str = "import T (good)
import Data.Sums.Validation (Validation, Valid, Invalid)

fn answer (n : Int) : Int = good (match leq_int n (5 : Int) {
  True ↦ Valid Int Int n; False ↦ Invalid Int Int n })
";

/// AC-1, with a type of the real catalog. The program makes both constructors.
#[test]
fn a_program_and_a_library_have_one_type_of_the_catalog() {
    let catalog = Folder::with_catalog(&[]);
    let built = Library::in_folder(catalog, "T", READS_VALIDATION, &["good"]);
    let folder = Folder::with_catalog(&[]);
    answers(&folder, MAKES_VALIDATION, &[built.pinned()], "3\n80\n");
}

/// The other half of the row above, on its own since each build reads the catalog.
#[test]
fn the_same_program_answers_the_same_from_source() {
    let folder = Folder::with_catalog(&[("T", READS_VALIDATION)]);
    answers(&folder, MAKES_VALIDATION, &[], "3\n80\n");
}

/// The program names neither the module nor the type.
#[test]
fn a_type_is_shared_that_the_program_reaches_through_another_module() {
    let face = "import Some.Kind (Kind, One, Two)
pub fn kind_of (n : Int) : Kind = match leq_int n (5 : Int) { True ↦ One n; False ↦ Two n }
";
    let program = "import T (good)
import Some.Face (kind_of)

fn answer (n : Int) : Int = good (kind_of n)
";
    both_answer(
        &[("T", READS_KIND, &["good"])],
        &[("Some/Kind", KIND), ("Some/Face", face)],
        program,
        &[(&["3", "8"], "3\n80\n")],
    );
}

/// The command loads such a program in a way of its own.
#[test]
fn a_program_that_is_a_module_of_the_catalog_shares_a_type() {
    let library = Library::new("T", READS_KIND, &["good"], &[("Some/Kind", KIND)]);
    let program = whole_program(
        "import T (good)
import Some.Kind (Kind, One, Two)

fn answer (n : Int) : Int = add_int (good (One n)) (good (Two n))
",
    );
    let folder = Folder::new(&[("Some/Kind", KIND), ("Main", &program)]);
    let (companion, hash) = library.pinned();
    let paths = ["catalog/packages/Main.ken", "out"].map(|name| folder.path(name));
    let output = folder
        .ken()
        .arg("--import-library")
        .arg(companion)
        .arg(hash)
        .args(paths)
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let run = folder.run(&["3", "8"]);
    assert_eq!(run.stdout, b"33\n88\n", "{run:?}");
}

/// AC-1. The value crosses from one archive into the program and from there into another
/// one, with and without a declaration of the program's own.
#[test]
fn two_libraries_share_a_type_with_and_without_the_programs_import() {
    let libraries: [(&str, &str, &[&str]); 2] =
        [("A", MAKES_KIND, &["make"]), ("B", READS_KIND, &["good"])];
    let modules = [("Some/Kind", KIND)];
    let rows: &[(&[&str], &str)] = &[(&["3", "8"], "3\n80\n")];
    let alone = "import A (make)
import B (good)

fn answer (n : Int) : Int = good (make n)
";
    both_answer(&libraries, &modules, alone, rows);
    let with_import = "import B (good)
import Some.Kind (Kind, One, Two)
import A (make)

fn other (k : Kind) : Kind = match k { One n ↦ Two n; Two n ↦ One n }
fn answer (n : Int) : Int = good (other (other (make n)))
";
    both_answer(&libraries, &modules, with_import, rows);
}

/// AC-1, with the type for which the package was asked.
#[test]
fn two_libraries_share_the_chunks_of_the_input() {
    let import = "import Capability.System.IO (InputChunk, InputEnd, InputOctets, InputFailed)\n";
    let makes = format!(
        "{import}pub fn make (n : Int) : InputChunk =
  match leq_int n (5 : Int) {{ True ↦ InputOctets b\"abc\"; False ↦ InputEnd }}
"
    );
    let reads = format!(
        "{import}pub fn length (c : InputChunk) : Int = match c {{
  InputEnd ↦ (90 : Int); InputOctets b ↦ bytes_length b; InputFailed _ ↦ (91 : Int) }}
"
    );
    let build = |module, text: &str, export| {
        Library::in_folder(Folder::with_catalog(&[]), module, text, &[export])
    };
    let libraries = [build("A", &makes, "make"), build("B", &reads, "length")];
    let pins = libraries.each_ref().map(Library::pinned);
    let own = "fn passed (c : InputChunk) : InputChunk = match c {
  InputEnd ↦ InputEnd; InputOctets b ↦ InputOctets (bytes_concat b b\"d\"); InputFailed e ↦ c }\n";
    for (more, passed, expected) in [
        ("", "make n".to_string(), "3\n90\n"),
        (
            &*format!("{import}{own}"),
            "passed (make n)".to_string(),
            "4\n90\n",
        ),
    ] {
        let program = format!(
            "import A (make)\nimport B (length)\n{more}\nfn answer (n : Int) : Int = length ({passed})\n"
        );
        answers(&Folder::with_catalog(&[]), &program, &pins, expected);
        let single = Folder::with_catalog(&[("A", &makes), ("B", &reads)]);
        answers(&single, &program, &[], expected);
    }
}

/// AC-2. Each library is one that a program with the same catalog accepts: the control is
/// the first line of the table.
#[test]
fn a_library_built_with_another_declaration_is_refused_by_its_name() {
    let ops = |row: &str| format!("pub record Ops {{ op : Int →{row} Int, start : Int }}\n");
    let (acts, idle) = (ops("[Console]"), ops(""));
    let reads_ops = "import Some.Ops (Ops)
pub proc good (o : Ops) : Int visits [Console] = o.start\n";
    let more = "export One, Two, Three\npub data Kind = One Int | Two Int | Three\n";
    let more_arms = "import Some.Kind (Kind, One, Two, Three)
pub fn good (k : Kind) : Int = match k { One n ↦ n; Two n ↦ n; Three ↦ (0 : Int) }
";
    let exchanged = "export One, Two\npub data Kind = Two Int | One Int\n";
    let inner = "export MkInner\npub data Inner = MkInner Int\n";
    let outer = "import Some.Inner (Inner)\npub data Kind = One Inner | Two Int\nexport One, Two\n";
    let reads_outer = "import Some.Kind (Kind, One, Two)
pub fn good (k : Kind) : Int = match k { One _ ↦ (1 : Int); Two n ↦ n }
";
    let (saved, shape) = (
        "saved export refused",
        "unsupported export shape or shape mismatch",
    );
    type Modules<'a> = &'a [(&'a str, &'a str)];
    let rows: &[(&str, &str, &str, Modules, Modules, Option<[&str; 2]>)] = &[
        (
            "Some.Kind",
            "Kind",
            READS_KIND,
            &[("Some/Kind", KIND)],
            &[("Some/Kind", KIND)],
            None,
        ),
        (
            "Some.Kind",
            "Kind",
            more_arms,
            &[("Some/Kind", more)],
            &[("Some/Kind", KIND)],
            Some([saved, "Some.Kind.Kind"]),
        ),
        (
            "Some.Kind",
            "Kind",
            READS_KIND,
            &[("Some/Kind", exchanged)],
            &[("Some/Kind", KIND)],
            Some([saved, "Some.Kind.Kind"]),
        ),
        // The type that differs, and not the one that has it in a field.
        (
            "Some.Kind",
            "Kind",
            reads_outer,
            &[("Some/Kind", outer), ("Some/Inner", inner)],
            &[
                ("Some/Kind", outer),
                (
                    "Some/Inner",
                    "export MkInner\npub data Inner = MkInner Bool\n",
                ),
            ],
            Some([saved, "Some.Inner.Inner"]),
        ),
        (
            "Some.Point",
            "Point",
            READS_POINT,
            &[("Some/Point", "pub record Point { y : Int, x : Int }\n")],
            &[("Some/Point", POINT)],
            Some([shape, "Some.Point.Point"]),
        ),
        (
            "Some.Ops",
            "Ops",
            reads_ops,
            &[("Some/Ops", &idle)],
            &[("Some/Ops", &acts)],
            Some([shape, "Some.Ops.Ops"]),
        ),
        (
            "Some.Ops",
            "Ops",
            reads_ops,
            &[("Some/Ops", &acts)],
            &[("Some/Ops", &acts)],
            None,
        ),
    ];
    for (module, ty, library, theirs, own, refused) in rows {
        let library = Library::new("T", library, &["good"], theirs);
        let (word, row) = match *ty {
            "Ops" => ("proc", " visits [Console]"),
            _ => ("fn", ""),
        };
        let program = format!(
            "import T (good)\nimport {module} ({ty})\n
{word} used (t : {ty}) : Int{row} = good t\nfn answer (n : Int) : Int = n\n"
        );
        let folder = Folder::new(own);
        match refused {
            None => answers(&folder, &program, &[library.pinned()], "3\n8\n"),
            Some([class, name]) => {
                let error = refusal(&folder, &program, &[library.pinned()]);
                let reason = format!(
                    "good: the library was built with another {name} than this program has"
                );
                has(&error, &["E0093", class, &reason]);
            }
        }
    }
}

/// What only a body uses is the library's own.
#[test]
fn another_version_of_a_helper_does_not_refuse_a_library() {
    let library = "import Some.Step (step)\npub fn good (n : Int) : Int = step n\n";
    let theirs = "pub fn step (n : Int) : Int = add_int n (1 : Int)\n";
    let own = "pub fn step (n : Int) : Int = add_int n (20 : Int)\n";
    let library = Library::new("T", library, &["good"], &[("Some/Step", theirs)]);
    let program = "import T (good)
import Some.Step (step)

fn answer (n : Int) : Int = add_int (mul_int (good n) (100 : Int)) (step n)
";
    let folder = Folder::new(&[("Some/Step", own)]);
    answers(&folder, program, &[library.pinned()], "423\n928\n");
}

/// The program does not import the module, so the first library gives the declaration.
#[test]
fn the_second_of_two_libraries_from_different_catalogs_is_refused() {
    let exchanged = "export One, Two\npub data Kind = Two Int | One Int\n";
    let first = Library::new("A", MAKES_KIND, &["make"], &[("Some/Kind", KIND)]);
    let second = Library::new("B", READS_KIND, &["good"], &[("Some/Kind", exchanged)]);
    let program = "import A (make)\nimport B (good)\n\nfn answer (n : Int) : Int = good (make n)\n";
    let error = refusal(
        &Folder::new(&[]),
        program,
        &[first.pinned(), second.pinned()],
    );
    has(
        &error,
        &[
            "B.kenlib: saved export refused",
            "good: the library was built with another Some.Kind.Kind than the library A has",
        ],
    );
}

/// Steps 1 and 2 of section 6 come first for all libraries.
#[test]
fn every_pin_is_compared_before_any_library_is_read() {
    let exchanged = "export One, Two\npub data Kind = Two Int | One Int\n";
    let first = Library::new("A", READS_KIND, &["good"], &[("Some/Kind", exchanged)]);
    let second = Library::new("B", "pub fn f (n : Int) : Int = n\n", &["f"], &[]);
    let program = "import Some.Kind (Kind)\nimport A (good)\nimport B (f)
fn answer (n : Int) : Int = f n\n";
    let folder = Folder::new(&[("Some/Kind", KIND)]);
    let right = refusal(&folder, program, &[first.pinned(), second.pinned()]);
    has(&right, &["A.kenlib: saved export refused"]);
    let stale = (second.companion_path(), "0".repeat(64));
    let wrong = refusal(&folder, program, &[first.pinned(), stale]);
    has(&wrong, &["B.kenlib: companion mismatch"]);
}

/// AC-3, and the types of two sources of one name.
#[test]
fn a_message_about_two_types_of_one_name_says_whose_they_are() {
    let library = "pub data Token = Mint Int\nexport Mint
pub fn good (t : Token) : Int = match t { Mint n ↦ n }
pub fn mint (n : Int) : Token = Mint n
";
    let library = Library::new("T", library, &["good", "mint"], &[]);
    let own = "data Token = Own Int\nfn spent (t : Token) : Int = match t { Own n ↦ n }\n";
    for (answer, line) in [
        (
            "good (Own n)",
            "Token of the library T and Token of this program are two types",
        ),
        (
            "spent (mint n)",
            "Token of this program and Token of the library T are two types",
        ),
    ] {
        let program = format!("import T (good, mint)\n{own}fn answer (n : Int) : Int = {answer}\n");
        let error = refusal(&Folder::new(&[]), &program, &[library.pinned()]);
        has(&error, &["K0004", line]);
    }
    // Each source with its own.
    let program = format!(
        "import T (good, mint)\n{own}
fn answer (n : Int) : Int = add_int (good (mint n)) (spent (Own n))\n"
    );
    answers(&Folder::new(&[]), &program, &[library.pinned()], "6\n16\n");
}

/// The library's inline module gives its type the name and the octets that the type of the
/// program's file module has.
#[test]
fn an_inline_module_is_not_the_file_module_of_its_path() {
    let library = "module Some.Kind {
export One, Two
pub data Kind = One Int | Two Int
}
pub fn good (k : Some.Kind.Kind) : Int =
  match k { Some.Kind.One n ↦ n; Some.Kind.Two n ↦ mul_int n (10 : Int) }
pub fn make (n : Int) : Some.Kind.Kind = Some.Kind.Two n
";
    let library = Library::new("T", library, &["good", "make"], &[]);
    let kinds = library.companion().declarations;
    assert!(kinds.iter().all(|entry| entry.kind == "effects"));
    let folder = Folder::new(&[("Some/Kind", KIND)]);
    let head = "import T (good, make)\nimport Some.Kind (Kind, One, Two)\n";
    let program = format!("{head}fn answer (n : Int) : Int = good (Two n)\n");
    let error = refusal(&folder, &program, &[library.pinned()]);
    has(
        &error,
        &[
            "K0004",
            "Kind of the library T and Kind of the module Some.Kind are two types",
        ],
    );
    let program = format!(
        "{head}fn own (k : Kind) : Int = match k {{ One n ↦ n; Two n ↦ add_int n (1 : Int) }}
fn answer (n : Int) : Int = add_int (good (make n)) (own (Two n))\n"
    );
    answers(&folder, &program, &[library.pinned()], "34\n89\n");
}

fn module_entry(companion: &Companion, name: &str) -> usize {
    let mut last = (name.len() as u64).to_be_bytes().to_vec();
    last.extend(name.as_bytes());
    let entries = &mut companion.declarations.iter();
    let of_name = |entry: &Declaration| entry.kind == "module" && entry.symbol.ends_with(&last);
    entries.position(of_name).unwrap()
}

/// `enc` of section 2.2.
fn path(module: &str) -> Vec<u8> {
    let mut content = Vec::new();
    put(&mut content, module);
    content
}

/// Section 2.3: which declarations have an entry, and what the program holds against it.
/// Each companion has its own hash as the pin.
#[test]
fn the_table_says_which_module_declares_what_a_type_reaches() {
    let modules = [
        (
            "Some/Inner",
            "export MkInner\ndata Inner = MkInner Int\npub def Held = Inner\n",
        ),
        (
            "Some/Kind",
            "import Some.Inner (Held)\nexport One, Two\npub data Kind = One Held | Two Int\n",
        ),
        ("Some/Step", "pub fn step (n : Int) : Int = n\n"),
    ];
    let text = "import Some.Kind (Kind, One, Two)
import Some.Step (step)
pub data Own = MkOwn Kind Int
export MkOwn
pub fn good (o : Own) : Int = match o { MkOwn k n ↦ step n }
";
    let mut library = Library::new("T", text, &["good"], &modules);
    let whole = library.companion();
    let named = |name: &str| {
        whole.declarations[module_entry(&whole, name)]
            .content
            .clone()
    };
    assert_eq!(named("Kind"), path("Some.Kind"));
    assert_eq!(named("Inner"), path("Some.Inner"));
    assert_eq!(named("Held"), path("Some.Inner"));
    let count = whole
        .declarations
        .iter()
        .filter(|entry| entry.kind == "module");
    assert_eq!(count.count(), 3);

    let program = "import T (good, Own, MkOwn)\nimport Some.Kind (Kind, Two)
fn answer (n : Int) : Int = good (MkOwn (Two n) n)\n";
    let folder = Folder::new(&modules);
    answers(&folder, program, &[library.pinned()], "3\n8\n");
    std::fs::remove_dir_all(folder.path("out")).unwrap();

    let (invalid, shape) = (
        "invalid companion",
        "unsupported export shape or shape mismatch",
    );
    type Change<'a> = &'a dyn Fn(&mut Companion);
    let to = |name: &'static str, content: Vec<u8>| {
        move |companion: &mut Companion| {
            let at = module_entry(companion, name);
            companion.declarations[at].content = content.clone();
        }
    };
    let trailing = [path("Some.Kind"), vec![0]].concat();
    let short = path("Some.Kind")[..12].to_vec();
    let changes: [(Change, [&str; 2]); 8] = [
        (
            &|companion| {
                drop(
                    companion
                        .declarations
                        .remove(module_entry(companion, "Inner")),
                )
            },
            [
                shape,
                "Inner: a declaration of a module reaches it, and it has no module",
            ],
        ),
        (
            &to("Kind", path("Some")),
            [
                shape,
                "the library has it from the module Some, and it is here from Some.Kind",
            ],
        ),
        (
            &to("Kind", path("Other.Kind")),
            [shape, "Kind: it is no declaration of the module Other.Kind"],
        ),
        (
            &to("Kind", path("Some.Kind.Kind")),
            [
                shape,
                "Kind: it is no declaration of the module Some.Kind.Kind",
            ],
        ),
        (
            &|companion| {
                let at = module_entry(companion, "Kind");
                let mut more = companion.declarations[at].clone();
                more.symbol.pop();
                more.symbol.push(b'e');
                companion.declarations.insert(at + 1, more);
            },
            [shape, "it has a module, and no export has it in its type"],
        ),
        (
            &to("Kind", trailing),
            [invalid, "octets follow the content of an entry"],
        ),
        (&to("Kind", short), [invalid, ""]),
        (
            &|companion| {
                let at = module_entry(companion, "Kind");
                companion.declarations.swap(at - 1, at);
            },
            [invalid, "the declarations are not in ascending order"],
        ),
    ];
    for (change, parts) in changes {
        let mut changed = whole.clone();
        change(&mut changed);
        library.rewrite(&changed);
        let error = refusal(&folder, program, &[library.pinned()]);
        has(&error, &["E0093"]);
        has(&error, &parts);
    }
}

/// `Some.X` imports a library and is built into another one, which must come later.
#[test]
fn a_library_that_brings_a_module_comes_after_the_libraries_which_that_module_imports() {
    let t = "pub fn step (n : Int) : Int = add_int n (1 : Int)\n";
    let x = "import T (step)\nexport MkX\npub data X = MkX Int
pub fn made (n : Int) : X = MkX (step n)\n";
    let b = "import Some.X (X, MkX)\npub fn good (x : X) : Int = match x { MkX n ↦ n }\n";
    let first = Library::new("T", t, &["step"], &[]);
    let second = Library::new("B", b, &["good"], &[("T", t), ("Some/X", x)]);
    let program = "import B (good)\nimport Some.X (X, made)
fn answer (n : Int) : Int = good (made n)\n";
    let folder = Folder::new(&[("Some/X", x)]);
    let error = refusal(&folder, program, &[second.pinned(), first.pinned()]);
    has(
        &error,
        &[
            "E0093",
            "Some.X was built into the library B; name the library T, which Some.X imports, \
             before B",
        ],
    );
    answers(
        &folder,
        program,
        &[first.pinned(), second.pinned()],
        "4\n9\n",
    );
}

/// Which instance a module may use without a word depends on the packages loaded before
/// it: a sole one is enough. The module that waits for the library has the same ones before
/// it as in a build from source, though the others were loaded first.
#[test]
fn a_module_that_waits_for_a_library_finds_the_instance_that_it_finds_from_source() {
    let shows = "pub class Weigh a { weigh : a → Int }\ninstance Weigh Int { weigh = λn. n }\n";
    let other = "pub class Mark a { mark : a → Int }\ninstance Mark Bool { mark = λb. (1 : Int) }
pub fn one (n : Int) : Int = (1 : Int)\n";
    let user = "import Some.Shows (Weigh)\nimport T (step)
fn weighed (n : Int) : Int where Weigh Int = n
pub fn used (n : Int) : Int = step (weighed n)\n";
    let t = "pub fn step (n : Int) : Int = add_int n (1 : Int)\n";
    let program = "import Some.User (used)\nimport Some.Other (one)
fn answer (n : Int) : Int = add_int (used n) (one n)\n";
    both_answer(
        &[("T", t, &["step"])],
        &[
            ("Some/Shows", shows),
            ("Some/Other", other),
            ("Some/User", user),
        ],
        program,
        &[(&["3", "8"], "5\n10\n")],
    );
}

/// Each occurrence of a literal in a source has a number of its own, so the program's
/// declaration and the library's have two for one text.
#[test]
fn a_shared_type_with_a_text_in_its_index_is_one_type() {
    let tagged = "export MkTagged\npub const tag : String = \"some tag\"
pub data Tagged : String → Type where { MkTagged : Int → Tagged tag }
pub def Held = Tagged tag\n";
    let import = "import Some.Tagged (tag, Tagged, MkTagged, Held)\n";
    let makes = format!("{import}pub fn make (n : Int) : Tagged tag = MkTagged n\n");
    let reads = format!("{import}pub fn good (t : Held) : Int = match t {{ MkTagged n ↦ n }}\n");
    let program = format!(
        "{import}import A (make)\nimport B (good)
fn answer (n : Int) : Int = add_int (good (make n)) (good (MkTagged n))\n"
    );
    both_answer(
        &[("A", &makes, &["make"]), ("B", &reads, &["good"])],
        &[("Some/Tagged", tagged)],
        &program,
        &[(&["3", "8"], "6\n16\n")],
    );
}

/// AC-2a. The library passes the two functions on, and neither is an export of it. The
/// program calls them under the library's module on resources of the prelude's types.
#[test]
fn a_library_passes_on_names_of_the_prelude() {
    let folder = Folder::with_catalog(&[]);
    let module = "catalog/packages/Capability/System/IO.ken.md";
    let build = |exports: &[&str]| {
        let mut command = folder.ken();
        command.arg("--library").args(exports);
        command.args([module, "lib"].map(|name| folder.path(name)));
        command.output().unwrap()
    };
    let alone = build(&["readAt"]);
    let error = String::from_utf8(alone.stderr).unwrap();
    assert_eq!(alone.status.code(), Some(1), "{error}");
    has(
        &error,
        &[
            "E0092",
            "library export readAt: every program has it from the prelude",
        ],
    );
    let elsewhere = build(&["input_chunks", "host_pure"]);
    let error = String::from_utf8(elsewhere.stderr).unwrap();
    assert_eq!(elsewhere.status.code(), Some(1), "{error}");
    has(&error, &["E0092", "library export host_pure: "]);

    let built = build(&["input_chunks", "readAt", "writeAll"]);
    assert!(built.status.success(), "{built:?}");
    let notes = String::from_utf8(built.stderr).unwrap();
    has(
        &notes,
        &["note: Capability.System.IO passes readAt on, and every program has it already"],
    );
    let lines = String::from_utf8(built.stdout).unwrap();
    assert!(!lines.contains("readAt"), "{lines}");
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();
    let path = folder.path("lib/Capability.System.IO.kenlib");
    let companion = Companion::read(&std::fs::read(&path).unwrap());
    assert_eq!((companion.exports.len(), companion.checked.len()), (1, 0));
    let public = |name: &str| companion.types.iter().any(|(public, _)| public == name);
    assert!(public("readAt") && public("writeAll") && !public("input_chunks"));

    for libraries in [vec![(path, hash)], Vec::new()] {
        folder.write("main.ken", COPIES);
        let mut command = folder.ken();
        for (companion, hash) in &libraries {
            command.arg("--import-library").arg(companion).arg(hash);
        }
        let profile = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
        let paths = ["main.ken", "out"].map(|name| folder.path(name));
        let built = command.args(paths).arg(profile).output().unwrap();
        assert!(built.status.success(), "{built:?}");
        std::fs::write(folder.path("input"), b"8 octets").unwrap();
        let mut program = std::process::Command::new(folder.path("out/ken-starter"));
        let run = program.current_dir(folder.path("")).output().unwrap();
        assert_eq!(run.status.code(), Some(0), "{run:?}");
        assert_eq!(std::fs::read(folder.path("output")).unwrap(), b"8 octets");
        std::fs::remove_file(folder.path("output")).unwrap();
        std::fs::remove_dir_all(folder.path("out")).unwrap();
    }
}

/// Copies the first eight octets of `input` to `output`.
const COPIES: &str = r#"program capabilities FS AFull

import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Buffer (BufferHandle, MkBufferWindow)
import Capability.System.IO (readAt, writeAll)
import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk,
    ResourceBracketResult, withBuffer, withResource)

const File : Type = Resource ResourceKind.FsHandle
const Body : Type = ResourceBodyResult Unit Unit
const Closed : Type = ResourceBracketResult Unit Unit
const good : Body = ResourceBodyOk Unit Unit MkUnit
const bad : Body = ResourceBodyErr Unit Unit MkUnit

proc copy (input : File) (output : File) (buffer : BufferHandle)
    : HostIO AFull Body visits [FS] =
  host_bind AFull (Result ResourceError ReadProgress) Body
    (readAt AFull input (0 : Int) buffer (MkBufferWindow (0 : Int) (8 : Int)))
    (λread. match read {
      Err _ ↦ host_pure AFull Body bad;
      Ok progress ↦ match progress {
        ReadProgress.ReadEof ↦ host_pure AFull Body bad;
        ReadProgress.ReadSome span _ ↦
          host_bind AFull (Result ResourceError Unit) Body
            (writeAll AFull output (0 : Int) buffer span)
            (λwritten.
              host_pure AFull Body (match written { Err _ ↦ bad; Ok _ ↦ good })) } })

proc into (input : File) (output : File) : HostIO AFull Body visits [FS] =
  host_bind AFull (Result ResourceError Closed) Body
    (withBuffer AFull Unit Unit (8 : Int) (copy input output))
    (λo. host_pure AFull Body
      (match o { Ok (ResourceBracketOk _) ↦ good; Ok _ ↦ bad; Err _ ↦ bad }))

proc from (cap : Cap AFull) (input : File) : HostIO AFull Body visits [FS] =
  host_bind AFull (Result FileError Closed) Body
    (withResource AFull Unit Unit cap (bytes_encode "output")
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate) (into input))
    (λo. host_pure AFull Body
      (match o { Ok (ResourceBracketOk _) ↦ good; Ok _ ↦ bad; Err _ ↦ bad }))

proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    host_bind AFull (Result FileError Closed) ExitCode
      (withResource AFull Unit Unit cap (bytes_encode "input")
        ResourceOpenMode.ResourceRead (from cap))
      (λo. host_pure AFull ExitCode (match o {
        Ok (ResourceBracketOk _) ↦ ExitCode.Success;
        Ok _ ↦ ExitCode.Failure 82;
        Err _ ↦ ExitCode.Failure 81 })) }
"#;

/// Section 6, step 4: a public name can be any that a source finds in the prelude.
#[test]
fn a_public_name_points_to_a_declaration_that_the_prelude_gives() {
    let text = "export Bool, True, False\npub fn flag (n : Int) : Bool = leq_int n (5 : Int)\n";
    let mut library = Library::new("T", text, &["flag"], &[]);
    let whole = library.companion();
    let names = whole.types.iter().map(|(name, _)| name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["Bool", "False", "True"]);
    let program = "import T (flag, Bool as Truth, True as Yes)
fn picked (b : Truth) : Int = match b { True ↦ (1 : Int); False ↦ (2 : Int) }
fn answer (n : Int) : Int = add_int (picked (flag n)) (picked Yes)\n";
    let folder = Folder::new(&[]);
    answers(&folder, program, &[library.pinned()], "2\n3\n");
    std::fs::remove_dir_all(folder.path("out")).unwrap();
    let shape = "unsupported export shape or shape mismatch";
    // No such declaration, and one that the prelude keeps to itself.
    for name in ["Bohl", "ctor_0"] {
        let mut changed = whole.clone();
        let (_, symbol) = &mut changed.types[0];
        let at = symbol.len() - 4 - 8;
        symbol.truncate(at);
        put(symbol, name);
        library.rewrite(&changed);
        let error = refusal(&folder, program, &[library.pinned()]);
        has(
            &error,
            &[
                "E0093",
                shape,
                "type table, Bool: the prelude gives no program",
            ],
        );
    }
}

/// A library that is a module of the catalog itself declares what another one was built
/// with. Either can come first, though the program's catalog has the source too.
#[test]
fn a_library_that_is_a_module_shares_its_own_types() {
    let t = "export MkOwn\npub data Own = MkOwn Int\npub record Twin { a : Int, b : Int }
pub fn own (n : Int) : Own = MkOwn n
pub fn both (n : Int) : Twin = { a = n, b = (1 : Int) }\n";
    let b = "import T (Own, MkOwn, Twin)
pub fn good (o : Own) (p : Twin) : Int = match o { MkOwn n ↦ add_int n (add_int p.a p.b) }\n";
    let built = Folder::new(&[("T", t)]);
    let made = built
        .ken()
        .args(["--library", "own", "both"])
        .args(["catalog/packages/T.ken", "lib"].map(|name| built.path(name)))
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let lines = String::from_utf8(made.stdout).unwrap();
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();
    let first = (built.path("lib/T.kenlib"), hash);
    let other = Library::new("B", b, &["good"], &[("T", t)]);
    let second = other.pinned();
    let program = "import T (Own, MkOwn, Twin, own, both)\nimport B (good)
fn named (p : Twin) : Int = p.b
fn answer (n : Int) : Int =
  add_int (named (both n)) (add_int (good (own n) (both n)) (good (MkOwn n) { a = n, b = n }))\n";
    let folder = Folder::new(&[("T", t)]);
    for order in [[&first, &second], [&second, &first]] {
        answers(&folder, program, &order.map(Clone::clone), "17\n42\n");
        std::fs::remove_dir_all(folder.path("out")).unwrap();
    }
}
