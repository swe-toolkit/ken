//! LET-4 — sequential multi-binding local `let` groups.

use ken_elaborator::{
    error::ElabError,
    parser::parse_expr,
    resolve::{resolve_expr_standalone, RExpr, RType},
    ElabEnv, Expr,
};

fn erase_spans(mut debug: String) -> String {
    const PREFIX: &str = "Span { start: ";
    while let Some(start) = debug.find(PREFIX) {
        let Some(relative_end) = debug[start..].find(" }") else {
            break;
        };
        debug.replace_range(start..start + relative_end + 2, "Span");
    }
    debug
}

fn resolved_shape(source: &str) -> String {
    let parsed = parse_expr(source).expect("fixture parses");
    let resolved = resolve_expr_standalone(&parsed).expect("fixture resolves");
    erase_spans(format!("{resolved:?}"))
}

/// Split a fully applied registered `bind E R A B action k` into
/// (action, k); None for any other term, including the pre-`36 §2.4`
/// `Let` shape.
fn assert_group_len(source: &str, expected: usize) {
    let parsed = parse_expr(source).expect("boundary fixture parses");
    let Expr::ELet(bindings, _, _) = &parsed else {
        panic!("expected a let expression, got {parsed:?}");
    };
    assert_eq!(bindings.len(), expected);
    for binding in bindings {
        assert_eq!(binding.name_span.start, binding.span.start);
        assert!(binding.span.end >= binding.value.span().end);
        if let Some(annotation) = &binding.annotation {
            assert_eq!(binding.annotation_span.as_ref(), Some(annotation.span()));
        }
    }
}

#[test]
fn ac1_binding_separators_are_context_local() {
    assert_group_len("let x = Zero; y = x in y", 2);
    assert_group_len("let x = match Zero { Zero ↦ Zero; }; y = x in y", 2);
    assert_group_len("let x = let inner = Zero in inner; y = x in y", 2);
    assert_group_len("let f = Nat → Nat; x = f in x", 2);

    let arm_body = parse_expr("match Zero { Zero ↦ let x = Zero; y = x in y; Suc n ↦ n; }")
        .expect("a grouped let in an arm must not consume arm separators");
    let Expr::EMatch { arms, .. } = &arm_body else {
        panic!("expected match fixture");
    };
    assert_eq!(arms.len(), 2);
    assert!(matches!(arms[0].body, Expr::ELet(ref bindings, _, _) if bindings.len() == 2));
}

#[test]
fn ac1_ac2_rejections_are_specific() {
    let trailing = parse_expr("let x = Zero; in x").unwrap_err();
    assert!(matches!(
        trailing,
        ElabError::ParseError { ref msg, .. }
            if msg == "trailing ';' is not allowed before 'in' in a let group"
    ));

    let duplicate = parse_expr("let x = Zero; x = x in x").unwrap_err();
    assert!(matches!(
        duplicate,
        ElabError::ParseError { ref msg, .. }
            if msg == "duplicate local binding 'x' in let group"
    ));

    let comma = parse_expr("let x = Zero, y = x in y").unwrap_err();
    assert!(matches!(comma, ElabError::ParseError { .. }));

    for (source, missing) in [
        ("let x = x; y = Zero in y", "x"),
        ("let x = y; y = Zero in x", "y"),
    ] {
        let mut env = ElabEnv::new().unwrap();
        let error = env
            .elaborate_expr("ac1_ac2_rejections_are_specific", source)
            .unwrap_err();
        assert!(matches!(
            error,
            ElabError::UnboundName { ref name, .. } if name == missing
        ));
    }
}

#[test]
fn ac2_ac3_group_and_nested_forms_resolve_and_lower_identically() {
    let grouped = "let a : Type = Nat; x : a = Zero in x";
    let nested = "let a : Type = Nat in let x : a = Zero in x";
    assert_eq!(resolved_shape(grouped), resolved_shape(nested));

    let parsed = parse_expr(grouped).unwrap();
    let resolved = resolve_expr_standalone(&parsed).unwrap();
    let RExpr::RLet(a, _, _, body, _) = &resolved else {
        panic!("outer binding must lower to RLet");
    };
    let RExpr::RLet(x, Some(ty), rhs, body, _) = &**body else {
        panic!("second binding must lower to nested RLet");
    };
    assert_eq!(a, "a");
    assert_eq!(x, "x");
    assert!(matches!(ty, RType::RVarTy(0, ref name, _) if name == "a"));
    assert!(matches!(**rhs, RExpr::RCon(ref name, _) if name == "Zero"));
    assert!(matches!(**body, RExpr::RVar(0, ref name, _) if name == "x"));

    let mut grouped_env = ElabEnv::new().unwrap();
    let mut nested_env = ElabEnv::new().unwrap();
    let (grouped_core, grouped_ty) = grouped_env
        .elaborate_expr("ac2_ac3_group_and_nested_forms", grouped)
        .unwrap();
    let (nested_core, nested_ty) = nested_env
        .elaborate_expr("ac2_ac3_group_and_nested_forms", nested)
        .unwrap();
    assert_eq!(grouped_core, nested_core);
    assert_eq!(grouped_ty, nested_ty);
}

#[test]
fn ac2_separate_nested_body_may_shadow_a_group_name() {
    let source = "let x : Nat = Zero; y : Nat = x in let x : Nat = Suc y in x";
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_expr("ac2_separate_nested_body_shadow", source)
        .expect("ordinary shadowing in a separately nested body remains legal");
}
