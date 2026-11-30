//! Checked export tolerates missing type formers, not missing values or
//! dynamic operations (LANG-EXPORT-TYPE-ONLY-ALIAS-CLOSURE).

use ken_elaborator::compiler_driver::{
    compile_checked_target_denotation, CheckedTargetDenotationError, CompilerSource,
};
use ken_elaborator::export::emit_checked_target_export;
use std::path::Path;

const LOCAL_TYPES: &str = r#"
data LocalOp = Ping

fn local_resp (_op : LocalOp) : Type = Unit

const Tree : Type = ITree LocalOp local_resp Nat

fn Tag (_n : Nat) : Type = Unit

fn ident (A : Type) (x : A) : A = x

fn ping (_t : Tag Zero) : Tree =
  ident
    (ITree LocalOp local_resp Nat)
    (ITree.Vis LocalOp local_resp Nat Ping
      (λ_response. ITree.Ret LocalOp local_resp Nat Zero))

proc target (_u : Unit) : Tree visits [Local] = ping MkUnit
"#;

const HIDDEN_DYNAMIC: &str = r#"
data LocalOp = Ping

fn local_resp (_op : LocalOp) : Type = Unit

const Tree : Type = ITree LocalOp local_resp Unit

fn hidden (operation : LocalOp) : Tree =
  ITree.Vis LocalOp local_resp Unit operation
    (λ_response. ITree.Ret LocalOp local_resp Unit MkUnit)

const act : Tree = hidden Ping

proc target (_u : Unit) : Tree visits [Local] = act
"#;

/// Durable invariant: the original readiness program exports without inlining
/// binder-only aliases. This observes a static export, not runtime readiness.
#[test]
fn readiness_pairs_exports_without_inlining_type_aliases() {
    let roots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    // The x86_64 Linux test-profile stack watermark measured 1,892,248
    // bytes for checking and export. A 4 MiB worker leaves 2,302,056 bytes
    // of headroom over that measurement.
    std::thread::Builder::new()
        .name("pairs-export".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            let target = compile_checked_target_denotation(
                "readiness_pairs_export",
                CompilerSource::new(
                    "px12_readiness_pairs.ken",
                    include_str!("fixtures/px12_readiness_pairs.ken"),
                )
                .with_roots(vec![roots]),
                "main",
            )
            .expect("checked readiness-pairs denotation");
            let export =
                emit_checked_target_export(&target, &[], &Default::default(), vec![], vec![])
                    .expect("checked readiness-pairs export");
            assert!(export.resource_lifetime_obligation.is_some());
        })
        .expect("readiness export worker")
        .join()
        .expect("readiness export completes");
}

/// Durable invariant: a local inductive family, a dependent type former and a
/// type alias don't prevent export of the closed operation that uses them.
#[test]
fn local_type_formers_preserve_the_static_operation() {
    let target = compile_checked_target_denotation(
        "local_alias_export",
        CompilerSource::new("local.ken", LOCAL_TYPES),
        "target",
    )
    .expect("checked local type-former denotation");
    let export = emit_checked_target_export(&target, &[], &Default::default(), vec![], vec![])
        .expect("checked local type-former export");
    assert!(export.alphabet.iter().any(|signature| {
        signature.starts_with("L5:") && signature.contains("LocalOp") && signature.contains("Ping")
    }));
}

/// Durable invariant: a tree alias cannot hide a dynamic operation from the
/// checked inventory, even when the source caller passes a constructor.
#[test]
fn a_const_tree_does_not_hide_a_dynamic_perform() {
    assert_refused(HIDDEN_DYNAMIC, "source Vis operation remains dynamic");
}

/// Transition sentinel for the conservative closure fallback. If the fallback
/// learns to exclude values reached only through types, revisit this witness.
#[test]
fn a_value_reached_only_in_a_binder_still_needs_traversal_coverage() {
    let source = LOCAL_TYPES
        .replacen("fn ident", "const size : Nat = Zero\n\nfn ident", 1)
        .replacen("(_t : Tag Zero)", "(_t : Tag size)", 1);
    assert_refused(
        &source,
        "denotation traversal disagrees with the selected source closure",
    );
}

fn assert_refused(source: &str, expected_reason: &str) {
    match compile_checked_target_denotation(
        "local_alias_export",
        CompilerSource::new("local.ken", source),
        "target",
    ) {
        Err(CheckedTargetDenotationError::NonClosedPerformGraph { reason }) => {
            assert!(
                reason.contains(expected_reason),
                "unexpected reason: {reason}"
            );
        }
        Err(error) => panic!("unexpected refusal: {error:?}"),
        Ok(_) => panic!("expected refusal: {expected_reason}"),
    }
}
