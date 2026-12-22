//! The planned aggregate ownership population together with its producer index.
//!
//! The records and the index are private to this module and have one
//! constructor, so no caller can hold a population without the index built
//! from it, or change a record behind the index.

use std::ops::Deref;

use super::{AggregateOccurrenceProducer, PlannedAggregateOwnership};

#[derive(Clone, Default)]
pub(super) struct AggregateOwnershipTable {
    records: Vec<PlannedAggregateOwnership>,
    /// Positions in `records`, ordered by producer and then by position.
    ///
    /// A repeated producer keeps every one of its positions. The population's
    /// validator and `boundary_closure_environment` both refuse a repeat, so
    /// the index must not hide one.
    by_producer: Vec<usize>,
}

impl AggregateOwnershipTable {
    pub(super) fn new(records: Vec<PlannedAggregateOwnership>) -> Self {
        let mut by_producer = (0..records.len()).collect::<Vec<_>>();
        by_producer.sort_by(|left, right| records[*left].producer.cmp(&records[*right].producer));
        Self {
            records,
            by_producer,
        }
    }

    /// Every record of one exact producer, in population order.
    pub(super) fn with_producer<'table>(
        &'table self,
        producer: &AggregateOccurrenceProducer,
    ) -> impl Iterator<Item = &'table PlannedAggregateOwnership> + 'table {
        let start = self
            .by_producer
            .partition_point(|position| self.records[*position].producer < *producer);
        let len = self.by_producer[start..]
            .partition_point(|position| self.records[*position].producer == *producer);
        self.by_producer[start..start + len]
            .iter()
            .map(|position| &self.records[*position])
    }

    /// Edit the population the way a corruption test needs, then re-index it.
    #[cfg(test)]
    pub(super) fn edit_for_test<T>(
        &mut self,
        edit: impl FnOnce(&mut Vec<PlannedAggregateOwnership>) -> T,
    ) -> T {
        let mut records = std::mem::take(&mut self.records);
        let result = edit(&mut records);
        *self = Self::new(records);
        result
    }
}

impl Deref for AggregateOwnershipTable {
    type Target = [PlannedAggregateOwnership];

    fn deref(&self) -> &Self::Target {
        &self.records
    }
}
