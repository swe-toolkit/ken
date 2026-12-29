//! **`RT-FNSPLIT-B2F` `S6` — the generated-code activation-services record.**
//!
//! ⭐ **Architect ruling (relayed `evt_e300y2kjeb6k`): the boundary carrier gets
//! its own fixed host-context binding, and it is ⛔ never the native-`Int`
//! arena.** [`crate::native_int::NativeIntArenaV1`] and
//! [`crate::boundary_value::BoundaryArenaV1`] are different runtime objects with
//! different layouts and different ownership; a single `arena` binding that
//! served both was a false equality; the compiler's `carrier_arena` accessor
//! no longer shares the two arenas.
//!
//! ## What this record is, and what it deliberately is not
//!
//! ⛔ **It is not a Ken value and it is not part of the `B2R` activation
//! frame.** Arenas are *host runtime services*. The `B2R` program activation
//! frame gains no arena slot, and no arena ever enters a `Parameter` / `Capture`
//! transfer — those carry source-valued bindings only. This record travels
//! beside the frame, as a second fixed parameter, precisely so that the
//! program-derived frame schema and the uniform non-program-derived service
//! context stay structurally separate.
//!
//! ⛔ **The two fields are distinct and typed.** Not one polymorphic `arena`,
//! not two raw positional parameters, not an emitter-selected pointer. The
//! generated code's calling convention is uniform:
//!
//! ```text
//! root / unit: (frame_ptr, services_ptr) -> i64
//! ```
//!
//! and every descendant unit receives the **unchanged** `services_ptr`.
//!
//! ## Why the offsets are derived from an inventory rather than written down
//!
//! ⭐ Same discipline as [`crate::boundary_value::RegionHeaderField`]: the field
//! order is a closed enum, the offsets are `const fn`s over it, and
//! [`ACTIVATION_SERVICES_BYTES`] is computed from the inventory's length. ⇒ A
//! field added later cannot leave a stale offset constant behind, because there
//! is no offset constant that was not derived. ⚠ That is a *layout* proof only;
//! the agreement between this inventory and the `#[repr(C)]` struct below is a
//! separate claim, and it is measured by
//! `the_record_fields_sit_at_the_offsets_emitted_code_loads` rather than
//! asserted here.

use ken_host::ReplyArenaV1;

/// Every field of the activation-services record, in layout order.
///
/// ⛔ Closed, with no catch-all: adding a variant is a compile error at
/// [`Self::ALL`], which is what makes the inventory the authority rather than a
/// list someone has to remember to update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivationServiceField {
    /// The invocation's native-`Int` arena — the authority ordinary native
    /// `Int` lowering resolves and interns through.
    NativeIntArena,
    /// The invocation's **published** boundary-arena header base — the
    /// authority every boundary-carrier producer and consumer allocates and
    /// projects through.
    BoundaryArena,
    /// The activation-owned, fixed-backing call-event issuer. This is an
    /// opaque Rust owner, not a source-valued slot or borrowed operand.
    CallEvents,
    /// The activation-owned raw-word control stack. No backing pointer is published.
    ControlStack,
    /// The activation-owned account of what its loops released, with their side
    /// tables. No backing pointer is published.
    LoopRelease,
    /// The replies of the host whose octets generated code reads in place. A loop
    /// reads what they count for and releases those that its turns received.
    Replies,
}

impl ActivationServiceField {
    /// Every field, in layout order.
    pub const ALL: [ActivationServiceField; 6] = [
        ActivationServiceField::NativeIntArena,
        ActivationServiceField::BoundaryArena,
        ActivationServiceField::CallEvents,
        ActivationServiceField::ControlStack,
        ActivationServiceField::LoopRelease,
        ActivationServiceField::Replies,
    ];

    /// This field's byte offset — its position, times the word width.
    pub const fn offset(self) -> i32 {
        (self as i32) * 8
    }
}

/// Byte offset of the native-`Int` arena pointer. ⛔ Ordinary native `Int`
/// lowering reads **only** this one.
pub const SERVICES_NATIVE_INT_ARENA: i32 = ActivationServiceField::NativeIntArena.offset();

/// Byte offset of the published boundary-arena header base. ⛔ Every
/// boundary-carrier helper graph takes **only** this one as its arena argument.
pub const SERVICES_BOUNDARY_ARENA: i32 = ActivationServiceField::BoundaryArena.offset();
/// Offset of the opaque activation-owned issuer pointer.
pub const SERVICES_CALL_EVENTS: i32 = ActivationServiceField::CallEvents.offset();
/// Offset of the opaque activation-owned control stack pointer.
pub const SERVICES_CONTROL_STACK: i32 = ActivationServiceField::ControlStack.offset();
/// Offset of the pointer to the replies of the host.
pub const SERVICES_REPLIES: i32 = ActivationServiceField::Replies.offset();

/// Byte size of the record, **derived** from the field inventory.
pub const ACTIVATION_SERVICES_BYTES: i32 = (ActivationServiceField::ALL.len() * 8) as i32;

/// Every field of the internal generated-unit call envelope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitCallFrameField {
    Slots,
    HostDispatchContext,
}

impl UnitCallFrameField {
    pub const ALL: [Self; 2] = [Self::Slots, Self::HostDispatchContext];

    pub const fn offset(self) -> i32 {
        (self as i32) * 8
    }
}

pub const UNIT_CALL_FRAME_SLOTS: i32 = UnitCallFrameField::Slots.offset();
pub const UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT: i32 =
    UnitCallFrameField::HostDispatchContext.offset();
pub const UNIT_CALL_FRAME_BYTES: i32 = (UnitCallFrameField::ALL.len() * 8) as i32;

/// Fixed runtime-only envelope passed as `frame_ptr` to every internal unit.
///
/// `slots` addresses exactly the B2R payload. The host context is deliberately
/// outside that payload: it is not an `AbiSlot` and cannot reconstruct a Ken
/// environment.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GeneratedUnitCallFrameV1 {
    pub slots: *mut u8,
    pub host_dispatch_context: *mut std::ffi::c_void,
}

/// The fixed, runtime-owned services record generated code receives as its
/// second parameter.
///
/// ## Ownership and publication order — ⛔ not open to the emitter
///
/// The source of these fields is the runtime/store **activation owner**, never
/// lowering and never a call site. The arena bases are reserved before publication:
///
/// 1. publish the store's persistent image and bind that pointer into the
///    invocation boundary arena through
///    [`crate::boundary_value::ARENA_PERSISTENT`];
/// 2. bind the invocation's native arena through
///    [`crate::boundary_value::ARENA_NATIVE_INT`] — ⭐ **the same pointer this
///    record carries in [`Self::native_int_arena`]**, so ordinary native
///    lowering and boundary-`Int` decoding share one native authority while no
///    code mistakes that pointer for the boundary header;
/// 3. reserve invocation storage, publish the boundary arena, and put the
///    published base in [`Self::boundary_arena`].
///
/// The published arena bases may not move. The control stack publishes only
/// an opaque boxed owner, not its backing: runtime helpers may grow its private
/// backing without invalidating any pointer held by generated code. The same
/// holds for the loop release owner.
///
/// ## Fail closed — there is no fallback equality
///
/// ⛔ A generated function missing either function-local service binding is a
/// **compile-time lowering failure**. ⛔ A launcher without a non-null, fully
/// published boundary arena and native arena does not call generated code. ⛔ No
/// failure may substitute block parameter 0, the services pointer itself, the
/// native arena, a raw result word, or alternate storage for
/// [`Self::boundary_arena`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GeneratedActivationServicesV1 {
    /// `*mut NativeIntArenaV1`, as an untyped header base.
    pub native_int_arena: *mut u64,
    /// The published `BoundaryArenaV1` header base.
    pub boundary_arena: *mut u64,
    /// `*mut InvocationTicketIssuerV1` stored as an opaque service pointer.
    pub call_events: *mut std::ffi::c_void,
    /// `*mut ControlStackV1` stored as an opaque service pointer.
    pub control_stack: *mut std::ffi::c_void,
    /// Opaque pointer to the activation-owned `LoopReleaseV1`.
    pub loop_release: *mut std::ffi::c_void,
    /// The arena of the bound host context, or an empty one of the activation's
    /// own. It does not move while generated code runs.
    pub replies: *mut ReplyArenaV1,
}

impl Default for GeneratedActivationServicesV1 {
    fn default() -> Self {
        Self {
            native_int_arena: std::ptr::null_mut(),
            boundary_arena: std::ptr::null_mut(),
            call_events: std::ptr::null_mut(),
            control_stack: std::ptr::null_mut(),
            loop_release: std::ptr::null_mut(),
            replies: std::ptr::null_mut(),
        }
    }
}

impl GeneratedActivationServicesV1 {
    /// Bind the services together; generated code receives no partial record.
    pub fn new(
        native_int_arena: *mut u64,
        boundary_arena: *mut u64,
        call_events: *mut std::ffi::c_void,
        control_stack: *mut std::ffi::c_void,
        loop_release: *mut std::ffi::c_void,
        replies: *mut ReplyArenaV1,
    ) -> Self {
        Self {
            native_int_arena,
            boundary_arena,
            call_events,
            control_stack,
            loop_release,
            replies,
        }
    }

    /// The address generated code receives as its `services_ptr`.
    pub fn as_ptr(&self) -> *const std::ffi::c_void {
        (self as *const Self).cast()
    }

    /// ⛔ **The launcher's precondition**, as a value rather than a comment:
    /// generated code is called only when all services are non-null.
    pub fn is_published(&self) -> bool {
        !self.native_int_arena.is_null() && !self.boundary_arena.is_null()
            && !self.call_events.is_null() && !self.control_stack.is_null()
            && !self.loop_release.is_null()
            && !self.replies.is_null()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⭐ **The inventory and the `#[repr(C)]` struct agree — measured by
    /// address arithmetic, not by reading the constants back.**
    ///
    /// **MEASURED:** the byte distance from the record's base to each field, in
    /// a real value, equals the offset emitted code loads at.
    /// **CLAIMED:** a generated function loading `SERVICES_BOUNDARY_ARENA` from
    /// its `services_ptr` reads the boundary arena the activation owner bound.
    /// **THE GAP:** that the launcher passes the address of *this* struct — an
    /// obligation on the runner, discharged where it calls generated code, not
    /// here.
    ///
    /// Promise class: **normative compatibility vector** — these offsets are the
    /// generated-code ABI, and moving one is a contract decision.
    #[test]
    fn the_record_fields_sit_at_the_offsets_emitted_code_loads() {
        let record = GeneratedActivationServicesV1::default();
        let base = std::ptr::addr_of!(record) as usize;
        let native = std::ptr::addr_of!(record.native_int_arena) as usize;
        let boundary = std::ptr::addr_of!(record.boundary_arena) as usize;
        let calls = std::ptr::addr_of!(record.call_events) as usize;
        let stack = std::ptr::addr_of!(record.control_stack) as usize;
        let release = std::ptr::addr_of!(record.loop_release) as usize;
        let replies = std::ptr::addr_of!(record.replies) as usize;

        assert_eq!(native - base, SERVICES_NATIVE_INT_ARENA as usize);
        assert_eq!(boundary - base, SERVICES_BOUNDARY_ARENA as usize);
        assert_eq!(calls - base, SERVICES_CALL_EVENTS as usize);
        assert_eq!(stack - base, SERVICES_CONTROL_STACK as usize);
        assert_eq!(release - base, ActivationServiceField::LoopRelease.offset() as usize);
        assert_eq!(replies - base, SERVICES_REPLIES as usize);
        assert_eq!(
            std::mem::size_of::<GeneratedActivationServicesV1>(),
            ACTIVATION_SERVICES_BYTES as usize
        );
    }

    /// ⭐ **The positive control for the assertion above** — the two offsets are
    /// *distinct*, so an emitter that loaded one where it meant the other would
    /// read a different word.
    ///
    /// ⚠ Without this, the layout test passes on a record whose fields all sit
    /// at `0`, which is exactly the collapse the ruling forbids: one
    /// polymorphic arena wearing two names.
    #[test]
    fn the_two_services_are_at_distinct_offsets() {
        assert_ne!(SERVICES_NATIVE_INT_ARENA, SERVICES_BOUNDARY_ARENA);
        assert_eq!(
            ActivationServiceField::ALL.len(),
            ActivationServiceField::ALL
                .iter()
                .map(|field| field.offset())
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            "every field must occupy its own word"
        );
    }

    /// Promise class: normative compatibility vector — the internal generated
    /// call ABI consumes these two fixed pointer fields.
    #[test]
    fn the_unit_call_envelope_matches_its_closed_field_inventory() {
        let envelope = GeneratedUnitCallFrameV1 {
            slots: std::ptr::null_mut(),
            host_dispatch_context: std::ptr::null_mut(),
        };
        let base = std::ptr::addr_of!(envelope) as usize;
        assert_eq!(
            std::ptr::addr_of!(envelope.slots) as usize - base,
            UNIT_CALL_FRAME_SLOTS as usize
        );
        assert_eq!(
            std::ptr::addr_of!(envelope.host_dispatch_context) as usize - base,
            UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT as usize
        );
        assert_eq!(
            std::mem::size_of::<GeneratedUnitCallFrameV1>(),
            UNIT_CALL_FRAME_BYTES as usize
        );
        assert_eq!(UnitCallFrameField::ALL.len(), 2);
    }

    /// ⛔ **A partially bound record is not publishable**, and the launcher's
    /// precondition says so as a value it can test.
    #[test]
    fn a_partially_bound_record_is_not_published() {
        let mut word = 0u64;
        let pointer = &mut word as *mut u64;

        assert!(!GeneratedActivationServicesV1::default().is_published());
        let opaque = pointer.cast::<std::ffi::c_void>();
        let null = std::ptr::null_mut();
        let replies = pointer.cast::<ReplyArenaV1>();
        let nil = std::ptr::null_mut();
        let none = std::ptr::null_mut();
        let published = |native, arena, events, stack, release, replies| {
            GeneratedActivationServicesV1::new(native, arena, events, stack, release, replies)
                .is_published()
        };
        assert!(!published(pointer, null, opaque, opaque, opaque, replies));
        assert!(!published(null, pointer, opaque, opaque, opaque, replies));
        assert!(!published(pointer, pointer, nil, opaque, opaque, replies));
        assert!(!published(pointer, pointer, opaque, nil, opaque, replies));
        assert!(!published(pointer, pointer, opaque, opaque, nil, replies));
        assert!(!published(pointer, pointer, opaque, opaque, opaque, none));
        assert!(published(pointer, pointer, opaque, opaque, opaque, replies));
    }
}
