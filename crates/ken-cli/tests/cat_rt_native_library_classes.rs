//! LANG-NATIVE-LIBRARY-CLASSES: a compiled library over the classes of the catalog.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 4.1,
//! 6 and 7.2. The other rows are in `rt_native_library_classes`. These stand alone because the
//! language lane of CI removes the modules that they read.
//!
//! **Promise class.** Durable invariant: a program answers the same with a library and
//! with its source. **MEASURED:** standard output of both builds. **GAP:** `Ord` at `Int`,
//! and the module `Data.Collections.OrderedTable`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::path::PathBuf;

use native_library::*;

#[track_caller]
fn answers(folder: &Folder, program: &str, libraries: &[(PathBuf, String)], expected: &str) {
    let output = folder.build(program, libraries);
    assert!(output.status.success(), "{program}: {output:?}");
    let run = folder.run(&["3", "8"]);
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{run:?}");
}

const SORTED: &str = "import Core.Classes.LawfulClasses (Ord)
fn put (a : Type) (d : Ord a) (x : a) (xs : List a) : List a = match xs {
  Nil ↦ Cons a x (Nil a);
  Cons y rest ↦ match d.leq x y { True ↦ Cons a x xs; False ↦ Cons a y (put a d x rest) } }
pub fn sorted (a : Type) (d : Ord a) (xs : List a) : List a = match xs {
  Nil ↦ Nil a; Cons x rest ↦ put a d x (sorted a d rest) }
";

const SORTS: &str = "import Core.Classes.LawfulClasses (Ord_instance_Int)
import T (sorted)
fn first (xs : List Int) : Int = match xs { Nil ↦ (0 : Int); Cons x _ ↦ x }
fn answer (n : Int) : Int =
  first (sorted Int Ord_instance_Int (Cons Int (5 : Int) (Cons Int n (Nil Int))))
";

/// AC-1. The library exports a function that asks for `Ord`, and the program gives it the
/// catalog's instance, which rests on axioms.
#[test]
fn a_program_sorts_with_a_compiled_function_over_ord() {
    let catalog = Folder::with_catalog(&[]);
    let library = Library::in_folder(catalog, "T", SORTED, &["sorted"]);
    answers(
        &Folder::with_catalog(&[]),
        SORTS,
        &[library.pinned()],
        "3\n5\n",
    );
}

/// The other half of the row above, on its own since each build reads the catalog.
#[test]
fn the_same_program_sorts_the_same_from_source() {
    answers(
        &Folder::with_catalog(&[("T", SORTED)]),
        SORTS,
        &[],
        "3\n5\n",
    );
}

const TABLE: &str = "Data.Collections.OrderedTable";

/// Every function, type and theorem of the module's text that is public.
fn public_names(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    for line in text.lines() {
        let mut words = line.split(' ');
        if words.next() == Some("pub") && matches!(words.next(), Some("fn" | "data" | "theorem")) {
            names.extend(words.next());
        }
    }
    names
}

const USES_TABLE: &str =
    "import Data.Collections.OrderedTable (OrderedTable, empty, insert, lookup, to_list)
import Core.Classes.LawfulClasses (Ord_instance_Int, ord_leq_at)
fn sum (xs : List (Pair Int Int)) : Int = match xs {
  Nil ↦ (0 : Int); Cons x rest ↦ add_int (pair_fst Int Int x) (mul_int (sum rest) (10 : Int)) }
fn found (o : Option Int) : Int = match o { None ↦ (0 : Int); Some n ↦ n }
fn looked (n : Int) (t : OrderedTable Int Int (ord_leq_at Int Ord_instance_Int)) : Int =
  add_int (found (lookup Int Int Ord_instance_Int n t)) (sum (to_list Int Int Ord_instance_Int t))
fn answer (n : Int) : Int = looked n (insert Int Int Ord_instance_Int n (100 : Int)
  (insert Int Int Ord_instance_Int (5 : Int) (200 : Int) (empty Int Int Ord_instance_Int)))
";

/// AC-3. A module of the catalog whose types name `Ord` and a function over it, with each
/// of its public functions, types and theorems.
#[test]
fn a_program_uses_a_module_over_a_class_as_a_library() {
    let folder = Folder::with_catalog(&[]);
    let module = "catalog/packages/Data/Collections/OrderedTable.ken.md";
    let text = std::fs::read_to_string(folder.path(module)).unwrap();
    let built = folder
        .ken()
        .arg("--library")
        .args(public_names(&text))
        .args([module, "lib"].map(|name| folder.path(name)))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let lines = String::from_utf8(built.stdout).unwrap();
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();
    let companion = folder.path("lib").join(format!("{TABLE}.kenlib"));
    answers(
        &Folder::with_catalog(&[]),
        USES_TABLE,
        &[(companion, hash)],
        "153\n185\n",
    );
}

/// The other half of the row above, without the library.
#[test]
fn the_same_program_uses_the_module_from_source() {
    answers(&Folder::with_catalog(&[]), USES_TABLE, &[], "153\n185\n");
}
