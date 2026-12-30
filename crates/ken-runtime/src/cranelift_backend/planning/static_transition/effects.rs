//! The planner-owned Effects domain -- the host-effect seat authority.
//!
//! `RT-PLANNER-EFFECTS-SPLIT` `D1` -- this module owns the host-effect seat
//! population: one `PlannedEffectSeat` per capability/argument seat of every
//! admitted `Effect` occurrence, its contract lookup, and its closed-form
//! rebuild-equality plus uniqueness validation. `StaticTransitionPlan` stays
//! in the parent; the impl block here reads ancestor-private root state
//! under the standing child-module pattern (item 4's `units.rs` precedent).
//!
//! The emitter-owned half (`EffectSeatGroupId`, `EffectSeatLedger`,
//! `EffectSeatClosure`, `EffectSeatVisitMutation`,
//! `EffectSeatDispatchMutation`) is a DIFFERENT thing entirely and stays in
//! `lowering/mod.rs` for item 16 -- see the `D0` ledger's boundary proposal
//! in `docs/program/issues/RT-PLANNER-EFFECTS-SPLIT.md`.

use std::collections::BTreeSet;

use super::{
    occurrence_authority, planner_capacity_error, planner_error, ConstructorIdentity,
    CraneliftBackendError, PredeclaredFunctionId, StaticOriginId, StaticTransitionPlan,
    SynthesizedConstructorRole, SynthesizedFixedConstructorRole,
};
use super::aggregates::{collect_site_operand_ordinals, host_effect_recipe_tree};
use crate::RuntimeExpr;

/// **`RT-DECL-CLOSURE-PORT` `D7` — the phase one host-effect seat's value is
/// actually in.**
///
/// ⛔ Deliberately its own type rather than a reuse of the continuation-input
/// projection's former boundary-use vocabulary. That vocabulary was keyed on
/// ABI slots; this one is keyed on a semantic seat of a host operation. They
/// answer different questions about different populations, and one enum
/// spanning both is what lets an answer derived for one be read as authority
/// for the other.
///
/// ⭐ That separation is why this type survived a deletion that took the other
/// one. `RT-CONTSPEC-LEDGER` (Architect `evt_1v9m7t4m9dmj7`) retired the four
/// continuation-side boundary-use axes as an unowned schema fragment, having
/// established that nothing consumed them. The proposal that preceded it was to
/// populate them by projecting THIS record onto them — refused precisely
/// because the two populations are not one. Keep them apart.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum EffectSeatPhase {
    /// A compile-time `Lowered` template the emitter may read directly.
    SpecializedTemplate,
    /// A boundary-carrier word, observable only through emitted helpers.
    CarriedWord,
}

/// What the emitter DOES at one seat.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum EffectSeatOperation {
    /// Select one member of a closed constructor set (`Stream`, `CreatePolicy`,
    /// `ResourceOpenMode`) and write its wire tag.
    SelectClosedTag,
    /// Project a byte span to a `(pointer, length)` pair.
    ProjectBytesSpan,
    /// Observe an opaque resource handle as a scalar.
    ObserveResourceHandle,
    /// Observe the opaque invocation capability token as a scalar.
    ObserveCapabilityToken,
    /// Narrow an exact `Int` to a checked `u64`.
    NarrowExactInt,
    /// Observe a `Bool` as its wire value 0 or 1.
    ObserveBool,
}

/// **Which slot of one effect occurrence a seat is.**
///
/// ⛔ The conditional capability is NOT argument ordinal 0, and collapsing the
/// two is the exact confusion the post-capability offset exists to prevent.
/// `FsOpen`'s capability and `FsOpen`'s first semantic argument are both real
/// consumed seats with different needs; keyed on the structural position alone
/// they would be positions 0 and 1, and keyed on a bare ordinal they would
/// collide at 0. This carries the distinction in the key itself.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum EffectSeatSlot {
    /// The capability at structural position 0, when the occurrence has one.
    Capability,
    /// The semantic argument at this ordinal, AFTER the capability offset.
    Argument(u32),
}

/// **What a seat must be able to OBSERVE — derived FIRST, before any
/// representation is selected.**
///
/// ⭐⭐ **The direction is the whole point.** A `Need` read off a chosen
/// disposition reverses the equation: it makes whatever the representation
/// happens to offer into the definition of what the consumer wanted. Planning
/// derives this from the seat's own semantics — what the wire request requires
/// at that ordinal — and only then selects and validates an `Avail` that
/// satisfies it.
///
/// ⛔ Equality-bearing, together with the operation and the semantic ordinal. A
/// seat's identity is not its structural role: `BufferAllocate.capacity`,
/// `FsChangeMode.mode` and `FsReadAt.length` are all `EffectArgument`s holding
/// an `Int`, and they are three different seats.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum EffectSeatNeed {
    /// The member identity of a closed constructor set.
    ConstructorTag,
    /// A byte span's address and length.
    BytesPointerLength,
    /// An opaque resource handle's scalar word.
    ResourceScalar,
    /// The invocation capability token's scalar word.
    ///
    /// ⛔ Deliberately not [`Self::ResourceScalar`]. Both are opaque scalars and
    /// the emitter reads both through `emit_carrier_scalar`, but a capability
    /// token authorizes an operation while a resource handle names an object.
    /// One need spanning both would let a seat proved for one be read as proof
    /// for the other.
    CapabilityTokenScalar,
    /// An exact `Int`'s magnitude as a checked `u64`.
    ExactIntU64,
    /// A `Bool`'s scalar, 0 or 1.
    ///
    /// Deliberately not [`Self::ConstructorTag`]. A carried `Bool` is the
    /// `ImmediateBool` immediate, not a constructor node, so it carries no
    /// constructor identity for a closed-set dispatcher to read.
    BoolScalar,
}

/// **The phases in which a seat's [`EffectSeatNeed`] can actually be
/// satisfied.**
///
/// ⛔ Per-SEAT, never per-need, and that is not redundancy. `BufferFreeze`'s
/// buffer and span-origin seats observe a resource handle in either phase
/// because their route already emits the helper; `ResourceRelease`'s and
/// `FsReadAt`'s observe the same `ResourceScalar` and have no such route. Same
/// need, different availability — a per-need table would have to answer one of
/// them wrongly.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct EffectSeatAvail {
    pub(in crate::cranelift_backend) specialized: bool,
    pub(in crate::cranelift_backend) carried: bool,
}

impl EffectSeatAvail {
    const SPECIALIZED_ONLY: Self = Self {
        specialized: true,
        carried: false,
    };
    const EITHER_PHASE: Self = Self {
        specialized: true,
        carried: true,
    };

    /// Whether a seat consumed in `phase` can satisfy its need.
    ///
    /// ⛔ This IS the `Need ⊆ Avail` test. It is a membership question, and the
    /// seat it is asked about carries its own coordinates — so a seat that
    /// fails it is refused as that exact seat of that exact operation, never as
    /// a generic specialized-only surface.
    pub(in crate::cranelift_backend) fn admits(self, phase: EffectSeatPhase) -> bool {
        match phase {
            EffectSeatPhase::SpecializedTemplate => self.specialized,
            EffectSeatPhase::CarriedWord => self.carried,
        }
    }
}

/// **One FULL semantic seat of one admitted host effect.**
///
/// ⭐ "Full" is the correction this record exists to make. A seat is not a
/// structural position and not a nominal role: it is the position *plus* the
/// operation it belongs to *plus* its post-capability-offset semantic ordinal.
/// Two seats agreeing on the first and differing on either of the others are
/// two records, because the wire request wants different things of them.
/// One artifact-static branch of the finite constructor dispatcher used by a
/// carried `ConstructorTag` seat.
///
/// Identity words are planner-issued [`ConstructorIdentity`] values. The
/// runtime carries only its ordinary constructor tag and positional fields;
/// neither variant adds a family/body/code tag to the carrier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum EffectSeatConstructorPath {
    /// A nullary constructor maps directly to one host-wire tag.
    Root {
        identity: ConstructorIdentity,
        field_count: u32,
        wire_tag: i64,
    },
    /// A constructor whose wire operands are authorized field by field.
    RootFields {
        identity: ConstructorIdentity,
        field_count: u32,
        wire_tag: i64,
        fields: EffectSeatFieldContracts,
    },
    /// A constructor whose one positional field contains the discriminant that
    /// completes the host-wire tag. `ResourceWriteCreate(CreatePolicy)` is the
    /// current instance.
    PositionalChild {
        root_identity: ConstructorIdentity,
        root_field_count: u32,
        child_position: u32,
        child_identity: ConstructorIdentity,
        child_field_count: u32,
        wire_tag: i64,
    },
}

/// Fixed-capacity field contracts for one exact operation/slot/path.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct EffectSeatFieldContracts {
    operation: ken_host::HostOpV1,
    slot: EffectSeatSlot,
    fields: [Option<(u32, EffectSeatNeed)>; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PlannedEffectSeatField {
    seat: PlannedEffectSeat,
    root: ConstructorIdentity,
    position: u32,
    need: EffectSeatNeed,
}

impl PlannedEffectSeatField {
    pub(in crate::cranelift_backend) fn need(self) -> EffectSeatNeed { self.need }
}

impl EffectSeatConstructorPath {
    pub(in crate::cranelift_backend) fn field_authority(
        self,
        seat: PlannedEffectSeat,
        position: u32,
    ) -> Option<PlannedEffectSeatField> {
        let Self::RootFields { identity: root, field_count, fields, .. } = self else {
            return None;
        };
        if (fields.operation, fields.slot) != (seat.operation, seat.slot)
            || seat.need != EffectSeatNeed::ConstructorTag
            || usize::try_from(field_count).ok()? != fields.fields.into_iter().flatten().count()
            || position >= field_count
        {
            return None;
        }
        let (actual_position, need) = fields.fields.get(position as usize).copied().flatten()?;
        (actual_position == position).then_some(PlannedEffectSeatField { seat, root, position, need })
    }
}

/// The closed source-constructor roles a host seat may dispatch.
///
/// Kept planner-private so lowering cannot submit a spelling and mint a second
/// identity authority. Lowering receives only [`EffectSeatConstructorPath`]
/// values resolved from the semantic plane.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum EffectSeatConstructorRole {
    StreamStdin,
    StreamStdout,
    StreamStderr,
    CreateNew,
    CreateOrTruncate,
    CreateOrKeep,
    CreateNewPrivate,
    FileTimeUnchanged,
    FileTimeNow,
    FileTimeAt,
    ResourceRead,
    ResourceMetadata,
    ResourceWriteCreate,
    ResourceWriteExisting,
    MappingReadOnly,
    MappingWritable,
    SocketIPv4,
    SocketIPv6,
    SocketUnix,
    ListeningSocket,
    ConnectedSocket,
    ShutdownRead,
    ShutdownWrite,
    ShutdownBoth,
    StreamOptionNoDelay,
    StreamOptionKeepAlive,
    ResourceKind(ken_host::ResourceKindV1),
    InterestReadable,
    InterestWritable,
    InterestPeerClosed,
    InterestChildExited,
    ModeLevelTriggered,
    ModeEdgeTriggered,
    ModeOneShot,
}

impl EffectSeatConstructorRole {
    fn suffix(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::StreamStdin => "::Stream::Stdin",
            Self::StreamStdout => "::Stream::Stdout",
            Self::StreamStderr => "::Stream::Stderr",
            Self::CreateNew => "::CreatePolicy::CreateNew",
            Self::CreateOrTruncate => "::CreatePolicy::CreateOrTruncate",
            Self::CreateOrKeep => "::CreatePolicy::CreateOrKeep",
            Self::CreateNewPrivate => "::CreatePolicy::CreateNewPrivate",
            Self::FileTimeUnchanged => "::FileTime::Unchanged",
            Self::FileTimeNow => "::FileTime::Now",
            Self::FileTimeAt => "::FileTime::At",
            Self::ResourceRead => "::ResourceOpenMode::ResourceRead",
            Self::ResourceMetadata => "::ResourceOpenMode::ResourceMetadata",
            Self::ResourceWriteCreate => "::ResourceOpenMode::ResourceWriteCreate",
            Self::ResourceWriteExisting => "::ResourceOpenMode::ResourceWriteExisting",
            Self::MappingReadOnly => "::MappingProt::ReadOnly",
            Self::MappingWritable => "::MappingProt::ReadWrite",
            Self::SocketIPv4 => "::SocketAddress::PrivateSocketIPv4",
            Self::SocketIPv6 => "::SocketAddress::PrivateSocketIPv6",
            Self::SocketUnix => "::SocketAddress::PrivateSocketUnix",
            Self::ListeningSocket => "::SocketTarget::ListeningSocket",
            Self::ConnectedSocket => "::SocketTarget::ConnectedSocket",
            Self::ShutdownRead => "::SocketShutdown::ShutdownRead",
            Self::ShutdownWrite => "::SocketShutdown::ShutdownWrite",
            Self::ShutdownBoth => "::SocketShutdown::ShutdownBoth",
            Self::StreamOptionNoDelay => "::StreamOption::NoDelay",
            Self::StreamOptionKeepAlive => "::StreamOption::KeepAlive",
            Self::ResourceKind(kind) => return format!("::ResourceKind::{kind:?}").into(),
            Self::InterestReadable => "::ReadinessInterest::ReadableInterest",
            Self::InterestWritable => "::ReadinessInterest::WritableInterest",
            Self::InterestPeerClosed => "::ReadinessInterest::PeerClosedInterest",
            Self::InterestChildExited => "::ReadinessInterest::ChildExitedInterest",
            Self::ModeLevelTriggered => "::ReadinessMode::LevelTriggered",
            Self::ModeEdgeTriggered => "::ReadinessMode::EdgeTriggered",
            Self::ModeOneShot => "::ReadinessMode::OneShot",
        }.into()
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct FieldPathContract {
    role: EffectSeatConstructorRole,
    wire_tag: i64,
    fields: EffectSeatFieldContracts,
}

type FieldPathContracts = [Option<FieldPathContract>; 3];

/// The sole field contract table. Derive both the planned seat inventory and
/// the constructor dispatcher from the exact operation/slot and role.
fn field_path_contracts(operation: ken_host::HostOpV1, slot: EffectSeatSlot) -> FieldPathContracts {
    use ken_host::HostOpV1 as Op;
    use EffectSeatConstructorRole as Role;
    use EffectSeatNeed::{BytesPointerLength, ExactIntU64, ResourceScalar};
    let path = |role, wire_tag, first, second: Option<EffectSeatNeed>| Some(FieldPathContract {
        role,
        wire_tag,
        fields: EffectSeatFieldContracts {
            operation,
            slot,
            fields: [Some((0, first)), second.map(|need| (1, need))],
        },
    });
    match (operation, slot) {
        (Op::NetListen | Op::NetConnect | Op::NetListenReusable | Op::NetDatagramBind, EffectSeatSlot::Argument(0))
        | (Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, EffectSeatSlot::Argument(5)) => [
            path(Role::SocketIPv4, 0, BytesPointerLength, Some(ExactIntU64)),
            path(Role::SocketIPv6, 1, BytesPointerLength, Some(ExactIntU64)),
            path(Role::SocketUnix, 2, BytesPointerLength, None),
        ],
        (Op::NetLocalAddress, EffectSeatSlot::Argument(0)) => [
            // NetLocalAddress writes only the resource, never this tag.
            path(Role::ListeningSocket, 0, ResourceScalar, None),
            path(Role::ConnectedSocket, 1, ResourceScalar, None),
            None,
        ],
        _ => [None; 3],
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct PlannedEffectSeat {
    pub(in crate::cranelift_backend) effect_origin: StaticOriginId,
    /// The exact child occurrence that produces this seat's value.
    pub(in crate::cranelift_backend) child_origin: StaticOriginId,
    /// The child's STRUCTURAL position, capability included.
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) operation: ken_host::HostOpV1,
    /// The slot: the capability, or a semantic argument ordinal AFTER the
    /// conditional capability offset.
    ///
    /// ⛔ Not the structural position. An operation carrying a capability shifts
    /// every argument by one, so a seat keyed on the structural position alone
    /// names a different semantic argument depending on a fact about the
    /// operation's capability that the position does not carry.
    pub(in crate::cranelift_backend) slot: EffectSeatSlot,
    /// The owner of the occurrence that PRODUCES this seat's value.
    pub(in crate::cranelift_backend) producer_owner: PredeclaredFunctionId,
    /// The owner of the body that DISPATCHES the effect.
    ///
    /// ⚠ **No phase accompanies either owner, and that is a measured
    /// correction rather than an omission.** A derived `consumer_phase` was
    /// built first, from the child's planned join-result representation widened
    /// to `CarriedWord` across an owner boundary, and checked against the phase
    /// the emitter actually held. It was WRONG on real programs: `BufferFreeze`
    /// argument 0 and `FsReadFile`'s capability both arrive carried while their
    /// child occurrence has no `CarrierWord` join result and no owner crossing,
    /// because the value reaches the body through a declared ABI slot — a fact
    /// about the enclosing unit's parameters, not about the child. Rather than
    /// keep a prediction that is false, the phase is OBSERVED at the claim and
    /// `Need ⊆ Avail` is asked there, of the operand actually in hand. The
    /// membership question is unchanged; only the thing it is asked about is
    /// now a measurement instead of a guess.
    pub(in crate::cranelift_backend) consumer_owner: PredeclaredFunctionId,
    pub(in crate::cranelift_backend) semantic_operation: EffectSeatOperation,
    pub(in crate::cranelift_backend) need: EffectSeatNeed,
    field_paths: FieldPathContracts,
    pub(in crate::cranelift_backend) avail: EffectSeatAvail,
}

/// **Test-only seat construction for the `RT-CARRIER-BYTESPAN-OBSERVE`
/// `D4` observer control.**
///
/// ⛔ Gated on its own, and the gate is not decoration: an earlier draft of
/// this insertion sat between the mutation enum's `#[cfg(test)]` and its
/// `#[derive]`, capturing the attribute and shipping that enum into
/// production builds. The `--lib` test profile cannot observe that, which
/// is why the repair is validated by a production build.
impl PlannedEffectSeat {
    pub(in crate::cranelift_backend) fn field_contracts_match(self) -> bool {
        self.field_paths == field_path_contracts(self.operation, self.slot)
    }

    /// Whether this seat's planned field paths are the `SocketAddress`
    /// constructors. `field_path_contracts` is the only authority for which
    /// seats carry an address; lowering asks this instead of naming operations.
    pub(in crate::cranelift_backend) fn carries_socket_address(self) -> bool {
        self.field_paths.iter().flatten().any(|path| {
            matches!(
                path.role,
                EffectSeatConstructorRole::SocketIPv4
                    | EffectSeatConstructorRole::SocketIPv6
                    | EffectSeatConstructorRole::SocketUnix
            )
        })
    }

    /// A seat record for a control, with a caller-chosen `need`.
    ///
    /// ⚠ Test-only scaffolding for `RT-CARRIER-BYTESPAN-OBSERVE` `D4`, whose
    /// observer consumes this record. The id newtypes are `pub(super)` here, so
    /// a control in the lowering cannot build one itself.
    ///
    /// ⛔ `avail` is `SPECIALIZED_ONLY` and stays that way: `D4` activates
    /// nothing, and a fixture handing itself `EITHER_PHASE` would be asserting
    /// `D5`'s outcome.
    #[cfg(test)]
    pub(in crate::cranelift_backend) fn for_observer_control(
        need: EffectSeatNeed,
    ) -> Self {
        PlannedEffectSeat {
            effect_origin: StaticOriginId(0),
            child_origin: StaticOriginId(1),
            position: 0,
            operation: ken_host::HostOpV1::FsReadFile,
            slot: EffectSeatSlot::Argument(0),
            producer_owner: PredeclaredFunctionId(0),
            consumer_owner: PredeclaredFunctionId(0),
            semantic_operation: EffectSeatOperation::ProjectBytesSpan,
            need,
            field_paths: [None; 3],
            avail: EffectSeatAvail::SPECIALIZED_ONLY,
        }
    }
}

/// **Erase one axis of the seat key, or collapse every seat onto one
/// contract.**
///
/// ⛔ Applied ONLY inside [`build_host_effect_seat_plan`], never in the
/// re-derivation the close performs. That asymmetry is the whole mechanism: the
/// rebuild-equality validation mutates on both sides and so cannot see any of
/// these, which is correct — it checks the derivation is a function, not that
/// the function is right. What sees them is the independent recomputation of
/// the contract from the operation and the slot at the ledger close.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum EffectSeatPlanMutation {
    Exact,
    /// The operation stops being part of the key: every seat records the first
    /// admitted operation.
    EraseOperation,
    /// The ordinal stops being part of the key: every argument seat becomes
    /// argument 0.
    EraseOrdinal,
    /// The need stops being part of the authority: every seat records one need.
    EraseNeed,
    /// Every seat takes one contract, which is the "all argument seats are the
    /// same kind of thing" collapse the full-seat key exists to refuse.
    CollapseContract,
}

#[cfg(test)]
thread_local! {
    static EFFECT_SEAT_PLAN_MUTATION: std::cell::Cell<EffectSeatPlanMutation> =
        const { std::cell::Cell::new(EffectSeatPlanMutation::Exact) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn set_effect_seat_plan_mutation(
    mutation: EffectSeatPlanMutation,
) {
    EFFECT_SEAT_PLAN_MUTATION.with(|cell| cell.set(mutation));
}

/// The typed refusal for a represented host operation that has no native
/// emitter. Both the planner's returned-Vis seat check and object emission
/// refuse with this one value.
pub(in crate::cranelift_backend) fn represented_unavailable_lane(
    family: &str,
    operation: ken_host::HostOpV1,
) -> CraneliftBackendError {
    crate::cranelift_backend::surface::unsupported(
        crate::cranelift_backend::surface::LoweringCause::Fragment,
        "Effect",
        format!("effect {family}.{} is a represented unavailable lane", operation as u16),
    )
}

/// **The host operations this backend represents as consumers.**
///
/// ⛔ It lives in PLANNING because the seat population is derived here and the
/// emitter's admission check reads the same list. A second copy on the lowering
/// side would be a second authority: the two could disagree about whether an
/// operation is admitted, and the disagreement would show up as a seat with no
/// planned record rather than as a contradiction anyone stated.
pub(in crate::cranelift_backend) const CRANELIFT_HOST_EFFECT_CONSUMERS_V1:
    [ken_host::HostOpV1; 92] = [
    ken_host::HostOpV1::ProcessPlanOpen,
    ken_host::HostOpV1::ProcessPlanPush,
    ken_host::HostOpV1::ProcessSpawn,
    ken_host::HostOpV1::ProcessTakePipe,
    ken_host::HostOpV1::ProcessWait,
    ken_host::HostOpV1::ProcessSignal,
    ken_host::HostOpV1::ProcessChangeNiceness,
    ken_host::HostOpV1::ResourceStreamRead,
    ken_host::HostOpV1::ResourceStreamWrite,
    ken_host::HostOpV1::NetListen,
    ken_host::HostOpV1::NetAccept,
    ken_host::HostOpV1::NetConnect,
    ken_host::HostOpV1::NetReceive,
    ken_host::HostOpV1::NetSend,
    ken_host::HostOpV1::NetShutdown,
    ken_host::HostOpV1::NetLocalAddress,
    ken_host::HostOpV1::NetDatagramBind,
    ken_host::HostOpV1::NetDatagramSendTo,
    ken_host::HostOpV1::NetDatagramReceiveFrom,
    ken_host::HostOpV1::NetDatagramLocalAddress,
    ken_host::HostOpV1::NetListenReusable,
    ken_host::HostOpV1::NetStreamOptionSet,
    ken_host::HostOpV1::NetStreamOptionGet,
    ken_host::HostOpV1::NetAcceptNonblocking,
    ken_host::HostOpV1::NetReceiveNonblocking,
    ken_host::HostOpV1::NetSendNonblocking,
    ken_host::HostOpV1::NetDatagramSendToNonblocking,
    ken_host::HostOpV1::NetDatagramReceiveFromNonblocking,
    ken_host::HostOpV1::ResolveName,
    ken_host::HostOpV1::ReadinessOpen,
    ken_host::HostOpV1::ReadinessRegister,
    ken_host::HostOpV1::ReadinessDeregister,
    ken_host::HostOpV1::ReadinessWait,
    ken_host::HostOpV1::ReadinessRearm,
    ken_host::HostOpV1::SignalClaimOpen,
    ken_host::HostOpV1::SignalClaimTake,
    ken_host::HostOpV1::ConsoleRead,
    ken_host::HostOpV1::ConsoleWrite,
    ken_host::HostOpV1::ConsoleFlush,
    ken_host::HostOpV1::ConsoleIsTerminal,
    ken_host::HostOpV1::ClockWallNow,
    ken_host::HostOpV1::ClockMonotonicNow,
    ken_host::HostOpV1::ClockSleepUntil,
    ken_host::HostOpV1::EntropyRandomBytes,
    ken_host::HostOpV1::FsReadFile,
    ken_host::HostOpV1::FsWriteFile,
    ken_host::HostOpV1::FsAppendFile,
    ken_host::HostOpV1::FsMetadata,
    ken_host::HostOpV1::FsOpenDirectory,
    ken_host::HostOpV1::FsReadLink,
    ken_host::HostOpV1::FsCreateDirectory,
    ken_host::HostOpV1::FsRemoveFile,
    ken_host::HostOpV1::FsRemoveDirectory,
    ken_host::HostOpV1::FsRename,
    ken_host::HostOpV1::FsCreateSymbolicLink,
    ken_host::HostOpV1::FsCreateHardLink,
    ken_host::HostOpV1::FsSetTimes,
    ken_host::HostOpV1::FsChangeOwner,
    ken_host::HostOpV1::FsEnterDirectory,
    ken_host::HostOpV1::FsChangeMode,
    ken_host::HostOpV1::FsOpen,
    ken_host::HostOpV1::FsOpenStandardStream,
    ken_host::HostOpV1::FsHandleMetadata,
    ken_host::HostOpV1::FsReadAt,
    ken_host::HostOpV1::FsReadDirectoryBatch,
    ken_host::HostOpV1::FsSetLength,
    ken_host::HostOpV1::FsSync,
    ken_host::HostOpV1::FsWriteAt,
    ken_host::HostOpV1::FsReadNext,
    ken_host::HostOpV1::FsWriteNext,
    ken_host::HostOpV1::ResourceRelease,
    ken_host::HostOpV1::BufferAllocate,
    ken_host::HostOpV1::BufferFreeze,
    ken_host::HostOpV1::MappingAllocate,
    ken_host::HostOpV1::MappingReadView,
    ken_host::HostOpV1::MappingWriteView,
    ken_host::HostOpV1::MappingAcquireFile,
    ken_host::HostOpV1::BufferThaw,
    ken_host::HostOpV1::EventCounterOpen,
    ken_host::HostOpV1::EventCounterAdd,
    ken_host::HostOpV1::EventCounterTake,
    ken_host::HostOpV1::MonotonicTimerOpen,
    ken_host::HostOpV1::MonotonicTimerArm,
    ken_host::HostOpV1::MonotonicTimerDisarm,
    ken_host::HostOpV1::MonotonicTimerTake,
    ken_host::HostOpV1::SystemNames,
    ken_host::HostOpV1::SystemProcessors,
    ken_host::HostOpV1::SystemIdentity,
    ken_host::HostOpV1::SystemUser,
    ken_host::HostOpV1::SystemGroup,
    ken_host::HostOpV1::SystemUserGroups,
    ken_host::HostOpV1::SystemNiceness,
];

/// The seat contract of one admitted operation at one semantic ordinal.
///
/// **Total over the operations in `CRANELIFT_HOST_EFFECT_CONSUMERS_V1`, with
/// no `_` arm**, so a new admitted operation is a compile error here rather
/// than an operation whose seats silently have no contract. `None` means the
/// operation has no seat at that ordinal, which is an arity disagreement and
/// is refused by the caller — never a seat that is exempt.
///
/// Every exact-`Int` seat admits either phase (`carried_exact_int`), and its
/// emitter arm reads both with the same range rule. A seat of another kind is
/// widened only on a measured, quoted refusal.
fn host_effect_seat_contract(
    operation: ken_host::HostOpV1,
    slot: EffectSeatSlot,
) -> Option<(EffectSeatOperation, EffectSeatNeed, EffectSeatAvail)> {
    use ken_host::HostOpV1 as Op;
    use EffectSeatAvail as Avail;
    use EffectSeatNeed as Need;
    use EffectSeatOperation as Semantic;
    // The capability-bearing set agrees with HostOpV1::takes_capability_operand,
    // as checked by the consumer inventory test. A `None` here means that the
    // operation does not admit a capability seat.
    let ordinal = match slot {
        EffectSeatSlot::Capability => {
            return match operation {
                Op::FsReadFile
                | Op::FsWriteFile
                | Op::FsAppendFile
                | Op::FsMetadata
                | Op::FsOpenDirectory
                | Op::FsReadLink
                | Op::FsCreateDirectory
                | Op::FsRemoveFile
                | Op::FsRemoveDirectory
                | Op::FsRename
                | Op::FsCreateSymbolicLink
                | Op::FsCreateHardLink
                | Op::FsSetTimes
                | Op::FsChangeOwner
                | Op::FsEnterDirectory
                | Op::FsChangeMode
                | Op::FsOpen
                | Op::ProcessPlanOpen
                | Op::ProcessChangeNiceness
                | Op::NetListen
                | Op::NetConnect
                | Op::NetListenReusable
                | Op::NetDatagramBind | Op::ResolveName => Some((
                    Semantic::ObserveCapabilityToken,
                    Need::CapabilityTokenScalar,
                    // Both phases: the emitter reads a specialized
                    // `CapabilityToken` template directly and a carried word
                    // through `emit_carrier_scalar`.
                    Avail::EITHER_PHASE,
                )),
                Op::ConsoleWrite
                | Op::ConsoleFlush
                | Op::ConsoleIsTerminal
                | Op::FsOpenStandardStream
                | Op::FsReadDirectoryBatch
                | Op::FsHandleMetadata
                | Op::FsReadAt
                | Op::FsWriteAt
                | Op::FsReadNext
                | Op::FsWriteNext
                | Op::FsSetLength
                | Op::FsSync
                | Op::ResourceRelease
                | Op::BufferAllocate
                | Op::BufferFreeze
                | Op::MappingAllocate
                | Op::MappingReadView
                | Op::MappingWriteView
                | Op::MappingAcquireFile
                | Op::ResourceStreamRead
                | Op::ResourceStreamWrite
                | Op::ProcessPlanPush
                | Op::ProcessSpawn
                | Op::ProcessTakePipe
                | Op::ProcessWait
                | Op::ProcessSignal
                | Op::ConsoleRead
                | Op::ClockWallNow
                | Op::ClockMonotonicNow
                | Op::ClockSleepUntil
                | Op::EntropyRandomBytes
                | Op::NetAccept
                | Op::NetReceive | Op::NetSend | Op::NetShutdown
                | Op::NetLocalAddress
                | Op::NetStreamOptionSet
                | Op::NetStreamOptionGet
                | Op::NetDatagramLocalAddress
                | Op::NetDatagramReceiveFrom
                | Op::NetDatagramSendTo => None,
                Op::ReadinessOpen | Op::ReadinessRegister
                | Op::ReadinessDeregister | Op::ReadinessWait | Op::ReadinessRearm
                | Op::EventCounterOpen | Op::EventCounterAdd | Op::EventCounterTake
                | Op::MonotonicTimerOpen | Op::MonotonicTimerArm | Op::MonotonicTimerDisarm | Op::MonotonicTimerTake
        | Op::SignalClaimOpen | Op::SignalClaimTake | Op::BufferThaw
                | Op::NetAcceptNonblocking | Op::NetReceiveNonblocking | Op::NetSendNonblocking | Op::NetDatagramSendToNonblocking | Op::NetDatagramReceiveFromNonblocking
                | Op::SystemNames | Op::SystemProcessors | Op::SystemIdentity
                | Op::SystemUser | Op::SystemGroup | Op::SystemUserGroups
                | Op::SystemNiceness => None,
            };
        }
        EffectSeatSlot::Argument(ordinal) => ordinal,
    };
    let tag = (
        Semantic::SelectClosedTag,
        Need::ConstructorTag,
        Avail::SPECIALIZED_ONLY,
    );
    let bytes = (
        Semantic::ProjectBytesSpan,
        Need::BytesPointerLength,
        Avail::SPECIALIZED_ONLY,
    );
    // `RT-CARRIER-BYTESPAN-OBSERVE` `D5` — the byte-span seats whose carried
    // route is PROVED, per seat and each against its own measured witness.
    //
    // The tuple is shared by construction, so it is deliberately NOT the
    // discriminator: `bytes` and `carried_bytes` differ only in `Avail`, and a
    // seat moves between them only when a row was observed refusing at that
    // exact `(operation, ordinal)` and observed lowering afterwards. `AC-4`'s
    // disposition table in the node records the evidence per seat, including
    // the proof for each seat left on `bytes`.
    let carried_bytes = (
        Semantic::ProjectBytesSpan,
        Need::BytesPointerLength,
        Avail::EITHER_PHASE,
    );
    let resource = (
        Semantic::ObserveResourceHandle,
        Need::ResourceScalar,
        Avail::SPECIALIZED_ONLY,
    );
    let phase_bearing_resource = (
        Semantic::ObserveResourceHandle,
        Need::ResourceScalar,
        Avail::EITHER_PHASE,
    );
    let carried_exact_int = (
        Semantic::NarrowExactInt,
        Need::ExactIntU64,
        Avail::EITHER_PHASE,
    );
    let carried_bool = (Semantic::ObserveBool, Need::BoolScalar, Avail::EITHER_PHASE);
    match (operation, ordinal) {
        (Op::ReadinessRegister | Op::ReadinessDeregister | Op::ReadinessWait
            | Op::ReadinessRearm | Op::SignalClaimTake | Op::EventCounterAdd | Op::EventCounterTake
            | Op::MonotonicTimerArm | Op::MonotonicTimerDisarm | Op::MonotonicTimerTake, 0)
        | (Op::ReadinessRegister, 2) => Some(phase_bearing_resource),
        (Op::ReadinessRegister, 1 | 3 | 4) => Some(tag),
        // ARCH-D0: the deadline is read field by field in either phase.
        // An `Option Int` too, as a period, an owner or a group.
        (Op::ReadinessWait | Op::MonotonicTimerArm, 1) | (Op::MonotonicTimerArm, 2)
        | (Op::FsChangeOwner, 1 | 2)
        | (Op::ClockSleepUntil, 0) =>
            Some((tag.0, tag.1, Avail::EITHER_PHASE)),
        // Open folds the checked list in either phase.
        (Op::SignalClaimOpen, 0) => Some((tag.0, tag.1, Avail::EITHER_PHASE)),
        (Op::ReadinessRegister, 5) | (Op::ReadinessDeregister | Op::ReadinessRearm | Op::EventCounterAdd, 1) => Some(carried_exact_int),
        // A name from a program argument arrives carried. Unlike the file paths
        // below, it has no second use: a lookup fails with a `ResourceError`,
        // which holds no name.
        (Op::ResolveName, 0) => Some(carried_bytes),
        // Spec 38 §1.17: whether the name is asked for, the number and the name.
        // The error of these look-ups holds none of them.
        (Op::SystemUser | Op::SystemGroup, 0) => Some(carried_bool),
        (Op::SystemUser | Op::SystemGroup, 1) => Some(carried_exact_int),
        (Op::SystemUser | Op::SystemGroup, 2) | (Op::SystemUserGroups, 0) => Some(carried_bytes),
        (Op::ResolveName, 1) => Some(carried_exact_int),
        (Op::NetListen | Op::NetConnect | Op::NetLocalAddress | Op::NetListenReusable, 0)
        | (Op::NetDatagramBind, 0)
        | (Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, 5)
        | (Op::NetShutdown, 1) => Some(tag),
        (Op::NetAccept | Op::NetAcceptNonblocking | Op::NetShutdown | Op::NetDatagramLocalAddress, 0) => Some(phase_bearing_resource),
        // PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc A: the stream is NetShutdown's
        // resource seat, the StreamOption a closed tag, and `enabled` a Bool
        // seat, readable in either phase.
        (Op::NetStreamOptionSet | Op::NetStreamOptionGet, 0) => Some(phase_bearing_resource),
        (Op::NetStreamOptionSet | Op::NetStreamOptionGet, 1) => Some(tag),
        (Op::NetStreamOptionSet, 2) => Some(carried_bool),
        (Op::ConsoleRead, 0)
        | (Op::ConsoleWrite, 0)
        | (Op::ConsoleFlush, 0)
        | (Op::ConsoleIsTerminal, 0)
        | (Op::FsOpenStandardStream, 0) => Some(tag),
        (Op::ConsoleRead, 1) => Some(carried_exact_int),
        // RT-EXACTINT-CARRIED-ENTROPY-COUNT: a bracket body after an FS
        // response reaches the count carried. narrow_positioned_int_seat
        // already reads it in either phase.
        (Op::EntropyRandomBytes, 0) => Some(carried_exact_int),
        // PROVED carried, per seat: the real-artifact measurements observed a
        // carried word reaching each and the existing span observer consuming
        // it. These are direct operation consumers, not site-bound uses.
        (Op::ConsoleWrite, 1)
        | (Op::FsWriteFile, 2)
        | (Op::FsAppendFile, 1)
        | (Op::FsRename, 1)
        | (Op::FsCreateSymbolicLink, 0)
        | (Op::FsCreateHardLink, 1)
        // ABI-S6 D5a-surface D1: `read -> write` measured this payload at the
        // carried refusal and the existing guarded observer consumes it. This
        // is the one newly evidenced byte-span row; no other Mapping seat is
        // widened speculatively.
        | (Op::MappingWriteView, 2) => Some(carried_bytes),
        // LEFT SPECIALIZED_ONLY for the direct operation consumer, and NOT
        // because the observer fails them — the observer succeeds at all seven.
        // Each operation's synthesized `FileError` separately declares
        // `SiteOperand(0)`. `RT-SITEOP-CARRIED-WITNESS` projects that exact
        // second use through the emitted byte-span helper without widening the
        // seat-wide `Avail` relation.
        (Op::FsReadFile, 0)
        | (Op::FsWriteFile, 0)
        | (Op::FsAppendFile, 0)
        | (Op::FsMetadata, 0)
        | (Op::FsReadLink, 0)
        | (Op::FsOpenDirectory, 0)
        | (Op::FsCreateDirectory, 0)
        | (Op::FsRemoveFile, 0)
        | (Op::FsRename, 0)
        | (Op::FsCreateSymbolicLink, 1)
        | (Op::FsCreateHardLink, 0)
        | (Op::FsSetTimes, 0)
        | (Op::FsChangeOwner, 0)
        | (Op::FsEnterDirectory, 0)
        | (Op::FsChangeMode, 0)
        | (Op::FsOpen, 0) => Some(bytes),
        // The `recursive` flag. A carried `Bool` has no constructor identity.
        (Op::FsRemoveDirectory, 0) => Some(carried_bool),
        // The `entry` flag, a `Bool` as well.
        (Op::FsEnterDirectory, 1)
        | (Op::FsChangeMode, 2)
        | (Op::FsSetTimes | Op::FsChangeOwner, 3) => Some(carried_bool),
        // The `private` flag, likewise.
        (Op::FsCreateDirectory, 1) => Some(carried_bool),
        (Op::FsRemoveDirectory, 1) => Some(bytes),
        (Op::FsWriteFile, 1) | (Op::FsOpen, 1) | (Op::FsSetTimes, 1 | 2) => Some(tag),
        // RT-EXACTINT-CARRIED-ENTROPY-COUNT: a bracket body reaches the mode
        // carried. The positioned reader preserves the existing range check.
        (Op::FsChangeMode, 1) => Some(carried_exact_int),
        (Op::FsReadDirectoryBatch, 0)
        | (Op::FsHandleMetadata, 0)
        | (Op::FsSetLength, 0)
        | (Op::FsSync, 0)
        | (Op::ResourceRelease, 0)
        | (Op::MappingAcquireFile, 0) => Some(resource),
        // The file-backed differential reaches this exact ordinal carried:
        // "seat Argument(1) of MappingAcquireFile needs ExactIntU64, which it
        // cannot observe in CarriedWord". The existing fail-closed carried
        // Int decoder and bounds lane handle the widened seat.
        (Op::MappingAcquireFile, 1) | (Op::FsSetLength, 1) => Some(carried_exact_int),
        (Op::MappingAcquireFile, 2) => Some(tag),
        // PROVED carried, per seat (PX10 B2): narrowing only Open Argument(0)
        // to SPECIALIZED_ONLY makes F argv/null/live and R-NODES refuse
        // precisely this BytesPointerLength seat in CarriedWord.
        (Op::ProcessPlanOpen, 0) => Some(carried_bytes),
        // Spec 38 §1.11.5: whether the change lowers the niceness, and its size. Both are
        // computed from an `Int` of the program.
        (Op::ProcessChangeNiceness, 0) => Some(carried_bool),
        (Op::ProcessChangeNiceness, 1) => Some(carried_exact_int),
        (Op::ProcessPlanPush, 0)
        | (Op::ProcessSpawn, 0)
        | (Op::ProcessTakePipe, 0)
        | (Op::ProcessWait, 0)
        | (Op::ProcessSignal, 0)
        | (Op::FsReadNext | Op::ResourceStreamRead | Op::NetReceive | Op::NetReceiveNonblocking
            | Op::NetDatagramReceiveFrom | Op::NetDatagramReceiveFromNonblocking, 0)
        | (Op::FsReadNext | Op::ResourceStreamRead | Op::NetReceive | Op::NetReceiveNonblocking
            | Op::NetDatagramReceiveFrom | Op::NetDatagramReceiveFromNonblocking, 1)
        | (Op::FsWriteNext | Op::ResourceStreamWrite | Op::NetSend | Op::NetSendNonblocking
            | Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, 0)
        | (Op::FsWriteNext | Op::ResourceStreamWrite | Op::NetSend | Op::NetSendNonblocking
            | Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, 1)
        | (Op::FsWriteNext | Op::ResourceStreamWrite | Op::NetSend | Op::NetSendNonblocking
            | Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, 4) => Some(phase_bearing_resource),
        (Op::ProcessPlanPush, 1)
        | (Op::ProcessPlanPush, 4)
        | (Op::ProcessTakePipe, 1)
        | (Op::ProcessSignal, 1)
        | (Op::FsReadNext | Op::ResourceStreamRead | Op::NetReceive | Op::NetReceiveNonblocking
            | Op::NetDatagramReceiveFrom | Op::NetDatagramReceiveFromNonblocking, 2)
        | (Op::FsReadNext | Op::ResourceStreamRead | Op::NetReceive | Op::NetReceiveNonblocking
            | Op::NetDatagramReceiveFrom | Op::NetDatagramReceiveFromNonblocking, 3)
        | (Op::FsWriteNext | Op::ResourceStreamWrite | Op::NetSend | Op::NetSendNonblocking
            | Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, 2)
        | (Op::FsWriteNext | Op::ResourceStreamWrite | Op::NetSend | Op::NetSendNonblocking
            | Op::NetDatagramSendTo | Op::NetDatagramSendToNonblocking, 3) => Some(carried_exact_int),
        // PROVED carried, per seat (PX10 B2): narrowing Push Argument(2)
        // or Argument(3) independently makes the native smoke, operation-pair,
        // and F argv/null/live rows refuse precisely that BytesPointerLength
        // seat in CarriedWord. Both slices have their own narrowing witness.
        (Op::ProcessPlanPush, 2) | (Op::ProcessPlanPush, 3) => Some(carried_bytes),
        (Op::BufferAllocate, 0) | (Op::MappingAllocate, 0) => Some(carried_exact_int),
        (Op::MappingAllocate, 1) => Some(tag),
        (Op::BufferFreeze, 0)
        | (Op::BufferFreeze, 3)
        | (Op::MappingReadView, 0)
        | (Op::MappingReadView, 3)
        | (Op::MappingWriteView, 0)
        | (Op::MappingWriteView, 3) => Some(phase_bearing_resource),
        (Op::BufferThaw, 0) => Some(resource),
        (Op::BufferThaw, 1) => Some(carried_exact_int),
        (Op::BufferThaw, 2) => Some(carried_bytes),
        // RT-COMPMATCH-TREE-SCRUTINEE: the span start and length arrive from
        // prelude `spanBytes` as carried words. Both move together, as the
        // Mapping window family did: leaving one specialized-only makes a
        // carried span depend on which coordinate is read first. Paired with
        // `narrow_positioned_int_seat` in the BufferFreeze emitter arm.
        (Op::BufferFreeze, 1) | (Op::BufferFreeze, 2) => Some(carried_exact_int),
        // ABI-S6 D5a-surface D1: the whole Mapping-window exact-`Int`
        // family can arrive through a declared ABI slot. Move the two read
        // coordinates and the write start together; leaving any one
        // specialized-only makes sequential checked composition depend on
        // which access happens second. The lowering pairs this availability
        // with the shared fail-closed carried `Int` decoder.
        (Op::MappingReadView, 1)
        | (Op::MappingReadView, 2)
        | (Op::MappingWriteView, 1) => Some(carried_exact_int),
        (Op::FsReadAt, 0) | (Op::FsReadAt, 2) | (Op::FsWriteAt, 0) | (Op::FsWriteAt, 2) => {
            Some(resource)
        }
        (Op::FsWriteAt, 5) => Some(resource),
        // `RT-EXACTINT-CARRIED-OBSERVE` `D1` -- the positioned arm's exact-`Int`
        // seats join the EITHER_PHASE classification `BufferAllocate` `0`
        // already uses. Architect `evt_2kspreq08s3a` ruled AVAIL here rather
        // than a route, and the distinction is need-specific rather than a
        // reversal: route-not-Avail was required for `ResourceScalar` because
        // `emit_carrier_scalar` would read ANY word's bits as a scalar, so a
        // guard had to dominate the read. `narrow_carried_int_u64` is itself
        // FAIL-CLOSED -- it branches on the boundary tag and `require_i64`s the
        // viewed path's status, so a word that is not a decodable `Int` takes
        // the failure return and an out-of-range one returns `valid = 0` into
        // this operation's EXISTING narrow-failure lane. The accept path
        // re-runs the fail-closed consumer; it is simply the decoder rather
        // than a route's guards.
        //
        // ⇒ One mechanism for one need. A route here would leave
        // `BufferAllocate` `0` on `Avail` and these on a route -- two admission
        // mechanisms for a single need.
        //
        // These six move together because ONE reader edit covers them: they
        // share the positioned emitter arm. The Avail widening is inert for a
        // seat that never arrives carried (`EITHER_PHASE` still admits the
        // specialized phase through `Direct`), and the reader is total over
        // both phases.
        (Op::FsReadAt, 1)
        | (Op::FsReadAt, 3)
        | (Op::FsReadAt, 4)
        | (Op::FsWriteAt, 1)
        | (Op::FsWriteAt, 3)
        | (Op::FsWriteAt, 4) => Some(carried_exact_int),
        // An ADMITTED operation at an ordinal it does not have. `None` here is
        // an arity disagreement, refused by the caller with the seat's own
        // coordinates -- never a seat that is exempt from having a contract.
        (
            Op::ConsoleRead
            | Op::ConsoleWrite
            | Op::ConsoleFlush
            | Op::ConsoleIsTerminal
            | Op::ClockWallNow
            | Op::ClockMonotonicNow
            | Op::ClockSleepUntil
            | Op::EntropyRandomBytes
            | Op::FsReadFile
            | Op::FsWriteFile
            | Op::FsAppendFile
            | Op::FsMetadata
            | Op::FsOpenDirectory
            | Op::FsReadLink
            | Op::FsCreateDirectory
            | Op::FsRemoveFile
            | Op::FsRemoveDirectory
            | Op::FsRename
            | Op::FsChangeMode
            | Op::FsCreateSymbolicLink
            | Op::FsCreateHardLink
            | Op::FsSetTimes
            | Op::FsChangeOwner
            | Op::FsEnterDirectory
            | Op::FsOpen
            | Op::FsOpenStandardStream
            | Op::FsReadDirectoryBatch
                | Op::FsHandleMetadata
            | Op::FsReadAt
            | Op::FsWriteAt
            | Op::FsReadNext
            | Op::FsWriteNext
            | Op::FsSetLength
            | Op::FsSync
            | Op::ResourceRelease
            | Op::BufferAllocate
            | Op::BufferFreeze
            | Op::MappingAllocate
            | Op::MappingReadView
            | Op::MappingWriteView
            | Op::MappingAcquireFile
            | Op::ResourceStreamRead
            | Op::ResourceStreamWrite
            | Op::ProcessPlanOpen
            | Op::ProcessPlanPush
            | Op::ProcessSpawn
            | Op::ProcessTakePipe
            | Op::ProcessWait
            | Op::ProcessSignal
            | Op::ProcessChangeNiceness
            | Op::NetListen
            | Op::NetAccept
            | Op::NetConnect
            | Op::NetReceive
            | Op::NetSend
            | Op::NetShutdown
            | Op::NetLocalAddress
            | Op::NetDatagramBind
            | Op::NetDatagramSendTo
            | Op::NetDatagramReceiveFrom
            | Op::NetDatagramLocalAddress
            | Op::NetListenReusable
            | Op::NetStreamOptionSet
            | Op::NetStreamOptionGet
            | Op::ResolveName
            | Op::ReadinessOpen | Op::ReadinessRegister
            | Op::ReadinessDeregister | Op::ReadinessWait | Op::ReadinessRearm
            | Op::EventCounterOpen | Op::EventCounterAdd | Op::EventCounterTake
            | Op::MonotonicTimerOpen | Op::MonotonicTimerArm | Op::MonotonicTimerDisarm | Op::MonotonicTimerTake
        | Op::SignalClaimOpen | Op::SignalClaimTake | Op::BufferThaw
                | Op::NetAcceptNonblocking | Op::NetReceiveNonblocking | Op::NetSendNonblocking | Op::NetDatagramSendToNonblocking | Op::NetDatagramReceiveFromNonblocking
            | Op::SystemNames | Op::SystemProcessors | Op::SystemIdentity
            | Op::SystemUser | Op::SystemGroup | Op::SystemUserGroups
            | Op::SystemNiceness,
            _,
        ) => None,
    }
}

/// **Derive one record for every capability/argument seat of every admitted
/// host effect occurrence.**
///
/// ⛔ **The population is every `Effect` source occurrence, not the ones some
/// reached trace visited**, and within one occurrence it is every slot the
/// operation actually has — not the slots the arm this compilation took
/// happened to read.
///
/// ⭐ The order of the derivation is the correction this record exists to make.
/// `Need` comes from [`host_effect_seat_contract`], which is keyed on the
/// operation and the slot and knows nothing about how the value will be
/// represented. Only then is the seat's `Avail` checked to admit the phase the
/// consumer will see it in. Reading the need off the representation instead is
/// what makes whatever the emitter happens to offer into the definition of what
/// the wire request wanted.
pub(in crate::cranelift_backend::planning::static_transition) fn build_host_effect_seat_plan(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<PlannedEffectSeat>, CraneliftBackendError> {
    let mut records = Vec::new();
    for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::Effect {
            operation,
            capability,
            args,
            ..
        } = occurrence.expr
        else {
            continue;
        };
        // A represented-unavailable lane has no seats at all: it is refused
        // whole, before any slot of it is derived.
        if !CRANELIFT_HOST_EFFECT_CONSUMERS_V1.contains(operation) {
            continue;
        }
        let effect_origin = occurrence.static_origin;
        let authority = occurrence_authority(plan, effect_origin)?;
        let consumer_owner = authority.owner;
        let argument_base = u32::from(capability.is_some());
        let slots = capability
            .iter()
            .map(|_| EffectSeatSlot::Capability)
            .chain((0..args.len()).map(|ordinal| {
                EffectSeatSlot::Argument(
                    u32::try_from(ordinal).expect("an argument list shorter than u32::MAX"),
                )
            }));
        for slot in slots {
            let position = match slot {
                EffectSeatSlot::Capability => 0,
                EffectSeatSlot::Argument(ordinal) => argument_base
                    .checked_add(ordinal)
                    .ok_or_else(|| planner_capacity_error("effect seat position overflows"))?,
            };
            let child = authority
                .children
                .get(position as usize)
                .ok_or_else(|| planner_error("a host effect seat has no child occurrence"))?;
            // ⛔ `Need` FIRST, from the seat's own semantics.
            let Some((semantic_operation, need, avail)) =
                host_effect_seat_contract(*operation, slot)
            else {
                return Err(planner_error(format!(
                    "host operation {:?} has no seat contract at {slot:?}, so the occurrence's \
                     shape and the operation's wire request disagree",
                    operation
                )));
            };
            let record = PlannedEffectSeat {
                effect_origin,
                child_origin: child.origin,
                position,
                operation: *operation,
                slot,
                producer_owner: child.owner,
                consumer_owner,
                semantic_operation,
                need,
                field_paths: field_path_contracts(*operation, slot),
                avail,
            };
            #[cfg(test)]
            let record = mutate_planned_effect_seat(record);
            records.push(record);
        }
    }
    records.sort();
    Ok(records)
}

/// Promise class: durable invariant. MEASURED: every native consumer's
/// Capability seat agrees with host admission. CLAIMED: the seat inventory
/// tracks the host's explicit operand shape. THE GAP: no seat is emitted here.
#[test]
fn native_capability_seats_agree_with_host_operands() {
    let consumers = CRANELIFT_HOST_EFFECT_CONSUMERS_V1;
    for &op in &consumers {
        assert_eq!(
            host_effect_seat_contract(op, EffectSeatSlot::Capability).is_some(),
            op.takes_capability_operand(),
            "{op:?}",
        );
    }
    eprintln!("Cranelift host-effect consumers: {}", consumers.len());
}

/// Durable invariant. MEASURED: with no source constructor, the planner
/// authorizes the three checked socket identities, without widening the seat.
/// CLAIMED: spelling is not required for socket dispatch. THE GAP: this
/// measures planner authority; the resolver CLI rows exercise consumption.
#[test]
fn carried_socket_dispatch_uses_checked_identities_without_source_spellings() {
    use super::plan_static_transition_graph;
    use ken_host::HostOpV1::NetConnect;
    use SynthesizedFixedConstructorRole as Fixed;

    let value = RuntimeExpr::Value(crate::RuntimeValue::Bool(true));
    let plan = plan_static_transition_graph(&value, &Default::default()).expect("plan unit");
    let slot = EffectSeatSlot::Argument(0);
    let (semantic, need, avail) = host_effect_seat_contract_of(NetConnect, slot).unwrap();
    assert_eq!(semantic, EffectSeatOperation::SelectClosedTag);
    assert_eq!(need, EffectSeatNeed::ConstructorTag);
    assert!(!avail.admits(EffectSeatPhase::CarriedWord));
    let paths = plan.host_effect_constructor_dispatch(NetConnect, slot).unwrap().unwrap();
    let roles = [
        (EffectSeatConstructorRole::SocketIPv4, Fixed::SocketAddressIPv4, 2),
        (EffectSeatConstructorRole::SocketIPv6, Fixed::SocketAddressIPv6, 2),
        (EffectSeatConstructorRole::SocketUnix, Fixed::SocketAddressUnix, 1),
    ];
    assert_eq!(paths.len(), roles.len());
    for (tag, ((source_role, fixed, arity), path)) in roles.into_iter().zip(paths).enumerate() {
        assert_eq!(plan.semantic.source_constructor_identity_with_suffix(&source_role.suffix()).unwrap(), None);
        let expected = plan.semantic.synthesized_constructor_identity(SynthesizedConstructorRole::Fixed(fixed)).unwrap();
        match path {
            EffectSeatConstructorPath::RootFields { identity, field_count, wire_tag, .. } => {
                assert_eq!((identity, field_count, wire_tag), (expected, arity, tag as i64));
            }
            other => panic!("expected a root with fields, got {other:?}"),
        }
    }
}

/// Durable invariant (Architect evt_2c3qs2kbstbvf). MEASURED: over every
/// admitted operation and slot, the seats that have a constructor dispatcher
/// are those that need a constructor tag and do not admit a carried word.
/// CLAIMED: a new tag seat without a dispatcher is red here, and not a refusal
/// of the first program that carries its operand. THE GAP: the constructors
/// that a dispatcher lists are not compared with the operand's type.
#[test]
fn a_tag_seat_that_reads_no_carried_word_itself_has_a_constructor_dispatcher() {
    use super::plan_static_transition_graph;
    let value = RuntimeExpr::Value(crate::RuntimeValue::Bool(true));
    let plan = plan_static_transition_graph(&value, &Default::default()).expect("plan unit");
    for operation in CRANELIFT_HOST_EFFECT_CONSUMERS_V1 {
        let slots = (0..16u32)
            .map(EffectSeatSlot::Argument)
            .chain(std::iter::once(EffectSeatSlot::Capability));
        for slot in slots {
            let needed = host_effect_seat_contract_of(operation, slot).is_some_and(
                |(_, need, avail)| {
                    need == EffectSeatNeed::ConstructorTag
                        && !avail.admits(EffectSeatPhase::CarriedWord)
                },
            );
            let present = plan
                .host_effect_constructor_dispatch(operation, slot)
                .expect("the dispatcher table resolves")
                .is_some();
            assert_eq!(present, needed, "{operation:?} {slot:?}");
        }
    }
}

#[cfg(test)]
fn mutate_planned_effect_seat(mut record: PlannedEffectSeat) -> PlannedEffectSeat {
    let tag = (
        EffectSeatOperation::SelectClosedTag,
        EffectSeatNeed::ConstructorTag,
        EffectSeatAvail::SPECIALIZED_ONLY,
    );
    match EFFECT_SEAT_PLAN_MUTATION.with(std::cell::Cell::get) {
        EffectSeatPlanMutation::Exact => record,
        EffectSeatPlanMutation::EraseOperation => PlannedEffectSeat {
            operation: CRANELIFT_HOST_EFFECT_CONSUMERS_V1[0],
            ..record
        },
        EffectSeatPlanMutation::EraseOrdinal => PlannedEffectSeat {
            slot: match record.slot {
                EffectSeatSlot::Capability => EffectSeatSlot::Capability,
                EffectSeatSlot::Argument(_) => EffectSeatSlot::Argument(0),
            },
            ..record
        },
        EffectSeatPlanMutation::EraseNeed => {
            record.need = EffectSeatNeed::ConstructorTag;
            for path in record.field_paths.iter_mut().flatten() {
                for (_, need) in path.fields.fields.iter_mut().flatten() {
                    *need = EffectSeatNeed::ConstructorTag;
                }
            }
            record
        },
        EffectSeatPlanMutation::CollapseContract => PlannedEffectSeat {
            semantic_operation: tag.0,
            need: tag.1,
            avail: tag.2,
            ..record
        },
    }
}

/// **The contract one operation/slot pair has, recomputed from nothing but the
/// pair.**
///
/// ⭐ This is the INDEPENDENT side of the seat authority's contract half. The
/// planned population records a semantic operation, a need and an availability;
/// this recomputes them at the close from the two key axes alone. Without it
/// `need` would be diagnostic text — nothing would read it, so erasing it would
/// change no decision and no gate could see the erasure.
pub(in crate::cranelift_backend) fn host_effect_seat_contract_of(
    operation: ken_host::HostOpV1,
    slot: EffectSeatSlot,
) -> Option<(EffectSeatOperation, EffectSeatNeed, EffectSeatAvail)> {
    host_effect_seat_contract(operation, slot)
}

/// Every record names a DISTINCT seat.
///
/// The non-aliasing law of the seat domain, in production rather than in a
/// test, for the same reason the aggregate producers have one: if two records
/// shared `(effect_origin, slot)`, one seat's contract could authorize
/// another's consumption.
fn validate_host_effect_seats_are_unique(
    records: &[PlannedEffectSeat],
) -> Result<(), CraneliftBackendError> {
    let mut seen = BTreeSet::new();
    for record in records {
        if !seen.insert((record.effect_origin, record.slot)) {
            return Err(planner_error(
                "two host effect seat records name the same occurrence slot, so a seat identity \
                 is not unique",
            ));
        }
    }
    Ok(())
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_host_effect_seat_plan(
    plan: &StaticTransitionPlan<'_>,
    records: &[PlannedEffectSeat],
) -> Result<(), CraneliftBackendError> {
    if records != build_host_effect_seat_plan(plan)? {
        return Err(planner_error(
            "the host effect seat population is not the exact closed seat-contract derivation",
        ));
    }
    validate_host_effect_seats_are_unique(records)
}

impl<'src> StaticTransitionPlan<'src> {
    /// A native consumer needs one planned record per operand slot. The
    /// empty plan is complete for a consumer with no operands.
    pub(super) fn has_complete_host_effect_seat_plan(&self, row: &super::StaticResponseContinuation) -> bool {
        let Ok(RuntimeExpr::Effect { operation, capability, args, .. }) =
            self.source_occurrence(row.effect_origin())
        else {
            return false;
        };
        *operation == row.operation()
            && CRANELIFT_HOST_EFFECT_CONSUMERS_V1.contains(operation)
            && self.host_effect_seat_records().iter().filter(|seat| {
                seat.effect_origin == row.effect_origin() && seat.operation == *operation
            }).count() == usize::from(capability.is_some()) + args.len()
    }

    /// The finite artifact-static dispatcher for an exact constructor-tag seat.
    ///
    /// `None` means the seat needs no dispatcher: it is no constructor-tag seat,
    /// or its emitter reads a carried word itself. An empty vector means it
    /// needs one but this artifact interned no
    /// matching constructor identity, so a carried value has no authority to
    /// enter the route. Every lookup is unique-or-error; there is no first-match
    /// or family fallback.
    pub(in crate::cranelift_backend) fn host_effect_constructor_dispatch(
        &self,
        operation: ken_host::HostOpV1,
        slot: EffectSeatSlot,
    ) -> Result<Option<Vec<EffectSeatConstructorPath>>, CraneliftBackendError> {
        use ken_host::HostOpV1 as Op;
        use EffectSeatConstructorPath::{PositionalChild, Root};
        use EffectSeatConstructorRole as Role;

        let identity = |role: Role| -> Result<Option<ConstructorIdentity>, CraneliftBackendError> {
            let source = self
                .semantic
                .source_constructor_identity_with_suffix(&role.suffix())?;
            let fixed = match role {
                Role::SocketIPv4 => Some(SynthesizedFixedConstructorRole::SocketAddressIPv4),
                Role::SocketIPv6 => Some(SynthesizedFixedConstructorRole::SocketAddressIPv6),
                Role::SocketUnix => Some(SynthesizedFixedConstructorRole::SocketAddressUnix),
                Role::ResourceKind(kind) => Some(super::semantic_ir::resource_kind_role(kind)),
                Role::InterestReadable => Some(SynthesizedFixedConstructorRole::ReadinessInterestReadable),
                Role::InterestWritable => Some(SynthesizedFixedConstructorRole::ReadinessInterestWritable),
                Role::InterestPeerClosed => Some(SynthesizedFixedConstructorRole::ReadinessInterestPeerClosed),
                Role::InterestChildExited => Some(SynthesizedFixedConstructorRole::ReadinessInterestChildExited),
                Role::ModeLevelTriggered => Some(SynthesizedFixedConstructorRole::ReadinessModeLevelTriggered),
                Role::ModeEdgeTriggered => Some(SynthesizedFixedConstructorRole::ReadinessModeEdgeTriggered),
                Role::ModeOneShot => Some(SynthesizedFixedConstructorRole::ReadinessModeOneShot),
                _ => None,
            };
            let Some(fixed) = fixed else { return Ok(source) };
            let synthesized = self
                .semantic
                .synthesized_constructor_identity(SynthesizedConstructorRole::Fixed(fixed))?;
            if source.is_some_and(|source| source != synthesized) {
                return Err(planner_error(
                    "a host operand constructor's source and synthesized identities differ",
                ));
            }
            Ok(Some(synthesized))
        };
        let roots = |roles: &[(Role, i64)]| -> Result<Vec<_>, CraneliftBackendError> {
            let mut paths = Vec::new();
            for (role, wire_tag) in roles {
                if let Some(identity) = identity(*role)? {
                    paths.push(Root {
                        identity,
                        field_count: 0,
                        wire_tag: *wire_tag,
                    });
                }
            }
            Ok(paths)
        };

        let field_paths = field_path_contracts(operation, slot);
        if field_paths.iter().any(Option::is_some) {
            let mut paths = Vec::new();
            for contract in field_paths.into_iter().flatten() {
                if let Some(identity) = identity(contract.role)? {
                    paths.push(EffectSeatConstructorPath::RootFields {
                        identity,
                        field_count: contract.fields.fields.into_iter().flatten().count() as u32,
                        wire_tag: contract.wire_tag,
                        fields: contract.fields,
                    });
                }
            }
            return Ok(Some(paths));
        }
        let paths = match (operation, slot) {
            (Op::ReadinessRegister, EffectSeatSlot::Argument(1)) => roots(
                &super::semantic_ir::RESOURCE_KIND_POPULATION.map(|(kind, tag)| {
                    (Role::ResourceKind(kind), tag as i64)
                }),
            )?,
            (Op::ReadinessRegister, EffectSeatSlot::Argument(3)) => roots(&[
                (Role::InterestReadable, 0),
                (Role::InterestWritable, 1),
                (Role::InterestPeerClosed, 2),
                (Role::InterestChildExited, 3),
            ])?,
            (Op::ReadinessRegister, EffectSeatSlot::Argument(4)) => roots(&[
                (Role::ModeLevelTriggered, 0),
                (Role::ModeEdgeTriggered, 1),
                (Role::ModeOneShot, 2),
            ])?,
            (Op::NetShutdown, EffectSeatSlot::Argument(1)) => roots(&[
                (Role::ShutdownRead, 0),
                (Role::ShutdownWrite, 1),
                (Role::ShutdownBoth, 2),
            ])?,
            (
                Op::NetStreamOptionSet | Op::NetStreamOptionGet,
                EffectSeatSlot::Argument(1),
            ) => roots(&[(Role::StreamOptionNoDelay, 0), (Role::StreamOptionKeepAlive, 1)])?,
            (
                Op::ConsoleRead
                | Op::ConsoleWrite
                | Op::ConsoleFlush
                | Op::ConsoleIsTerminal
                | Op::FsOpenStandardStream,
                EffectSeatSlot::Argument(0),
            ) => roots(&[
                (Role::StreamStdin, 0),
                (Role::StreamStdout, 1),
                (Role::StreamStderr, 2),
            ])?,
            (Op::FsWriteFile, EffectSeatSlot::Argument(1)) => roots(&[
                (Role::CreateNew, 0),
                (Role::CreateOrTruncate, 1),
                (Role::CreateOrKeep, 2),
                (Role::CreateNewPrivate, 3),
            ])?,
            (Op::FsSetTimes, EffectSeatSlot::Argument(1 | 2)) => {
                let mut paths = roots(&[(Role::FileTimeUnchanged, 0), (Role::FileTimeNow, 1)])?;
                if let Some(identity) = identity(Role::FileTimeAt)? {
                    // The reader of the seat checks the `Instant` in it.
                    paths.push(Root {
                        identity,
                        field_count: 1,
                        wire_tag: 2,
                    });
                }
                paths
            }
            (Op::FsOpen, EffectSeatSlot::Argument(1)) => {
                let mut paths = roots(&[
                    (Role::ResourceRead, 0),
                    (Role::ResourceMetadata, 1),
                    (Role::ResourceWriteExisting, 5),
                ])?;
                if let Some(root_identity) = identity(Role::ResourceWriteCreate)? {
                    for (role, wire_tag) in [
                        (Role::CreateNew, 2),
                        (Role::CreateOrTruncate, 3),
                        (Role::CreateOrKeep, 4),
                        (Role::CreateNewPrivate, 6),
                    ] {
                        if let Some(child_identity) = identity(role)? {
                            paths.push(PositionalChild {
                                root_identity,
                                root_field_count: 1,
                                child_position: 0,
                                child_identity,
                                child_field_count: 0,
                                wire_tag,
                            });
                        }
                    }
                }
                paths
            }
            (Op::MappingAllocate, EffectSeatSlot::Argument(1))
            | (Op::MappingAcquireFile, EffectSeatSlot::Argument(2)) => {
                roots(&[(Role::MappingReadOnly, 0), (Role::MappingWritable, 1)])?
            }
            _ => return Ok(None),
        };
        Ok(Some(paths))
    }

    /// The closed planned seat population, for the whole-pass seat closeout.
    pub(in crate::cranelift_backend) fn host_effect_seat_records(&self) -> &[PlannedEffectSeat] {
        &self.host_effect_seats
    }

    /// **The planned slot population of ONE effect occurrence.**
    ///
    /// ⛔ This is what a visit's completeness is measured against, so it is
    /// derived from the population rather than from the occurrence's argument
    /// list: a visit that read every argument it happened to lower would be
    /// complete by construction.
    pub(in crate::cranelift_backend) fn host_effect_seat_slots(
        &self,
        effect_origin: StaticOriginId,
    ) -> BTreeSet<EffectSeatSlot> {
        self.host_effect_seats
            .iter()
            .filter(|record| record.effect_origin == effect_origin)
            .map(|record| record.slot)
            .collect()
    }

    /// The exact argument slots that the operation's planned synthesized
    /// result tree consumes as site-bound operands.
    ///
    /// This is deliberately occurrence-keyed even though the recipe is chosen
    /// by operation: the emitter asks about the effect occurrence it is
    /// lowering, and a non-effect coordinate must refuse rather than borrow an
    /// operation from elsewhere.
    pub(in crate::cranelift_backend) fn host_effect_site_operand_slots(
        &self,
        effect_origin: StaticOriginId,
    ) -> Result<BTreeSet<EffectSeatSlot>, CraneliftBackendError> {
        let operation = self.host_effect_operation(effect_origin)?;
        let tree = host_effect_recipe_tree(operation);
        let mut ordinals = BTreeSet::new();
        collect_site_operand_ordinals(tree.error, &mut ordinals);
        collect_site_operand_ordinals(tree.ok, &mut ordinals);
        Ok(ordinals.into_iter().map(EffectSeatSlot::Argument).collect())
    }

    /// **Claim the ONE planned record for an exact seat.**
    ///
    /// ⛔ Keyed on the occurrence and the slot, never on the operation alone: a
    /// lookup by operation would answer for whichever occurrence of that
    /// operation came first, so one effect's proof would authorize another's
    /// consumption. A seat with no record is a loud refusal, not a fallback —
    /// it means the emitter reached a seat planning never derived.
    ///
    /// CAPACITY step 7, item 3(a): the seat's `consumer_owner` (the raw
    /// function containing the effect) is provenance; it is compared with the
    /// body raw owner of the Function being lowered. `producer_owner` names the
    /// operand's producer, which may lawfully be another function.
    pub(in crate::cranelift_backend) fn host_effect_seat(
        &self,
        body_raw_owner: super::owner_roles::SourceBodyOwner,
        effect_origin: StaticOriginId,
        slot: EffectSeatSlot,
    ) -> Result<PlannedEffectSeat, CraneliftBackendError> {
        let record = self.host_effect_seats
            .iter()
            .find(|record| record.effect_origin == effect_origin && record.slot == slot)
            .copied()
            .ok_or_else(|| {
                planner_error(format!(
                    "host effect occurrence {effect_origin:?} has no planned seat at {slot:?}"
                ))
            })?;
        Self::check_raw_owner_record(
            "host_effect_seats", (effect_origin, slot), Some(record.consumer_owner), body_raw_owner)?;
        Ok(record)
    }




    /// The host operation of one `Effect` seat.
    pub(in crate::cranelift_backend::planning::static_transition) fn host_effect_operation(
        &self,
        seat: StaticOriginId,
    ) -> Result<ken_host::HostOpV1, CraneliftBackendError> {
        let occurrence = self
            .source_occurrences
            .get(seat.0 as usize)
            .and_then(|slot| slot.as_ref())
            .ok_or_else(|| planner_error("synthesized aggregate seat is not an occurrence"))?;
        match occurrence.expr {
            RuntimeExpr::Effect { operation, .. } => Ok(*operation),
            _ => Err(planner_error(
                "synthesized aggregate seat is not a host effect",
            )),
        }
    }
}
