//! Derive implicit instance binders before elaborating the whole head.

use super::*;

pub(super) fn infer_sorts(
    cx: &mut ElabCtx<'_>,
    count: usize,
    head: &RType,
    class_param_kind: Option<&Term>,
) -> Result<Vec<Term>, ElabError> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut taken = vec![false; count];
    // Keep the resolver's indices stable while learning the telescope. Earlier
    // arguments are visited before they are elaborated; unset slots are never
    // used to store a sort that depends on them.
    cx.ctx = Context::from_types(vec![Term::ty(Level::Zero); count]);
    let result = visit(cx, &mut taken, head, class_param_kind);
    let sorts = std::mem::take(&mut cx.ctx).types().cloned().collect();
    result.map(|()| sorts)
}

fn slot(cx: &ElabCtx<'_>, count: usize, ty: &RType) -> Option<usize> {
    let RType::RVarTy(index, _, _) = ty else {
        return None;
    };
    let (position, _) = cx.surface_var(*index)?;
    (position < count).then_some(position)
}

fn visit(
    cx: &mut ElabCtx<'_>,
    taken: &mut [bool],
    ty: &RType,
    expected: Option<&Term>,
) -> Result<(), ElabError> {
    match ty {
        RType::RVarTy(_, name, span) => {
            if let Some(i) = slot(cx, taken.len(), ty) {
                let sort = expected.cloned().unwrap_or_else(|| Term::ty(Level::Zero));
                // A sort for slot i must strengthen from the whole current
                // context to the prefix 0..i without capturing any variables.
                let removed = cx.ctx.len() - i;
                if mentions_removed_var(&sort, removed, 0) {
                    return Err(ElabError::TypeMismatch {
                        span: span.clone(),
                        reason: format!(
                            "instance head variable `{name}` has a sort that depends on a non-earlier binder"
                        ),
                    });
                }
                let sort = weaken(&sort, -(removed as i64));
                if taken[i] {
                    let first = cx.ctx.type_at_level(i).expect("slot is within the context");
                    let prefix = Context::from_types(cx.ctx.types().take(i).cloned());
                    if !convert_type(cx.env, &prefix, first, &sort) {
                        return Err(ElabError::InstanceHeadSortMismatch {
                            name: name.clone(),
                            first: Box::new(first.clone()),
                            second: Box::new(sort),
                            span: span.clone(),
                        });
                    }
                } else {
                    cx.ctx.assume_at_level(i, sort);
                    taken[i] = true;
                }
            }
            Ok(())
        }
        RType::RApp(..) => visit_spine(cx, taken, ty),
        RType::RArr(a, b, _) | RType::REffectArr(a, _, b, _) => {
            visit(cx, taken, a, None)?;
            visit(cx, taken, b, None)
        }
        RType::RPi(_, a, b, _) | RType::RSigma(_, a, b, _) => {
            visit(cx, taken, a, None)?;
            let domain = elab_type(cx, a)?;
            cx.ctx.push(cx.metas.zonk_term(&domain));
            let result = visit(cx, taken, b, None);
            cx.ctx.pop();
            result
        }
        RType::RRefine(_, carrier, _, _) | RType::RTrunc(carrier, _) => {
            visit(cx, taken, carrier, None)
        }
        RType::RCon(..)
        | RType::RCheckedGlobal { .. }
        | RType::RUniv(..)
        | RType::RPatternAliasTy(..)
        | RType::RProj(..) => Ok(()),
    }
}

fn visit_spine(cx: &mut ElabCtx<'_>, taken: &mut [bool], ty: &RType) -> Result<(), ElabError> {
    let mut head = ty;
    let mut args = Vec::new();
    while let RType::RApp(f, a, _) = head {
        args.push(a.as_ref());
        head = f;
    }
    args.reverse();
    // Only inspect the telescope through the final position that contributes a
    // sort at this spine. Nested spines find their own telescope.
    let last = args
        .iter()
        .rposition(|arg| slot(cx, taken.len(), arg).is_some());
    let telescope =
        if last.is_some() && matches!(head, RType::RCon(..) | RType::RCheckedGlobal { .. }) {
            let core = elab_type(cx, head)?;
            if matches!(core, Term::Const { .. } | Term::IndFormer { .. }) {
                Some(kernel_infer_raw(cx.env, &cx.ctx, &core).map_err(|error| {
                    ElabError::KernelRejected {
                        error,
                        span: head.span().clone(),
                    }
                })?)
            } else {
                None
            }
        } else {
            None
        };
    let Some(mut telescope) = telescope else {
        visit(cx, taken, head, None)?;
        for arg in args {
            visit(cx, taken, arg, None)?;
        }
        return Ok(());
    };
    let last = last.expect("the telescope was requested by a bare head variable");
    for (index, arg) in args.into_iter().enumerate() {
        if index > last {
            visit(cx, taken, arg, None)?;
            continue;
        }
        let Term::Pi(domain, codomain) = whnf(cx.env, &cx.ctx, &telescope) else {
            return Err(ElabError::TypeMismatch {
                span: arg.span().clone(),
                reason: format!(
                    "instance head `{}` has no exposed Pi domain at argument {}",
                    head_type_name(head),
                    index + 1,
                ),
            });
        };
        visit(cx, taken, arg, Some(&domain))?;
        if index < last {
            let arg = elab_type(cx, arg)?;
            // Use the same level equation as ordinary type application before
            // substituting this argument into the rest of the telescope.
            if let Ok(actual) = kernel_infer_in_context_open(cx, &cx.ctx, &arg) {
                unify_sorts_up_to_whnf(cx, &domain, &actual);
            }
            telescope = subst0(&codomain, &cx.metas.zonk_term(&arg));
        }
    }
    Ok(())
}

fn mentions_removed_var(term: &Term, removed: usize, depth: usize) -> bool {
    match term {
        Term::Var(index) => *index >= depth && *index - depth < removed,
        Term::Pi(a, b) | Term::Sigma(a, b) | Term::Lam(a, b) => {
            mentions_removed_var(a, removed, depth) || mentions_removed_var(b, removed, depth + 1)
        }
        Term::Let { ty, val, body } => {
            mentions_removed_var(ty, removed, depth)
                || mentions_removed_var(val, removed, depth)
                || mentions_removed_var(body, removed, depth + 1)
        }
        _ => term
            .children()
            .into_iter()
            .any(|child| mentions_removed_var(child, removed, depth)),
    }
}
