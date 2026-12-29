//! LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS: a generic module of the catalog as
//! a compiled library.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 4.1 and 7, and
//! the package's AC-3. The other rows of the package are in
//! `rt_native_library_checked_exports`. This one stands alone because the language lane of
//! CI removes the module that it reads.
//!
//! **Promise class.** Durable invariant: a program answers the same with the module's
//! library and with its source. **MEASURED:** standard output of both builds. **GAP:** one
//! module and three of its functions.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::path::Path;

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
