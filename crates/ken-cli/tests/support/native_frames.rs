//! What a native service leaves on the stack, read from the build a test makes:
//! the calls inside each cycle of tail calls.

use ken_runtime::TailCallCycleObservation;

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
