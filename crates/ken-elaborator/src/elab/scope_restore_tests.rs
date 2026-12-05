//! Durable scope invariants. These rows observe the checked error exit and
//! both the restored stack and a subsequent reader. The baseline and repair
//! are distinguished only when cargo disables debug assertions.

use super::*;
use crate::ElabEnv;

fn con(name: &str) -> RExpr {
    RExpr::RCon(name.into(), Span::zero())
}

fn ill_typed() -> RExpr {
    RExpr::RApp(Box::new(con("True")), Box::new(con("True")), Span::zero())
}

#[test]
fn if_error_exit_restores_outer_split() {
    let mut env = ElabEnv::new().expect("checked prelude");
    let mut cx = ElabCtx::new(
        &mut env.env,
        &env.globals,
        &mut env.num_values,
        &env.numeric_env,
        &env.refinement_facts,
        "scope restore: split",
    );
    let outer = cx.mint_split();
    cx.active_splits.push(outer);
    let before = cx.active_splits.clone();
    let result = infer_if(
        &mut cx,
        &con("True"),
        &con("False"),
        &ill_typed(),
        &Span::zero(),
    );
    assert!(
        matches!(result, Err(ElabError::NotAFunction { .. })),
        "{result:?}"
    );

    let condition = Term::constructor(cx.numeric_env.bool_true_id, vec![]);
    cx.push_path(condition, cx.ctx.len(), SplitKind::If);
    assert_eq!(
        (
            &cx.active_splits,
            cx.path_conditions.last().map(|frame| frame.split_id)
        ),
        (&before, Some(outer)),
        "the next refinement path belongs to the original outer split"
    );
}

#[test]
fn convoy_if_error_exit_unhides_next_binder() {
    let mut env = ElabEnv::new().expect("checked prelude");
    let mut cx = ElabCtx::new(
        &mut env.env,
        &env.globals,
        &mut env.num_values,
        &env.numeric_env,
        &env.refinement_facts,
        "scope restore: hidden position",
    );
    let split = cx.mint_split();
    cx.active_splits.push(split);
    cx.convoy_splits.insert(split);
    let hidden_before = cx.hidden_positions.clone();
    let depth_before = cx.ctx.len();
    let result = infer_if_once(
        &mut cx,
        &con("True"),
        &con("False"),
        &ill_typed(),
        &Span::zero(),
    );
    assert!(
        matches!(result, Err(ElabError::NotAFunction { .. })),
        "{result:?}"
    );
    assert_eq!(cx.ctx.len(), depth_before);

    cx.ctx.push(Term::indformer(cx.numeric_env.bool_id, vec![]));
    assert_eq!(
        (&cx.hidden_positions, cx.surface_binding_position(0)),
        (&hidden_before, Some(depth_before)),
        "a new binder reusing the convoy position is visible"
    );
}
