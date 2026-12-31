//! RT-NATIVE-BUILD-LOADS-SAVED-MODULES, AC-1: three programs of `examples` are the same,
//! octet for octet, whether their modules were checked now or loaded.
//!
//! **Source.** `spec/30-surface/33-declarations.md` §3.2.2. **Promise class.** Durable
//! invariant. **MEASURED:** the files of both builds, and that the second one loaded
//! every module and left declarations out. **CLAIMED:** what the build reads of a module
//! is in its saved form. **THE GAP:** these programs; small modules with what they lack
//! are in `rt_native_build_saved_modules`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_saved_modules.rs"]
mod native_saved_modules;

use std::path::Path;

use ken_elaborator::modules::Way;
use native_saved_modules::both_ways_of;

#[track_caller]
fn is_the_same(example: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Err(refusal) = both_ways_of(&path.join(example), &[], &[Way::Needed]) {
        panic!("{example}: {refusal}");
    }
}

#[test]
fn file_service_is_the_same_from_saved_modules() {
    is_the_same("../../examples/file_service/file_service.ken");
}

#[test]
fn wc_is_the_same_from_saved_modules() {
    is_the_same("../../examples/wc/wc.ken.md");
}

#[test]
fn cat_is_the_same_from_saved_modules() {
    is_the_same("../../examples/cat/cat.ken.md");
}
