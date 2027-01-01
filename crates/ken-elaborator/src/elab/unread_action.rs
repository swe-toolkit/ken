//! Refuse a `let` whose name is an action that nothing reads (`36 §2.4`).
//!
//! Whether a `let` performs its right side is decided by the row of that side, so a `let`
//! can name an action that is not performed. When nothing reads the name, the program goes
//! on without the action and says nothing about it.

use super::*;

/// The error for the `let` that binds `name` to a value of type `ty` over `body`, if that
/// value is an action and neither a later binding of the group nor the body reads the name.
/// Where [`runs_nothing`] holds of the body, its `let` drops no action.
#[inline(never)]
pub(super) fn unread_action(
    cx: &ElabCtx<'_>,
    name: &str,
    ty: &Term,
    body: &RExpr,
    span: &Span,
) -> Option<ElabError> {
    let action = action_type(cx, ty)?;
    if reads_innermost_binder(body) {
        return None;
    }
    Some(ElabError::TypeMismatch {
        span: span.clone(),
        reason: format!(
            "`{name}` names an action (`{}`) that nothing reads, so it would never be performed \
             (36 §2.4). To perform it here, sequence it with `host_bind`, or write the effect on \
             the arrow of the function that gives it (`Int →[Console] HostIO …`). Otherwise \
             leave the binding out",
            type_text(cx, &cx.metas.zonk_term(&action))
        ),
    })
}

/// Whether what has the type `ty` is never run: a proof, a proposition or a type.
#[inline(never)]
pub(super) fn runs_nothing(cx: &ElabCtx<'_>, ty: &Term) -> bool {
    matches!(
        whnf(cx.env, &cx.ctx, &cx.metas.zonk_term(ty)),
        Term::Omega(_) | Term::Type(_)
    ) || is_proposition(cx, ty)
}

/// `ty`, if it is the type of an action. A refined action is one too, and is used as one, so
/// for it the answer is the type without the refinement. Reduction alone does not see through
/// a name that an enclosing `let` gives to a type: there the answer is what it stands for.
fn action_type<'t>(cx: &ElabCtx<'_>, ty: &'t Term) -> Option<Cow<'t, Term>> {
    let mut ty = Cow::Borrowed(ty);
    loop {
        if let_itree_parts(cx, &ty).is_some() {
            return Some(ty);
        }
        if let Some((carrier, _)) = subset_refinement(cx, &ty) {
            ty = Cow::Owned(carrier);
            continue;
        }
        if cx.let_values.is_empty() {
            return None;
        }
        let normal = whnf(cx.env, &cx.ctx, &cx.metas.zonk_term(&ty));
        let (head, arguments) = peel_app(&normal);
        let Term::Var(index) = head else {
            return None;
        };
        let value = cx
            .ctx
            .len()
            .checked_sub(index + 1)
            .and_then(|at| cx.let_values.iter().find(|(position, _)| *position == at));
        let value = weaken(&value?.1, index as i64 + 1);
        ty = Cow::Owned(arguments.into_iter().fold(value, Term::app));
    }
}

/// A part of a resolved expression, and the number of binders between it and the binder
/// that is asked for.
enum Part<'e> {
    Expr(&'e RExpr, usize),
    Type(&'e RType, usize),
}

/// Whether `body` reads the binder that it stands directly under. Every variant is named,
/// so that one which gains a child must say here how it is searched. The parts are on a
/// worklist, because a group of `let`s can be long.
fn reads_innermost_binder(body: &RExpr) -> bool {
    use Part::{Expr, Type};
    let mut parts = vec![Expr(body, 0)];
    while let Some(part) = parts.pop() {
        match part {
            Expr(expr, at) => match expr {
                RExpr::RVar(index, _, _) => {
                    if *index == at {
                        return true;
                    }
                }
                // None of these reads a `let`: an alias and a recursive result belong to a
                // pattern, a cell to its space, and no surface name reaches a slot local.
                RExpr::RPatternAlias(..)
                | RExpr::RRecursiveResult { .. }
                | RExpr::RCell(..)
                | RExpr::RSlotLocal { .. }
                | RExpr::RCon(..)
                | RExpr::RCheckedGlobal { .. }
                | RExpr::RUniv(..)
                | RExpr::RNumLit(..)
                | RExpr::RStr(..)
                | RExpr::RCharLit(..)
                | RExpr::RByteStr(..)
                | RExpr::RAttachedProofRef { .. } => {}
                RExpr::RLam(_, inner, _) => parts.push(Expr(inner, at + 1)),
                RExpr::ROld(inner, _)
                | RExpr::RBecomes(_, _, inner, _)
                | RExpr::RProj(inner, _, _)
                | RExpr::RPosProj(inner, _, _)
                | RExpr::RTrunc(inner, _) => parts.push(Expr(inner, at)),
                RExpr::RApp(first, second, _)
                | RExpr::RBinOp(_, first, second, _)
                | RExpr::RArrow(first, second, _)
                | RExpr::RStandardOp {
                    op: _,
                    lhs: first,
                    rhs: second,
                    span: _,
                } => {
                    parts.extend([Expr(first, at), Expr(second, at)]);
                }
                RExpr::RAsc(inner, ty, _) => parts.extend([Expr(inner, at), Type(ty, at)]),
                RExpr::RPi(_, domain, codomain, _) | RExpr::RSigma(_, domain, codomain, _) => {
                    parts.extend([Type(domain, at), Expr(codomain, at + 1)]);
                }
                RExpr::RLet(_, annotation, value, body, _) => {
                    parts.extend(annotation.iter().map(|ty| Type(ty, at)));
                    parts.extend([Expr(body, at + 1), Expr(value, at)]);
                }
                RExpr::RIf {
                    condition,
                    then_branch,
                    else_branch,
                    span: _,
                } => {
                    parts.extend([condition, then_branch, else_branch].map(|e| Expr(e, at)));
                }
                RExpr::RPair(children, _)
                | RExpr::RInfixSpine {
                    operands: children,
                    operators: _,
                    span: _,
                } => {
                    parts.extend(children.iter().map(|child| Expr(child, at)));
                }
                RExpr::RRecord {
                    base,
                    fields,
                    span: _,
                } => {
                    parts.extend(base.iter().map(|base| Expr(base, at)));
                    parts.extend(fields.iter().map(|(_, value, _)| Expr(value, at)));
                }
                RExpr::RMatch {
                    scrut,
                    equation: _,
                    arms,
                    span: _,
                } => {
                    parts.push(Expr(scrut, at));
                    for arm in arms {
                        let at = at + arm.scope_width;
                        parts.extend(arm.guard.iter().map(|guard| Expr(guard, at)));
                        parts.push(Expr(&arm.body, at));
                    }
                }
            },
            Type(ty, at) => match ty {
                RType::RVarTy(index, _, _) => {
                    if *index == at {
                        return true;
                    }
                }
                RType::RUniv(..)
                | RType::RCon(..)
                | RType::RCheckedGlobal { .. }
                | RType::RPatternAliasTy(..) => {}
                RType::RTrunc(inner, _) => parts.push(Type(inner, at)),
                RType::RPi(_, domain, codomain, _) | RType::RSigma(_, domain, codomain, _) => {
                    parts.extend([Type(domain, at), Type(codomain, at + 1)]);
                }
                RType::RArr(first, second, _)
                | RType::REffectArr(first, _, second, _)
                | RType::RApp(first, second, _) => {
                    parts.extend([Type(first, at), Type(second, at)]);
                }
                RType::RRefine(_, carrier, predicate, _) => {
                    parts.extend([Type(carrier, at), Expr(predicate, at + 1)]);
                }
                RType::RProj(base, _, _) => parts.push(Expr(base, at)),
            },
        }
    }
    false
}

/// The type as a program writes it, with `_` for a part that has no global name.
fn type_text(cx: &ElabCtx<'_>, ty: &Term) -> String {
    let (head, arguments) = peel_app(ty);
    let head = match head {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => cx
            .globals
            .iter()
            .filter(|(_, candidate)| **candidate == id)
            .map(|(name, _)| name.as_str())
            // Several names can stand for one identity: always the same one.
            .min_by_key(|name| (name.len(), *name)),
        _ => None,
    };
    let Some(head) = head else {
        return "_".into();
    };
    arguments.iter().fold(head.to_owned(), |text, argument| {
        let argument = type_text(cx, argument);
        if argument.contains(' ') {
            format!("{text} ({argument})")
        } else {
            format!("{text} {argument}")
        }
    })
}
