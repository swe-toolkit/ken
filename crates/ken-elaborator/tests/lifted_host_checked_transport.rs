//! Checked-only acceptance for the Rule-3 carrier. The exact native refusal
//! lives in ken-cli's rt_native_nested_inductive_recursion_trap target.

use ken_elaborator::checked_core::{StableSymbol, SymbolNamespace};
use ken_elaborator::compiler_driver::{
    CompilerManifest, CompilerSource, CompilerTargetKind, TargetSelector,
    compile_ken_package_sources,
};
use ken_elaborator::erasure::erase_checked_core_package_for_target;
use std::path::PathBuf;

const R3IN: &str = include_str!(
    "../../ken-cli/tests/fixtures/rt_native_nested_inductive_recursion_trap/r3in.ken"
);

// Durable invariant. MEASURED: standalone package erasure accepts the selected
// Rule-3 body despite having no live kernel environment or native seed.
// CLAIMED: the checked package supplies the Direct authority needed by erasure.
// THE GAP: admission is not execution; the producer-side false-bit mutation
// must refuse at this consumer rather than merely changing a hash.
#[test]
fn r3in_checked_package_authorizes_standalone_direct_leaf_erasure() {
    let package_name = "r3in_checked_transport";
    let target = StableSymbol::declaration(package_name, &[], "liftSizeAcc");
    let source = CompilerSource::new("src/main.ken", R3IN).with_roots(vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages"),
    ]);
    let package = compile_ken_package_sources(
        &CompilerManifest::new(package_name, Vec::new()),
        vec![source],
        TargetSelector::StableSymbol {
            package_identity: StableSymbol::new(
                SymbolNamespace::Module,
                vec![package_name.to_string()],
            ),
            symbol: target,
            kind: CompilerTargetKind::Executable,
        },
    )
    .expect("exact r3in elaborates");
    let closure = package.closures.first().expect("selected liftSizeAcc closure");
    erase_checked_core_package_for_target(&package.package, closure.reachable_declarations.iter())
        .expect("the checked Direct leaf authorizes standalone erasure");
}
