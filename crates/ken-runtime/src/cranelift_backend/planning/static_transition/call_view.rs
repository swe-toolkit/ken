//! The lists that say who calls whom, for a pass that asks about many owners.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use super::continuations::{build_checked_binder_provenance, CheckedBinderResolution};
use super::occurrences::StaticOriginId;
use super::units::{EmittableCallEdge, EmittableUnit};
use super::{ContinuationContextView, CraneliftBackendError, StaticTransitionPlan};

type Kept<T> = OnceCell<Result<T, CraneliftBackendError>>;

/// What the plan says about all its calls. Each list is made when it is first asked for.
///
/// The view borrows its plan, so the plan cannot change while there is a view of it. Who
/// takes a view reads the plan from it too, and never gets another plan beside it. An
/// error is kept like a list: some passes go on without the owner that met it, and the
/// next owner has to meet it as well.
pub(in crate::cranelift_backend) struct CallView<'p, 'src> {
    plan: &'p StaticTransitionPlan<'src>,
    contexts: Kept<Vec<ContinuationContextView<'p>>>,
    units: Kept<Vec<EmittableUnit<'p>>>,
    edges: Kept<Vec<EmittableCallEdge>>,
    binders: Kept<BTreeMap<StaticOriginId, CheckedBinderResolution>>,
    executable: Kept<Vec<EmittableUnit<'p>>>,
    /// Whether the view was made for one question alone. Only counted.
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    for_one_question: bool,
}

impl<'p, 'src> CallView<'p, 'src> {
    pub(in crate::cranelift_backend) fn of(plan: &'p StaticTransitionPlan<'src>) -> Self {
        Self {
            plan,
            contexts: OnceCell::new(),
            units: OnceCell::new(),
            edges: OnceCell::new(),
            binders: OnceCell::new(),
            executable: OnceCell::new(),
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            for_one_question: false,
        }
    }

    /// A view for a reader that asks once and cannot keep it, as lowering, which changes its
    /// own state between two questions.
    pub(super) fn for_one_question(plan: &'p StaticTransitionPlan<'src>) -> Self {
        Self {
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            for_one_question: true,
            ..Self::of(plan)
        }
    }

    pub(super) fn plan(&self) -> &'p StaticTransitionPlan<'src> {
        self.plan
    }

    pub(super) fn contexts(&self) -> Result<&[ContinuationContextView<'p>], CraneliftBackendError> {
        kept(&self.contexts, || self.plan.continuation_contexts()).map(Vec::as_slice)
    }

    pub(super) fn units(&self) -> Result<&[EmittableUnit<'p>], CraneliftBackendError> {
        kept(&self.units, || self.plan.emittable_units()).map(Vec::as_slice)
    }

    pub(super) fn edges(&self) -> Result<&[EmittableCallEdge], CraneliftBackendError> {
        kept(&self.edges, || {
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            if self.for_one_question {
                super::count_planning_work(|work| work.call_edge_lists_for_one_question += 1);
            }
            self.plan.emittable_call_edges()
        })
        .map(Vec::as_slice)
    }

    pub(super) fn binders(
        &self,
    ) -> Result<&BTreeMap<StaticOriginId, CheckedBinderResolution>, CraneliftBackendError> {
        kept(&self.binders, || build_checked_binder_provenance(self.plan))
    }

    pub(in crate::cranelift_backend) fn executable_units(
        &self,
    ) -> Result<&[EmittableUnit<'p>], CraneliftBackendError> {
        kept(&self.executable, || self.plan.executable_units()).map(Vec::as_slice)
    }

    /// A view that says there are no calls at all.
    #[cfg(test)]
    pub(super) fn without_edges(plan: &'p StaticTransitionPlan<'src>) -> Self {
        let view = Self::of(plan);
        assert!(view.edges.set(Ok(Vec::new())).is_ok());
        view
    }
}

fn kept<T>(
    cell: &Kept<T>,
    make: impl FnOnce() -> Result<T, CraneliftBackendError>,
) -> Result<&T, CraneliftBackendError> {
    cell.get_or_init(make).as_ref().map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{b2o_two_closure_fixture, b2r_plan};
    use super::super::{with_planning_work, EdgeKind};
    use super::*;

    /// Promise class: durable invariant (Architect evt_194zv3rcj8qpz). MEASURED: what a view
    /// answers when it is asked twice for a list that fails, and for another one after that,
    /// and how often the list was made. CLAIMED: each owner that a pass asks about meets the
    /// same error, as when each of them had its own list. THE GAP: no program is known whose
    /// plan gets this far with such a list; the plan here is damaged after it was made.
    #[test]
    fn a_list_that_fails_gives_the_same_error_to_each_who_asks() {
        let expr = b2o_two_closure_fixture();
        let mut plan = b2r_plan(&expr);
        let mut foreign = *plan
            .edges
            .iter()
            .find(|edge| edge.kind == EdgeKind::StaticBody)
            .expect("a closure body");
        foreign.to = plan.nodes[0].id;
        plan.edges.push(foreign);
        let (answers, work) = with_planning_work(|| {
            let view = CallView::of(&plan);
            let first = view
                .edges()
                .expect_err("an edge to a shared exit")
                .to_string();
            let again = view.edges().expect_err("the same edge").to_string();
            assert!(!view
                .units()
                .expect("the units do not read the edges")
                .is_empty());
            (first, again)
        });
        assert!(
            answers.0.contains("does not join two function units"),
            "{}",
            answers.0
        );
        assert_eq!(answers.0, answers.1);
        assert_eq!(work.call_edge_lists, 1);
    }
}
