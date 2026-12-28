//! What a separately compiled Ken library and the program that links it must
//! agree on (`spec/40-runtime/49-library-artifact-contract.md`,
//! `runtime_support_abi_identity`).
//!
//! A library carries its own copies of the helpers that read and write the
//! activation's arenas. The arenas' layouts therefore belong to the identity,
//! beside the services record and the native `Int`. So does the record of a loop,
//! which stands in the library's own frame and which the runtime support writes.

use std::mem::{offset_of, size_of};

use crate::activation_abi::{
    KEN_REGION_CAPACITY_ALLOC, KEN_REGION_CAPACITY_BYTES, KEN_REGION_CAPACITY_LIMBS,
};
use crate::activation_services::{
    ActivationServiceField, UnitCallFrameField, ACTIVATION_SERVICES_BYTES, UNIT_CALL_FRAME_BYTES,
};
use crate::boundary_value::{
    BoundaryClass, BoundaryTag, NodeField, RegionHeaderField, BOUNDARY_INT_REGION_LIMBS,
    BOUNDARY_NODE_STRIDE, BOUNDARY_REGION_HEADER_BYTES, BOUNDARY_TAG_BITS,
};
use crate::loop_release::{LOOP_STATE_BYTES, LOOP_TRIGGERS};
use crate::native_int::{
    NativeBigEntryV1, NativeIntArenaV1, NativeIntV1, NATIVE_INT_BIG_TAG_V1, NATIVE_INT_SMALL_TAG_V1,
};

/// Raised by hand when a shared field or helper changes its meaning while every
/// layout stays the same.
pub const LIBRARY_ABI_PROTOCOL: u64 = 0;

/// Every shared layout fact as `(name, value)`. The order is part of the identity.
pub fn library_abi_facts() -> Vec<(String, u64)> {
    let mut facts = vec![("protocol".to_string(), LIBRARY_ABI_PROTOCOL)];
    let mut record = |record: &str, fields: Vec<(String, u64)>, bytes: u64| {
        facts.extend(
            fields
                .into_iter()
                .map(|(field, value)| (format!("{record}.{field}"), value)),
        );
        facts.push((format!("{record}.bytes"), bytes));
    };
    macro_rules! derived {
        ($fields:expr) => {
            $fields
                .iter()
                .map(|field| (format!("{field:?}"), field.offset() as u64))
                .collect()
        };
    }
    macro_rules! layout {
        ($record:ty: $($field:ident),+) => {
            vec![$((stringify!($field).to_string(), offset_of!($record, $field) as u64)),+]
        };
    }
    record(
        "services",
        derived!(ActivationServiceField::ALL),
        ACTIVATION_SERVICES_BYTES as u64,
    );
    record(
        "unit_call_frame",
        derived!(UnitCallFrameField::ALL),
        UNIT_CALL_FRAME_BYTES as u64,
    );
    record(
        "region_header",
        derived!(RegionHeaderField::ALL),
        BOUNDARY_REGION_HEADER_BYTES as u64,
    );
    record(
        "node",
        derived!(NodeField::ALL),
        BOUNDARY_NODE_STRIDE as u64,
    );
    record(
        "native_int",
        layout!(NativeIntV1: tag, payload),
        size_of::<NativeIntV1>() as u64,
    );
    record(
        "native_int_arena",
        layout!(NativeIntArenaV1: head, next_slot, final_tag, final_payload, final_sign, final_len, final_limbs, final_small),
        size_of::<NativeIntArenaV1>() as u64,
    );
    record(
        "native_big_entry",
        layout!(NativeBigEntryV1: next, slot, sign, len, limbs),
        size_of::<NativeBigEntryV1>() as u64,
    );
    // A generated loop reserves this record, and the runtime writes all of it.
    facts.push(("loop_state.bytes".to_string(), LOOP_STATE_BYTES as u64));
    facts.extend(
        LOOP_TRIGGERS
            .iter()
            .enumerate()
            .map(|(row, (_, _, at))| (format!("loop_state.trigger{row}"), *at as u64)),
    );
    facts.push((
        "boundary_tag_bits".to_string(),
        u64::from(BOUNDARY_TAG_BITS),
    ));
    facts.extend(
        BoundaryTag::ALL
            .iter()
            .map(|tag| (format!("boundary_tag.{tag:?}"), *tag as u64)),
    );
    facts.extend(
        BoundaryClass::ALL
            .iter()
            .map(|class| (format!("boundary_class.{class:?}"), *class as u64)),
    );
    facts.push(("native_int_tag.small".to_string(), NATIVE_INT_SMALL_TAG_V1));
    facts.push(("native_int_tag.big".to_string(), NATIVE_INT_BIG_TAG_V1));
    // Numbers that generated code hands to the runtime support.
    facts.extend(
        [
            ("int_marker.region_limbs", BOUNDARY_INT_REGION_LIMBS),
            ("region_capacity.alloc", KEN_REGION_CAPACITY_ALLOC),
            ("region_capacity.limbs", KEN_REGION_CAPACITY_LIMBS),
            ("region_capacity.bytes", KEN_REGION_CAPACITY_BYTES),
        ]
        .map(|(name, value)| (name.to_string(), value)),
    );
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Promise class: durable invariant. MEASURED: every name occurs once, and the
    /// fields of each record fill it without a gap. CLAIMED: a field added to a
    /// record without being listed changes the identity, or fails here.
    /// GAP: a change of meaning needs `LIBRARY_ABI_PROTOCOL`.
    #[test]
    fn every_shared_record_is_listed_completely() {
        let facts = library_abi_facts();
        let names = facts
            .iter()
            .map(|(name, _)| name)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(names.len(), facts.len());
        assert!(facts.contains(&("loop_state.bytes".to_string(), LOOP_STATE_BYTES as u64)));
        for record in [
            "services",
            "unit_call_frame",
            "region_header",
            "node",
            "native_int",
            "native_int_arena",
        ] {
            let values = facts
                .iter()
                .filter_map(|(name, value)| {
                    Some((name.strip_prefix(record)?.strip_prefix('.')?, *value))
                })
                .collect::<Vec<_>>();
            let (last, fields) = values.split_last().unwrap();
            assert_eq!(last.0, "bytes", "{record}");
            let expected = (0..fields.len() as u64)
                .map(|at| at * 8)
                .collect::<Vec<_>>();
            assert_eq!(
                fields.iter().map(|(_, offset)| *offset).collect::<Vec<_>>(),
                expected,
                "{record}"
            );
            assert_eq!(last.1, fields.len() as u64 * 8, "{record}");
        }
    }
}
