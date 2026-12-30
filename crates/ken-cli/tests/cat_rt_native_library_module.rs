//! LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS: a generic module of the catalog as
//! a compiled library. LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES: a type of a module that a
//! library and a program both import.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.3, 4.1, 6 and
//! 7, AC-3 of the first package and AC-1 of the second. Their other rows are in
//! `rt_native_library_checked_exports` and `rt_native_library_shared_types`. These stand
//! alone because the language lane of CI removes the modules that they read.
//!
//! **Promise class.** Durable invariant: a program answers the same with a library and
//! with its source. **MEASURED:** standard output of both builds. **GAP:** two modules,
//! three functions of the one and one type of the other.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::path::{Path, PathBuf};

use native_library::*;

const PLACE: &str = "fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a\n";

/// AC-3. A catalog module without one plain function. The two exports that it has beside
/// these are propositions, which no library exports.
#[test]
fn a_program_uses_a_generic_module_of_the_catalog_as_a_library() {
    let module = "Algorithm.Sorting.Comparators";
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    let folder = Folder::new(&[]);
    let out = folder.path("lib");
    let built = folder
        .ken()
        .args(["--library", "by_key", "turned", "then_by", "all_equivalent"])
        .arg(real.join("packages/Algorithm/Sorting/Comparators.ken.md"))
        .arg(&out)
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let lines = String::from_utf8(built.stdout).unwrap();
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();

    let program = format!(
        "import {module} (by_key, turned, then_by)

fn tens (n : Int) : Int = div_int n (10 : Int)
fn ones (n : Int) : Int = mod_int n (10 : Int)
fn before (x : Int) (y : Int) : Bool = then_by Int
  (by_key Int Int tens (turned Int (λp. λq. leq_int p q) True))
  (by_key Int Int ones (λp. λq. leq_int p q)) x y
fn bit (b : Bool) : Int = match b {{ True ↦ (1 : Int); False ↦ (0 : Int) }}
{PLACE}fn answer (n : Int) : Int = place (place
  (bit (before n (34 : Int))) (bit (before n (52 : Int)))) (bit (before n (57 : Int)))
"
    );
    // The catalog of the program does not have the module.
    let output = folder.build(&program, &[(out.join(format!("{module}.kenlib")), hash)]);
    assert!(output.status.success(), "{output:?}");
    let single = Folder(tempfile::tempdir().unwrap());
    std::os::unix::fs::symlink(&real, single.path("catalog")).unwrap();
    let output = single.build(&program, &[]);
    assert!(output.status.success(), "{output:?}");
    for folder in [&folder, &single] {
        let run = folder.run(&["55", "12"]);
        assert_eq!(run.stdout, b"101\n0\n", "{run:?}");
    }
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

#[track_caller]
fn answers(folder: &Folder, libraries: &[(PathBuf, String)]) {
    let output = folder.build(MAKES_VALIDATION, libraries);
    assert!(output.status.success(), "{output:?}");
    let run = folder.run(&["3", "8"]);
    assert_eq!(run.stdout, b"3\n80\n", "{run:?}");
}

/// AC-1 of the second package. The program makes both constructors.
#[test]
fn a_program_and_a_library_have_one_type_of_the_catalog() {
    let catalog = Folder::with_catalog(&[]);
    let built = Library::in_folder(catalog, "T", READS_VALIDATION, &["good"]);
    let folder = Folder::with_catalog(&[]);
    answers(&folder, &[built.pinned()]);
}

/// The other half of the row above, on its own since each build reads the catalog.
#[test]
fn the_same_program_answers_the_same_from_source() {
    let folder = Folder::with_catalog(&[("T", READS_VALIDATION)]);
    answers(&folder, &[]);
}
