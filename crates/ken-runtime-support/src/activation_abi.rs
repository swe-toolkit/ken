//! **`RT-FNSPLIT-C3-ACTIVATION` `D2` — the small C ABI over an opaque
//! activation handle.**
//!
//! ⭐ **C stores an opaque pointer and status values, and nothing else.** That
//! is the whole point of `§3a`: the existing generated C already **duplicates**
//! `struct KenNativeIntArenaV1` twice and **constructs** an arena itself, and
//! the ruling says to **subsume** that precedent, ⛔ not repeat it. So no arena,
//! services or activation layout crosses into C — only handles.
//!
//! ## The two scopes survive the crossing
//!
//! `S2` measured that the persistent image is **store**-lifetime while the
//! arenas are **invocation**-lifetime. ⇒ The C ABI keeps both, rather than
//! flattening them into one call and re-introducing the bug at the boundary:
//!
//! ```text
//! ken_boundary_store_v1_open(profile, &store)      // once per store
//! ken_activation_v1_begin(store, &activation)      // once per activation
//! ken_activation_v1_services(activation, &services)
//! ken_activation_v1_finish(activation, store, ...)
//! ken_activation_v1_destroy(activation)
//! ken_boundary_store_v1_destroy(store)
//! ```
//!
//! ## ⛔ The profile is the ONE layout C is allowed to know
//!
//! `§4` bans a second copy of the **arena, services, native-`Int` or
//! activation** layouts in generated C. ⚠ The profile is not among them, and
//! `D5` explicitly contemplates the stub *"embedding those already-authorized
//! numbers"*. ⇒ [`KenBoundaryResourceProfileV3`] is deliberately the only
//! `#[repr(C)]` struct that crosses.
//!
//! ⭐ And it carries its own `version` and `size` so a C/Rust disagreement
//! **fails closed** rather than being read under a layout it does not have —
//! ⛔ eleven bare positional `u64` parameters would have reintroduced exactly the
//! transposition hazard that `BoundaryRegionLimitsV1`'s named fields removed,
//! in the one language with no help against it.

use std::ffi::c_void;
use std::io::Write;

use crate::boundary_activation::{
    BoundaryActivationV1, BoundaryStoreBindingV1, BoundaryStoreOpenErrorV2,
};
use crate::boundary_resource_profile::{
    BOUNDARY_RESOURCE_PROFILE_VERSION, BoundaryRegionLimitsV1, BoundaryResourceProfileV3,
    InvocationCallLimitsV3, RuntimeResourceLimitsV2,
};
use crate::boundary_value::{
    BoundaryReferentOwner, BoundaryTag, BoundaryValueStore, BoundaryWord, RegionHeaderField,
};
use crate::activation_services::GeneratedActivationServicesV1;
use crate::invocation_tickets::{InvocationTicketIssuerV1, IssuerTerminalFaultV1,
    SelectedCallTargetV1, SelectedCallTicketV1};

/// Success.
pub const KEN_ACTIVATION_OK: i64 = 0;
/// A required out-parameter or handle was null.
pub const KEN_ACTIVATION_ERR_NULL: i64 = -1;
/// The profile's `version`/`size` do not describe a layout this runtime
/// implements. ⛔ Fail closed rather than reinterpret.
pub const KEN_ACTIVATION_ERR_PROFILE: i64 = -2;
/// The activation is finished, so it has no services pointer to give.
pub const KEN_ACTIVATION_ERR_FINISHED: i64 = -3;
/// Adoption of the escaping result failed. ⚠ The boundary status is not
/// squashed into this one: it is returned through the out-parameter.
pub const KEN_ACTIVATION_ERR_ADOPT: i64 = -4;
/// ⛔ Generated code wrote a MALFORMED final export. ⚠ Distinct from "nothing
/// was exported", which succeeds and renders the raw entry result — collapsing
/// the two would turn a corrupt export into a printed number.
pub const KEN_ACTIVATION_ERR_EXPORT: i64 = -5;
/// The rendering does not fit the caller's buffer. ⛔ Nothing partial is
/// written: a truncated integer is a wrong answer, not a short one.
pub const KEN_ACTIVATION_ERR_BUFFER: i64 = -6;
/// The runtime's process-wide epoch authority refused the declared limit.
/// A typed opaque failure handle is returned alongside this status.
pub const KEN_ACTIVATION_ERR_CAPACITY: i64 = -7;
/// A later store supplied a different process-wide epoch ceiling. No store
/// handle was published and no capacity fault was minted.
pub const KEN_ACTIVATION_ERR_PROFILE_MISMATCH: i64 = -8;
/// A region-capacity recorder call supplied an invalid tag/table or counters
/// that do not attest the claimed exhaustion. No terminal fault is recorded.
pub const KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE: i64 = -9;
/// The control stack does not have a top record with the requested tag and size.
pub const KEN_ACTIVATION_ERR_CSTACK_MISMATCH: i64 = -10;

/// The region operation whose returned capacity status generated the record.
/// These identifiers are shared with emitted lowering; they are not a second
/// resource mapping. The recorder reads the actual region counters and limits.
pub const KEN_REGION_CAPACITY_ALLOC: u64 = 0;
pub const KEN_REGION_CAPACITY_LIMBS: u64 = 1;
pub const KEN_REGION_CAPACITY_BYTES: u64 = 2;

/// **The deployment-authorized profile, as it crosses into C.**
///
/// Eleven named limits and no default — the C side supplies all eleven or the
/// call is refused. ⭐ `version` and `size` make a layout disagreement a
/// **checked refusal** instead of a silent misread.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct KenBoundaryResourceProfileV3 {
    /// Must equal [`BOUNDARY_RESOURCE_PROFILE_VERSION`].
    pub version: u64,
    /// Must equal `size_of::<KenBoundaryResourceProfileV3>()`.
    pub size: u64,
    /// Process-wide activation-epoch ceiling.
    pub runtime_invocation_epochs: u64,
    /// Per-activation generation and simultaneous live-ticket ceilings.
    pub call_event_generations: u64,
    pub call_live_pending_slots: u64,
    /// Invocation-arena node ceiling.
    pub invocation_nodes: u64,
    /// Invocation-arena child-word ceiling.
    pub invocation_words: u64,
    /// Invocation-arena data-byte ceiling.
    pub invocation_data_bytes: u64,
    /// Invocation-arena native-`Int` limb ceiling.
    pub invocation_native_int_limbs: u64,
    /// Persistent-image node ceiling.
    pub persistent_nodes: u64,
    /// Persistent-image child-word ceiling.
    pub persistent_words: u64,
    /// Persistent-image data-byte ceiling.
    pub persistent_data_bytes: u64,
    /// Persistent-image native-`Int` limb ceiling.
    pub persistent_native_int_limbs: u64,
}

impl KenBoundaryResourceProfileV3 {
    /// Convert to the Rust profile, refusing a layout this runtime does not
    /// implement.
    ///
    /// ⛔ No default and no widening: a wrong `version` or `size` is
    /// [`KEN_ACTIVATION_ERR_PROFILE`], ⛔ never a fallback profile.
    fn to_rust(self) -> Option<BoundaryResourceProfileV3> {
        if self.version != u64::from(BOUNDARY_RESOURCE_PROFILE_VERSION)
            || self.size != std::mem::size_of::<KenBoundaryResourceProfileV3>() as u64
        {
            return None;
        }
        Some(BoundaryResourceProfileV3 {
            runtime: RuntimeResourceLimitsV2 {
                invocation_epochs: self.runtime_invocation_epochs,
            },
            call_events: InvocationCallLimitsV3 {
                event_generations: self.call_event_generations,
                live_pending_slots: usize::try_from(self.call_live_pending_slots).ok()?,
            },
            invocation: BoundaryRegionLimitsV1 {
                nodes: self.invocation_nodes as usize,
                words: self.invocation_words as usize,
                data_bytes: self.invocation_data_bytes as usize,
                native_int_limbs: self.invocation_native_int_limbs as usize,
            },
            persistent: BoundaryRegionLimitsV1 {
                nodes: self.persistent_nodes as usize,
                words: self.persistent_words as usize,
                data_bytes: self.persistent_data_bytes as usize,
                native_int_limbs: self.persistent_native_int_limbs as usize,
            },
        })
    }
}

/// The store-lifetime handle. ⛔ Opaque to C.
pub struct KenBoundaryStoreV1 {
    store: BoundaryValueStore,
    binding: BoundaryStoreBindingV1,
}

/// The activation handle. ⛔ Opaque to C.
pub struct KenActivationV1 {
    activation: BoundaryActivationV1,
}

/// Opaque error handle: C never decodes or invents a capacity payload.
pub struct KenCapacityFailureV1 {
    fault: ken_host::CapacityExhaustedV1,
}

/// Owned in-flight terminal handed back from the activation exactly once.
/// Neither C nor a raw negative generated status may fabricate it.
pub struct KenSelectedCallFailureV1 {
    fault: IssuerTerminalFaultV1,
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    static COPIED_OLD_TICKET_AT_ISSUE: std::cell::Cell<Option<SelectedCallTicketV1>> =
        const { std::cell::Cell::new(None) };
    static COPIED_OLD_TICKET_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
    static REPLAY_SPENT_SLOT_TICKET: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static FIRST_SPENT_SLOT_TICKET: std::cell::Cell<Option<SelectedCallTicketV1>> =
        const { std::cell::Cell::new(None) };
    static REPLAY_SPENT_SLOT_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(any(test, feature = "test-hooks"))]
#[doc(hidden)]
pub fn with_replayed_spent_slot_ticket<T>(action: impl FnOnce() -> T) -> (T, usize) {
    REPLAY_SPENT_SLOT_TICKET.with(|cell| assert!(!cell.replace(true)));
    FIRST_SPENT_SLOT_TICKET.with(|cell| cell.set(None));
    REPLAY_SPENT_SLOT_APPLICATIONS.with(|cell| cell.set(0));
    let outcome = action();
    REPLAY_SPENT_SLOT_TICKET.with(|cell| cell.set(false));
    FIRST_SPENT_SLOT_TICKET.with(|cell| cell.set(None));
    let applications = REPLAY_SPENT_SLOT_APPLICATIONS.with(std::cell::Cell::get);
    (outcome, applications)
}

#[cfg(any(test, feature = "test-hooks"))]
#[doc(hidden)]
pub fn with_copied_old_ticket_at_issue<T>(
    old: SelectedCallTicketV1,
    action: impl FnOnce() -> T,
) -> (T, usize) {
    COPIED_OLD_TICKET_AT_ISSUE.with(|cell| {
        assert!(cell.replace(Some(old)).is_none(), "nested replay fixture");
    });
    COPIED_OLD_TICKET_APPLICATIONS.with(|cell| cell.set(0));
    let outcome = action();
    COPIED_OLD_TICKET_AT_ISSUE.with(|cell| cell.set(None));
    let applications = COPIED_OLD_TICKET_APPLICATIONS.with(std::cell::Cell::get);
    (outcome, applications)
}

/// Raw payload words followed by the payload size and static resume tag.
/// Only the owner is published; neither generated code nor the boundary arena
/// may retain a pointer to the Vec backing.
#[derive(Default)]
pub(crate) struct ControlStackV1 {
    words: Vec<u64>,
    depth: u64,
}

impl ControlStackV1 {
    /// Records open now.
    pub(crate) fn depth(&self) -> u64 {
        self.depth
    }

    /// A stack with one empty record, for the loop release rows.
    #[cfg(test)]
    pub(crate) fn with_open_record() -> Self {
        Self {
            words: vec![0, 1],
            depth: 1,
        }
    }

    fn top_tag(&self) -> u64 {
        self.words.last().copied().unwrap_or(0)
    }

    fn reserve_record(&mut self, n: u64) -> Result<usize, ken_host::CapacityExhaustedV1> {
        let additional = u128::from(n) + 2;
        let requested = self.words.len() as u128 + additional;
        let failure = ken_host::CapacityExhaustedV1 {
            scope: ken_host::CapacityScopeV1::Invocation,
            resource: ken_host::CapacityResourceV1::ControlStackWords,
            limit: self.words.capacity() as u128,
            requested,
        };
        let additional = usize::try_from(additional).map_err(|_| failure)?;
        // Unlike try_reserve_exact, this allows amortized growth. After this
        // succeeds the payload and suffix fit without any fallible operation.
        self.words.try_reserve(additional).map_err(|_| failure)?;
        Ok(additional - 2)
    }

    fn payload(&self, tag: u64, n: u64) -> Option<&[u64]> {
        let end = self.words.len().checked_sub(2)?;
        if self.top_tag() != tag || self.words[end] != n {
            return None;
        }
        let start = end.checked_sub(usize::try_from(n).ok()?)?;
        Some(&self.words[start..end])
    }
}

/// Invoke a control-stack operation, preserving the first terminal fault.
///
/// # Safety
/// Non-null `services` and fields must be the live, exclusively used service
/// pointers of this activation.
unsafe fn with_control_stack(
    services: *const GeneratedActivationServicesV1,
    action: impl FnOnce(&mut ControlStackV1, &mut InvocationTicketIssuerV1) -> i64,
) -> i64 {
    let Some(service) = (unsafe { services.as_ref() }) else {
        return KEN_ACTIVATION_ERR_NULL;
    };
    if service.control_stack.is_null() || service.call_events.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let issuer = unsafe { &mut *service.call_events.cast::<InvocationTicketIssuerV1>() };
    if let Some(fault) = issuer.terminal_fault() {
        return match fault {
            IssuerTerminalFaultV1::Capacity(_) => ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
            IssuerTerminalFaultV1::Integrity(_) => ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1,
        };
    }
    let stack = unsafe { &mut *service.control_stack.cast::<ControlStackV1>() };
    action(stack, issuer)
}

/// Push a raw-word record. Reserve before reading the payload or mutating the
/// stack so a failed reservation cannot publish a partial record.
///
/// # Safety
/// `services` must come from a live, exclusively used activation. After a
/// successful reservation, `words` must address `n` initialized, aligned words
/// outside the stack and issuer, without concurrent mutation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_cstack_push(
    services: *const GeneratedActivationServicesV1,
    tag: u64,
    words: *const u64,
    n: u64,
) -> i64 {
    if words.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    unsafe {
        with_control_stack(services, |stack, issuer| {
            let count = match stack.reserve_record(n) {
                Ok(count) => count,
                Err(failure) => {
                    issuer.record_terminal_fault(IssuerTerminalFaultV1::Capacity(failure));
                    return ken_host::CAPACITY_EXHAUSTED_STATUS_V1;
                }
            };
            if count != 0 {
                stack.words.extend_from_slice(std::slice::from_raw_parts(words, count));
            }
            stack.words.extend_from_slice(&[n, tag]);
            stack.depth += 1;
            KEN_ACTIVATION_OK
        })
    }
}

/// Read record depth and the top tag (zero when empty).
///
/// # Safety
/// `services` must come from a live, exclusively used activation. Both output
/// slots must be aligned, writable and disjoint from each other and the services.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_cstack_top(
    services: *const GeneratedActivationServicesV1,
    out_depth: *mut u64,
    out_tag: *mut u64,
) -> i64 {
    if out_depth.is_null() || out_tag.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    unsafe {
        with_control_stack(services, |stack, _| {
            out_depth.write(stack.depth);
            out_tag.write(stack.top_tag());
            KEN_ACTIVATION_OK
        })
    }
}

/// Pop exactly one matching record; a mismatch leaves the output and stack
/// unchanged. Truncation makes the backing available to the next push.
///
/// # Safety
/// `services` must come from a live, exclusively used activation. `out` must
/// address `n` aligned writable words disjoint from the services and backing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_cstack_pop(
    services: *const GeneratedActivationServicesV1,
    tag: u64,
    out: *mut u64,
    n: u64,
) -> i64 {
    if out.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    unsafe {
        with_control_stack(services, |stack, _| {
            let Some(payload) = stack.payload(tag, n) else {
                return KEN_ACTIVATION_ERR_CSTACK_MISMATCH;
            };
            let count = payload.len();
            if count != 0 {
                std::ptr::copy_nonoverlapping(payload.as_ptr(), out, count);
            }
            stack.words.truncate(stack.words.len() - count - 2);
            stack.depth -= 1;
            KEN_ACTIVATION_OK
        })
    }
}

/// Issue one selected call from the live activation's checked service record.
/// The generated caller must branch on the status before any operand load.
///
/// # Safety
/// `services` is a live published activation service pointer and `out_ticket`
/// is writable. Both belong to this one invocation; no pointer outlives it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_selected_call_v1_issue(
    services: *const GeneratedActivationServicesV1,
    body: u64,
    callee: u64,
    out_ticket: *mut SelectedCallTicketV1,
) -> i64 {
    if services.is_null() || out_ticket.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    let service = unsafe { &*services };
    if service.call_events.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    let issuer = unsafe { &mut *service.call_events.cast::<InvocationTicketIssuerV1>() };
    if let Some(fault) = issuer.terminal_fault() {
        return match fault {
            IssuerTerminalFaultV1::Capacity(_) => ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
            IssuerTerminalFaultV1::Integrity(_) => ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1,
        };
    }
    match issuer.issue(SelectedCallTargetV1 { body, callee }) {
        Ok(ticket) => {
            #[cfg(any(test, feature = "test-hooks"))]
            let ticket = COPIED_OLD_TICKET_AT_ISSUE.with(|cell| match cell.get() {
                Some(old) => {
                    COPIED_OLD_TICKET_APPLICATIONS.with(|count| count.set(count.get() + 1));
                    old
                }
                None => ticket,
            });
            #[cfg(any(test, feature = "test-hooks"))]
            let ticket = if REPLAY_SPENT_SLOT_TICKET.with(std::cell::Cell::get) {
                FIRST_SPENT_SLOT_TICKET.with(|cell| match cell.get() {
                    None => { cell.set(Some(ticket)); ticket }
                    Some(first) => {
                        REPLAY_SPENT_SLOT_APPLICATIONS.with(|count| count.set(count.get() + 1));
                        first
                    }
                })
            } else { ticket };
            unsafe { *out_ticket = ticket };
            KEN_ACTIVATION_OK
        }
        Err(fault) => {
            issuer.record_terminal_fault(IssuerTerminalFaultV1::Capacity(fault));
            ken_host::CAPACITY_EXHAUSTED_STATUS_V1
        }
    }
}

/// Record the exact capacity fault that a boundary helper just reported.
/// The owner is the live activation's existing ticket issuer; the generated
/// status alone cannot mint a typed fault. The table identifies the failed
/// operation, while the selected region's published header supplies the
/// measured resource and effective limit.
///
/// # Safety
/// `services` must be a live published activation service pointer. Its
/// boundary arena and call-event issuer must outlive this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_record_region_capacity(
    services: *const GeneratedActivationServicesV1,
    tag: u64,
    table: u64,
    need: u64,
) -> i64 {
    if services.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let service = unsafe { &*services };
    if service.call_events.is_null() || service.boundary_arena.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let issuer = unsafe { &mut *service.call_events.cast::<InvocationTicketIssuerV1>() };
    if let Some(fault) = issuer.terminal_fault() {
        return match fault {
            IssuerTerminalFaultV1::Capacity(_) => ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
            IssuerTerminalFaultV1::Integrity(_) => ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1,
        };
    }
    let (scope, region) = match BoundaryTag::from_bits(tag).map(BoundaryTag::referent_owner) {
        Some(BoundaryReferentOwner::InvocationArena) => (
            ken_host::CapacityScopeV1::Invocation,
            service.boundary_arena.cast_const(),
        ),
        Some(BoundaryReferentOwner::PersistentStore) => {
            let base = service.boundary_arena;
            let persistent = unsafe {
                *base.add(
                    RegionHeaderField::Persistent.offset() as usize / std::mem::size_of::<u64>(),
                )
            };
            if persistent == 0 {
                return KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE;
            }
            (
                ken_host::CapacityScopeV1::Persistent,
                persistent as usize as *const u64,
            )
        }
        Some(BoundaryReferentOwner::NoReferent) | None => {
            return KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE;
        }
    };
    // RegionHeaderField is the single header-layout authority shared by the
    // CLIF helpers and this owner-side attribution. Read no Rust-side mirror.
    let read = |field: RegionHeaderField| unsafe {
        *region.add(field.offset() as usize / std::mem::size_of::<u64>()) as u128
    };
    let failed = match table {
        KEN_REGION_CAPACITY_ALLOC => {
            let nodes = read(RegionHeaderField::NodeCount);
            let node_limit = read(RegionHeaderField::NodeCapacity);
            if nodes >= node_limit {
                Some((ken_host::CapacityResourceV1::Nodes, node_limit, nodes + 1))
            } else {
                let words = read(RegionHeaderField::WordCount);
                let word_limit = read(RegionHeaderField::WordCapacity);
                let requested = words + u128::from(need);
                (u128::from(need) > word_limit || requested > word_limit).then_some((
                    ken_host::CapacityResourceV1::Words,
                    word_limit,
                    requested,
                ))
            }
        }
        KEN_REGION_CAPACITY_LIMBS => {
            let live = read(RegionHeaderField::LimbCount);
            let limit = read(RegionHeaderField::LimbCapacity);
            let requested = live + u128::from(need);
            (u128::from(need) > limit || requested > limit).then_some((
                ken_host::CapacityResourceV1::NativeIntLimbs,
                limit,
                requested,
            ))
        }
        KEN_REGION_CAPACITY_BYTES => {
            let live = read(RegionHeaderField::DataCount);
            let limit = read(RegionHeaderField::DataCapacity);
            let requested = live + u128::from(need);
            (u128::from(need) > limit || requested > limit).then_some((
                ken_host::CapacityResourceV1::DataBytes,
                limit,
                requested,
            ))
        }
        _ => return KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE,
    };
    let Some((resource, limit, requested)) = failed else {
        return KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE;
    };
    issuer.record_terminal_fault(IssuerTerminalFaultV1::Capacity(
        ken_host::CapacityExhaustedV1 {
            scope,
            resource,
            limit,
            requested,
        },
    ));
    ken_host::CAPACITY_EXHAUSTED_STATUS_V1
}

/// Consume exactly one selected ticket before accessing its borrowed inputs.
/// A failed gate returns its recorded typed integrity terminal status.
///
/// # Safety
/// `services` is live and `ticket` points to a readable ticket previously
/// issued by an invocation; the ticket bytes are copied, never retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_selected_call_v1_consume(
    services: *const GeneratedActivationServicesV1,
    ticket: *const SelectedCallTicketV1,
    body: u64,
    callee: u64,
) -> i64 {
    if services.is_null() || ticket.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    let service = unsafe { &*services };
    if service.call_events.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    let issuer = unsafe { &mut *service.call_events.cast::<InvocationTicketIssuerV1>() };
    if let Some(fault) = issuer.terminal_fault() {
        return match fault {
            IssuerTerminalFaultV1::Capacity(_) => ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
            IssuerTerminalFaultV1::Integrity(_) => ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1,
        };
    }
    match issuer.consume(unsafe { *ticket }, SelectedCallTargetV1 { body, callee }) {
        Ok(()) => KEN_ACTIVATION_OK,
        Err(fault) => {
            issuer.record_terminal_fault(IssuerTerminalFaultV1::Integrity(fault));
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1
        }
    }
}

/// Record both regions' ends in the bound host context, once, after the
/// generated entry returns and before any host finish. The live counts are read
/// from the published headers, the same words the emitted allocator bumps. What
/// the activation's loops released is recorded beside them.
///
/// # Safety
/// `activation` is a live handle whose process frame is bound to a host
/// context that no finish or destroy has consumed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_record_region_end(
    activation: *const KenActivationV1,
) -> i64 {
    if activation.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    let activation = unsafe { &*activation };
    let (Some(end), Some(context)) = (
        activation.activation.published_region_end(),
        activation.activation.bound_host_context(),
    ) else {
        return KEN_ACTIVATION_ERR_FINISHED;
    };
    match unsafe { ken_host::ken_host_invocation_v1_record_region_end(context, end) } {
        0 => KEN_ACTIVATION_OK,
        _ => KEN_ACTIVATION_ERR_EXPORT,
    }
}

/// Move the authentic in-flight failure from the active owner to C. Return 0
/// with a null out pointer if no generated fault occurred.
///
/// # Safety
/// `activation` is a live unique handle and `out_failure` a writable slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_take_selected_call_failure(
    activation: *mut KenActivationV1,
    out_failure: *mut *mut KenSelectedCallFailureV1,
) -> i64 {
    if activation.is_null() || out_failure.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    unsafe { *out_failure = std::ptr::null_mut() };
    let activation = unsafe { &mut *activation };
    let Some(issuer) = activation.activation.call_event_issuer() else {
        return KEN_ACTIVATION_ERR_FINISHED;
    };
    let Some(fault) = issuer.take_terminal_fault() else { return KEN_ACTIVATION_OK; };
    unsafe { *out_failure = Box::into_raw(Box::new(KenSelectedCallFailureV1 { fault })) };
    match fault {
        IssuerTerminalFaultV1::Capacity(_) => ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
        IssuerTerminalFaultV1::Integrity(_) => ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1,
    }
}

/// Tell the person who started the program why it ends. The caller ends the
/// process next, so a line that cannot be written has no one to report to. It is
/// one write, so that no other writer comes between its parts.
fn write_native_trap(cause: impl std::fmt::Display) {
    let line = format!("ken native trap: {cause}\n");
    let _ = std::io::stderr().write_all(line.as_bytes());
}

/// Finish the authentic in-flight fault under the same host observation
/// context and effect prefix as the generated entry used, and name it on
/// standard error, whether or not the observation could be written.
///
/// # Safety
/// Both inputs must be live unique handles and are consumed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_finish_selected_call_failure(
    context: *mut c_void,
    failure: *mut KenSelectedCallFailureV1,
) -> i64 {
    if context.is_null() || failure.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    match unsafe { Box::from_raw(failure) }.fault {
        IssuerTerminalFaultV1::Capacity(fault) => {
            let finished =
                unsafe { ken_host::ken_host_invocation_v1_finish_with_capacity(context, fault) };
            write_native_trap(fault);
            finished
        }
        IssuerTerminalFaultV1::Integrity(fault) => {
            let finished =
                unsafe { ken_host::ken_host_invocation_v1_finish_with_integrity(context, fault) };
            write_native_trap(fault);
            finished
        }
    }
}

/// Nonprocess image of the same owner-backed in-flight fault.
///
/// # Safety
/// `failure` is a live unique handle, consumed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_write_starter_selected_call_failure(
    failure: *mut KenSelectedCallFailureV1,
) -> i64 {
    if failure.is_null() { return KEN_ACTIVATION_ERR_NULL; }
    let fault = unsafe { Box::from_raw(failure) }.fault;
    let (status, terminal) = match fault {
        IssuerTerminalFaultV1::Capacity(fault) => (
            ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
            ken_host::TerminalErrorV1::CapacityExhausted(fault),
        ),
        IssuerTerminalFaultV1::Integrity(fault) => (
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1,
            ken_host::TerminalErrorV1::SelectedCallIntegrity(fault),
        ),
    };
    let trace = ken_host::LinkedEffectTrace {
        plan_hash: 0,
        target_abi_hash: ken_host::TARGET_ABI_MANIFEST_HASH,
        host_effect_abi_hash: ken_host::HOST_EFFECT_ABI_V1_HASH,
        terminal_value: status,
        terminal_error: Some(terminal),
        effect_trace: Vec::new(),
        terminal_exit: ken_host::TerminalExitClass::ControlledTrap,
        region_end: None,
    };
    let Ok(bytes) = ken_host::encode_linked_effect_trace(&trace) else {
        return KEN_ACTIVATION_ERR_EXPORT;
    };
    if std::io::stderr().write_all(&bytes).is_err() {
        return KEN_ACTIVATION_ERR_EXPORT;
    }
    KEN_ACTIVATION_OK
}

/// Open a store and reserve/publish its persistent image from the authorized
/// profile. ⛔ Once per store.
///
/// # Safety
///
/// `profile` must point to a readable [`KenBoundaryResourceProfileV3`] and
/// `out_store` to a writable pointer slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_boundary_store_v1_open(
    profile: *const KenBoundaryResourceProfileV3,
    out_store: *mut *mut KenBoundaryStoreV1,
    out_failure: *mut *mut KenCapacityFailureV1,
) -> i64 {
    if profile.is_null() || out_store.is_null() || out_failure.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    unsafe {
        *out_store = std::ptr::null_mut();
        *out_failure = std::ptr::null_mut();
    }
    let Some(profile) = (unsafe { *profile }).to_rust() else {
        return KEN_ACTIVATION_ERR_PROFILE;
    };
    let mut store = BoundaryValueStore::new();
    let binding = match BoundaryStoreBindingV1::open(&mut store, profile) {
        Ok(binding) => binding,
        Err(BoundaryStoreOpenErrorV2::ProfileMismatch(_)) =>
            return KEN_ACTIVATION_ERR_PROFILE_MISMATCH,
        Err(BoundaryStoreOpenErrorV2::CapacityExhausted(fault)) => {
            unsafe { *out_failure = Box::into_raw(Box::new(KenCapacityFailureV1 { fault })) };
            return KEN_ACTIVATION_ERR_CAPACITY;
        }
    };
    let handle = Box::into_raw(Box::new(KenBoundaryStoreV1 { store, binding }));
    unsafe { *out_store = handle };
    KEN_ACTIVATION_OK
}

/// Destroy a store handle.
///
/// # Safety
///
/// `store` must be a handle from [`ken_boundary_store_v1_open`] that has not
/// already been destroyed, and every activation opened against it must already
/// have been destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_boundary_store_v1_destroy(store: *mut KenBoundaryStoreV1) -> i64 {
    if store.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    drop(unsafe { Box::from_raw(store) });
    KEN_ACTIVATION_OK
}

/// Begin one activation against an open store.
///
/// # Safety
///
/// `store` must be a live handle and `out_activation` a writable pointer slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_begin(
    store: *mut KenBoundaryStoreV1,
    out_activation: *mut *mut KenActivationV1,
    out_failure: *mut *mut KenCapacityFailureV1,
) -> i64 {
    if store.is_null() || out_activation.is_null() || out_failure.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    unsafe {
        *out_activation = std::ptr::null_mut();
        *out_failure = std::ptr::null_mut();
    }
    let store = unsafe { &*store };
    match BoundaryActivationV1::begin(&store.binding) {
        Ok(activation) => {
            unsafe { *out_activation = Box::into_raw(Box::new(KenActivationV1 { activation })) };
            KEN_ACTIVATION_OK
        }
        Err(fault) => {
            unsafe { *out_failure = Box::into_raw(Box::new(KenCapacityFailureV1 { fault })) };
            KEN_ACTIVATION_ERR_CAPACITY
        }
    }
}

/// Consume a failed begin's exact error and the live host observation context.
/// This pre-launch path emits a typed linked terminal trace, with no generated
/// call or partially published activation, and names the resource on standard
/// error, whether or not the trace could be written.
///
/// # Safety
/// Both handles must be live, unique, and consumed only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_finish_capacity_failure(
    context: *mut c_void,
    failure: *mut KenCapacityFailureV1,
) -> i64 {
    if context.is_null() || failure.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let failure = unsafe { Box::from_raw(failure) };
    let finished =
        unsafe { ken_host::ken_host_invocation_v1_finish_with_capacity(context, failure.fault) };
    write_native_trap(failure.fault);
    finished
}

/// Consume a nonprocess starter's real failed-begin handle into the same
/// typed linked terminal codec as the checked process path. Standard error is
/// the starter's binary terminal/result boundary; plan hash zero marks its
/// lack of a process plan, and no generated entry has executed.
///
/// # Safety
/// The handle must come from a failed begin and be consumed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_write_starter_capacity_failure(
    failure: *mut KenCapacityFailureV1,
) -> i64 {
    if failure.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let fault = unsafe { Box::from_raw(failure) }.fault;
    let trace = ken_host::LinkedEffectTrace {
        plan_hash: 0,
        target_abi_hash: ken_host::TARGET_ABI_MANIFEST_HASH,
        host_effect_abi_hash: ken_host::HOST_EFFECT_ABI_V1_HASH,
        terminal_value: ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
        terminal_error: Some(ken_host::TerminalErrorV1::CapacityExhausted(fault)),
        effect_trace: Vec::new(),
        terminal_exit: ken_host::TerminalExitClass::ControlledTrap,
        region_end: None,
    };
    let Ok(bytes) = ken_host::encode_linked_effect_trace(&trace) else {
        return KEN_ACTIVATION_ERR_EXPORT;
    };
    if std::io::stderr().write_all(&bytes).is_err() {
        return KEN_ACTIVATION_ERR_EXPORT;
    }
    KEN_ACTIVATION_OK
}

/// **The generated-entry services view** — the `services_ptr` the internal
/// `(frame_ptr, services_ptr)` convention will take.
///
/// ⛔ `KEN_ACTIVATION_ERR_FINISHED` when the activation is finished or was never
/// published. ⭐ That is the permitted fail-closed shape: the launcher learns it
/// has nothing to call **with**, before calling — ⛔ never a starter that runs
/// and silently omits generated execution.
///
/// # Safety
///
/// `activation` must be a live handle and `out_services` a writable slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_services(
    activation: *const KenActivationV1,
    out_services: *mut *const c_void,
) -> i64 {
    if activation.is_null() || out_services.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let activation = unsafe { &*activation };
    match activation.activation.services_ptr() {
        Some(services) => {
            unsafe { *out_services = services };
            KEN_ACTIVATION_OK
        }
        None => KEN_ACTIVATION_ERR_FINISHED,
    }
}

/// **Bind process ingress and hand back the `frame_ptr` generated code takes as
/// its FIRST parameter.**
///
/// ⭐ `§3d`: the adapter obtains the root frame view **from the Rust owner**. ⇒
/// The generated C stub stops declaring `struct KenNativeInvocationV1`, stops
/// declaring `struct KenNativeIntArenaV1`, and stops constructing an arena on
/// its own stack — it passes `process_input`, `host_context` and `capability`
/// in and receives one opaque pointer back.
///
/// ⛔ `KEN_ACTIVATION_ERR_FINISHED` when the activation is finished or was never
/// published — the frame and the services pointer are withdrawn **together**, so
/// a caller cannot obtain half of a withdrawn pair.
///
/// # Safety
///
/// `activation` must be a live handle and `out_frame` a writable slot.
/// `process_input` and `host_context` are passed through unmodified and are the
/// caller's to keep alive across generated execution.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_bind_process_frame(
    activation: *mut KenActivationV1,
    process_input: *const c_void,
    host_context: *mut c_void,
    capability: u64,
    out_frame: *mut *const c_void,
) -> i64 {
    if activation.is_null() || out_frame.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let activation = unsafe { &mut *activation };
    match activation
        .activation
        .bind_process_frame(process_input, host_context, capability)
    {
        Some(frame) => {
            unsafe { *out_frame = frame };
            KEN_ACTIVATION_OK
        }
        None => KEN_ACTIVATION_ERR_FINISHED,
    }
}

/// **The `frame_ptr` for the non-process launch shape.**
///
/// ⭐ The generated root's single parameter is the native-`Int` arena there, so
/// the adapter hands that back — ⛔ still as one opaque pointer, with no layout
/// crossing into C.
///
/// # Safety
///
/// `activation` must be a live handle and `out_frame` a writable slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_native_frame(
    activation: *const KenActivationV1,
    out_frame: *mut *const c_void,
) -> i64 {
    if activation.is_null() || out_frame.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let activation = unsafe { &*activation };
    match activation.activation.native_frame_ptr() {
        Some(frame) => {
            unsafe { *out_frame = frame };
            KEN_ACTIVATION_OK
        }
        None => KEN_ACTIVATION_ERR_FINISHED,
    }
}

/// **Render the final exported `Int`, or the raw entry result when nothing was
/// exported, into a caller-supplied buffer.**
///
/// ⭐⭐ **This is what lets the stub stop declaring the arena layout.** The C
/// side used to read `final_tag`/`final_payload`/`final_sign`/`final_len`/
/// `final_limbs` itself, re-derive the export's canonicality checks, and format
/// the digits — a second implementation of both. Now it asks the owner and
/// writes bytes.
///
/// `out_len` receives the number of bytes written. ⛔ `KEN_ACTIVATION_ERR_EXPORT`
/// when generated code wrote an export that is **malformed** — ⚠ a different
/// outcome from *"nothing was exported"*, which renders `fallback` and succeeds.
/// Collapsing the two would turn a corrupt export into a printed number.
///
/// ⛔ `KEN_ACTIVATION_ERR_BUFFER` when the rendering does not fit; ⚠ nothing
/// partial is written, because a truncated integer is a wrong answer rather than
/// a short one.
///
/// # Safety
///
/// `activation` must be live, `buffer` must be writable for `capacity` bytes,
/// and `out_len` must be a writable slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_write_final_export(
    activation: *const KenActivationV1,
    fallback: i64,
    buffer: *mut u8,
    capacity: usize,
    out_len: *mut usize,
) -> i64 {
    if activation.is_null() || buffer.is_null() || out_len.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let arena = unsafe { &*activation }.activation.native_int_arena();
    let rendered = if arena.has_final_export() {
        match arena.decode_final_export() {
            Some(export) => format_final_export(Some(export), fallback),
            None => return KEN_ACTIVATION_ERR_EXPORT,
        }
    } else {
        format_final_export(None, fallback)
    };
    if rendered.len() > capacity {
        return KEN_ACTIVATION_ERR_BUFFER;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(rendered.as_ptr(), buffer, rendered.len());
        *out_len = rendered.len();
    }
    KEN_ACTIVATION_OK
}

/// Seal the persistent image and adopt an escaping result.
///
/// `escaping_word` is `0` for *"nothing escapes"*; otherwise it is a boundary
/// word. On success `out_word` receives the adopted word.
///
/// # Safety
///
/// Both handles must be live, and `out_word` must be a writable slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_finish(
    activation: *mut KenActivationV1,
    store: *mut KenBoundaryStoreV1,
    escaping_word: u64,
    out_word: *mut u64,
) -> i64 {
    if activation.is_null() || store.is_null() || out_word.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    let activation = unsafe { &mut *activation };
    let store = unsafe { &mut *store };
    let escaping = (escaping_word != 0).then(|| BoundaryWord(escaping_word));
    match activation.activation.finish(&mut store.store, escaping) {
        Ok(word) => {
            unsafe { *out_word = word.map_or(0, |word| word.0) };
            KEN_ACTIVATION_OK
        }
        Err(_) => KEN_ACTIVATION_ERR_ADOPT,
    }
}

/// Destroy an activation handle.
///
/// # Safety
///
/// `activation` must be a handle from [`ken_activation_v1_begin`] that has not
/// already been destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ken_activation_v1_destroy(activation: *mut KenActivationV1) -> i64 {
    if activation.is_null() {
        return KEN_ACTIVATION_ERR_NULL;
    }
    drop(unsafe { Box::from_raw(activation) });
    KEN_ACTIVATION_OK
}

/// Every symbol this ABI publishes, so a link-level check has one authority to
/// compare against.
///
/// ⭐ `D1`'s own warning is that a `crate-type` line is a **build-system**
/// claim and not a **link** one. ⇒ The archive is checked against *this* list.
/// ⛔ Pinned as the exact permitted set, so an addition reddens too.
pub const KEN_ACTIVATION_ABI_SYMBOLS: [&str; 18] = [
    "ken_boundary_store_v1_open",
    "ken_boundary_store_v1_destroy",
    "ken_activation_v1_begin",
    "ken_activation_v1_finish_capacity_failure",
    "ken_activation_v1_write_starter_capacity_failure",
    "ken_selected_call_v1_issue",
    "ken_activation_v1_record_region_capacity",
    "ken_selected_call_v1_consume",
    "ken_activation_v1_record_region_end",
    "ken_activation_v1_take_selected_call_failure",
    "ken_activation_v1_finish_selected_call_failure",
    "ken_activation_v1_write_starter_selected_call_failure",
    "ken_activation_v1_services",
    "ken_activation_v1_bind_process_frame",
    "ken_activation_v1_native_frame",
    "ken_activation_v1_write_final_export",
    "ken_activation_v1_finish",
    "ken_activation_v1_destroy",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn c_profile() -> KenBoundaryResourceProfileV3 {
        KenBoundaryResourceProfileV3 {
            version: u64::from(BOUNDARY_RESOURCE_PROFILE_VERSION),
            size: std::mem::size_of::<KenBoundaryResourceProfileV3>() as u64,
            runtime_invocation_epochs: u64::MAX,
            call_event_generations: 29,
            call_live_pending_slots: 13,
            invocation_nodes: 12,
            invocation_words: 24,
            invocation_data_bytes: 36,
            invocation_native_int_limbs: 48,
            persistent_nodes: 60,
            persistent_words: 72,
            persistent_data_bytes: 84,
            persistent_native_int_limbs: 96,
        }
    }

    fn with_control_stack_services(action: impl FnOnce(*const GeneratedActivationServicesV1)) {
        let mut store = BoundaryValueStore::new();
        let profile = c_profile().to_rust().expect("test profile");
        let binding = BoundaryStoreBindingV1::open(&mut store, profile).expect("test store");
        let activation = BoundaryActivationV1::begin(&binding).expect("test activation");
        action(activation.services_ptr().unwrap().cast());
    }

    /// Durable invariant. MEASURED: helper-observed depth, returned payload,
    /// and backing growth across 100,000 repetitions. CLAIMED: depth-one
    /// push/pop reuses capacity. GAP: this does not measure a lowered R2 edge.
    #[test]
    fn control_stack_reuses_backing_at_depth_one() {
        with_control_stack_services(|services| unsafe {
            let mut peak = 0;
            let mut backing = 0;
            for word in 0..100_000u64 {
                let mut out = [0; 2];
                let mut depth = 0;
                let mut tag = 0;
                assert_eq!(ken_activation_v1_cstack_push(services, 9, [word, !word].as_ptr(), 2), 0);
                assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, &mut tag), 0);
                assert_eq!((depth, tag), (1, 9));
                peak = peak.max(depth);
                let capacity = (*(*services).control_stack.cast::<ControlStackV1>()).words.capacity();
                if word == 0 { backing = capacity; }
                assert_eq!(capacity, backing);
                assert_eq!(ken_activation_v1_cstack_pop(services, 9, out.as_mut_ptr(), 2), 0);
                assert_eq!(out, [word, !word]);
                assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, &mut tag), 0);
                assert_eq!((depth, tag), (0, 0));
            }
            assert_eq!(peak, 1);
            eprintln!("control stack: 100000 push/pop pairs, peak depth {peak}, backing {backing} words");
        });
    }

    /// Durable invariant. A rejected pop neither writes output nor consumes the
    /// top. The next valid pop and independent earlier record witness both.
    #[test]
    fn control_stack_mismatch_keeps_top_and_respects_nested_base() {
        with_control_stack_services(|services| unsafe {
            let mismatch = KEN_ACTIVATION_ERR_CSTACK_MISMATCH;
            let null = std::ptr::null_mut();
            let mut word = 71;
            let mut depth = 0;
            let mut tag = 0;
            let absent = GeneratedActivationServicesV1::default();
            assert_eq!(ken_activation_v1_cstack_top(&absent, &mut depth, &mut tag), KEN_ACTIVATION_ERR_NULL);
            assert_eq!(ken_activation_v1_cstack_top(std::ptr::null(), &mut depth, &mut tag), KEN_ACTIVATION_ERR_NULL);
            assert_eq!(ken_activation_v1_cstack_top(services, null, &mut tag), KEN_ACTIVATION_ERR_NULL);
            assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, null), KEN_ACTIVATION_ERR_NULL);
            assert_eq!(ken_activation_v1_cstack_push(services, 1, null, 0), KEN_ACTIVATION_ERR_NULL);
            assert_eq!(ken_activation_v1_cstack_pop(services, 1, null, 0), KEN_ACTIVATION_ERR_NULL);
            assert_eq!(ken_activation_v1_cstack_pop(services, 1, &mut word, 0), mismatch);
            assert_eq!(ken_activation_v1_cstack_push(services, 1, &17, 1), 0);
            assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, &mut tag), 0);
            let base = depth;
            assert_eq!((base, tag), (1, 1));
            assert_eq!(ken_activation_v1_cstack_push(services, 2, &word, 0), 0);
            assert_eq!(ken_activation_v1_cstack_pop(services, 9, &mut word, 0), mismatch);
            assert_eq!(ken_activation_v1_cstack_pop(services, 2, &mut word, 1), mismatch);
            assert_eq!(word, 71);
            assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, &mut tag), 0);
            assert_eq!((depth, tag), (base + 1, 2));
            assert_eq!(ken_activation_v1_cstack_pop(services, 2, &mut word, 0), 0);
            assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, &mut tag), 0);
            assert_eq!((depth, tag), (base, 1));
            assert_eq!(ken_activation_v1_cstack_pop(services, 1, &mut word, 1), 0);
            assert_eq!(word, 17);
        });
    }

    /// Durable invariant. Force the real reserve branch with a representable
    /// word count whose byte size exceeds Vec's maximum, not host memory load.
    #[test]
    fn control_stack_reservation_failure_is_an_issuer_terminal() {
        with_control_stack_services(|services| unsafe {
            let stack = (*services).control_stack.cast::<ControlStackV1>();
            let issuer = (*services).call_events.cast::<InvocationTicketIssuerV1>();
            assert_eq!(ken_activation_v1_cstack_push(services, 4, &17, 1), 0);
            let limit = (*stack).words.capacity() as u128;
            let n = isize::MAX as u64;
            assert_eq!(ken_activation_v1_cstack_push(services, 5, &17, n), ken_host::CAPACITY_EXHAUSTED_STATUS_V1);
            let expected = IssuerTerminalFaultV1::Capacity(ken_host::CapacityExhaustedV1 {
                scope: ken_host::CapacityScopeV1::Invocation,
                resource: ken_host::CapacityResourceV1::ControlStackWords,
                limit,
                requested: u128::from(n) + 5,
            });
            assert_eq!((*issuer).take_terminal_fault(), Some(expected));
            let mut depth = 37;
            let mut tag = 43;
            assert_eq!(ken_activation_v1_cstack_top(services, &mut depth, &mut tag), ken_host::CAPACITY_EXHAUSTED_STATUS_V1);
            assert_eq!((depth, tag), (37, 43));
            assert_eq!((*stack).words.as_slice(), &[17, 1, 4]);
        });
    }

    fn with_region_capacity_services(
        action: impl FnOnce(
            *const GeneratedActivationServicesV1,
            &mut [u64; RegionHeaderField::ALL.len()],
            &mut [u64; RegionHeaderField::ALL.len()],
        ),
    ) {
        let mut invocation = [0u64; RegionHeaderField::ALL.len()];
        let mut persistent = [0u64; RegionHeaderField::ALL.len()];
        let mut issuer = InvocationTicketIssuerV1::reserve(
            42,
            InvocationCallLimitsV3 {
                event_generations: 20,
                live_pending_slots: 4,
            },
        )
        .expect("small ticket backing");
        for (header, limits) in [
            (&mut invocation, [12, 24, 36, 48]),
            (&mut persistent, [60, 72, 84, 96]),
        ] {
            for (field, limit) in [
                RegionHeaderField::NodeCapacity,
                RegionHeaderField::WordCapacity,
                RegionHeaderField::DataCapacity,
                RegionHeaderField::LimbCapacity,
            ]
            .into_iter()
            .zip(limits)
            {
                header[field as usize] = limit;
            }
        }
        invocation[RegionHeaderField::Persistent as usize] = persistent.as_ptr() as u64;
        let services = GeneratedActivationServicesV1::new(
            std::ptr::null_mut(),
            invocation.as_mut_ptr(),
            (&mut issuer as *mut InvocationTicketIssuerV1).cast(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        action(&services, &mut invocation, &mut persistent);
    }

    /// Promise class: normative compatibility vector for the closed region
    /// resource and scope identities. MEASURED: a live issuer records the exact
    /// resource/counter/limit selected from both headers, with Nodes preceding
    /// Words. CLAIMED: a reported -6 can become an owner-backed typed fault.
    /// THE GAP: these synthetic headers do not exercise a generated call edge.
    #[test]
    fn region_capacity_recorder_attributes_each_resource_in_allocator_order() {
        use ken_host::{CapacityResourceV1 as Resource, CapacityScopeV1 as Scope};
        let rows = [
            (
                BoundaryTag::InvocationAggregate,
                KEN_REGION_CAPACITY_ALLOC,
                RegionHeaderField::NodeCount,
                12,
                0,
                Scope::Invocation,
                Resource::Nodes,
                12,
                13,
            ),
            (
                BoundaryTag::InvocationAggregate,
                KEN_REGION_CAPACITY_ALLOC,
                RegionHeaderField::WordCount,
                24,
                1,
                Scope::Invocation,
                Resource::Words,
                24,
                25,
            ),
            (
                BoundaryTag::PersistentGround,
                KEN_REGION_CAPACITY_ALLOC,
                RegionHeaderField::NodeCount,
                60,
                0,
                Scope::Persistent,
                Resource::Nodes,
                60,
                61,
            ),
            (
                BoundaryTag::PersistentGround,
                KEN_REGION_CAPACITY_ALLOC,
                RegionHeaderField::WordCount,
                72,
                1,
                Scope::Persistent,
                Resource::Words,
                72,
                73,
            ),
            (
                BoundaryTag::PersistentGround,
                KEN_REGION_CAPACITY_BYTES,
                RegionHeaderField::DataCount,
                84,
                1,
                Scope::Persistent,
                Resource::DataBytes,
                84,
                85,
            ),
            (
                BoundaryTag::PersistentGround,
                KEN_REGION_CAPACITY_LIMBS,
                RegionHeaderField::LimbCount,
                96,
                1,
                Scope::Persistent,
                Resource::NativeIntLimbs,
                96,
                97,
            ),
        ];
        for (tag, table, field, live, need, scope, resource, limit, requested) in rows {
            with_region_capacity_services(|services, invocation, persistent| {
                let header = if scope == Scope::Invocation {
                    invocation
                } else {
                    persistent
                };
                header[field as usize] = live;
                let result = unsafe {
                    ken_activation_v1_record_region_capacity(services, tag as u64, table, need)
                };
                assert_eq!(
                    result,
                    ken_host::CAPACITY_EXHAUSTED_STATUS_V1,
                    "{resource:?}"
                );
                let issuer =
                    unsafe { &mut *(*services).call_events.cast::<InvocationTicketIssuerV1>() };
                assert_eq!(
                    issuer.take_terminal_fault(),
                    Some(IssuerTerminalFaultV1::Capacity(
                        ken_host::CapacityExhaustedV1 {
                            scope,
                            resource,
                            limit,
                            requested
                        }
                    ))
                );
            });
        }
        // Both counters exhausted: an alloc names Nodes rather than Words.
        with_region_capacity_services(|services, invocation, _| {
            invocation[RegionHeaderField::NodeCount as usize] = 12;
            invocation[RegionHeaderField::WordCount as usize] = 24;
            assert_eq!(
                unsafe {
                    ken_activation_v1_record_region_capacity(
                        services,
                        BoundaryTag::InvocationAggregate as u64,
                        KEN_REGION_CAPACITY_ALLOC,
                        1,
                    )
                },
                ken_host::CAPACITY_EXHAUSTED_STATUS_V1
            );
            let issuer =
                unsafe { &mut *(*services).call_events.cast::<InvocationTicketIssuerV1>() };
            assert!(matches!(
                issuer.take_terminal_fault(),
                Some(IssuerTerminalFaultV1::Capacity(
                    ken_host::CapacityExhaustedV1 {
                        resource: Resource::Nodes,
                        ..
                    }
                ))
            ));
        });
    }

    /// Promise class: durable fail-closed invariant. MEASURED: null inputs,
    /// unknown/immediate tags, unknown table and a non-exhausted header cannot
    /// mint an issuer fault; an already recorded fault remains sticky.
    /// CLAIMED: the recorder cannot turn a spurious call into capacity.
    /// THE GAP: this is direct recorder invocation, not linked executable ABI.
    #[test]
    fn region_capacity_recorder_refuses_spurious_or_unauthorized_calls() {
        assert_eq!(
            unsafe {
                ken_activation_v1_record_region_capacity(
                    std::ptr::null(),
                    9,
                    KEN_REGION_CAPACITY_ALLOC,
                    1,
                )
            },
            KEN_ACTIVATION_ERR_NULL
        );
        let empty = GeneratedActivationServicesV1::default();
        assert_eq!(
            unsafe {
                ken_activation_v1_record_region_capacity(&empty, 9, KEN_REGION_CAPACITY_ALLOC, 1)
            },
            KEN_ACTIVATION_ERR_NULL
        );
        with_region_capacity_services(|services, _, _| {
            for (tag, table, need) in [
                (
                    BoundaryTag::ImmediateInt as u64,
                    KEN_REGION_CAPACITY_ALLOC,
                    1,
                ),
                (u64::MAX, KEN_REGION_CAPACITY_ALLOC, 1),
                (BoundaryTag::InvocationAggregate as u64, u64::MAX, 1),
                (
                    BoundaryTag::InvocationAggregate as u64,
                    KEN_REGION_CAPACITY_ALLOC,
                    0,
                ),
                (
                    BoundaryTag::PersistentGround as u64,
                    KEN_REGION_CAPACITY_LIMBS,
                    1,
                ),
            ] {
                assert_eq!(
                    unsafe { ken_activation_v1_record_region_capacity(services, tag, table, need) },
                    KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE
                );
            }
            let issuer =
                unsafe { &mut *(*services).call_events.cast::<InvocationTicketIssuerV1>() };
            assert_eq!(issuer.take_terminal_fault(), None);
            issuer.record_terminal_fault(IssuerTerminalFaultV1::Integrity(
                ken_host::SelectedCallIntegrityFaultV1::Spent,
            ));
            assert_eq!(
                unsafe {
                    ken_activation_v1_record_region_capacity(
                        services,
                        BoundaryTag::InvocationAggregate as u64,
                        KEN_REGION_CAPACITY_ALLOC,
                        1,
                    )
                },
                ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1
            );
        });
    }

    /// Durable capacity invariant: both opaque C owners preserve the exact
    /// resource-bearing fault instead of allowing a Rust panic across extern C.
    #[test]
    fn c_open_and_begin_return_owned_typed_region_refusals() {
        let mut profile = c_profile();
        profile.persistent_words = u64::MAX;
        let mut store = std::ptr::null_mut();
        let mut failure = std::ptr::null_mut();
        assert_eq!(unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut failure) }, KEN_ACTIVATION_ERR_CAPACITY);
        assert!(store.is_null());
        assert!(!failure.is_null());
        let fault = unsafe { (*failure).fault };
        assert_eq!(fault.scope, ken_host::CapacityScopeV1::Persistent);
        assert_eq!(fault.resource, ken_host::CapacityResourceV1::Words);
        assert_eq!(fault.requested, u128::from(u64::MAX));
        // Consume the opaque failure through the real nonprocess wire terminal.
        assert_eq!(unsafe { ken_activation_v1_write_starter_capacity_failure(failure) }, KEN_ACTIVATION_OK);

        let mut profile = c_profile();
        profile.invocation_words = u64::MAX;
        assert_eq!(unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut failure) }, KEN_ACTIVATION_OK);
        let mut activation = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_begin(store, &mut activation, &mut failure) }, KEN_ACTIVATION_ERR_CAPACITY);
        assert!(activation.is_null());
        assert!(!failure.is_null());
        let fault = unsafe { (*failure).fault };
        assert_eq!(fault.scope, ken_host::CapacityScopeV1::Invocation);
        assert_eq!(fault.resource, ken_host::CapacityResourceV1::Words);
        assert_eq!(fault.requested, u128::from(u64::MAX));
        assert_eq!(unsafe { ken_activation_v1_write_starter_capacity_failure(failure) }, KEN_ACTIVATION_OK);
        assert_eq!(unsafe { ken_boundary_store_v1_destroy(store) }, KEN_ACTIVATION_OK);
    }

    /// Durable one-use ABI control on the very issue/consume helpers emitted by
    /// Cranelift. Each negative uses a live activation; statuses are paired to
    /// the owner's typed fault, never interpreted from a bare root token.
    #[test]
    fn selected_call_checked_services_gate_rejects_capacity_and_integrity() {
        let mut profile = c_profile();
        profile.call_event_generations = 2;
        profile.call_live_pending_slots = 1;
        let mut store = std::ptr::null_mut();
        let mut before = std::ptr::null_mut();
        assert_eq!(unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut before) }, 0);
        let mut begin = || {
            let mut activation = std::ptr::null_mut();
            let mut fault = std::ptr::null_mut();
            assert_eq!(unsafe { ken_activation_v1_begin(store, &mut activation, &mut fault) }, 0);
            let mut services = std::ptr::null();
            assert_eq!(unsafe { ken_activation_v1_services(activation, &mut services) }, 0);
            (activation, services.cast::<GeneratedActivationServicesV1>())
        };
        let (a, services_a) = begin();
        let mut first = std::mem::MaybeUninit::<SelectedCallTicketV1>::uninit();
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_a, 17, 29, first.as_mut_ptr()) }, 0);
        let first = unsafe { first.assume_init() };
        let mut untouched = first;
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_a, 17, 29, &mut untouched) },
            ken_host::CAPACITY_EXHAUSTED_STATUS_V1);
        assert_eq!(untouched, first, "no half ticket may be written on refusal");
        let mut fault = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_take_selected_call_failure(a, &mut fault) },
            ken_host::CAPACITY_EXHAUSTED_STATUS_V1);
        assert_eq!(unsafe { (*fault).fault }, IssuerTerminalFaultV1::Capacity(
            ken_host::CapacityExhaustedV1 {
                scope: ken_host::CapacityScopeV1::Invocation,
                resource: ken_host::CapacityResourceV1::LivePendingSlots,
                limit: 1, requested: 2,
            }
        ));
        drop(unsafe { Box::from_raw(fault) });
        assert_eq!(unsafe { ken_activation_v1_destroy(a) }, 0);

        let (a, services_a) = begin();
        let mut first = std::mem::MaybeUninit::<SelectedCallTicketV1>::uninit();
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_a, 17, 29, first.as_mut_ptr()) }, 0);
        let first = unsafe { first.assume_init() };
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_a, &first, 17, 30) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        let mut fault = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_take_selected_call_failure(a, &mut fault) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        assert_eq!(unsafe { (*fault).fault }, IssuerTerminalFaultV1::Integrity(
            ken_host::SelectedCallIntegrityFaultV1::WrongTarget));
        drop(unsafe { Box::from_raw(fault) });
        // Taking an opaque terminal must not rearm the issuer or allow the
        // formerly mismatched selected call to invoke after refusal.
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_a, &first, 17, 29) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        let mut twice = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_take_selected_call_failure(a, &mut twice) }, 0);
        assert!(twice.is_null(), "the typed terminal is extracted only once");
        assert_eq!(unsafe { ken_activation_v1_destroy(a) }, 0);

        let (a, services_a) = begin();
        let mut first = std::mem::MaybeUninit::<SelectedCallTicketV1>::uninit();
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_a, 17, 29, first.as_mut_ptr()) }, 0);
        let first = unsafe { first.assume_init() };
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_a, &first, 17, 29) }, 0);
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_a, &first, 17, 29) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        let mut fault = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_take_selected_call_failure(a, &mut fault) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        assert_eq!(unsafe { (*fault).fault }, IssuerTerminalFaultV1::Integrity(
            ken_host::SelectedCallIntegrityFaultV1::Spent));
        drop(unsafe { Box::from_raw(fault) });
        assert_eq!(unsafe { ken_activation_v1_destroy(a) }, 0);

        let (a, services_a) = begin();
        let mut old = std::mem::MaybeUninit::<SelectedCallTicketV1>::uninit();
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_a, 17, 29, old.as_mut_ptr()) }, 0);
        let old = unsafe { old.assume_init() };
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_a, &old, 17, 29) }, 0);
        let mut next = std::mem::MaybeUninit::<SelectedCallTicketV1>::uninit();
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_a, 17, 29, next.as_mut_ptr()) }, 0);
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_a, &old, 17, 29) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        let mut fault = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_take_selected_call_failure(a, &mut fault) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        assert_eq!(unsafe { (*fault).fault }, IssuerTerminalFaultV1::Integrity(
            ken_host::SelectedCallIntegrityFaultV1::StaleGeneration));
        drop(unsafe { Box::from_raw(fault) });
        assert_eq!(unsafe { ken_activation_v1_destroy(a) }, 0);

        let (b, services_b) = begin();
        let mut next = std::mem::MaybeUninit::<SelectedCallTicketV1>::uninit();
        assert_eq!(unsafe { ken_selected_call_v1_issue(services_b, 17, 29, next.as_mut_ptr()) }, 0);
        assert_eq!(unsafe { ken_selected_call_v1_consume(services_b, &old, 17, 29) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        let mut fault = std::ptr::null_mut();
        assert_eq!(unsafe { ken_activation_v1_take_selected_call_failure(b, &mut fault) },
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
        assert_eq!(unsafe { (*fault).fault }, IssuerTerminalFaultV1::Integrity(
            ken_host::SelectedCallIntegrityFaultV1::WrongActivation));
        drop(unsafe { Box::from_raw(fault) });
        assert_eq!(unsafe { ken_activation_v1_destroy(b) }, 0);
        assert_eq!(unsafe { ken_boundary_store_v1_destroy(store) }, 0);
    }

    /// ⭐ **The whole C lifecycle, driven exactly as the stub will drive it**,
    /// with only handles and status values crossing.
    #[test]
    fn the_c_abi_drives_the_whole_lifecycle_with_handles_and_statuses_only() {
        let profile = c_profile();
        let mut store = std::ptr::null_mut();
        let mut open_failure = std::ptr::null_mut();
        assert_eq!(
            unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut open_failure) },
            KEN_ACTIVATION_OK
        );
        assert!(!store.is_null());

        let mut activation = std::ptr::null_mut();
        let mut failure = std::ptr::null_mut();
        assert_eq!(
            unsafe { ken_activation_v1_begin(store, &mut activation, &mut failure) },
            KEN_ACTIVATION_OK
        );

        let mut services = std::ptr::null();
        assert_eq!(
            unsafe { ken_activation_v1_services(activation, &mut services) },
            KEN_ACTIVATION_OK
        );
        assert!(!services.is_null());

        // ⭐ `D7` — the generated root's frame comes from the OWNER, so the C
        // stub needs no `KenNativeInvocationV1` and no arena of its own.
        let mut frame = std::ptr::null();
        assert_eq!(
            unsafe {
                ken_activation_v1_bind_process_frame(
                    activation,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    3,
                    &mut frame,
                )
            },
            KEN_ACTIVATION_OK
        );
        assert!(!frame.is_null());
        assert_ne!(
            frame, services,
            "the frame and the services view are the two distinct parameters of \
             the internal convention; one pointer for both would collapse them"
        );

        let mut word = u64::MAX;
        assert_eq!(
            unsafe { ken_activation_v1_finish(activation, store, 0, &mut word) },
            KEN_ACTIVATION_OK
        );
        assert_eq!(word, 0);

        // ⛔ After finishing there is nothing to call generated code WITH, and
        // the launcher learns that before calling rather than after.
        assert_eq!(
            unsafe { ken_activation_v1_services(activation, &mut services) },
            KEN_ACTIVATION_ERR_FINISHED
        );
        assert_eq!(
            unsafe {
                ken_activation_v1_bind_process_frame(
                    activation,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    3,
                    &mut frame,
                )
            },
            KEN_ACTIVATION_ERR_FINISHED,
            "the frame must be withdrawn with the services view, not after it"
        );

        assert_eq!(
            unsafe { ken_activation_v1_destroy(activation) },
            KEN_ACTIVATION_OK
        );
        assert_eq!(
            unsafe { ken_boundary_store_v1_destroy(store) },
            KEN_ACTIVATION_OK
        );
    }

    /// ⭐⭐ **`AC-2` survives the C crossing** — two activations against one
    /// store get distinct services records, and the two scopes are not
    /// flattened by the ABI.
    #[test]
    fn two_activations_across_the_c_abi_get_distinct_services() {
        let profile = c_profile();
        let mut store = std::ptr::null_mut();
        let mut open_failure = std::ptr::null_mut();
        assert_eq!(
            unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut open_failure) },
            KEN_ACTIVATION_OK
        );

        let mut first = std::ptr::null_mut();
        let mut second = std::ptr::null_mut();
        let mut failure = std::ptr::null_mut();
        assert_eq!(
            unsafe { ken_activation_v1_begin(store, &mut first, &mut failure) },
            KEN_ACTIVATION_OK
        );
        assert_eq!(
            unsafe { ken_activation_v1_begin(store, &mut second, &mut failure) },
            KEN_ACTIVATION_OK
        );

        let (mut a, mut b) = (std::ptr::null(), std::ptr::null());
        unsafe { ken_activation_v1_services(first, &mut a) };
        unsafe { ken_activation_v1_services(second, &mut b) };
        assert!(!a.is_null() && !b.is_null());
        assert_ne!(
            a, b,
            "AC-2: two activations opened through the C ABI share one services \
             record, so the ABI flattened the two scopes"
        );

        unsafe { ken_activation_v1_destroy(first) };
        unsafe { ken_activation_v1_destroy(second) };
        unsafe { ken_boundary_store_v1_destroy(store) };
    }

    /// Promise: durable invariant; zero is an explicit deployment limit.
    /// This exercises the real C boundary and its opaque failure handle, not
    /// a Rust-only synthetic constructor for a terminal fault.
    #[test]
    fn zero_epoch_profile_refuses_before_publishing_an_activation_handle() {
        let result = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args(["--exact", "activation_abi::tests::zero_epoch_profile_child"])
            .env("KEN_ABI_EPOCH_ZERO_CHILD", "1")
            .output()
            .expect("isolated C ABI test");
        assert!(result.status.success(), "isolated C ABI: {result:?}");
        assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed; 0 failed"));
    }

    #[test]
    fn zero_epoch_profile_child() {
        if std::env::var_os("KEN_ABI_EPOCH_ZERO_CHILD").is_none() { return; }
        let mut profile = c_profile();
        profile.runtime_invocation_epochs = 0;
        let mut store = std::ptr::null_mut();
        let mut open_failure = std::ptr::null_mut();
        assert_eq!(unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut open_failure) }, KEN_ACTIVATION_OK);
        let mut activation = std::ptr::null_mut();
        let mut failure = std::ptr::null_mut();
        assert_eq!(
            unsafe { ken_activation_v1_begin(store, &mut activation, &mut failure) },
            KEN_ACTIVATION_ERR_CAPACITY,
        );
        assert!(activation.is_null(), "an exhausted epoch published an activation");
        assert!(!failure.is_null(), "a typed capacity failure has no owner");
        let fault = unsafe { (*failure).fault };
        assert_eq!(fault.scope, ken_host::CapacityScopeV1::Runtime);
        assert_eq!(fault.resource, ken_host::CapacityResourceV1::InvocationEpochs);
        assert_eq!(fault.limit, 0);
        assert_eq!(fault.requested, 1, "zero ceiling has exactly one impossible request");
        assert_eq!(unsafe { ken_activation_v1_write_starter_capacity_failure(failure) }, KEN_ACTIVATION_OK);
        assert_eq!(unsafe { ken_boundary_store_v1_destroy(store) }, KEN_ACTIVATION_OK);
    }

    /// ⛔ **A profile whose layout this runtime does not implement is REFUSED**,
    /// not reinterpreted — and refused at *open*, which is before any activation
    /// exists.
    ///
    /// ⚠ Both discriminators are exercised separately: a wrong `version` and a
    /// wrong `size` are different disagreements, and a check that only looked at
    /// one would pass on the other.
    #[test]
    fn a_profile_from_a_layout_this_runtime_does_not_implement_is_refused() {
        let mut store = std::ptr::null_mut();
        let mut open_failure = std::ptr::null_mut();

        let mut wrong_version = c_profile();
        wrong_version.version += 1;
        assert_eq!(
            unsafe { ken_boundary_store_v1_open(&wrong_version, &mut store, &mut open_failure) },
            KEN_ACTIVATION_ERR_PROFILE
        );
        assert!(
            store.is_null(),
            "a refused open must not hand back a handle"
        );

        let mut wrong_size = c_profile();
        wrong_size.size += 8;
        assert_eq!(
            unsafe { ken_boundary_store_v1_open(&wrong_size, &mut store, &mut open_failure) },
            KEN_ACTIVATION_ERR_PROFILE
        );
        assert!(store.is_null());
    }

    #[test]
    fn c_abi_refuses_epoch_ceiling_mismatch_before_publishing_a_store() {
        let profile = c_profile();
        let mut store = std::ptr::null_mut();
        let mut open_failure = std::ptr::null_mut();
        assert_eq!(unsafe { ken_boundary_store_v1_open(&profile, &mut store, &mut open_failure) }, KEN_ACTIVATION_OK);
        let mut mismatch = profile;
        mismatch.runtime_invocation_epochs = u64::MAX - 1;
        let mut second = 1usize as *mut KenBoundaryStoreV1;
        assert_eq!(unsafe { ken_boundary_store_v1_open(&mismatch, &mut second, &mut open_failure) },
            KEN_ACTIVATION_ERR_PROFILE_MISMATCH);
        assert!(second.is_null(), "refused profile returned a store handle");
        assert_eq!(unsafe { ken_boundary_store_v1_destroy(store) }, KEN_ACTIVATION_OK);
    }

    /// ⛔ Every entry point refuses a null handle or out-slot rather than
    /// dereferencing it. ⚠ `S2` already paid for the lesson that a crash is not
    /// a loud failure.
    #[test]
    fn every_entry_point_refuses_null_rather_than_dereferencing_it() {
        let profile = c_profile();
        let mut store_slot = std::ptr::null_mut();
        let mut open_failure = std::ptr::null_mut();
        let mut services_slot = std::ptr::null();
        let mut word = 0u64;

        assert_eq!(
            unsafe { ken_boundary_store_v1_open(std::ptr::null(), &mut store_slot, &mut open_failure) },
            KEN_ACTIVATION_ERR_NULL
        );
        assert_eq!(
            unsafe { ken_boundary_store_v1_open(&profile, std::ptr::null_mut(), &mut open_failure) },
            KEN_ACTIVATION_ERR_NULL
        );
        assert_eq!(
            unsafe {
                ken_activation_v1_begin(
                    std::ptr::null_mut(),
                    &mut store_slot.cast(),
                    std::ptr::null_mut(),
                )
            },
            KEN_ACTIVATION_ERR_NULL
        );
        assert_eq!(
            unsafe { ken_activation_v1_services(std::ptr::null(), &mut services_slot) },
            KEN_ACTIVATION_ERR_NULL
        );
        assert_eq!(
            unsafe {
                ken_activation_v1_finish(std::ptr::null_mut(), std::ptr::null_mut(), 0, &mut word)
            },
            KEN_ACTIVATION_ERR_NULL
        );
        assert_eq!(
            unsafe { ken_activation_v1_destroy(std::ptr::null_mut()) },
            KEN_ACTIVATION_ERR_NULL
        );
        assert_eq!(
            unsafe { ken_boundary_store_v1_destroy(std::ptr::null_mut()) },
            KEN_ACTIVATION_ERR_NULL
        );
    }

    /// ⛔ Each status is distinct — a caller can tell a process-profile
    /// disagreement from an exhausted activation epoch.
    /// A null
    /// argument from a rejected profile from a finished activation.
    #[test]
    fn the_abi_statuses_are_distinct() {
        let statuses = [
            KEN_ACTIVATION_OK,
            KEN_ACTIVATION_ERR_NULL,
            KEN_ACTIVATION_ERR_PROFILE,
            KEN_ACTIVATION_ERR_FINISHED,
            KEN_ACTIVATION_ERR_ADOPT,
            KEN_ACTIVATION_ERR_EXPORT,
            KEN_ACTIVATION_ERR_BUFFER,
            KEN_ACTIVATION_ERR_CAPACITY,
            KEN_ACTIVATION_ERR_PROFILE_MISMATCH,
            KEN_ACTIVATION_ERR_REGION_CAPACITY_STATE,
        ];
        let distinct = statuses.iter().collect::<std::collections::BTreeSet<_>>();
        assert_eq!(distinct.len(), statuses.len());
        assert_eq!(
            KEN_ACTIVATION_ABI_SYMBOLS
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            KEN_ACTIVATION_ABI_SYMBOLS.len(),
            "the published symbol list names one symbol twice"
        );
    }
}

/// **`RT-FNSPLIT-C3-ACTIVATION` `D7` — rendering the final exported `Int`, in
/// Rust.**
///
/// ⭐⭐ **A finding, and it is why the stub rewrite is bigger than a deletion.**
/// The generated C stub's `ken_print_exported_int` is not merely a *reader* of
/// the native-`Int` arena layout — it is a **second implementation of `Int`
/// rendering and of the export's canonicality checks**, re-deriving in C what
/// `NativeIntArenaV1::decode_final_export` already decides in Rust. ⇒ Removing
/// the C layout copy is not possible without moving the rendering too, and
/// `docs/PRINCIPLES.md`'s subsume-don't-proliferate says that is the right
/// direction rather than a cost.
///
/// ⛔ **The output is byte-for-byte the C stub's**, because the pre-existing
/// smoke positives assert exact stdout and `AC-6` is discharged by *those*
/// tests, ⛔ not by new ones. The three shapes:
///
/// | case | rendering |
/// |---|---|
/// | no export (`final_tag` untouched) | the raw entry result, `"%lld\n"` |
/// | `Small` | decimal, `"%PRId64\n"` |
/// | `Big` | optional `-`, `0x`, top limb `"%PRIx64"`, each lower limb `"%016PRIx64"`, `\n` |
///
/// ⚠ **The `Big` padding asymmetry is the part that would be got wrong** — the
/// most-significant limb is printed *unpadded* and every lower limb is padded to
/// 16 hex digits. Padding the top limb too would emit leading zeroes that the C
/// stub never emitted.
pub fn format_final_export(
    export: Option<crate::native_int::RuntimeIntV1>,
    fallback: i64,
) -> String {
    use crate::native_int::RuntimeIntV1;
    use crate::values::Sign;
    match export {
        None => format!("{fallback}\n"),
        Some(RuntimeIntV1::Small(value)) => format!("{value}\n"),
        Some(RuntimeIntV1::Big { sign, limbs }) => {
            let mut rendered = String::new();
            if sign == Sign::Negative {
                rendered.push('-');
            }
            rendered.push_str("0x");
            let (top, lower) = limbs.split_last().expect("a Big export has limbs");
            rendered.push_str(&format!("{top:x}"));
            for limb in lower.iter().rev() {
                rendered.push_str(&format!("{limb:016x}"));
            }
            rendered.push('\n');
            rendered
        }
    }
}

#[cfg(test)]
mod export_rendering_tests {
    use super::*;
    use crate::native_int::RuntimeIntV1;
    use crate::values::Sign;

    /// ⭐ **The three shapes render exactly as the C stub rendered them.**
    ///
    /// **MEASURED:** the bytes this function produces for each shape.
    /// **CLAIMED:** replacing the stub's `ken_print_exported_int` with a call
    /// into Rust changes no observable output.
    /// **THE GAP:** ⛔ that the stub actually calls it. That is `S4b`, and
    /// `AC-6`'s discharge is the **pre-existing** smoke positives going green
    /// after the swap — ⛔ not this test.
    ///
    /// Promise class: **normative compatibility vector** — these bytes are a
    /// linked executable's observable output and a starter's contract.
    #[test]
    fn the_rendered_export_matches_the_c_stubs_bytes_for_every_shape() {
        assert_eq!(format_final_export(None, 42), "42\n");
        assert_eq!(format_final_export(None, -7), "-7\n");
        assert_eq!(
            format_final_export(Some(RuntimeIntV1::Small(42)), 0),
            "42\n"
        );
        assert_eq!(
            format_final_export(Some(RuntimeIntV1::Small(-42)), 0),
            "-42\n"
        );

        // One limb: the top limb is UNPADDED.
        assert_eq!(
            format_final_export(
                Some(RuntimeIntV1::Big {
                    sign: Sign::NonNegative,
                    limbs: vec![0x8000_0000_0000_0001],
                }),
                0
            ),
            "0x8000000000000001\n"
        );
        // Two limbs: top unpadded, lower padded to 16 — the asymmetry.
        assert_eq!(
            format_final_export(
                Some(RuntimeIntV1::Big {
                    sign: Sign::NonNegative,
                    limbs: vec![0x0000_0000_0000_00ab, 0x1],
                }),
                0
            ),
            "0x100000000000000ab\n"
        );
        assert_eq!(
            format_final_export(
                Some(RuntimeIntV1::Big {
                    sign: Sign::Negative,
                    limbs: vec![0x0000_0000_0000_00ab, 0x1],
                }),
                0
            ),
            "-0x100000000000000ab\n"
        );
    }

    /// ⛔ **The positive control for the padding asymmetry.** Without it, a
    /// renderer that padded *every* limb would pass the single-limb case and
    /// the sign cases, and fail only on a multi-limb value — the shape least
    /// likely to appear in a smoke fixture.
    #[test]
    fn padding_the_top_limb_too_would_change_the_bytes() {
        let rendered = format_final_export(
            Some(RuntimeIntV1::Big {
                sign: Sign::NonNegative,
                limbs: vec![0xffff_ffff_ffff_ffff, 0x1],
            }),
            0,
        );
        assert_eq!(rendered, "0x1ffffffffffffffff\n");
        assert!(
            !rendered.starts_with("0x0"),
            "the most-significant limb was zero-padded, which the C stub never did"
        );
    }
}
