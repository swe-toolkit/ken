//! LET-4 — runtime observation of sequential local `let` groups.

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, CheckedNatIds, EvalStore};
use ken_kernel::{GlobalId, Term};

fn bind_parts(term: &Term, bind: GlobalId) -> Option<(&Term, &Term)> {
    let mut args = Vec::new();
    let mut head = term;
    while let Term::App(function, arg) = head {
        args.push(arg.as_ref());
        head = function.as_ref();
    }
    args.reverse();
    match (head, args.as_slice()) {
        (Term::Const { id, .. }, [_, _, _, _, action, k]) if *id == bind => Some((*action, *k)),
        _ => None,
    }
}

/// Promise class: durable invariant. Grouped and nested pure bindings have
/// identical core and strict value order; performed bindings produce checked
/// binds in source order, anchored by the first single-binding action.
#[test]
fn ac4_strict_evaluation_and_effectful_lowering_keep_source_order() {
    let grouped = "let x : Nat = Zero; y : Nat = Suc x in Suc y";
    let nested = "let x : Nat = Zero in let y : Nat = Suc x in Suc y";
    let mut grouped_env = ElabEnv::new().unwrap();
    let mut nested_env = ElabEnv::new().unwrap();
    let (grouped_core, _) = grouped_env
        .elaborate_expr("ac4_strict_evaluation_source_order", grouped)
        .unwrap();
    let (nested_core, _) = nested_env
        .elaborate_expr("ac4_strict_evaluation_source_order", nested)
        .unwrap();
    assert_eq!(grouped_core, nested_core);
    assert!(matches!(
        grouped_core,
        Term::Let { ref body, .. } if matches!(body.as_ref(), Term::Let { .. })
    ));
    let grouped_value = eval(
        &[],
        &grouped_core,
        &grouped_env.env,
        &mut EvalStore::for_prelude(&grouped_env.prelude_env),
    );
    let ids = CheckedNatIds::from_prelude(&grouped_env.prelude_env);
    assert_eq!(ids.count(&grouped_value), Some(2));

    let effect_grouped =
        "let first = print_line \"first\"; second = print_line \"second\" in second";
    let effect_nested =
        "let first = print_line \"first\" in let second = print_line \"second\" in second";
    let selected_console = || {
        let mut env = ElabEnv::new().expect("prelude");
        env.set_catalog_roots_v1(&[
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
        ])
        .expect("checked catalog root");
        env.elaborate_file("import Capability.Console.Text (print_line)")
            .expect("checked Console.Text home");
        env
    };
    let mut effect_grouped_env = selected_console();
    let mut effect_nested_env = selected_console();
    let (effect_grouped_core, effect_grouped_ty) = effect_grouped_env
        .elaborate_expr("ac4_effectful_lowering_source_order", effect_grouped)
        .unwrap();
    let (effect_nested_core, effect_nested_ty) = effect_nested_env
        .elaborate_expr("ac4_effectful_lowering_source_order", effect_nested)
        .unwrap();
    assert_eq!(effect_grouped_core, effect_nested_core);
    assert_eq!(effect_grouped_ty, effect_nested_ty);
    // `36 §2.4`: both effects are performed, outer first. The anchor is a
    // single-binding let in a fresh environment, whose one action is
    // unambiguously `print_line "first"`.
    let bind = effect_grouped_env.prelude_env.bind_id;
    let (first, outer_k) = bind_parts(&effect_grouped_core, bind)
        .expect("first effect must be the outer bind's action");
    let mut anchor_env = selected_console();
    let (anchor_core, _) = anchor_env
        .elaborate_expr(
            "ac4_effectful_lowering_source_order",
            "let only = print_line \"first\" in only",
        )
        .unwrap();
    let (first_anchor, _) = bind_parts(&anchor_core, anchor_env.prelude_env.bind_id)
        .expect("a performed single let lowers to bind");
    assert_eq!(
        first, first_anchor,
        "the outer bind performs the first binding"
    );
    let Term::Lam(_, outer_body) = outer_k else {
        panic!("the outer bind's continuation must bind `first`");
    };
    let (second, _) =
        bind_parts(outer_body, bind).expect("second effect must be the inner bind's action");
    assert_ne!(
        first, second,
        "distinguishable effects must retain their order"
    );
}
