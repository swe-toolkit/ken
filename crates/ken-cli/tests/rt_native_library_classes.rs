//! LANG-NATIVE-LIBRARY-CLASSES: classes and their instances across the boundary of a
//! compiled library.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 4.1, 6
//! and 7.2; `spec/30-surface/33-declarations.md` sections 5.3 and 5.5; and the cases of
//! `conformance/runtime/seed-native-library-classes-and-instances.md`.
//!
//! **Promise classes.** That a program answers the same with a library and with its source,
//! that no program has two instances of one class for one type, that an export states each
//! effect that it performs, and that an assumption is new to a program unless a module that
//! it imports makes it, are durable invariants. The kinds and contents of the entries are
//! normative compatibility vectors, written here from the text of section 2.2 alone.
//!
//! **MEASURED:** standard output of the linked program and of the build from source; the
//! text of each refusal; the declaration table. **CLAIMED:** what the program finds for a
//! class and a type is what the library was checked with. **GAP:** the listed modules. The
//! rows with the catalog's `Ord` are in `cat_rt_native_library_classes`.
//!
//! The rows from `a_program_finds_a_librarys_own_instance` on are of
//! LANG-NATIVE-LIBRARY-INSTANCES: the instances that a library declares itself. **MEASURED:**
//! what the program answers with the library and from source, the builder's notes and the
//! second table. **CLAIMED:** a program finds each public instance that it finds from source,
//! or the builder has said which it does not find. **GAP:** the listed shapes.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::path::PathBuf;

use native_library::*;

const BEFORE: &str = "pub class Before a { before : a → a → Bool }
instance Before Int { before = leq_int }
";

const FIRST: &str = "import Some.Before (Before)
pub fn first (a : Type) (d : Before a) (x : a) (y : a) : a =
  match d.before x y { True ↦ x; False ↦ y }
";

const SHOWS: &str = "pub class Shows a { shows : a → Int ; twice : a → Int }
pub fn shown (a : Type) (d : Shows a) (x : a) : Int = add_int (d.shows x) (d.twice x)
";

/// One instance, which adds `more`.
fn rank(more: &str) -> String {
    format!(
        "pub class Rank a {{ rank : a → Int }}
instance Rank Int {{ rank = λn. add_int n ({more} : Int) }}
pub fn ranked (a : Type) (d : Rank a) (x : a) : Int = d.rank x
"
    )
}

/// The class stands in the body alone.
const USES_RANK: &str = "import Some.Rank (Rank_instance_Int, ranked)
pub fn r (n : Int) : Int = ranked Int Rank_instance_Int n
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

/// AC-1. A function over a class of a module, with the module's instance and with one that
/// the program declares.
#[test]
fn a_function_over_a_class_of_a_module_takes_every_instance() {
    let program = "import T (first)
import Some.Before (Before, Before_instance_Int)
data Turned = Turn Int
fn of (t : Turned) : Int = match t { Turn n ↦ n }
instance Before Turned { before = λx. λy. leq_int (of y) (of x) }
fn answer (n : Int) : Int = add_int
  (mul_int (first Int Before_instance_Int n (5 : Int)) (10 : Int))
  (of (first Turned Before_instance_Turned (Turn n) (Turn (5 : Int))))
";
    both_answer(
        &[("T", FIRST, &["first"])],
        &[("Some/Before", BEFORE)],
        program,
        &[(&["3", "8"], "35\n58\n")],
    );
}

/// AC-1. A class of the library's own: the program names it, declares instances of it, one
/// with a premise, and `where` finds them.
#[test]
fn a_program_declares_instances_of_a_librarys_class() {
    let program = "import L (Shows, shown)
data Colour = Red | Blue Int
instance Shows Colour {
  shows = λc. match c { Red ↦ (1 : Int); Blue n ↦ n };
  twice = λc. (100 : Int) }
data Held a = Hold a
instance Shows (Held a) where Shows a {
  shows = λh. match h { Hold x ↦ add_int (d.shows x) (1000 : Int) };
  twice = λh. (0 : Int) }
fn held (n : Int) : Int where Shows (Held Colour) = d.shows (Hold Colour (Blue n))
fn answer (n : Int) : Int = add_int (shown Colour Shows_instance_Colour (Blue n)) (held n)
";
    both_answer(
        &[("L", SHOWS, &["shown", "Shows"])],
        &[],
        program,
        &[(&["3", "8"], "1106\n1116\n")],
    );
}

/// AC-2 of LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON. The library's functions recur and
/// hand on the dictionary of a class with a function and a value; the program compiles them
/// for an instance of its own (49 section 6).
#[test]
fn a_library_sorts_by_a_programs_instance_of_a_class_with_two_fields() {
    let library = "pub class Before a { before : a → a → Bool ; last : a }
fn put (a : Type) (d : Before a) (x : a) (xs : List a) : List a = match xs {
  Nil ↦ Cons a x (Nil a);
  Cons y ys ↦ match d.before x y { True ↦ Cons a x (Cons a y ys); False ↦ Cons a y (put a d x ys) } }
pub fn sorted (a : Type) (d : Before a) (xs : List a) : List a =
  match xs { Nil ↦ Cons a d.last (Nil a); Cons y ys ↦ put a d y (sorted a d ys) }
";
    let program = "import L (Before, sorted)
data Turned = Turn Int
fn of (t : Turned) : Int = match t { Turn n ↦ n }
instance Before Turned { before = λx y. leq_int (of y) (of x) ; last = Turn 1 }
fn weigh (xs : List Turned) (w : Int) : Int =
  match xs { Nil ↦ 0; Cons x r ↦ add_int (mul_int w (of x)) (weigh r (mul_int w (10 : Int))) }
fn answer (n : Int) : Int = weigh (sorted Turned Before_instance_Turned
  (Cons Turned (Turn 5) (Cons Turned (Turn n) (Cons Turned (Turn 6) (Nil Turned))))) 1
";
    // 6, 5, 3, 1 and 8, 6, 5, 1, the first one last in the number.
    both_answer(
        &[("L", library, &["sorted", "Before"])],
        &[],
        program,
        &[(&["3", "8"], "1356\n1568\n")],
    );
}

/// AC-4 and section 2.2: the entries themselves. A private class has one too, so nobody
/// takes it for a record, and its values keep the names of their fields.
#[test]
fn a_class_and_an_instance_have_entries_and_no_place_among_the_records() {
    let library = "class Marks a { const size : Int ; fn mark : a → Int ; plain : a }
instance Marks Int { size = 7 ; mark = λn. n ; plain = 1 }
pub fn marked (a : Type) (d : Marks a) (x : a) : Int = add_int d.size (d.mark x)
pub fn seven (n : Int) : Int = marked Int Marks_instance_Int n
";
    let built = Library::new("L", library, &["marked", "seven"], &[]);
    let companion = built.companion();
    assert!(companion.records.is_empty() && companion.types.is_empty());
    let entry = |kind: &str| {
        let mut entries = companion
            .declarations
            .iter()
            .filter(|entry| entry.kind == kind);
        let entry = entries.next().unwrap();
        assert!(entries.next().is_none(), "one {kind}");
        entry
    };
    let mut fields = 3u64.to_be_bytes().to_vec();
    for (name, mark) in [("size", 1u64), ("mark", 2), ("plain", 0)] {
        put(&mut fields, name);
        // The mark, and a row without a label.
        fields.extend([mark, 0, 0].map(u64::to_be_bytes).concat());
    }
    assert_eq!(entry("class").content, fields);
    // No parameter, a head that the type states, and three empty rows.
    let rows = [0u64, 0, 3, 0, 0, 0].map(u64::to_be_bytes);
    assert_eq!(entry("instance").content, rows.concat());

    // The program cannot name the class, and reads a value of it by the names.
    let program = "import L (seven)\nfn answer (n : Int) : Int = seven n\n";
    answers(&Folder::new(&[]), program, &[built.pinned()], "10\n15\n");
}

/// Section 4.1. A class is an export by its own name, one without fields too.
#[test]
fn a_public_class_is_an_export() {
    let library = "pub class Marker a { }
pub class Named a { name : a → Int }
instance Named Int { name = λn. n }
";
    let built = Library::new("L", library, &["Marker", "Named"], &[]);
    let mut companion = built.companion();
    let types = companion.types.iter().map(|(name, _)| name.as_str());
    assert_eq!(types.collect::<Vec<_>>(), ["Marker", "Named"]);
    assert_eq!(entry(&mut companion, "class", "Marker").content, class(&[]));
    let named = entry(&mut companion, "class", "Named");
    assert_eq!(named.content, class(&[("name", 0)]));
    let program = "import L (Marker, Named)
data Own = Mine
instance Marker Own { }
instance Named Own { name = λo. (4 : Int) }
fn named (a : Type) (d : Named a) (_ : Marker a) (x : a) : Int = d.name x
fn answer (n : Int) : Int = add_int n (named Own Named_instance_Own Marker_instance_Own Mine)
";
    answers(&Folder::new(&[]), program, &[built.pinned()], "7\n12\n");
}

/// Section 6, steps 3 and 4. The library and the program were checked with two versions of
/// a module that declares an instance. Equal versions answer as from source.
#[test]
fn a_library_with_another_version_of_an_instance_is_refused() {
    let program = "import Some.Rank (Rank_instance_Int, ranked)
import T (r)
fn answer (n : Int) : Int = add_int (r n) (ranked Int Rank_instance_Int n)
";
    let libraries: &[(&str, &str, &[&str])] = &[("T", USES_RANK, &["r"])];
    let same = rank("1000");
    let (_, built) = both_answer(
        libraries,
        &[("Some/Rank", &same)],
        program,
        &[(&["3", "8"], "2006\n2016\n")],
    );
    let other = Folder::new(&[("Some/Rank", &rank("1"))]);
    let error = refusal(&other, program, &[built[0].pinned()]);
    let reason = "the library was built with another Some.Rank.Rank_instance_Int than this \
                  program has";
    has(&error, &["E0093", "decl:T::r", reason]);
}

/// The same with two libraries, and a program that knows nothing of the module. The instance
/// has one name in both, so the comparison of declarations refuses it, and not the one for
/// two instances.
#[test]
fn two_libraries_with_two_versions_of_an_instance_are_refused() {
    let again = USES_RANK.replace(" r ", " s ");
    let first = Library::new("A", USES_RANK, &["r"], &[("Some/Rank", &rank("1"))]);
    let second = |more| Library::new("B", &again, &["s"], &[("Some/Rank", &rank(more))]);
    let program = "import A (r)
import B (s)
fn answer (n : Int) : Int = add_int (r n) (s n)
";
    let equal = second("1");
    let same = [first.pinned(), equal.pinned()];
    answers(&Folder::new(&[]), program, &same, "8\n18\n");
    let differs = second("2");
    let other = [first.pinned(), differs.pinned()];
    let error = refusal(&Folder::new(&[]), program, &other);
    let reason = "the library was built with another Some.Rank.Rank_instance_Int than the \
                  library A has";
    has(&error, &["E0093", "decl:B::s", reason]);
}

/// `33 §5.3`: an instance can stand in the module of its type. The program and the library
/// share it from there too.
#[test]
fn an_instance_in_the_module_of_its_type_is_shared() {
    let kind = "import Some.Rank (Rank)
pub data Kind = One | Two
export One, Two
instance Rank Kind { rank = λk. match k { One ↦ (1 : Int); Two ↦ (2 : Int) } }
";
    let library = "import Some.Kind (Kind, One, Rank_instance_Kind)
import Some.Rank (ranked)
pub fn one (n : Int) : Int = add_int n (ranked Kind Rank_instance_Kind One)
";
    let program = "import Some.Kind (Kind, Two, Rank_instance_Kind)
import Some.Rank (ranked)
import T (one)
fn answer (n : Int) : Int = add_int (one n) (ranked Kind Rank_instance_Kind Two)
";
    both_answer(
        &[("T", library, &["one"])],
        &[("Some/Rank", &rank("1")), ("Some/Kind", kind)],
        program,
        &[(&["3", "8"], "6\n11\n")],
    );
}

/// Section 6, step 4. An attached proof has a name after what it is about, and can stand in
/// another module, as an instance can. The path of either is still compared where the
/// program has the module.
#[test]
fn a_proof_in_another_module_than_its_subject_is_shared() {
    let base = "pub fn twice (n : Int) : Int = add_int n n\n";
    let facts = "import Some.Base (twice)
export twice
pub proof fixed for twice (n : Int) : Equal Int (twice n) (twice n) = Refl
pub data Kind = One | Two
export One, Two
pub class Runs a { run : a → Int ; same : (x : a) → Equal Int (run x) (run x) }
instance Runs Int { run = twice ; same = λx. twice::fixed x }
pub fn ran (a : Type) (d : Runs a) (x : a) : Int = d.run x
";
    let moved = "import Some.Facts (Runs)
pub data Mine = Own
theorem itself (n : Int) : Equal Int n n = Refl
instance Runs Mine { run = λm. (7 : Int) ; same = λm. itself (7 : Int) }
export Own
";
    let library = "import Some.Facts (Runs_instance_Int, ran)
import Some.Moved (Mine, Own, Runs_instance_Mine)
pub fn r (n : Int) : Int = add_int (ran Int Runs_instance_Int n) (ran Mine Runs_instance_Mine Own)
";
    let program = "import Some.Facts (Runs_instance_Int, ran)
import Some.Moved (Runs_instance_Mine)
import T (r)
fn answer (n : Int) : Int = add_int (r n) (ran Int Runs_instance_Int n)
";
    let modules = [
        ("Some/Base", base),
        ("Some/Facts", facts),
        ("Some/Moved", moved),
    ];
    let rows: &[(&[&str], &str)] = &[(&["3", "8"], "19\n39\n")];
    let (_, mut built) = both_answer(&[("T", library, &["r"])], &modules, program, rows);
    // The last part of the instance's name is that of the type.
    let path = |name: &'static str, path: &'static str| -> Change {
        Box::new(move |companion| {
            let mut modules = companion.declarations.iter_mut();
            let has_name = |entry: &Declaration| {
                let mut parts = entry.symbol.windows(name.len());
                entry.kind == "module" && parts.any(|part| part == name.as_bytes())
            };
            let entry = modules.find(|entry| has_name(entry)).unwrap();
            entry.content.clear();
            put(&mut entry.content, path);
        })
    };
    refused_after(
        &mut built[0],
        || Folder::new(&modules),
        program,
        vec![
            (
                path("fixed", "Some.Base"),
                "the library has it from the module Some.Base, and it is here from Some.Facts",
            ),
            (
                path("Runs_instance_Some", "Some.Facts"),
                "the library has it from the module Some.Facts, and it is here from Some.Moved",
            ),
        ],
    );
}

/// Section 6, step 4. In the one version of the module the instance is for `Int` by
/// another name, so no declaration of the two versions has the name of the other one's.
#[test]
fn two_instances_for_one_type_are_refused_whatever_their_names_are() {
    let named = rank("1").replace(
        "instance Rank Int",
        "pub def Weight = Int\ninstance Rank Weight",
    );
    let library = USES_RANK.replace("Rank_instance_Int", "Rank_instance_Weight");
    let built = Library::new("T", &library, &["r"], &[("Some/Rank", &named)]);
    let program = "import Some.Rank (Rank)
import T (r)
fn answer (n : Int) : Int = r n
";
    let there = Folder::new(&[("Some/Rank", &rank("1"))]);
    let error = refusal(&there, program, &[built.pinned()]);
    let reason = "T brings the instance Some.Rank.Rank Weight of the module Some.Rank, and there \
                  is the one of the module Some.Rank";
    has(&error, &["E0093", reason]);
}

/// `33 §5.5`: two instances of a class of propositions are equal, so the first one stays.
#[test]
fn a_second_instance_of_a_class_of_propositions_is_no_conflict() {
    let facts = "pub class Fact a { same : (x : a) → Equal a x x }
instance Fact Int { same = λx. Refl }
pub fn kept (a : Type) (d : Fact a) (n : Int) : Int = n
";
    let named = facts.replace(
        "instance Fact Int",
        "pub def Weight = Int\ninstance Fact Weight",
    );
    let library = "import Some.Fact (Fact_instance_Weight, kept)
pub fn r (n : Int) : Int = kept Int Fact_instance_Weight n
";
    let built = Library::new("T", library, &["r"], &[("Some/Fact", &named)]);
    let program = "import Some.Fact (Fact_instance_Int, kept)
import T (r)
fn answer (n : Int) : Int = add_int (r n) (kept Int Fact_instance_Int n)
";
    let there = Folder::new(&[("Some/Fact", facts)]);
    answers(&there, program, &[built.pinned()], "6\n16\n");
}

/// Section 6, step 4, and the seed `two-library-instance-conflict`. Each library brings an
/// instance of its own for one class and one type. Both have the class from `Some.Rank` and
/// the type from `Some.Kind`, and the two instances have two names, so no other comparison
/// refuses the second one. The control is two libraries with the one instance: a declaration
/// that is shared is no second one.
#[test]
fn two_libraries_with_two_instances_for_one_type_are_refused() {
    let class = "pub class Rank a { rank : a → Int }
pub fn of (a : Type) (d : Rank a) (x : a) : Int = d.rank x
";
    let kind = "pub data Kind = One | Two\nexport One, Two\n";
    let instance = |head: &str, one: u32| {
        format!(
            "instance Rank {head} {{ rank = λk. match k {{ One ↦ ({one} : Int); Two ↦ (2 : Int) }} }}\n"
        )
    };
    // The class's module calls the type by a second name, which names its instance.
    let with_class = format!(
        "import Some.Kind (Kind, One, Two)\n{class}pub def Weight = Kind\n{}",
        instance("Weight", 10)
    );
    let with_type = format!("import Some.Rank (Rank)\n{kind}{}", instance("Kind", 200));
    let beside_the_class = [("Some/Kind", kind), ("Some/Rank", &*with_class)];
    let beside_the_type = [("Some/Kind", &*with_type), ("Some/Rank", class)];
    let library = |module: &str, function: &str, home: &str, name: &str, modules: &[_]| {
        let text = format!(
            "import Some.Kind (Kind, One)
import Some.Rank (of)
import {home} (Rank_instance_{name})
pub fn {function} (n : Int) : Int = add_int n (of Kind Rank_instance_{name} One)
"
        );
        Library::new(module, &text, &[function], modules)
    };
    let program = "import A (a)
import B (b)
fn answer (n : Int) : Int = add_int (a n) (b n)
";
    let first = library("A", "a", "Some.Rank", "Weight", &beside_the_class);
    let same = library("B", "b", "Some.Rank", "Weight", &beside_the_class);
    let pins = [first.pinned(), same.pinned()];
    answers(&Folder::new(&[]), program, &pins, "26\n36\n");

    let other = library("B", "b", "Some.Kind", "Kind", &beside_the_type);
    let error = refusal(
        &Folder::new(&[]),
        program,
        &[first.pinned(), other.pinned()],
    );
    let reason = "B brings the instance Some.Rank.Rank Kind of the module Some.Kind, and there \
                  is the one of the module Some.Rank";
    has(&error, &["E0093", reason]);
}

/// Section 6, step 4. One instance in two modules: in one version it stands with the class,
/// in the other with the type. It has one name in both, so the comparison of the modules
/// refuses it, and not the one for two instances.
#[test]
fn two_libraries_with_an_instance_from_two_modules_are_refused() {
    let class = "pub class Rank a { rank : a → Int }
pub fn of (a : Type) (d : Rank a) (x : a) : Int = d.rank x
";
    let kind = "pub data Kind = One | Two\nexport One, Two\n";
    let instance =
        "instance Rank Kind { rank = λk. match k { One ↦ (1 : Int); Two ↦ (2 : Int) } }\n";
    let with_class = format!("import Some.Kind (Kind, One, Two)\n{class}{instance}");
    let with_type = format!("import Some.Rank (Rank)\n{kind}{instance}");
    let user = |name: &str, home: &str| {
        format!(
            "import Some.Kind (Kind, One)
import Some.Rank (of)
import {home} (Rank_instance_Kind)
pub fn {name} (n : Int) : Int = add_int n (of Kind Rank_instance_Kind One)
"
        )
    };
    let first = Library::new(
        "A",
        &user("a", "Some.Rank"),
        &["a"],
        &[("Some/Kind", kind), ("Some/Rank", &with_class)],
    );
    let second = Library::new(
        "B",
        &user("b", "Some.Kind"),
        &["b"],
        &[("Some/Kind", &with_type), ("Some/Rank", class)],
    );
    let program = "import A (a)
import B (b)
fn answer (n : Int) : Int = add_int (a n) (b n)
";
    let pins = [first.pinned(), second.pinned()];
    let error = refusal(&Folder::new(&[]), program, &pins);
    let parts = [
        "Rank_instance_Some::Kind::Kind",
        "the library has it from the module Some.Kind, and it is here from Some.Rank",
    ];
    has(&error, &["E0093", parts[0], parts[1]]);
}

/// Section 6, step 4. The first library brings the record in the body of an instance and
/// cannot say how its fields are called. The second one has it in a type and says it.
#[test]
fn a_record_that_a_library_brought_in_a_body_is_described_by_the_next_one() {
    let point = "pub record Point { x : Int, y : Int }
pub class Rank a { rank : a → Int }
fn far (n : Int) : Point = { x = n, y = 1 }
instance Rank Int { rank = λn. sub_int (far n).x (far n).y }
pub fn ranked (a : Type) (d : Rank a) (x : a) : Int = d.rank x
";
    let body = "import Some.Point (Rank_instance_Int, ranked)
pub fn b (n : Int) : Int = ranked Int Rank_instance_Int n
";
    let ty = "import Some.Point (Point)
pub fn point (n : Int) : Point = { x = n, y = 10 }
";
    let program = "import B (b)
import C (point)
fn answer (n : Int) : Int = add_int (b n) (add_int (point n).x (point n).y)
";
    both_answer(
        &[("B", body, &["b"]), ("C", ty, &["point"])],
        &[("Some/Point", point)],
        program,
        &[(&["3", "8"], "15\n25\n")],
    );
}

const ACTS: &str = "import Capability.Console.Text (write)
import Capability.Process.Exit (host_console)
class Acts a { proc go : Int →[Console] HostIO FullAccess (Result IOError Unit) ; size : Int }
proc say (n : Int) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b\"say\\n\")
instance Acts Bool { go = say ; size = 7 }
";

/// AC-3a. `big` reads only the number of an instance that also acts, through a function
/// over the class.
#[test]
fn a_function_that_reads_a_pure_field_of_an_acting_instance_is_an_export() {
    let library = format!(
        "{ACTS}fn size_of (a : Type) (d : Acts a) : Int = d.size
pub fn big (n : Int) : Int = add_int n (size_of Bool Acts_instance_Bool)
"
    );
    let program = "import J (big)\nfn answer (n : Int) : Int = big n\n";
    let rows: &[(&[&str], &str)] = &[(&["3", "8"], "10\n15\n")];
    let (_, built) = both_answer(&[("J", &library, &["big"])], &[], program, rows);
    let companion = built[0].companion();
    let instance = companion
        .declarations
        .iter()
        .find(|entry| entry.kind == "instance");
    let mut rows = [0u64, 0, 2, 1].map(u64::to_be_bytes).concat();
    put(&mut rows, "Console");
    rows.extend(0u64.to_be_bytes());
    assert_eq!(instance.unwrap().content, rows);
    // The class says it of the field: its mark and a row of one label. The other has neither.
    let mut class = 2u64.to_be_bytes().to_vec();
    put(&mut class, "go");
    class.extend([3u64, 0, 1].map(u64::to_be_bytes).concat());
    put(&mut class, "Console");
    put(&mut class, "size");
    class.extend([0u64, 0, 0].map(u64::to_be_bytes).concat());
    let entry = companion
        .declarations
        .iter()
        .find(|entry| entry.kind == "class");
    assert_eq!(entry.unwrap().content, class);
}

/// A class of a library releases in the program what it releases in the source: a `fn` that
/// reads the field is refused, and a `proc` that states the effect is not, whether the field
/// is marked or not.
#[test]
fn a_librarys_class_releases_the_row_of_a_field_in_the_program() {
    for mark in ["proc ", ""] {
        let library = format!(
            "pub class Acts a {{ {mark}go : Int →[Console] Int ; size : Int }}
pub fn size_of (a : Type) (d : Acts a) : Int = d.size
"
        );
        let library = Library::new("J", &library, &["Acts", "size_of"], &[]);
        let program = |head: &str, visits: &str, body: &str| {
            format!(
                "import J (Acts, size_of)
{head} reads (t : Acts Bool) (n : Int) : Int{visits} = {body}
fn answer (n : Int) : Int = n
"
            )
        };
        let folder = Folder::new(&[]);
        for body in ["t.go n", "t.1 n"] {
            let error = refusal(&folder, &program("fn", "", body), &[library.pinned()]);
            has(&error, &["E0038", "EffectEscapes in 'reads': Console"]);
            let paid = program("proc", " visits [Console]", body);
            answers(&Folder::new(&[]), &paid, &[library.pinned()], "3\n8\n");
        }
        let pure = program("fn", "", "size_of Bool t");
        answers(&Folder::new(&[]), &pure, &[library.pinned()], "3\n8\n");
    }
}

/// A class of the same shape that says nothing of an effect. The kernel takes an instance of
/// `Acts` for one of it, so a function that reads `go` from it passes for a pure one in the
/// source. Only the walk through the body sees what it runs.
const QUIET: &str =
    "class Quiet a { fn go : Int → HostIO FullAccess (Result IOError Unit) ; size : Int }
";

/// The other half: the same instance behind a name whose field `go` is run. The source check
/// refuses it by the class, and the walk through the body if the class does not say it.
#[test]
fn a_function_that_runs_an_acting_field_is_no_pure_export() {
    let refused = |class: &str| {
        let library = format!(
            "{ACTS}{QUIET}const alias : {class} Bool = Acts_instance_Bool
pub fn sly (n : Int) : HostIO FullAccess (Result IOError Unit) = (alias).go n
"
        );
        let built = Library::attempt(&Folder::new(&[]), "J", &library, &["sly"], &[]);
        assert_eq!(built.status.code(), Some(1), "{built:?}");
        String::from_utf8(built.stderr).unwrap()
    };
    has(
        &refused("Acts"),
        &["E0038", "EffectEscapes in 'sly': Console"],
    );
    let reason = "library export sly: its body reaches the effect Console, which its row does \
                  not state";
    has(&refused("Quiet"), &["E0092", reason]);
}

/// LANG-NATIVE-LIBRARY-EFFECT-CHECK-MISSES-A-DICTIONARY-IN-A-PAIR. The instance stands
/// behind other values in a pair, so its first field has a later place there: as a constant,
/// as an argument, behind two and three values, and in a pair that a function makes, which
/// can be one of the program. The class says nothing of the effect, so the source passes.
#[test]
fn an_instance_behind_other_values_does_not_hide_what_it_does() {
    let io = "HostIO FullAccess (Result IOError Unit)";
    let refused = |declarations: &str| {
        let library = format!("{ACTS}{QUIET}{}", declarations.replace("IO", io));
        let built = Library::attempt(&Folder::new(&[]), "J", &library, &["sly"], &[]);
        let error = String::from_utf8(built.stderr).unwrap();
        assert_eq!(built.status.code(), Some(1), "{declarations}: {error}");
        let reason = "library export sly: its body reaches the effect Console, which its row \
                      does not state";
        has(&error, &["E0092", reason]);
    };
    for declarations in [
        "const both : (k : Int) × Quiet Bool = (1, Acts_instance_Bool)
pub fn sly (n : Int) : IO = (both.2).go n
",
        "fn run (p : (k : Int) × Quiet Bool) (n : Int) : IO = (p.2).go n
pub fn sly (n : Int) : IO = run (1, Acts_instance_Bool) n
",
        "const both : (j : Int) × ((k : Int) × Quiet Bool) = (0, (1, Acts_instance_Bool))
pub fn sly (n : Int) : IO = ((both.2).2).go n
",
        "fn run (p : (i : Int) × ((j : Int) × ((k : Int) × Quiet Bool))) (n : Int) : IO =
  (((p.2).2).2).go n
pub fn sly (n : Int) : IO = run (0, (1, (2, Acts_instance_Bool))) n
",
        "fn pair (d : Quiet Bool) : (k : Int) × Quiet Bool = (1, d)
pub fn sly (n : Int) : IO = ((pair Acts_instance_Bool).2).go n
",
        "pub fn sly (h : Quiet Bool → (k : Int) × Quiet Bool) (n : Int) : IO =
  ((h Acts_instance_Bool).2).go n
",
    ] {
        refused(declarations);
    }
}

/// The honest library beside it builds, and a program that has its companion without the
/// effect is refused.
#[test]
fn an_instance_behind_another_value_acts_with_its_effect_stated() {
    let library = format!(
        "{ACTS}const both : (k : Int) × Acts Bool = (1, Acts_instance_Bool)
pub proc sly (n : Int) : HostIO FullAccess (Result IOError Unit) visits [Console] = (both.2).go n
"
    );
    let program = "import J (sly)
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode (sly (1 : Int))
    (λ_. host_pure FullAccess ExitCode ExitCode.Success)
";
    let rows: &[(&[&str], &str)] = &[(&[], "say\n")];
    let (_, mut built) = both_answer(&[("J", &library, &["sly"])], &[], program, rows);
    let library = &mut built[0];
    let mut companion = library.companion();
    // No own effect, none in a type, and no data type.
    entry(&mut companion, "effects", "sly").content = [0u64; 3].map(u64::to_be_bytes).concat();
    library.rewrite(&companion);
    let error = refusal(&Folder::new(&[]), program, &[library.pinned()]);
    let reason = "its body reaches the effect Console, which its row does not state";
    has(&error, &["E0093", reason]);
}

/// A pure export reads the number of an instance that also acts: behind another value, as a
/// constant and as an argument; and where the number comes first, beside the read of a
/// class with one field, which no instance of two fields can be.
#[test]
fn a_pure_field_of_an_instance_behind_another_value_is_read_without_an_effect() {
    let library = format!(
        "{ACTS}const both : (k : Int) × Acts Bool = (1, Acts_instance_Bool)
fn of_pair (p : (k : Int) × Acts Bool) : Int = (p.2).size
class Later a {{ size : Int ; proc go : Int →[Console] HostIO FullAccess (Result IOError Unit) }}
instance Later Bool {{ size = 100 ; go = say }}
class Tag a {{ tag : a → Int }}
instance Tag Int {{ tag = λn. n }}
fn later (a : Type) (d : Later a) : Int = d.size
fn tagged (a : Type) (t : Tag a) (x : a) : Int = t.tag x
pub fn constant (n : Int) : Int = add_int n ((both.2).size)
pub fn argument (n : Int) : Int = add_int n (of_pair (1, Acts_instance_Bool))
pub fn beside (n : Int) : Int =
  add_int (later Bool Later_instance_Bool) (tagged Int Tag_instance_Int n)
"
    );
    let exports = ["constant", "argument", "beside"];
    let program = "import J (constant, argument, beside)
fn answer (n : Int) : Int = add_int (beside n) (add_int (constant n) (argument n))
";
    let rows: &[(&[&str], &str)] = &[(&["3", "8"], "123\n138\n")];
    both_answer(&[("J", &library, &exports)], &[], program, rows);
}

const ASSUMES: &str = "pub class Even a { half : a → Int ; same : (x : a) → Equal a x x }
pub axiom trusted : (x : Int) → Equal Int x x
pub theorem reused : (x : Int) → Equal Int x x = trusted
instance Even Int { half = λn. div_int n (2 : Int) ; same = trusted }
pub fn halved (a : Type) (d : Even a) (x : a) : Int = d.half x
";

/// Section 6, step 3. An assumption of a module that the program imports is the program's
/// own. A body can lead to it through an instance and through a theorem alone.
#[test]
fn an_assumption_that_the_program_makes_itself_is_reported_and_not_refused() {
    let through_instance = "import Some.Even (Even_instance_Int, halved)
pub fn h (n : Int) : Int = halved Int Even_instance_Int n
";
    let through_theorem = "import Some.Even (reused)
data Kept : Type where { Keep : (n : Int) → Equal Int n n → Kept }
pub fn h (n : Int) : Int = match Keep n (reused n) { Keep m _ ↦ div_int m (2 : Int) }
";
    let modules: &[(&str, &str)] = &[("Some/Even", ASSUMES)];
    let without = "import T (h)\nfn answer (n : Int) : Int = h n\n";
    let with = format!("import Some.Even (Even)\n{without}");
    for text in [through_instance, through_theorem] {
        let library = Library::new("T", text, &["h"], modules);
        let folder = Folder::new(modules);
        let error = refusal(&folder, without, &[library.pinned()]);
        has(
            &error,
            &[
                "E0093",
                "assumption refused: decl:T::h rests on decl:source::Some::Even::trusted",
                "which nobody proved; a program that imports Some.Even assumes it itself",
            ],
        );
        answers(&folder, &with, &[library.pinned()], "1\n4\n");
        let report = std::fs::read_to_string(folder.path("out/library-trust.txt")).unwrap();
        has(&report, &["assumes decl:source::Some::Even::trusted"]);
    }
}

/// A program that has the module in another version is not told to import it.
#[test]
fn an_assumption_that_the_programs_module_does_not_make_is_refused_as_such() {
    let theorem = "import Some.Even (reused)
data Kept : Type where { Keep : (n : Int) → Equal Int n n → Kept }
pub fn h (n : Int) : Int = match Keep n (reused n) { Keep m _ ↦ m }
";
    let library = Library::new("T", theorem, &["h"], &[("Some/Even", ASSUMES)]);
    let program = "import Some.Even (Other)
import T (h)
fn answer (n : Int) : Int = h n
";
    let folder = Folder::new(&[("Some/Even", "pub data Other = Another\n")]);
    let error = refusal(&folder, program, &[library.pinned()]);
    has(
        &error,
        &[
            "assumption refused: decl:T::h rests on decl:source::Some::Even::trusted",
            "nobody proved; the module Some.Even of this program does not have it",
        ],
    );
    assert!(!error.contains("assumes it itself"), "{error}");
}

/// The same, by identity: an assumption of the library's own with the saved name of one
/// that the program makes is another one.
#[test]
fn an_assumption_with_the_name_of_the_programs_one_stays_refused() {
    let library = "module Some.Even {
pub axiom trusted : (x : Int) → Equal Int x x
}
data Kept : Type where { Keep : (n : Int) → Equal Int n n → Kept }
pub fn h (n : Int) : Int = match Keep n (Some.Even.trusted n) { Keep m _ ↦ m }
";
    let library = Library::new("T", library, &["h"], &[]);
    let folder = Folder::new(&[("Some/Even", ASSUMES)]);
    let program = "import Some.Even (Even)\nimport T (h)\nfn answer (n : Int) : Int = h n\n";
    let error = refusal(&folder, program, &[library.pinned()]);
    has(&error, &["assumption refused", "which nobody proved"]);
    assert!(!error.contains("assumes it itself"), "{error}");
}

type Change = Box<dyn Fn(&mut Companion)>;

/// Each companion has its own hash as the pin.
#[track_caller]
fn refused_after(
    library: &mut Library,
    folder: impl Fn() -> Folder,
    program: &str,
    changes: Vec<(Change, &str)>,
) {
    let whole = library.companion();
    for (change, reason) in changes {
        let mut changed = whole.clone();
        change(&mut changed);
        library.rewrite(&changed);
        let error = refusal(&folder(), program, &[library.pinned()]);
        has(&error, &["E0093", reason]);
    }
    library.rewrite(&whole);
    let output = folder().build(program, &[library.pinned()]);
    assert!(output.status.success(), "{output:?}");
}

/// The entry of this kind whose symbol ends in `name`.
fn entry<'c>(companion: &'c mut Companion, kind: &str, name: &str) -> &'c mut Declaration {
    let mut entries = companion.declarations.iter_mut();
    let is_it = |entry: &Declaration| entry.kind == kind && entry.symbol.ends_with(name.as_bytes());
    entries.find(|entry| is_it(entry)).unwrap()
}

/// The content of a class whose fields release nothing.
fn class(fields: &[(&str, u64)]) -> Vec<u8> {
    let mut out = (fields.len() as u64).to_be_bytes().to_vec();
    for (name, mark) in fields {
        put(&mut out, name);
        out.extend([*mark, 0, 0].map(u64::to_be_bytes).concat());
    }
    out
}

/// Section 6, step 4, for an entry of the kind `class`.
#[test]
fn an_entry_of_a_class_that_does_not_fit_is_refused() {
    let module = "pub class Two a { fn one : a → Int ; other : a → Int }
instance Two Int { one = λn. n ; other = λn. n }
pub fn both (a : Type) (d : Two a) (x : a) : Int = add_int (d.one x) (d.other x)
";
    let text = "import Some.Two (Two, both)
pub fn f (a : Type) (d : Two a) (x : a) : Int = both a d x
";
    let mut library = Library::new("T", text, &["f"], &[("Some/Two", module)]);
    let set = |fields: &'static [(&'static str, u64)]| -> Change {
        Box::new(move |companion| entry(companion, "class", "Two").content = class(fields))
    };
    // The first field as it is, and the second with another release, up to a label.
    let releasing = |release: &'static [u64], label: &'static str| -> Change {
        Box::new(move |companion| {
            let mut content = class(&[("one", 2), ("other", 0)]);
            content.truncate(content.len() - 16);
            content.extend(release.iter().copied().flat_map(u64::to_be_bytes));
            if !label.is_empty() {
                put(&mut content, label);
            }
            entry(companion, "class", "Two").content = content;
        })
    };
    let as_record: Change = Box::new(|companion| {
        let symbol = entry(companion, "class", "Two").symbol.clone();
        companion
            .records
            .push((symbol, vec!["one".into(), "other".into()]));
    });
    let on_a_function: Change = Box::new(|companion| {
        let both = entry(companion, "effects", "f").symbol.clone();
        let class = entry(companion, "class", "Two");
        class.symbol = both;
        companion
            .declarations
            .sort_by_key(|entry| (entry.symbol.clone(), entry.kind.clone()));
    });
    let elsewhere: Change = Box::new(|companion| {
        let mut class = entry(companion, "class", "Two").clone();
        let end = class.symbol.len();
        class.symbol[end - 3..].copy_from_slice(b"Zoo");
        companion.declarations.push(class);
        let order = |entry: &Declaration| (entry.symbol.clone(), entry.kind.clone());
        companion.declarations.sort_by_key(order);
    });
    let program = "import T (f)
import Some.Two (Two_instance_Int)
fn answer (n : Int) : Int = f Int Two_instance_Int n
";
    refused_after(
        &mut library,
        || Folder::new(&[("Some/Two", module)]),
        program,
        vec![
            (set(&[("one", 2)]), "it has another number of fields"),
            (set(&[("one", 2), ("one", 0)]), "two fields have one name"),
            (set(&[("one", 2), ("other", 4)]), "4 is no mark of a field"),
            (
                set(&[("one", 0), ("other", 2)]),
                "the library was built with another Some.Two.Two than this program has",
            ),
            (
                set(&[("other", 2), ("one", 0)]),
                "the library was built with another Some.Two.Two than this program has",
            ),
            (
                releasing(&[0, 1], "Console"),
                "the library was built with another Some.Two.Two than this program has",
            ),
            (
                releasing(&[1], ""),
                "the library was built with another Some.Two.Two than this program has",
            ),
            (releasing(&[2], ""), "2 is no release of a field"),
            (as_record, "it is a class and stands in the field table"),
            (on_a_function, "it is no class"),
            (elsewhere, "no export of the library holds it"),
        ],
    );
}

/// Section 6, step 4, for an entry of the kind `instance`.
#[test]
fn an_entry_of_an_instance_that_does_not_fit_is_refused() {
    let library = format!(
        "{ACTS}fn size_of (a : Type) (d : Acts a) : Int = d.size
fn plain (n : Int) : Int = size_of Bool Acts_instance_Bool
pub fn big (n : Int) : Int = add_int n (plain n)
"
    );
    let mut library = Library::new("J", &library, &["big"], &[]);
    let set = |content: Vec<u64>| -> Change {
        let content = content
            .into_iter()
            .flat_map(u64::to_be_bytes)
            .collect::<Vec<_>>();
        Box::new(move |companion| {
            entry(companion, "instance", "Acts_instance_Bool").content = content.clone();
        })
    };
    let on_a_function: Change = Box::new(|companion| {
        let mut on_big = entry(companion, "instance", "Acts_instance_Bool").clone();
        on_big.symbol = entry(companion, "effects", "big").symbol.clone();
        companion.declarations.push(on_big);
        companion
            .declarations
            .sort_by_key(|entry| (entry.symbol.clone(), entry.kind.clone()));
    });
    refused_after(
        &mut library,
        || Folder::new(&[]),
        "import J (big)\nfn answer (n : Int) : Int = big n\n",
        vec![
            (
                set(vec![0, 0, 2, 0, 0]),
                "its field 1 reaches the effect Console, which its row does not state",
            ),
            (
                set(vec![0, 0, 1, 0]),
                "it has effects for another number of fields",
            ),
            (set(vec![0, 3, 2, 0, 0]), "3 is no head of an instance"),
            (
                set(vec![0, 2, 2, 0, 0]),
                "its type has a head of another kind",
            ),
            (
                set(vec![1, 0, 2, 0, 0]),
                "its type takes fewer arguments than it has parameters",
            ),
            (on_a_function, "it is no instance of a class"),
        ],
    );
}

/// Section 6, step 4: the program finds the instances that a library brings of a module,
/// one for a type, one with a premise and one for all types. That one is found under the
/// name of its parameter alone, as from source.
#[test]
fn a_program_finds_the_instances_that_a_library_brings() {
    let tag = "pub class Tag a { tag : a → Int }
instance Tag a { tag = λx. (4 : Int) }
instance Tag Bool { tag = λb. (9 : Int) }
instance Tag (List a) where Tag a {
  tag = λxs. match xs { Nil ↦ (0 : Int); Cons x _ ↦ add_int (d.tag x) (100 : Int) } }
pub fn tagged (a : Type) (t : Tag a) (x : a) : Int = t.tag x
";
    let library =
        "import Some.Tag (Tag, Tag_instance_a, Tag_instance_Bool, Tag_instance_List, tagged)
export Tag
pub fn four (d : Tag Int) (n : Int) : Int =
  add_int (tagged Int (Tag_instance_a Int) n)
    (tagged (List Bool) (Tag_instance_List Bool Tag_instance_Bool) (Nil Bool))
";
    let program = |parameter: &str| {
        let text = "import L (four, Tag)
fn found (a : Type) (x : a) : Int where Tag a = d.tag x
fn nine (n : Int) : Int where Tag Bool = d.tag True
fn many (n : Int) : Int where Tag (List Bool) = d.tag (Cons Bool True (Nil Bool))
fn answer (n : Int) : Int = add_int (many n) (add_int (found Int n) (nine n))
";
        let text = text
            .replace(
                "(a : Type) (x : a)",
                &format!("({parameter} : Type) (x : {parameter})"),
            )
            .replace("where Tag a", &format!("where Tag {parameter}"));
        let header = "program capabilities";
        whole_program(&text).replace(header, "program admits Some.Tag, L capabilities")
    };
    let built = Library::new("L", library, &["four"], &[("Some/Tag", tag)]);
    let (companion, hash) = built.pinned();
    for is_linked in [true, false] {
        let sources: &[(&str, &str)] = &[("Some/Tag", tag), ("L", library)];
        let build = |parameter: &str| {
            let folder = Folder::new(if is_linked { &[] } else { sources });
            folder.write("main.ken", &program(parameter));
            let mut command = folder.ken();
            if is_linked {
                command.arg("--import-library").arg(&companion).arg(&hash);
            }
            let paths = ["main.ken", "out"].map(|name| folder.path(name));
            let profile = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
            let output = command.args(paths).arg(profile).output().unwrap();
            (folder, output)
        };
        let (folder, output) = build("a");
        assert!(output.status.success(), "{is_linked}: {output:?}");
        assert_eq!(folder.run(&["3"]).stdout, b"122\n", "{is_linked}");
        let (_, output) = build("b");
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{is_linked}: {error}");
        has(&error, &["E0051", "NoInstance"]);
    }
}

/// Section 2.2: what the checked type of an instance does not say. The parameter of `Odd`
/// is itself a dictionary, `Tag` has an instance for every type, and `Cfg` has no
/// parameter. A program finds the last one from source alone, which the builder notes.
#[test]
fn an_instance_states_its_parameters_and_its_head() {
    let library = "pub class Two a { two : a → Int }
pub class Odd (k : Two Int) { odd : Int }
pub class Tag a { tag : a → Int }
pub class Cfg { size : Int }
instance Odd k { odd = k.two (3 : Int) }
instance Tag a { tag = λx. (4 : Int) }
instance Cfg Int { size = 5 }
fn two_of (k : Two Int) (o : Odd k) : Int = o.odd
fn tag_of (a : Type) (t : Tag a) (x : a) : Int = t.tag x
pub fn size_of (c : Cfg) : Int = c.size
pub fn all (k : Two Int) (n : Int) : Int = add_int (two_of k (Odd_instance_k k))
  (add_int (tag_of Int (Tag_instance_a Int) n) (size_of Cfg_instance_Int))
";
    let exports = ["all", "size_of"];
    let folder = Folder::new(&[]);
    let output = Library::attempt(&folder, "L", library, &exports, &[]);
    let notes = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{notes}");
    let note = "note: a program that imports L does not find Cfg_instance_Int with `where`, \
                though it does from source: its class has no parameter";
    assert!(notes.lines().any(|line| line == note), "{notes}");

    let mut built = Library::new("L", library, &exports, &[]);
    let whole = built.companion();
    let head = |name: &str| {
        let mut whole = whole.clone();
        let content = entry(&mut whole, "instance", name).content.clone();
        let mut reader = Reader(&content);
        (reader.number(), reader.number())
    };
    assert_eq!(head("Odd_instance_k"), (1, 1));
    assert_eq!(head("Tag_instance_a"), (1, 1));
    assert_eq!(head("Cfg_instance_Int"), (0, 2));

    let start = |name: &'static str, start: Vec<u8>, after: usize| -> Change {
        Box::new(move |companion| {
            let entry = entry(companion, "instance", name);
            entry.content = [start.clone(), entry.content[after..].to_vec()].concat();
        })
    };
    let numbers = |numbers: [u64; 2]| numbers.map(u64::to_be_bytes).concat();
    let named = |parameters: u64| {
        let mut out = numbers([parameters, 1]);
        put(&mut out, "k");
        out
    };
    let another = "its type has a head of another kind";
    // For the kernel a class without a parameter is a pair, which could cross.
    let with_native_name: Change = Box::new(|companion| {
        let is_it = |export: &CheckedExport| export.symbol.ends_with(b"size_of");
        let place = companion.checked.iter().position(is_it).unwrap();
        let export = companion.checked.remove(place);
        companion.exports.push(Export {
            symbol: export.symbol,
            shape: vec!["Int".into(), "Int".into()],
            native_name: format!("ken_lib_v1_{}", "0".repeat(64)),
            saved_export_digest: export.saved_export_digest,
            fixity: Some(export.fixity),
        });
    });
    // What stands before the rows: two numbers, and the name of one letter.
    let with_name = 16 + 9;
    let program = "import L (Two, all, size_of, Cfg)
const ten : Two Int = { two = λn. mul_int n (10 : Int) }
data Mine = Own
instance Cfg Mine { size = 6 }
fn answer (n : Int) : Int = add_int (all ten n) (size_of Cfg_instance_Mine)
";
    refused_after(
        &mut built,
        || Folder::new(&[]),
        program,
        vec![
            (
                start("Odd_instance_k", named(2), with_name),
                "its type takes fewer arguments than it has parameters",
            ),
            (
                start("Odd_instance_k", named(0), with_name),
                "its head is a premise",
            ),
            (start("Tag_instance_a", numbers([1, 0]), with_name), another),
            (start("Tag_instance_a", numbers([1, 2]), with_name), another),
            (start("Cfg_instance_Int", numbers([0, 0]), 16), another),
            (start("Cfg_instance_Int", named(0), 16), another),
            (with_native_name, "argument 1 is a class"),
        ],
    );
    let folder = Folder::new(&[]);
    answers(&folder, program, &[built.pinned()], "45\n45\n");
}

/// `33 §5.3`: the program's own file owns no module, whichever it imports last.
#[test]
fn the_programs_file_declares_no_instance_for_another_module() {
    let modules = [
        ("Some/A", "pub class C a { c : a → Int }\n"),
        ("Some/Z", "pub fn z (n : Int) : Int = n\n"),
    ];
    let instance = "instance C Bool { c = λb. (1 : Int) }\nfn answer (n : Int) : Int = z n\n";
    let (a, z) = ("import Some.A (C)\n", "import Some.Z (z)\n");
    for program in [format!("{a}{z}{instance}"), format!("{z}{a}{instance}")] {
        let error = refusal(&Folder::new(&modules), &program, &[]);
        has(&error, &["E0047", "OrphanInstance"]);
    }
    // One for a type of its own is no orphan.
    let own = instance.replace("C Bool", "C Own").replace("λb.", "λo.");
    let program = format!("{z}{a}data Own = Mine\n{own}");
    answers(&Folder::new(&modules), &program, &[], "3\n8\n");
}

/// Linked with the libraries and from source, a program that admits the instances of
/// `admitted` answers `expected`. Each library is built with those before it. The builder's
/// notes on each.
#[track_caller]
fn both_find(
    admitted: &str,
    libraries: &[(&str, &str, &[&str])],
    modules: &[(&str, &str)],
    program: &str,
    expected: &str,
) -> Vec<String> {
    let header = format!("program admits {admitted} capabilities");
    let text = whole_program(program).replace("program capabilities", &header);
    let (mut folders, mut notes, mut pins) = (Vec::new(), Vec::new(), Vec::new());
    for (module, library, exports) in libraries {
        let folder = Folder::new(modules);
        let output = Library::attempt(&folder, module, library, exports, &pins);
        notes.push(String::from_utf8(output.stderr).unwrap());
        assert!(
            output.status.success(),
            "{module}: {}",
            notes.last().unwrap()
        );
        let lines = String::from_utf8(output.stdout).unwrap();
        let hash = lines
            .lines()
            .last()
            .unwrap()
            .strip_prefix("companion_hash ");
        let companion = folder.path("lib").join(format!("{module}.kenlib"));
        pins.push((companion, hash.unwrap().to_string()));
        folders.push(folder);
    }
    let paths = libraries
        .iter()
        .map(|(module, ..)| module.replace('.', "/"));
    let paths = paths.collect::<Vec<_>>();
    let texts = libraries.iter().map(|(_, text, _)| *text);
    let of_libraries = paths.iter().map(String::as_str).zip(texts);
    let sources = modules
        .iter()
        .copied()
        .chain(of_libraries)
        .collect::<Vec<_>>();
    for (modules, pins) in [(modules, &pins[..]), (&sources[..], &[][..])] {
        let folder = Folder::new(modules);
        folder.write("main.ken", &text);
        let mut command = folder.ken();
        for (companion, hash) in pins {
            command.arg("--import-library").arg(companion).arg(hash);
        }
        let paths = ["main.ken", "out"].map(|name| folder.path(name));
        let profile = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
        let output = command.args(paths).arg(profile).output().unwrap();
        assert!(output.status.success(), "{} linked: {output:?}", pins.len());
        let run = folder.run(&["3", "8"]);
        let answers = String::from_utf8_lossy(&run.stdout);
        assert_eq!(answers, expected, "{} linked: {run:?}", pins.len());
    }
    notes
}

/// The instances that the builder says no program finds, without the common words.
fn unfound(notes: &str) -> Vec<&str> {
    let notes = notes.lines().filter(|line| line.contains("does not find"));
    notes
        .map(|note| {
            note.strip_prefix("note: a program that imports L does not find ")
                .unwrap()
        })
        .collect()
}

/// AC-1. The library's own class at the library's own instance, by its name and through
/// `where`, beside an instance of the program's. Nobody asked for the export.
#[test]
fn a_program_finds_a_librarys_own_instance() {
    let library = "pub class Shows a { shows : a → Int }
instance Shows Bool { shows = λb. match b { True ↦ (7 : Int); False ↦ (1 : Int) } }
pub fn shown (a : Type) (d : Shows a) (x : a) : Int = d.shows x
";
    let program = "import L (Shows, Shows_instance_Bool, shown)
data Own = Mine Int
instance Shows Own { shows = λo. match o { Mine n ↦ n } }
fn found (n : Int) : Int where Shows Bool = d.shows False
fn answer (n : Int) : Int = add_int (found n)
  (add_int (shown Bool Shows_instance_Bool True) (shown Own Shows_instance_Own (Mine n)))
";
    let notes = both_find("L", &[("L", library, &["shown"])], &[], program, "11\n16\n");
    assert!(unfound(&notes[0]).is_empty(), "{}", notes[0]);
}

/// AC-1. The class of a module at types of the library, which is a module of the catalog
/// itself. The symbol of such an instance ends in the name of its type, so two for one type
/// and the type itself are three exports with one last part. One is for a type of functions.
#[test]
fn a_program_finds_the_instances_for_a_librarys_type() {
    let before = "pub class Before a { before : a → a → Bool }\n";
    let library = "import Some.Before (Before)
pub data Colour = Red | Blue Int
export Red, Blue
pub class Shows a { shows : a → Int }
instance Before Colour { before = λx. λy. match x { Red ↦ True; Blue n ↦ False } }
instance Shows Colour { shows = λx. match x { Red ↦ (1 : Int); Blue n ↦ n } }
instance Shows (Int → Int) { shows = λf. f (2 : Int) }
pub fn red (n : Int) : Colour = Blue n
";
    let program =
        "import My.L (Colour, Red, Shows, red, Before_instance_Colour, Shows_instance_Colour)
import Some.Before (Before)
fn first (a : Type) (d : Before a) (x : a) : Int =
  match d.before x x { True ↦ (1 : Int); False ↦ (0 : Int) }
fn second (a : Type) (d : Shows a) (x : a) : Int = d.shows x
fn found (x : Colour) : Int where Before Colour =
  match d.before x x { True ↦ (10 : Int); False ↦ (0 : Int) }
fn applied (f : Int → Int) : Int where Shows (Int → Int) = d.shows f
fn answer (n : Int) : Int = add_int (add_int (applied (λx. mul_int x (100 : Int))) (found Red))
  (add_int (first Colour Before_instance_Colour Red) (second Colour Shows_instance_Colour (red n)))
";
    let header = "program admits My.L, Some.Before capabilities";
    let text = whole_program(program).replace("program capabilities", header);
    let modules = [("Some/Before", before), ("My/L", library)];
    let folder = Folder::new(&modules);
    let paths = ["catalog/packages/My/L.ken", "lib"].map(|name| folder.path(name));
    let built = folder
        .ken()
        .args(["--library", "red", "Colour"])
        .args(paths)
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let lines = String::from_utf8(built.stdout).unwrap();
    let hash = lines
        .lines()
        .last()
        .unwrap()
        .strip_prefix("companion_hash ");
    let companion = folder.path("lib/My.L.kenlib");
    for is_linked in [true, false] {
        let folder = Folder::new(&modules[..if is_linked { 1 } else { 2 }]);
        folder.write("main.ken", &text);
        let mut command = folder.ken();
        if is_linked {
            command
                .arg("--import-library")
                .arg(&companion)
                .arg(hash.unwrap());
        }
        let paths = ["main.ken", "out"].map(|name| folder.path(name));
        let profile = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
        let output = command.args(paths).arg(profile).output().unwrap();
        assert!(output.status.success(), "{is_linked}: {output:?}");
        let run = folder.run(&["3", "8"]);
        let answers = String::from_utf8_lossy(&run.stdout);
        assert_eq!(answers, "214\n219\n", "{is_linked}");
    }
}

/// AC-1 with two libraries: the class of the first at a type of the second, and an instance
/// that the second one derives.
#[test]
fn a_program_finds_an_instance_of_another_librarys_class() {
    let classes = "pub class Shows a { shows : a → Int }
pub class Marker a { }
pub fn shown (a : Type) (d : Shows a) (x : a) : Int = d.shows x
";
    let colours = "import L (Shows, Marker)
pub data Colour = Red | Blue Int
export Red, Blue
instance Shows Colour { shows = λc. match c { Red ↦ (1 : Int); Blue n ↦ n } }
derive Marker for Colour
pub fn blue (n : Int) : Colour = Blue n
";
    let program = "import U (blue, Colour, Red, Shows_instance_Colour, Marker_instance_Colour)
import L (Shows, Marker, shown)
fn found (c : Colour) : Int where Shows Colour = d.shows c
fn marked (n : Int) : Int where Marker Colour = add_int n (1 : Int)
fn answer (n : Int) : Int =
  marked (add_int (shown Colour Shows_instance_Colour (blue n)) (found Red))
";
    let libraries: &[(&str, &str, &[&str])] = &[
        ("L", classes, &["shown", "Shows", "Marker"]),
        ("U", colours, &["blue"]),
    ];
    both_find("L, U", libraries, &[], program, "5\n10\n");
}

/// Section 2.3: an instance has the name of its class and that of its type, also if these
/// hold `_instance_` themselves. The class `A` beside `A_instance_B` fits the symbol too.
#[test]
fn an_instance_has_its_name_if_the_class_or_the_type_looks_like_one() {
    let flag = "pub data Flag = Up | Down\nexport Up, Down\n";
    let library = "import Some.T (Flag, Up, Down)
pub class A a { size : a → Int }
pub class A_instance_B a { value : a → Int }
pub data C_instance_D = Held Int
export Held
instance A Flag { size = λx. (100 : Int) }
instance A_instance_B Flag { value = λx. match x { Up ↦ (10 : Int); Down ↦ (20 : Int) } }
instance A C_instance_D { size = λx. match x { Held n ↦ n } }
instance A_instance_B C_instance_D { value = λx. (1000 : Int) }
pub fn apply (a : Type) (d : A_instance_B a) (e : A a) (x : a) : Int =
  add_int (d.value x) (e.size x)
";
    let program = "import L (A, A_instance_B, C_instance_D, Held, apply, A_instance_Flag,
  A_instance_B_instance_Flag, A_instance_C_instance_D, A_instance_B_instance_C_instance_D)
import Some.T (Flag, Down)
fn found (x : Flag) : Int where A_instance_B Flag = d.value x
fn answer (n : Int) : Int = add_int (found Down) (add_int
  (apply Flag A_instance_B_instance_Flag A_instance_Flag Down)
  (apply C_instance_D A_instance_B_instance_C_instance_D A_instance_C_instance_D (Held n)))
";
    let libraries: &[(&str, &str, &[&str])] = &[("L", library, &["apply"])];
    let notes = both_find("L", libraries, &[("Some/T", flag)], program, "1143\n1148\n");
    assert!(unfound(&notes[0]).is_empty(), "{}", notes[0]);
}

/// The same for the class of another library, which has no entry in the companion of the
/// library that declares the instance. That one is a module of the catalog, so the full name
/// of its type has a path.
#[test]
fn an_instance_has_its_name_if_another_librarys_class_looks_like_one() {
    let classes = "pub class A_instance_B a { value : a → Int }
pub fn apply (a : Type) (d : A_instance_B a) (x : a) : Int = d.value x
";
    let colours = "import L (A_instance_B)
pub data Colour = Red | Blue Int
export Red, Blue
instance A_instance_B Colour { value = λc. match c { Red ↦ (1 : Int); Blue n ↦ n } }
pub fn blue (n : Int) : Colour = Blue n
";
    let program = "import My.U (blue, Colour, Red, A_instance_B_instance_Colour)
import L (A_instance_B, apply)
fn found (c : Colour) : Int where A_instance_B Colour = d.value c
fn answer (n : Int) : Int =
  add_int (apply Colour A_instance_B_instance_Colour (blue n)) (found Red)
";
    let libraries: &[(&str, &str, &[&str])] = &[
        ("L", classes, &["apply", "A_instance_B"]),
        ("My.U", colours, &["blue"]),
    ];
    let notes = both_find("L, My.U", libraries, &[], program, "4\n9\n");
    assert!(unfound(&notes[1]).is_empty(), "{}", notes[1]);
}

/// AC-1. An instance with a premise, for which the program finds another one.
#[test]
fn a_program_finds_an_instance_with_a_premise() {
    let library = "pub class Shows a { shows : a → Int }
instance Shows Int { shows = λn. add_int n (100 : Int) }
instance Shows (List a) where Shows a {
  shows = λxs. match xs { Nil ↦ (0 : Int); Cons x _ ↦ d.shows x } }
pub fn shown (a : Type) (d : Shows a) (x : a) : Int = d.shows x
";
    let program = "import L (Shows)
fn answer (n : Int) : Int where Shows (List Int) = d.shows (Cons Int n (Nil Int))
";
    both_find(
        "L",
        &[("L", library, &["shown"])],
        &[],
        program,
        "103\n108\n",
    );
}

/// AC-1 and the mutation. `Inner Bool` is brought only because `Outer Int` needs it: the
/// type of the one export that was asked for has neither `Inner` nor `Bool`.
#[test]
fn an_instance_that_another_one_needs_is_brought() {
    let library = "pub class Inner a { inner : a → Int }
pub class Outer a { outer : a → Int }
instance Inner Bool { inner = λb. (10 : Int) }
instance Outer Int where (i : Inner Bool) { outer = λn. add_int n (i.inner True) }
pub fn run (a : Type) (o : Outer a) (x : a) : Int = o.outer x
";
    let program = "import L (Outer)
fn answer (n : Int) : Int where Outer Int = d.outer n
";
    let notes = both_find("L", &[("L", library, &["run"])], &[], program, "13\n18\n");
    assert!(unfound(&notes[0]).is_empty(), "{}", notes[0]);
}

/// AC-2. An instance is public if its class is, whatever its type is. One of a private class
/// is no export, by request neither, and one that needs such an instance is noted.
#[test]
fn an_instance_has_the_visibility_of_its_class() {
    let library = "class Hidden a { hidden : a → Int }
data Secret = Kept
pub class Open a { open_ : a → Int }
instance Hidden Bool { hidden = λb. (5 : Int) }
instance Hidden Int { hidden = λn. n }
instance Open Secret { open_ = λs. (3 : Int) }
instance Open Int where (h : Hidden Bool) { open_ = λn. h.hidden True }
pub const secret : Secret = Kept
fn hide (a : Type) (d : Hidden a) (x : a) : Int = d.hidden x
pub fn opened (a : Type) (d : Open a) (x : a) : Int = d.open_ x
pub fn plain (n : Int) : Int = hide Int Hidden_instance_Int n
";
    // No program can write the type `Secret`.
    let program = "import L (Open_instance_Secret, plain, secret)
fn answer (n : Int) : Int = add_int (plain n) ((Open_instance_Secret).open_ secret)
";
    let exports = ["opened", "plain", "secret"];
    let notes = both_find("L", &[("L", library, &exports)], &[], program, "6\n11\n");
    let note =
        "Open_instance_Int with `where`, though it does from source: it needs an instance of \
                the class Hidden, which is not declared `pub`";
    assert_eq!(unfound(&notes[0]), [note], "{}", notes[0]);

    let mut companion = Library::new("L", library, &exports, &[]).companion();
    let is_hidden = |symbol: &[u8]| symbol.windows(6).any(|part| part == b"Hidden");
    assert!(!companion
        .checked
        .iter()
        .any(|export| is_hidden(&export.symbol)));
    // A body holds this one, so its rows are stated all the same.
    entry(&mut companion, "instance", "Hidden_instance_Int");

    let built = Library::new("L", library, &exports, &[]);
    let program = "import L (Hidden_instance_Int)\nfn answer (n : Int) : Int = n\n";
    let error = refusal(&Folder::new(&[]), program, &[built.pinned()]);
    has(&error, &["Hidden_instance_Int"]);
    let ask = |name| Library::attempt(&Folder::new(&[]), "L", library, &["plain", name], &[]);
    let refused = ask("Hidden_instance_Int");
    let error = String::from_utf8(refused.stderr).unwrap();
    assert_eq!(refused.status.code(), Some(1), "{error}");
    let reason = "library export Hidden_instance_Int: its class is not declared `pub`";
    has(&error, &["E0092", reason]);
    let asked = ask("Open_instance_Secret");
    assert!(asked.status.success(), "{asked:?}");
}

/// AC-2. An instance that rests on what nobody proved is left out, or no program could take
/// the library. If an export that was asked for rests on the same, a program that takes the
/// library assumes it itself, and has the instance.
#[test]
fn an_instance_with_an_unproved_law_is_left_out() {
    let library = "pub class Fact a { size : Int ; fact : (x : a) → Equal a x x }
axiom trusted : (x : Int) → Equal Int x x
theorem same (b : Bool) : Equal Bool b b = Refl
instance Fact Int { size = 3 ; fact = trusted }
instance Fact Bool { size = 4 ; fact = same }
pub fn size_of (a : Type) (d : Fact a) : Int = d.size
";
    let program = "import L (Fact, Fact_instance_Bool, size_of)
fn answer (n : Int) : Int = add_int n (size_of Bool Fact_instance_Bool)
";
    let libraries: &[(&str, &str, &[&str])] = &[("L", library, &["size_of"])];
    let notes = both_find("L", libraries, &[], program, "7\n12\n");
    let note = "the instance Fact_instance_Int, though it does from source: it rests on trusted, \
                which nobody proved";
    assert_eq!(unfound(&notes[0]), [note], "{}", notes[0]);

    let of_module = "import Some.Even (reused, trusted)
export trusted
pub class Fact a { size : Int ; fact : (x : a) → Equal a x x }
instance Fact Int { size = 3 ; fact = trusted }
data Kept : Type where { Keep : (n : Int) → Equal Int n n → Kept }
pub fn h (n : Int) : Int = match Keep n (reused n) { Keep m _ ↦ m }
pub fn size_of (a : Type) (d : Fact a) : Int = d.size
";
    let program = "import Some.Even (Even)
import L (Fact_instance_Int, h, size_of)
fn answer (n : Int) : Int = add_int (h n) (size_of Int Fact_instance_Int)
";
    let libraries: &[(&str, &str, &[&str])] = &[("L", of_module, &["h", "size_of"])];
    let modules = [("Some/Even", ASSUMES)];
    let notes = both_find("L", libraries, &modules, program, "6\n11\n");
    assert!(unfound(&notes[0]).is_empty(), "{}", notes[0]);
}

/// AC-4 and `33 §5.3`. The program owns neither the class nor the type, and hears whose the
/// instance is that it has.
#[test]
fn a_program_that_declares_a_librarys_instance_again_hears_whose_it_is() {
    let library = "pub class Shows a { shows : a → Int }
instance Shows Int { shows = λn. n }
pub fn shown (a : Type) (d : Shows a) (x : a) : Int = d.shows x
";
    let program = "import L (Shows)
instance Shows Int { shows = λn. n }
fn answer (n : Int) : Int = n
";
    let built = Library::new("L", library, &["shown"], &[]);
    let error = refusal(&Folder::new(&[]), program, &[built.pinned()]);
    has(
        &error,
        &[
            "E0047",
            "OrphanInstance",
            "the instance of the library L is there already",
        ],
    );
    let other = program.replace("Shows Int", "Shows Bool");
    let error = refusal(&Folder::new(&[]), &other, &[built.pinned()]);
    has(&error, &["E0047", "OrphanInstance"]);
    assert!(!error.contains("there already"), "{error}");
}

/// `33 §5.5.1`. A module that admits nobody may use the instances of the only other package
/// that has any before it. A library gives the instances of a module where an import comes
/// to it, as its source does, whichever library was read last. So does a library that its
/// exports use, and not one that was only named when it was built.
#[test]
fn an_import_of_a_library_counts_the_packages_that_its_source_leads_to() {
    let tag = "pub class Tag a { tag : a → Int }
instance Tag Bool { tag = λb. (9 : Int) }
pub fn tagged (a : Type) (t : Tag a) (x : a) : Int = t.tag x
";
    let size = "pub class Size a { size : a → Int }
instance Size Bool { size = λb. (5 : Int) }
pub fn sized (a : Type) (t : Size a) (x : a) : Int = t.size x
";
    let passes_tag = "import Some.Tag (Tag, Tag_instance_Bool, tagged)
export Tag
pub fn four (n : Int) : Int = add_int n (tagged Bool Tag_instance_Bool True)
pub fn given (d : Tag Int) (n : Int) : Int = d.tag n
";
    let has_size = "import Some.Size (Size_instance_Bool, sized)
pub fn five (n : Int) : Int = add_int n (sized Bool Size_instance_Bool True)
";
    let alone = "pub fn one (n : Int) : Int = add_int n (1 : Int)\n";
    let uses = "import N (five)\npub fn one (n : Int) : Int = five n\n";
    let nine = "import L (Tag)
import K (one)
pub fn nine (n : Int) : Int where Tag Bool = add_int (one n) (d.tag True)
";
    let program = "import Some.V (nine)\nfn answer (n : Int) : Int = nine n\n";
    let modules = [("Some/Tag", tag), ("Some/Size", size), ("Some/V", nine)];
    // The program has the libraries and not the modules that they were built from.
    let linked = || Folder::new(&modules[2..]);
    let source = |k| {
        Folder::new(
            &[
                &modules[..],
                &[("N", has_size), ("L", passes_tag), ("K", k)],
            ]
            .concat(),
        )
    };

    let l = Library::new("L", passes_tag, &["four", "given"], &modules[..1]);
    let n = Library::new("N", has_size, &["five"], &modules[1..2]);
    let on = |k, libraries: &[_]| Library::on(Folder::new(&[]), "K", k, &["one"], libraries);

    let k = on(alone, &[]);
    answers(&linked(), program, &[l.pinned(), k.pinned()], "13\n18\n");
    let k = on(alone, &[n.pinned()]);
    let pins = [n.pinned(), l.pinned(), k.pinned()];
    answers(&linked(), program, &pins, "13\n18\n");
    answers(&source(alone), program, &[], "13\n18\n");

    // Now `Some.Size` comes before the module too, and neither is the only one.
    let k = on(uses, &[n.pinned()]);
    let pins = [n.pinned(), l.pinned(), k.pinned()];
    for (folder, pins) in [(linked(), &pins[..]), (source(uses), &[][..])] {
        let error = refusal(&folder, program, pins);
        has(&error, &["E0049", "UnadmittedInstance", "Some.Tag"]);
    }
}
