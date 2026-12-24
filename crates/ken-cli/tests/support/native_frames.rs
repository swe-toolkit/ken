//! What a native service leaves on the stack, read from the build a test makes:
//! the size of each generated frame, and the calls inside each tail-call cycle.

use ken_runtime::{FrameSlotObservation, TailCallCycleObservation};
use std::collections::BTreeSet;

/// Normative bound (Architect evt_6d2vh7xze0kbp, RT-NATIVE-UNIT-FRAME-SIZE AC-2
/// and the residual of its merge). MEASURED: the bytes of named stack slots in
/// every Function lowering defined, and every way a Function could store an
/// address of its own slots or of its caller's. CLAIMED: no generated frame is
/// large, and nothing keeps the address of a slot that is used again. THE GAP:
/// a frame also holds spilled values. The runtime's helpers are not read here:
/// neither those written in Rust, nor the generated boundary-value and
/// native-`Int` ones.
pub fn assert_frames_are_bounded(label: &str, rows: &[FrameSlotObservation]) {
    const MOST_SLOT_BYTES: u64 = 64 * 1024;
    let largest = rows
        .iter()
        .max_by_key(|row| row.defined_bytes)
        .unwrap_or_else(|| panic!("{label}: no Function was defined"));
    let emitted = rows.iter().map(|row| row.emitted_bytes).max().unwrap();
    // Only a generated caller merges the slots it lends. The root adapter has
    // none: the launcher calls it, with a launch record in place of a frame.
    let called = rows
        .iter()
        .flat_map(|row| &row.callees)
        .collect::<BTreeSet<_>>();
    let (lent, uncalled) = rows
        .iter()
        .partition::<Vec<_>, _>(|row| called.contains(&row.function));
    eprintln!(
        "{label}: {} Functions, {} called by none; the most bytes of named slots is {} as defined \
         and {emitted} as emitted",
        rows.len(),
        uncalled.len(),
        largest.defined_bytes
    );
    assert!(
        largest.defined_bytes <= MOST_SLOT_BYTES,
        "{label}: a frame has more than {MOST_SLOT_BYTES} bytes of named slots: {largest:?}"
    );
    assert!(!lent.is_empty(), "{label}: no Function calls another");
    for row in lent {
        assert_eq!(row.keeps_callers_address, None, "{label}: {row:?}");
    }
    for row in rows {
        assert_eq!(row.keeps_own_address, None, "{label}: {row:?}");
    }
}

/// Durable invariant (Architect evt_1da8ndyj6k3gw, AC-3 of
/// RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK). MEASURED: each cycle of tail
/// calls that lowering defined as a loop, and every call between two different
/// members of it. CLAIMED: a service whose loop passes through several units
/// leaves no native frame behind per turn on such a path. THE GAP: a call that
/// keeps two units off a common cycle is not listed, and the stack of a run is
/// not measured; `rt_native_tail_call_cycle` runs smaller programs of the same
/// shape on a stated stack.
pub fn assert_no_call_kept_on_a_cycle(label: &str, cycles: &[TailCallCycleObservation]) {
    for cycle in cycles {
        let kept = cycle.calls.iter().filter(|call| call.kept.is_some()).count();
        eprintln!(
            "{label}: a cycle of {} units, {} calls between members, {kept} kept",
            cycle.members.len(),
            cycle.calls.len()
        );
    }
    assert!(!cycles.is_empty(), "{label}: no tail calls form a cycle");
    for cycle in cycles {
        for call in &cycle.calls {
            assert_eq!(
                call.kept, None,
                "{label}: a call between members stayed a call: {cycle:?}"
            );
        }
    }
}
