//! Elaborate a `let` and every `let` that is directly its body.
//!
//! The walk keeps one heap entry per binding instead of a set of native
//! frames. Context changes, splits and retries happen in the order of the
//! recursive definition: a `let` mints its split, elaborates its value, opens
//! its binders, elaborates its body, closes its binders and leaves its split.
//!
//! FRAME BUDGET: a value can itself hold a `match` over further `let`s, so
//! [`LetWalk::run`], [`LetWalk::enter`] and [`LetWalk::elaborate_value`]
//! stay live across each such nesting (`elab_recursive_frame_budget` row M).
//! They hold references and flags only; what moves terms or errors is
//! outlined and returns before the next elaboration starts.

use super::*;

/// What one `let` is elaborated for. Its body has the same kind of goal, under
/// its binders.
enum Goal {
    /// Check against this type, scoped outside the binders.
    Check(Term),
    Infer,
}

impl Goal {
    fn expected(&self) -> Option<&Term> {
        match self {
            Goal::Check(expected) => Some(expected),
            Goal::Infer => None,
        }
    }
}

/// One `let` whose value or body is being elaborated, with everything its
/// return owes.
struct Level<'e> {
    name: &'e str,
    ty_opt: &'e Option<RType>,
    rhs: &'e RExpr,
    body: &'e RExpr,
    span: &'e Span,
    goal: Goal,
    /// This level's own split. `None` for the unsequenced fallback of a
    /// performed `let`, which runs under the split its caller opened.
    split: Option<Split>,
    /// The value of `returned_tree_mode` to restore on return, when this
    /// `let` is not itself a result position.
    outer_returned_tree_mode: Option<bool>,
    value: Option<Result<(Term, Term), ElabError>>,
    binders: Option<Binders>,
}

struct Split {
    id: u64,
    /// Taken by the one retry.
    snapshot: Option<refinement_snapshot::Snapshot>,
}

/// The scope an elaborated value opens over the body.
struct Binders {
    rhs_core: Term,
    rhs_ty: Term,
    equation: Option<Term>,
    convoy: bool,
    path_base: usize,
    /// The refusal of an inferred `let` whose name is an unread action. Only the type of
    /// its body shows whether the body runs at all.
    unread: Option<ElabError>,
}

/// The core term, and its type when the goal was [`Goal::Infer`].
type Outcome = Result<(Term, Option<Term>), ElabError>;

pub(super) struct LetWalk<'e, 'p> {
    levels: Vec<Level<'e>>,
    result_predicates: &'p [ResultPredicate],
    /// Whether the innermost level may take the `36 §2.4` sequenced arm.
    sequencing: bool,
    outcome: Option<Outcome>,
}

impl<'e, 'p> LetWalk<'e, 'p> {
    /// A group headed by this `let`, checked at `expected` or inferred.
    #[inline(never)]
    pub(super) fn new(
        name: &'e str, ty_opt: &'e Option<RType>, rhs: &'e RExpr, body: &'e RExpr, span: &'e Span,
        expected: Option<&Term>, result_predicates: &'p [ResultPredicate],
    ) -> Box<Self> {
        let goal = expected.map_or(Goal::Infer, |expected| Goal::Check(expected.clone()));
        Box::new(Self {
            levels: vec![Level::new(name, ty_opt, rhs, body, span, goal)],
            result_predicates,
            sequencing: true,
            outcome: None,
        })
    }

    /// Elaborate the group, its first `let` under a split of its own.
    pub(super) fn run(&mut self, cx: &mut ElabCtx) {
        self.open_split(cx);
        self.run_opened(cx);
    }

    /// Elaborate the group with its first `let` unsequenced, under the split
    /// that the performed route already opened for it.
    pub(super) fn run_unsequenced(&mut self, cx: &mut ElabCtx) {
        self.sequencing = false;
        self.run_opened(cx);
    }

    fn run_opened(&mut self, cx: &mut ElabCtx) {
        loop {
            if self.enter(cx) {
                if self.descend(cx) {
                    continue;
                }
                self.elaborate_body(cx);
            }
            if self.leave(cx) {
                return;
            }
        }
    }

    #[inline(never)]
    pub(super) fn into_checked(self: Box<Self>) -> Result<Term, ElabError> {
        self.outcome.expect("the group ran").map(|(core, _)| core)
    }

    #[inline(never)]
    pub(super) fn into_inferred(self: Box<Self>) -> Result<(Term, Term), ElabError> {
        self.outcome.expect("the group ran")
            .map(|(core, ty)| (core, ty.expect("an inferred let has a type")))
    }

    fn innermost(&mut self) -> &mut Level<'e> {
        self.levels.last_mut().expect("the group has an open let")
    }

    #[inline(never)]
    fn open_split(&mut self, cx: &mut ElabCtx) {
        let id = cx.mint_split();
        cx.active_splits.push(id);
        let snapshot = Some(refinement_snapshot::Snapshot::capture(cx));
        self.innermost().split = Some(Split { id, snapshot });
    }

    /// Elaborate the innermost `let`'s value and open its binders. `false`
    /// when that produced the level's outcome: an error, or a performed `let`,
    /// whose bind elaborated its body too.
    #[inline(never)]
    fn enter(&mut self, cx: &mut ElabCtx) -> bool {
        if self.may_perform(cx) {
            self.perform(cx);
            return false;
        }
        self.elaborate_value(cx);
        if self.may_perform_after_all(cx) {
            self.perform(cx);
            return false;
        }
        self.open_binders(cx)
    }

    #[inline(never)]
    fn may_perform(&mut self, cx: &ElabCtx<'_>) -> bool {
        let sequencing = self.sequencing;
        let level = self.innermost();
        sequencing && let_may_perform(cx, level.rhs, level.goal.expected())
    }

    /// Asks again once the value is elaborated, because only that shows what it reads of
    /// class values. If it performs, what the elaboration left is taken back. The reads stay
    /// noted, so a `let` inside the value is not asked twice when it is elaborated again.
    #[inline(never)]
    fn may_perform_after_all(&mut self, cx: &mut ElabCtx) -> bool {
        let sequencing = self.sequencing;
        let level = self.innermost();
        let value = level.value.as_ref().expect("the value was elaborated");
        let expected = level.goal.expected();
        if !sequencing || !performs_by_its_class_reads(cx, level.ty_opt, level.rhs, value, expected)
        {
            return false;
        }
        // A `let` that was entered again has none, and knew the reads from the start.
        let Some(split) = &mut level.split else {
            return false;
        };
        let Some(snapshot) = split.snapshot.take() else {
            return false;
        };
        if let Err(error) = snapshot.rollback(cx) {
            level.value = Some(Err(error));
            return false;
        }
        split.snapshot = Some(refinement_snapshot::Snapshot::capture(cx));
        level.value = None;
        true
    }

    #[inline(never)]
    fn perform(&mut self, cx: &mut ElabCtx) {
        let result_predicates = self.result_predicates;
        let Level { name, ty_opt, rhs, body, span, ref goal, .. } = *self.innermost();
        let outcome = match goal {
            Goal::Check(expected) =>
                check_performed_let(cx, name, ty_opt, rhs, body, expected, span, result_predicates)
                    .map(|core| (core, None)),
            Goal::Infer => infer_performed_let(cx, name, ty_opt, rhs, body, span)
                .map(|(core, ty)| (core, Some(ty))),
        };
        self.outcome = Some(outcome);
    }

    #[inline(never)]
    fn elaborate_value(&mut self, cx: &mut ElabCtx) {
        #[cfg(test)]
        stack_probe::visit();
        let level = self.innermost();
        level.value = Some(prepare_let_rhs(cx, level.ty_opt, level.rhs, level.span));
    }

    #[inline(never)]
    fn open_binders(&mut self, cx: &mut ElabCtx) -> bool {
        match self.innermost().open_binders(cx) {
            Ok(()) => true,
            Err(error) => {
                self.outcome = Some(Err(error));
                false
            }
        }
    }

    /// Make the innermost `let`'s body the next level when it is a `let`,
    /// entered as `check_result_position` or `infer` would enter it. Both hand
    /// a `let` straight to `check_let` or `infer_let`, hiding
    /// `returned_tree_mode` unless the `let` is a result position.
    #[inline(never)]
    fn descend(&mut self, cx: &mut ElabCtx) -> bool {
        let level = self.innermost();
        let RExpr::RLet(name, ty_opt, rhs, body, span) = level.body else { return false };
        if !cx.result_predicates.is_empty() {
            return false; // The recursive entry reports the escaped predicate.
        }
        let goal = level.body_goal();
        let is_result_position = goal.expected().is_some_and(|expected| {
            !self.result_predicates.is_empty()
                || (cx.returned_tree_mode && let_itree_parts(cx, expected).is_some())
        });
        let mut inner = Level::new(name, ty_opt, rhs, body, span, goal);
        if cx.returned_tree_mode && !is_result_position {
            cx.returned_tree_mode = false;
            inner.outer_returned_tree_mode = Some(true);
        }
        self.levels.push(inner);
        self.sequencing = true;
        self.open_split(cx);
        true
    }

    #[inline(never)]
    fn elaborate_body(&mut self, cx: &mut ElabCtx) {
        let result_predicates = self.result_predicates;
        let level = self.innermost();
        let outcome = match level.body_goal() {
            Goal::Check(expected) =>
                check_result_position(cx, level.body, &expected, level.span, result_predicates)
                    .map(|core| (core, None)),
            Goal::Infer => infer(cx, level.body).map(|(core, ty)| (core, Some(ty))),
        };
        self.outcome = Some(outcome);
    }

    /// Return the outcome through the levels it completes. `false` when one of
    /// them must be entered again, with its equation bound.
    #[inline(never)]
    fn leave(&mut self, cx: &mut ElabCtx) -> bool {
        while let Some(mut level) = self.levels.pop() {
            if let Some(binders) = level.binders.take() {
                let body = self.outcome.take().expect("a body has an outcome");
                self.outcome = Some(level.close_binders(cx, binders, body));
            }
            if let Some(split) = &mut level.split {
                let retry = match &self.outcome {
                    Some(Err(ElabError::RefinementSplitDemand { split_id, .. }))
                        if *split_id == split.id => split.snapshot.take(),
                    _ => None,
                };
                let split_id = split.id;
                if let Some(snapshot) = retry {
                    match snapshot.rollback(cx) {
                        Ok(()) => {
                            cx.convoy_splits.insert(split_id);
                            self.outcome = None;
                            self.levels.push(level);
                            self.sequencing = true;
                            return false;
                        }
                        Err(error) => self.outcome = Some(Err(error)),
                    }
                }
                leave_split(cx, split_id);
            }
            if let Some(mode) = level.outer_returned_tree_mode {
                cx.returned_tree_mode = mode;
            }
        }
        true
    }
}

impl<'e> Level<'e> {
    fn new(
        name: &'e str, ty_opt: &'e Option<RType>, rhs: &'e RExpr, body: &'e RExpr,
        span: &'e Span, goal: Goal,
    ) -> Self {
        Self {
            name, ty_opt, rhs, body, span, goal,
            split: None, outer_returned_tree_mode: None, value: None, binders: None,
        }
    }

    /// The goal of the body, under this level's open binders.
    fn body_goal(&self) -> Goal {
        let binders = self.binders.as_ref().expect("the binders are open");
        match &self.goal {
            Goal::Check(expected) =>
                Goal::Check(weaken(expected, if binders.convoy { 2 } else { 1 })),
            Goal::Infer => Goal::Infer,
        }
    }

    /// Refuse a value that performs unsequenced, then open the binders. A
    /// checked `let` first refines its value by the enclosing indexed-match
    /// branches.
    fn open_binders(&mut self, cx: &mut ElabCtx) -> Result<(), ElabError> {
        let (mut rhs_core, mut rhs_ty) = self.value.take().expect("the value was elaborated")?;
        let expected = self.goal.expected();
        if expected.is_some() {
            refine_let_rhs(cx, &mut rhs_core, &mut rhs_ty)?;
        }
        refuse_unsequenced_performed_let(cx, self.rhs, &rhs_ty, expected, self.span)?;
        let unread = unread_action::unread_action(cx, self.name, &rhs_ty, self.body, self.span);
        let unread = match (unread, expected) {
            (Some(error), Some(expected)) if !unread_action::runs_nothing(cx, expected) => {
                return Err(error)
            }
            (Some(_), Some(_)) => None,
            (unread, _) => unread,
        };
        let equation = let_equation(cx, &rhs_ty, &rhs_core);
        let convoy = cx.active_splits.last().is_some_and(|id| cx.convoy_splits.contains(id));
        if convoy && equation.is_none() {
            return Err(ElabError::TypeMismatch {
                span: self.span.clone(),
                reason: if expected.is_some() {
                    "let result has no informative checked equation".into()
                } else {
                    "inferred let has no informative checked equation".into()
                },
            });
        }
        let latent = let_latent(cx, self.ty_opt, self.rhs, &rhs_ty, false);
        cx.push_match_binder(rhs_ty.clone(), MatchBinderOrigin::UserLocal);
        cx.push_let_latent(latent);
        cx.let_values.push((cx.ctx.len() - 1, rhs_core.clone()));
        let path_base = cx.path_conditions.len();
        if let Some(equation) = &equation {
            cx.push_path(equation.clone(), cx.ctx.len(), SplitKind::Let);
            if convoy {
                let position = cx.ctx.len();
                cx.push_match_binder(equation.clone(), MatchBinderOrigin::GeneratedEquation);
                cx.hidden_positions.push(position);
                cx.path_conditions.last_mut().expect("let path installed").witness_position =
                    Some(position);
            }
        }
        self.binders = Some(Binders { rhs_core, rhs_ty, equation, convoy, path_base, unread });
        Ok(())
    }

    /// Close the binders, whatever the body's outcome, and build the core.
    fn close_binders(&self, cx: &mut ElabCtx, binders: Binders, body: Outcome) -> Outcome {
        let Binders { rhs_core, rhs_ty, equation, convoy, path_base, unread } = binders;
        let body = match (body, unread) {
            (Ok((_, Some(ty))), Some(error)) if !unread_action::runs_nothing(cx, &ty) => Err(error),
            (body, _) => body,
        };
        cx.path_conditions.truncate(path_base);
        if convoy {
            let top = cx.ctx.len() - 1;
            leave_hidden_position(cx, top);
            cx.ctx.pop();
        }
        cx.ctx.pop();
        cx.pop_let_latent();
        cx.let_values.pop().expect("local let value is balanced with its binder");
        let (body_core, body_ty) = body?;
        let (body_core, body_ty) = match equation.filter(|_| convoy) {
            Some(equation) =>
                self.apply_convoy(cx, equation, &rhs_core, &rhs_ty, body_core, body_ty)?,
            None => (body_core, body_ty),
        };
        let body_ty = body_ty.map(|ty| subst0(&ty, &rhs_core));
        let rhs_core = ascribe_introduction_let_value(rhs_core, &rhs_ty);
        let core = Term::Let {
            ty: Box::new(rhs_ty),
            val: Box::new(rhs_core),
            body: Box::new(body_core),
        };
        Ok((core, body_ty))
    }

    /// Discharge the body's equation binder with reflexivity of the value.
    fn apply_convoy(
        &self, cx: &ElabCtx<'_>, equation: Term, rhs_core: &Term, rhs_ty: &Term,
        body_core: Term, body_ty: Option<Term>,
    ) -> Outcome {
        let (codomain, outer_ty) = match (&self.goal, body_ty) {
            (Goal::Check(expected), _) => (weaken(expected, 2), None),
            (Goal::Infer, body_ty) => {
                let body_ty = body_ty.expect("an inferred let body has a type");
                let without_proof =
                    lower_binders(&body_ty, 1, 0).map_err(|_| ElabError::TypeMismatch {
                        span: self.span.clone(),
                        reason: "inferred let result type depends on its equation proof".into(),
                    })?;
                (body_ty, Some(without_proof))
            }
        };
        let witness = if kernel_infer_raw(cx.env, &cx.ctx, rhs_core).is_ok() {
            rhs_core.clone()
        } else {
            ascribe_introduction_let_value(rhs_core.clone(), rhs_ty)
        };
        let function = Term::Ascript(
            Box::new(Term::lam(equation.clone(), body_core)),
            Box::new(Term::pi(equation, codomain)),
        );
        Ok((Term::app(function, Term::Refl(Box::new(weaken(&witness, 1)))), outer_ty))
    }
}

/// Bind each `(type, value)` around `body`, the first outermost.
pub(super) fn bind_all(bindings: Vec<(Term, Term)>, body: Term) -> Term {
    bindings.into_iter().rev().fold(body, |body, (ty, val)| Term::Let {
        ty: Box::new(ty),
        val: Box::new(val),
        body: Box::new(body),
    })
}

/// Rebuild the `let` `term` and every `let` that is directly its body, in one
/// native frame. `walk` maps each type and value, and then the body, given how
/// many of the group's binders are above it.
#[inline(never)]
pub(super) fn rebuild(term: &Term, mut walk: impl FnMut(&Term, usize) -> Term) -> Term {
    let (mut bindings, mut inner) = (Vec::new(), term);
    while let Term::Let { ty, val, body } = inner {
        let binders = bindings.len();
        let ty = walk(ty, binders);
        bindings.push((ty, walk(val, binders)));
        inner = body;
    }
    let body = walk(inner, bindings.len());
    bind_all(bindings, body)
}

/// The native stack position at which each `let` value is elaborated.
#[cfg(test)]
pub(super) mod stack_probe {
    use std::cell::RefCell;

    thread_local! {
        static POSITIONS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }

    #[inline(never)]
    pub(super) fn visit() {
        let here = 0u8;
        let position = std::hint::black_box(&raw const here) as usize;
        POSITIONS.with_borrow_mut(|positions| positions.push(position));
    }

    /// Run `run` and return the positions it visited, in order.
    pub(in crate::elab) fn record(run: impl FnOnce()) -> Vec<usize> {
        POSITIONS.take();
        run();
        POSITIONS.take()
    }
}

#[cfg(test)]
#[path = "let_group_tests.rs"]
mod let_group_tests;
