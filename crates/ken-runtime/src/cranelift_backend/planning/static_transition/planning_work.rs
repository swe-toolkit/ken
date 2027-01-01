//! What a build derives for its plan, and how often it reads each table.
//!
//! A table read by many units must be derived once for all of them. These
//! counts let a row tell the two apart: the readers grow with the program, the
//! derivations do not. Test support only.

use std::cell::RefCell;

/// The derivations and readers of one observed operation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlanningWork {
    /// Derivations of the occurrence index, each a scan of every occurrence.
    pub occurrence_indexes: usize,
    /// Function units whose occurrences were read from it.
    pub owner_reads: usize,
    /// Nodes whose source kind was read from it.
    pub source_kind_reads: usize,
    /// Reads of one occurrence's authority record.
    pub authority_reads: usize,
    /// Records looked at to find them.
    pub authority_visits: usize,
    /// Derivations of the dead match arms, each a scan of every occurrence.
    pub dead_arm_tables: usize,
    /// Occurrences that were asked for in them.
    pub dead_arm_reads: usize,
    /// Derivations of the template overrides, each with the body dispositions.
    pub template_override_tables: usize,
    /// Overrides that were looked up in them.
    pub template_override_reads: usize,
    /// Lists of all call edges, each made from every unit and edge of the plan.
    pub call_edge_lists: usize,
    /// Those of them that one question alone asked for.
    pub call_edge_lists_for_one_question: usize,
    /// Lists of the executable units, each of which asks for the call edges.
    pub executable_unit_lists: usize,
    /// Occurrences that the walks for the sources of a continuation's values entered.
    pub value_walks: usize,
}

thread_local! {
    static PLANNING_WORK: RefCell<Option<PlanningWork>> = const { RefCell::new(None) };
}

pub(in crate::cranelift_backend) fn count_planning_work(count: impl FnOnce(&mut PlanningWork)) {
    PLANNING_WORK.with(|cell| {
        if let Some(work) = cell.borrow_mut().as_mut() {
            count(work);
        }
    });
}

/// Run `operation` and count the planning work it does on this thread.
pub fn with_planning_work<T>(operation: impl FnOnce() -> T) -> (T, PlanningWork) {
    struct Restore(Option<PlanningWork>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PLANNING_WORK.with(|cell| *cell.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(PLANNING_WORK.with(|cell| cell.replace(Some(PlanningWork::default()))));
    let result = operation();
    let work = PLANNING_WORK.with(|cell| cell.borrow().expect("the counter is installed"));
    (result, work)
}
