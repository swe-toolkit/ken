//! The stored steps that are built without their rest.
//!
//! A step that the program stores and never performs is still a value, so it has to be
//! built. Its last field, the function that gives the rest of the action, is never
//! called: nothing performs the step, and no fold or match reads the field. So the rest
//! is not lowered, and a word that ends the program stands in its place
//! (`Lowering::unbuilt_rest`).
//!
//! This holds for the whole program or not at all. It needs two facts that the plan can
//! show, and if one of them fails, every rest is built:
//!
//! 1. Every action that a performed place gets is followed to its construction, and
//!    each step found there is one of `performed_steps`
//!    ([`StaticTransitionPlan::unfollowed_performed_answer`]).
//! 2. No `match` on a step, and no fold that builds a stored step, uses the rest of the
//!    step it looks at, other than in a rest that is not built either
//!    ([`StaticTransitionPlan::reader_of_a_stored_rest`]).
//!
//! Two kinds of function are no starting point of the first walk, because nothing in their
//! answers says that they perform an action: one that answers only with its own
//! parameters and calls, and one that answers only with what an action it performs has
//! given it. The erasure refuses an action that is not known at such a place, so none
//! gets there today.

use std::collections::BTreeSet;

use super::responses::{response_parents, ResponseParents};
use super::{RuntimeExpr, StaticOriginId, StaticTransitionPlan};
use crate::cranelift_backend::CraneliftBackendError;
use crate::{RuntimeSymbol, RuntimeValue};

/// The names that a case binds for the results of its fold: `count` of them, after
/// `first` other names.
#[derive(Clone, Copy, Default)]
struct FoldResults {
    first: usize,
    count: usize,
}

impl FoldResults {
    fn under(self, binders: usize) -> Self {
        Self {
            first: self.first + binders,
            ..self
        }
    }

    fn names(self, index: u32) -> bool {
        (self.first..self.first + self.count).contains(&(index as usize))
    }
}

/// The position of the rest among the two fields of a step.
const REST: usize = 1;

fn is_step(expr: &RuntimeExpr, vis: &RuntimeSymbol) -> bool {
    matches!(expr, RuntimeExpr::Construct { constructor, args }
        if constructor == vis && args.len() == REST + 1)
}

/// How many names the child of `expr` at `position` sees that `expr` does not.
fn binders_at(expr: &RuntimeExpr, position: usize) -> usize {
    match (expr, position.checked_sub(1)) {
        (RuntimeExpr::Let { .. }, Some(_)) => 1,
        (RuntimeExpr::Match { cases, .. }, Some(case)) => cases[case].binders,
        (RuntimeExpr::ComputationalMatch { cases, .. }, Some(case)) => {
            cases[case].argument_binders + cases[case].ih_binder_count()
        }
        _ => 0,
    }
}

impl StaticTransitionPlan<'_> {
    /// Whether the step at `origin` is built without its rest.
    pub(in crate::cranelift_backend) fn rest_is_unbuilt(&self, origin: StaticOriginId) -> bool {
        self.unbuilt_rests.contains(&origin)
    }

    /// Whether the field at `position` of the constructor at `origin` is a rest that is
    /// not built.
    pub(in crate::cranelift_backend) fn field_is_unbuilt(
        &self,
        origin: StaticOriginId,
        position: usize,
    ) -> bool {
        position == REST && self.rest_is_unbuilt(origin)
    }

    /// Whether the fold at `fold` never looks at the rest of a step. Then the rest may be
    /// the word that ends the program, and the fold must not decode it.
    pub(in crate::cranelift_backend) fn fold_reads_no_rest(
        &self,
        fold: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        if self.unbuilt_rests.is_empty() {
            return Ok(false);
        }
        let vis = &self.process_symbols.itree_vis;
        match self.planned_occurrence_expr(fold)? {
            RuntimeExpr::ComputationalMatch { cases, .. }
                if cases.iter().any(|case| case.constructor == *vis) =>
            {
                Ok(!self.reads_the_rest_of_its_step(fold, &self.unbuilt_rests)?)
            }
            _ => Ok(false),
        }
    }

    /// See the module text. The set holds outermost steps only: a step that stands in the
    /// rest of one of them goes away with that rest.
    pub(super) fn derive_unbuilt_rests(
        &self,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let vis = &self.process_symbols.itree_vis;
        let stored = self
            .source_occurrences
            .iter()
            .flatten()
            .filter(|occurrence| is_step(occurrence.expr, vis))
            .map(|occurrence| occurrence.static_origin)
            .filter(|origin| !self.performed_steps.contains(origin))
            .collect::<BTreeSet<_>>();
        #[cfg(test)]
        let whatever_reads_it = tests::NO_REST_IS_BUILT.get();
        #[cfg(not(test))]
        let whatever_reads_it = false;
        if stored.is_empty()
            || !whatever_reads_it
                && (self.unfollowed_performed_answer()?.is_some()
                    || self.reader_of_a_stored_rest(&stored)?.is_some())
        {
            return Ok(BTreeSet::new());
        }
        let parents = response_parents(self)?;
        let inside_a_stored_rest = |step: StaticOriginId| {
            let mut cursor = step;
            while let Some(&(parent, position)) = parents.get(&cursor) {
                if position == REST && stored.contains(&parent) {
                    return true;
                }
                cursor = parent;
            }
            false
        };
        Ok(stored
            .iter()
            .copied()
            .filter(|step| !inside_a_stored_rest(*step))
            .collect())
    }

    /// The first place that answers a performed place with an action the plan cannot
    /// follow to its construction, or with a step that is not in `performed_steps`.
    fn unfollowed_performed_answer(&self) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
        let vis = &self.process_symbols.itree_vis;
        let mut pending = self.places_that_perform()?;
        let mut seen = BTreeSet::new();
        while let Some((origin, results)) = pending.pop() {
            if !seen.insert(origin) {
                continue;
            }
            let child = |position| self.semantic.child_origin(origin, position);
            let expr = self.planned_occurrence_expr(origin)?;
            match expr {
                RuntimeExpr::CheckedBracketFinalizer { .. }
                | RuntimeExpr::CheckedJoinSite { .. }
                | RuntimeExpr::CheckedSubcontinuationFrame { .. }
                | RuntimeExpr::CheckedRecursiveInvocation { .. }
                | RuntimeExpr::CheckedComputationalIHSlots { .. } => {
                    pending.push((child(0)?, results));
                }
                // The result of a fold for the rest of a step. The fold's scrutinee is a
                // starting point of its own.
                RuntimeExpr::CheckedComputationalIHInvocation { .. } => {}
                RuntimeExpr::Let { .. } => pending.push((child(1)?, results.under(1))),
                RuntimeExpr::If { .. } => {
                    pending.push((child(1)?, results));
                    pending.push((child(2)?, results));
                }
                RuntimeExpr::Match { cases, .. } => {
                    for position in 1..=cases.len() {
                        pending.push((child(position)?, results.under(binders_at(expr, position))));
                    }
                }
                RuntimeExpr::ComputationalMatch { cases, .. } => {
                    if cases.iter().any(|case| case.constructor == *vis) {
                        pending.push((child(0)?, results));
                    }
                    for (case, position) in cases.iter().zip(1..) {
                        let count = case.ih_binder_count();
                        pending.push((child(position)?, FoldResults { first: 0, count }));
                    }
                }
                RuntimeExpr::Construct { constructor, .. } if constructor == vis => {
                    if !is_step(expr, vis) || !self.performed_steps.contains(&origin) {
                        return Ok(Some(origin));
                    }
                    let mut rest = child(REST)?;
                    while let RuntimeExpr::CheckedComputationalIHInvocation { .. } =
                        self.planned_occurrence_expr(rest)?
                    {
                        rest = self.semantic.child_origin(rest, 0)?;
                    }
                    match self.planned_occurrence_expr(rest)? {
                        RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } => {
                            let body = self.semantic.child_origin(rest, 0)?;
                            pending.push((body, FoldResults::default()));
                        }
                        RuntimeExpr::Var(index) if results.names(*index) => {}
                        RuntimeExpr::Call { callee, .. }
                            if matches!(callee.as_ref(),
                                RuntimeExpr::Var(index) if results.names(*index)) => {}
                        _ => return Ok(Some(rest)),
                    }
                }
                RuntimeExpr::DeclarationRef { symbol } => {
                    let Some(body) = self.declaration_occurrence_origin(symbol.as_str()) else {
                        return Ok(Some(origin));
                    };
                    pending.push((body, FoldResults::default()));
                }
                RuntimeExpr::Call { callee, .. } => {
                    let function = match callee.as_ref() {
                        RuntimeExpr::Var(index) if results.names(*index) => continue,
                        RuntimeExpr::DeclarationRef { symbol } => {
                            self.declaration_occurrence_origin(symbol.as_str())
                        }
                        _ => Some(child(0)?),
                    };
                    let Some(function) = function else {
                        return Ok(Some(origin));
                    };
                    if !matches!(
                        self.planned_occurrence_expr(function)?,
                        RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. }
                    ) {
                        return Ok(Some(origin));
                    }
                    let body = self.semantic.child_origin(function, 0)?;
                    pending.push((body, FoldResults::default()));
                }
                RuntimeExpr::Var(index) if results.names(*index) => {}
                // None of these is an action.
                RuntimeExpr::Construct { .. }
                | RuntimeExpr::PrimitiveCall { .. }
                | RuntimeExpr::Trap(_)
                | RuntimeExpr::Value(
                    RuntimeValue::Bool(_)
                    | RuntimeValue::Int(_)
                    | RuntimeValue::Bytes(_)
                    | RuntimeValue::String(_),
                ) => {}
                RuntimeExpr::Value(RuntimeValue::Constructor { constructor, .. })
                    if constructor != vis => {}
                RuntimeExpr::Value(
                    RuntimeValue::Constructor { .. }
                    | RuntimeValue::Record { .. }
                    | RuntimeValue::ClosureRef { .. }
                    | RuntimeValue::Unknown,
                )
                | RuntimeExpr::Var(_)
                | RuntimeExpr::Project { .. }
                | RuntimeExpr::Record { .. }
                | RuntimeExpr::Effect { .. }
                | RuntimeExpr::Closure { .. }
                | RuntimeExpr::LexicalClosure { .. }
                | RuntimeExpr::ImportedDeclarationRef { .. } => return Ok(Some(origin)),
            }
        }
        Ok(None)
    }

    /// Where the walk of the first fact starts: the bodies that answer with an action or
    /// stand in the operation of a step, as the body of a bracket does, and what a
    /// performing fold looks at.
    fn places_that_perform(
        &self,
    ) -> Result<Vec<(StaticOriginId, FoldResults)>, CraneliftBackendError> {
        let vis = &self.process_symbols.itree_vis;
        let ret = &self.process_symbols.itree_ret;
        let parents = response_parents(self)?;
        let mut places = Vec::new();
        for occurrence in self.source_occurrences.iter().flatten() {
            let origin = occurrence.static_origin;
            let parent = parents.get(&origin).copied();
            let body = match occurrence.expr {
                RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } => {
                    let continues_a_step = match parent {
                        Some((parent, position)) => {
                            position == REST && is_step(self.planned_occurrence_expr(parent)?, vis)
                        }
                        None => false,
                    };
                    (!continues_a_step)
                        .then(|| self.semantic.child_origin(origin, 0))
                        .transpose()?
                }
                _ => parent.is_none().then_some(origin),
            };
            if let Some(body) = body {
                let mut performs = false;
                for answer in self.answers_of(body)? {
                    performs |= matches!(self.planned_occurrence_expr(answer)?,
                        RuntimeExpr::Construct { constructor, .. }
                            if constructor == vis || constructor == ret)
                        && !self.is_performed_inside(&parents, answer, body)?;
                }
                let mut inner = origin;
                while let Some(&(outer, position)) = parents.get(&inner) {
                    performs |=
                        position != REST && is_step(self.planned_occurrence_expr(outer)?, vis);
                    inner = outer;
                }
                if performs {
                    places.push((body, FoldResults::default()));
                }
            }
            if self.performs_what_it_looks_at(origin)? {
                places.push((
                    self.semantic.child_origin(origin, 0)?,
                    FoldResults::default(),
                ));
            }
        }
        Ok(places)
    }

    /// Whether a fold in `body` performs the action at `answer`. The body then answers
    /// with what the fold makes of it, and the fold is a place of its own.
    fn is_performed_inside(
        &self,
        parents: &ResponseParents,
        answer: StaticOriginId,
        body: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        let mut inner = answer;
        while inner != body {
            let Some(&(outer, position)) = parents.get(&inner) else {
                break;
            };
            if position == 0 && self.performs_what_it_looks_at(outer)? {
                return Ok(true);
            }
            inner = outer;
        }
        Ok(false)
    }

    /// Whether `origin` is a fold over an action that does not answer with an action.
    fn performs_what_it_looks_at(
        &self,
        origin: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        let vis = &self.process_symbols.itree_vis;
        Ok(matches!(self.planned_occurrence_expr(origin)?,
            RuntimeExpr::ComputationalMatch { cases, .. }
                if cases.iter().any(|case| case.constructor == *vis))
            && !super::brackets::answers_with_an_action(self, origin)?)
    }

    /// The first `match` on a step, or fold that builds one of the `stored` steps, that
    /// uses the rest of the step it looks at.
    fn reader_of_a_stored_rest(
        &self,
        stored: &BTreeSet<StaticOriginId>,
    ) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
        let vis = &self.process_symbols.itree_vis;
        for occurrence in self.source_occurrences.iter().flatten() {
            let origin = occurrence.static_origin;
            let looks_at_a_stored_step = match occurrence.expr {
                RuntimeExpr::Match { .. } => true,
                RuntimeExpr::ComputationalMatch { cases, .. } => {
                    match cases.iter().position(|case| case.constructor == *vis) {
                        Some(case) => self
                            .answers_of(self.semantic.child_origin(origin, 1 + case)?)?
                            .iter()
                            .any(|answer| stored.contains(answer)),
                        None => false,
                    }
                }
                _ => false,
            };
            if looks_at_a_stored_step && self.reads_the_rest_of_its_step(origin, stored)? {
                return Ok(Some(origin));
            }
        }
        Ok(None)
    }

    /// Whether the `Vis` case of the match or fold at `origin` uses the rest of the step,
    /// or the fold's result for it, outside a rest of one of the `unbuilt` steps.
    fn reads_the_rest_of_its_step(
        &self,
        origin: StaticOriginId,
        unbuilt: &BTreeSet<StaticOriginId>,
    ) -> Result<bool, CraneliftBackendError> {
        let vis = &self.process_symbols.itree_vis;
        let expr = self.planned_occurrence_expr(origin)?;
        // The results of a fold come first, then the fields.
        let (case, results, binders) = match expr {
            RuntimeExpr::Match { cases, .. } => {
                let Some(case) = cases.iter().position(|case| case.constructor == *vis) else {
                    return Ok(false);
                };
                (case, 0, cases[case].binders)
            }
            RuntimeExpr::ComputationalMatch { cases, .. } => {
                let Some(case) = cases.iter().position(|case| case.constructor == *vis) else {
                    return Ok(false);
                };
                let results = cases[case].ih_binder_count();
                (case, results, results + cases[case].argument_binders)
            }
            _ => return Ok(false),
        };
        let mut pending = vec![(self.semantic.child_origin(origin, 1 + case)?, 0usize)];
        while let Some((origin, depth)) = pending.pop() {
            let expr = self.planned_occurrence_expr(origin)?;
            if let RuntimeExpr::Var(index) = expr {
                if let Some(index) = (*index as usize).checked_sub(depth) {
                    if index < results || index + 1 == binders {
                        return Ok(true);
                    }
                }
            }
            for (position, &child) in self.semantic.child_origins(origin)?.iter().enumerate() {
                let own_names = position == 0
                    && matches!(
                        expr,
                        RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. }
                    );
                if own_names || (position == REST && unbuilt.contains(&origin)) {
                    continue;
                }
                pending.push((child, depth + binders_at(expr, position)));
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
pub(in crate::cranelift_backend) mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;

    use super::super::{plan_static_transition_graph_with_symbols, AbiRootIngress};
    use super::*;
    use crate::{
        NativeProcessSymbols, RuntimeComputationalMatchCase, RuntimeMatchCase, RuntimePartiality,
        RuntimePrimitive, RuntimeTrap, RuntimeTrapCode,
    };

    thread_local! {
        /// Takes the rest of every stored step away, whether it is read or not.
        pub(in crate::cranelift_backend) static NO_REST_IS_BUILT: Cell<bool> =
            const { Cell::new(false) };
    }

    fn int(value: i64) -> RuntimeExpr {
        RuntimeExpr::Value(RuntimeValue::Int(value.into()))
    }

    fn construct(constructor: &str, args: Vec<RuntimeExpr>) -> RuntimeExpr {
        RuntimeExpr::Construct {
            constructor: constructor.to_string(),
            args,
        }
    }

    fn ret(answer: RuntimeExpr) -> RuntimeExpr {
        construct(
            &NativeProcessSymbols::legacy_prelude().itree_ret,
            vec![answer],
        )
    }

    /// A step whose operation is a number: no row here performs it.
    fn step(operation: RuntimeExpr, rest: RuntimeExpr) -> RuntimeExpr {
        construct(
            &NativeProcessSymbols::legacy_prelude().itree_vis,
            vec![operation, rest],
        )
    }

    fn rest(captures: Vec<RuntimeExpr>, body: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::LexicalClosure {
            captures,
            params: vec!["answer".to_string()],
            body: Box::new(body),
        }
    }

    fn a_step() -> RuntimeExpr {
        step(int(1), rest(Vec::new(), ret(int(2))))
    }

    /// Stores `action`, then goes on with `body`, which has the list as `Var(0)`.
    fn stored_then(action: RuntimeExpr, body: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Let {
            value: Box::new(construct("ctor:fixture::List::One", vec![action])),
            body: Box::new(body),
        }
    }

    fn trap() -> RuntimeTrap {
        RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "the fixture has every case".to_string(),
        }
    }

    /// A `match` on `step`. `body` has the operation as `Var(0)` and the rest as `Var(1)`.
    fn match_on(step: RuntimeExpr, body: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Match {
            scrutinee: Box::new(step),
            cases: vec![RuntimeMatchCase {
                constructor: NativeProcessSymbols::legacy_prelude().itree_vis,
                binders: 2,
                body,
            }],
            default: trap(),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        }
    }

    /// Hands a step to a function that answers with the step's rest.
    pub(in crate::cranelift_backend) fn rest_of_a_step() -> RuntimeExpr {
        RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["step".to_string()],
                body: Box::new(match_on(RuntimeExpr::Var(0), RuntimeExpr::Var(1))),
            }),
            args: vec![a_step()],
        }
    }

    /// A fold over a step that builds a step with `operation`, in which `Var(0)` is the
    /// fold's result, `Var(1)` the operation and `Var(2)` the rest. The rest of the new
    /// step is the fold of the old one.
    fn fold_to_a_step(operation: RuntimeExpr) -> RuntimeExpr {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let again = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::Var(1)),
            args: vec![RuntimeExpr::Var(0)],
        };
        RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(a_step()),
            cases: vec![
                RuntimeComputationalMatchCase {
                    constructor: symbols.itree_ret,
                    argument_binders: 1,
                    recursive_positions: Vec::new(),
                    lifted_host_positions: Vec::new(),
                    body: ret(RuntimeExpr::Var(0)),
                },
                RuntimeComputationalMatchCase {
                    constructor: symbols.itree_vis,
                    argument_binders: 2,
                    recursive_positions: vec![1],
                    lifted_host_positions: Vec::new(),
                    body: step(operation, rest(vec![RuntimeExpr::Var(0)], again)),
                },
            ],
            default: trap(),
        }
    }

    fn with_plan<T>(source: &RuntimeExpr, read: impl FnOnce(&StaticTransitionPlan<'_>) -> T) -> T {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let plan = plan_static_transition_graph_with_symbols(
            source,
            &BTreeMap::new(),
            &symbols,
            AbiRootIngress::Value,
            false,
        )
        .expect("the fixture has a plan");
        read(&plan)
    }

    fn unbuilt(source: &RuntimeExpr) -> usize {
        with_plan(source, |plan| plan.unbuilt_rests.len())
    }

    /// `Ret 3`, or `answer` in the other arm.
    fn or_ret(answer: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::If {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            then_expr: Box::new(answer),
            else_expr: Box::new(ret(int(3))),
        }
    }

    // Promise class: durable invariant (Architect `evt_77x267n8m127p`). MEASURED: how many
    // steps of a hand-made body the plan builds without their rest. CLAIMED: a rest is left
    // out only if every performed place gets an action that the plan follows to its
    // construction, and no case of a step reads the rest. THE GAP: no Ken program that
    // builds is known to fail either condition, so the bodies are made by hand.

    #[test]
    fn a_stored_step_has_no_rest() {
        assert_eq!(unbuilt(&stored_then(a_step(), ret(int(3)))), 1);
    }

    #[test]
    fn a_step_in_a_rest_that_is_not_built_is_not_counted_again() {
        let outer = step(int(1), rest(Vec::new(), a_step()));
        with_plan(&stored_then(outer, ret(int(3))), |plan| {
            let [step] = plan.unbuilt_rests.iter().copied().collect::<Vec<_>>()[..] else {
                panic!("one step: {:?}", plan.unbuilt_rests)
            };
            let holds_a_step = plan.semantic.child_origin(step, REST).unwrap();
            let inner = plan.semantic.child_origin(holds_a_step, 0).unwrap();
            let inner = plan.planned_occurrence_expr(inner).unwrap();
            assert!(is_step(inner, &plan.process_symbols.itree_vis), "{inner:?}");
        });
    }

    #[test]
    fn an_answer_that_is_not_followed_keeps_every_rest() {
        let with = |answer| unbuilt(&stored_then(a_step(), or_ret(answer)));
        assert_eq!(with(RuntimeExpr::Var(0)), 0);
        assert_eq!(with(RuntimeExpr::Value(RuntimeValue::Unknown)), 0);
        // A literal is no action.
        assert_eq!(with(int(6)), 1);
        assert_eq!(with(RuntimeExpr::Value(RuntimeValue::Bool(true))), 1);
        let sum = RuntimePrimitive {
            symbol: "add_int".to_string(),
            partiality: RuntimePartiality::Total,
        };
        let sum = RuntimeExpr::PrimitiveCall {
            primitive: sum,
            args: vec![int(2), int(3)],
        };
        assert_eq!(with(sum), 1);
    }

    /// A fold that performs an action and answers with its value, or for a step with
    /// `of_a_step`, in which `Var(0)` is the fold's result.
    fn performing(of_a_step: RuntimeExpr) -> RuntimeExpr {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let case = |constructor, fields, recursive, body| RuntimeComputationalMatchCase {
            constructor,
            argument_binders: fields,
            recursive_positions: recursive,
            lifted_host_positions: Vec::new(),
            body,
        };
        RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(ret(int(2))),
            cases: vec![
                case(symbols.itree_ret, 1, Vec::new(), RuntimeExpr::Var(0)),
                case(symbols.itree_vis, 2, vec![1], of_a_step),
            ],
            default: trap(),
        }
    }

    /// The value of a performed action is no action, unless the body answers with one in
    /// another arm.
    #[test]
    fn the_value_of_a_performed_action_is_followed_only_beside_an_action() {
        assert_eq!(unbuilt(&stored_then(a_step(), performing(int(4)))), 1);
        assert_eq!(
            unbuilt(&stored_then(a_step(), or_ret(performing(int(4))))),
            0
        );
    }

    #[test]
    fn a_match_that_reads_the_rest_keeps_every_rest() {
        let with = |used: RuntimeExpr| unbuilt(&match_on(a_step(), stored_then(used, ret(int(3)))));
        // The operation is read, then the rest.
        assert_eq!(with(RuntimeExpr::Var(0)), 1);
        assert_eq!(with(RuntimeExpr::Var(1)), 0);
        // The old rest is the rest of a new step, which is not built either.
        assert_eq!(with(step(int(1), RuntimeExpr::Var(1))), 2);
        assert_eq!(with(step(RuntimeExpr::Var(1), RuntimeExpr::Var(1))), 0);
    }

    #[test]
    fn a_fold_decodes_no_rest_if_it_reads_none() {
        let with = |fold: RuntimeExpr| {
            with_plan(
                &stored_then(a_step(), stored_then(fold, ret(int(3)))),
                |plan| {
                    let folds = plan.source_occurrences.iter().flatten();
                    let fold = folds
                        .filter(|it| matches!(it.expr, RuntimeExpr::ComputationalMatch { .. }))
                        .map(|it| it.static_origin)
                        .next()
                        .unwrap();
                    (
                        !plan.unbuilt_rests.is_empty(),
                        plan.fold_reads_no_rest(fold).unwrap(),
                    )
                },
            )
        };
        assert_eq!(with(fold_to_a_step(RuntimeExpr::Var(1))), (true, true));
        // The fold's result, or the old rest, in the operation of the new step.
        assert_eq!(with(fold_to_a_step(RuntimeExpr::Var(0))), (false, false));
        assert_eq!(with(fold_to_a_step(RuntimeExpr::Var(2))), (false, false));
        // A fold that performs looks at steps with a rest, beside one without.
        let result = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::Var(0)),
            args: vec![int(5)],
        };
        assert_eq!(with(performing(result)), (true, false));
    }
}
