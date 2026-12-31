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
//! rows with the catalog's `Ord` are in `cat_rt_native_library_classes`. Instances that a
//! library exports are of LANG-NATIVE-LIBRARY-INSTANCES.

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
        fields.extend(mark.to_be_bytes());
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
class Acts a { proc go : Int →[Console] HostIO AFull (Result IOError Unit) ; size : Int }
proc say (n : Int) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout b\"say\\n\")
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
}

/// The other half: the same instance behind a name whose field `go` is run. The source
/// takes that function for a pure one, and the walk through its body does not.
#[test]
fn a_function_that_runs_an_acting_field_is_no_pure_export() {
    let library = format!(
        "{ACTS}const alias : Acts Bool = Acts_instance_Bool
pub fn sly (n : Int) : HostIO AFull (Result IOError Unit) = (alias).go n
"
    );
    let built = Library::attempt(&Folder::new(&[]), "J", &library, &["sly"], &[]);
    let error = String::from_utf8(built.stderr).unwrap();
    assert_eq!(built.status.code(), Some(1), "{error}");
    let reason = "library export sly: its body reaches the effect Console, which its row does \
                  not state";
    has(&error, &["E0092", reason]);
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

fn class(fields: &[(&str, u64)]) -> Vec<u8> {
    let mut out = (fields.len() as u64).to_be_bytes().to_vec();
    for (name, mark) in fields {
        put(&mut out, name);
        out.extend(mark.to_be_bytes());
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
/// one for a type, one with a premise and one for all types. That one is found under the name of its parameter
/// alone, as from source.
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
    let note = "note: a program that imports L does not find Cfg_instance_Int with `where`: its \
                class has no parameter";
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
