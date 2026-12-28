//! The representation and call-ABI contract for values crossing a generated
//! function boundary — declared, validated, and **inert**.
//!
//! `RT-FNSPLIT-B2O` landed the authority this plane consumes: the validated
//! `SemanticOwner` partition. This module attaches a **frame layout** to each
//! `PredeclaredFunction` in that partition.
//!
//! ⛔ **The population is the owner partition, never a source-text census.** The
//! authority for "what is a function unit" is the occurrence's
//! `StaticOriginId`, its validated `SemanticOwner`, and the planned edge kind —
//! never a Rust signature, name, visibility, or file. A pin over this module
//! that reddens because a Rust method was renamed, wrapped, made private, or
//! moved between files is measuring source topology and reporting success.
//!
//! ⛔ **Inert.** Nothing here emits. There is no `FunctionBuilder`, no
//! `define_function`, no call edge, no dispatch edge, no encoder and no decoder.
//! `RT-FNSPLIT-B2F` performs the atomic switch-over; this node only makes the
//! contract expressible and checkable before it does.

use crate::cranelift_backend::surface::LoweringCause;
use std::collections::BTreeSet;

use super::semantic_ir::{
    positioned_sources, DenseRange, RuntimeExprShape, SemanticAtomKind,
    SemanticOperandElement, SemanticOwner,
};
use super::units::PredeclaredFunctionId;
use super::{
    planner_capacity_error, planner_error, unsupported, BoundaryReferentOwner,
    ContinuationContextId, ContinuationSourceCoordinate, ContinuationSourceSlotAuthority,
    ContinuationSpecializationId,
    CraneliftBackendError, EdgeKind,
    PlannedContinuationContext, PlannedContinuationSpecialization, SemanticPlane,
    SemanticSourceKind, SemanticSourceSeed, StaticContinuationFusionId, StaticEdge, StaticEdgeId,
    StaticNode, StaticNodeId, StaticOriginId, TransitionKind,
};

/// The exclusive end of a dense range, with its overflow named.
///
/// ⚠ `DenseRange::end` is `semantic_ir`-private on purpose, so this plane
/// computes its own rather than widening that surface for a convenience.
fn range_end(range: DenseRange) -> Result<usize, CraneliftBackendError> {
    (range.start as usize)
        .checked_add(range.len as usize)
        .ok_or_else(|| planner_capacity_error("abi dense range end exhausted"))
}

/// ⭐ **The closed carrier language.**
///
/// Every value that crosses a generated-function boundary travels in exactly
/// one of these. The enum is exhaustive and has no wildcard consumer: adding a
/// carrier must choose a width, an alignment, and an ownership mode explicitly,
/// so a new carrier cannot inherit another's contract by omission.
///
/// ⚠ **Why these are carriers and not derived types, stated honestly.** This
/// plane records `ParamName` and `CaptureSymbol` atoms — *names*, not types.
/// No per-slot static type is derivable from it. The frame therefore permits a
/// **closed handle/tag carrier** rather than a derived type lattice, which is
/// the sanctioned answer where a layout cannot be derived statically. Per-origin
/// variation is real and is carried by **arity and provenance mix**, not by
/// per-slot typing.
///
/// ⛔ **"Fixed frame" does not mean equal byte size across origins.** It means
/// one closed layout language and one common control/store/result/trap
/// convention, which is what this enum and `AbiFrameHeader` together are.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub(in crate::cranelift_backend) enum AbiCarrier {
    /// One machine word holding a Ken value under this frame's ownership rules.
    /// Chosen for declared parameters and for **lexical** captures, whose static
    /// type is not derivable from this plane.
    ValueWord,
    /// ⭐ **The single fixed carrier for a SEED capture**, able to represent the
    /// entire permitted `RuntimeGroundValue` family — `Bool`, `Int`, `Bytes`,
    /// `String`, `Constructor`, `Record` — **without inspecting which variant a
    /// particular JIT-time value holds.**
    ///
    /// ⛔ This is the `C2` constraint made structural. The seed provenance's
    /// layout is a function of *provenance*, never of the value: the builder
    /// below cannot inspect a value because neither `SemanticPlane` nor
    /// `SemanticSourceSeed` contains one.
    GroundValueCarrier,
    /// The activation's single result word.
    ResultWord,
    /// The activation-frame control word: which normal successor the activation
    /// resumed into.
    ControlWord,
    /// The activation's trap word.
    TrapWord,
    /// A handle into the persistent store.
    StoreHandle,
}

impl AbiCarrier {
    /// Declared width, in bytes.
    ///
    /// ⛔ Exhaustive with no `_ =>` arm: a new carrier is a compile error here
    /// rather than a silent inheritance of some other carrier's width.
    const fn width_bytes(self) -> u16 {
        match self {
            Self::ValueWord
            | Self::GroundValueCarrier
            | Self::ResultWord
            | Self::ControlWord
            | Self::TrapWord
            | Self::StoreHandle => 8,
        }
    }

    /// Declared alignment, in bytes.
    ///
    /// ⭐ **Widened to the backend by `RT-FNSPLIT-B2F` `D3`, and the reason is
    /// the same one that makes this a declaration rather than a constant:** the
    /// artifact-static seed material an emitter mints must be aligned for the
    /// carrier that addresses it, and an emitter that hard-codes `8` instead of
    /// reading this would keep working right up until a carrier's declared
    /// alignment changed — at which point the material and the slot addressing
    /// it would disagree with nothing going red.
    ///
    /// ⛔ Widened as a **reader**, not as a setter: it is a `const fn` over a
    /// closed enum with no parameter, so a caller can learn a carrier's
    /// alignment and cannot choose one.
    pub(in crate::cranelift_backend) const fn align_bytes(self) -> u16 {
        match self {
            Self::ValueWord
            | Self::GroundValueCarrier
            | Self::ResultWord
            | Self::ControlWord
            | Self::TrapWord
            | Self::StoreHandle => 8,
        }
    }

    /// **`D4` — the ownership rule this carrier declares.**
    ///
    /// ⛔ An opaque pointer without a stated rule does not discharge the
    /// prerequisite, so every carrier answers here and the match is exhaustive.
    ///
    /// ⚠ A **borrow is only meaningful against an owner that outlives the
    /// borrower**, so this answer is incomplete on its own: read it together
    /// with `storage_owner`, which names who that owner is.
    pub(super) const fn ownership(self) -> AbiOwnership {
        match self {
            // A parameter or lexical capture arrives owned by the frame for the
            // activation's extent and is reclaimed when the activation ends.
            Self::ValueWord => AbiOwnership::OwnedByFrame,
            // Borrowed from durable artifact-static material — see
            // `storage_owner`, which is where the corrected premise lives.
            Self::GroundValueCarrier => AbiOwnership::BorrowedForActivation,
            // A result leaves the callee for the caller at return.
            Self::ResultWord => AbiOwnership::TransferredToCaller,
            // Control and trap words are frame-local scalars with no reclamation
            // obligation beyond the frame itself.
            Self::ControlWord | Self::TrapWord => AbiOwnership::OwnedByFrame,
            // The persistent store outlives every activation; a frame never
            // reclaims it.
            Self::StoreHandle => AbiOwnership::BorrowedForActivation,
        }
    }

    /// **`D4` — WHO owns the storage this carrier names.**
    ///
    /// ⛔ **This dimension exists because an earlier revision of this file got
    /// the seed carrier's premise factually wrong**, and the error was exactly
    /// the kind a stated-but-unnamed owner hides. It said the seed carrier is
    /// *"minted from the seed environment, which outlives every activation
    /// reading it."* **It does not, and it cannot:**
    ///
    /// - `Lowering<'a>` holds `seed_env: &'a NativeSeedEnvironment`
    ///   (`lowering/mod.rs:267`) — a borrow that exists only for the duration of
    ///   **compilation**;
    /// - `CompiledModule<M>` has **no lifetime parameter** and takes only owned
    ///   data (`lowering/mod.rs:281-285`), so nothing borrowed can be stored in
    ///   it — the compiler rejects it, and
    ///   `escaping_a_source_borrow_into_the_compiled_artifact_does_not_typecheck`
    ///   pins precisely that.
    ///
    /// ⇒ **A runtime activation cannot borrow the seed environment.** An ABI
    /// that says it can is describing a program that cannot be written, and
    /// `B2F` would have inherited that as its calling convention.
    ///
    /// The corrected contract: a seed capture borrows **artifact-static**
    /// material — minted *before* execution begins and therefore outliving every
    /// activation. ⛔ **Minting that material is `B2F`'s work and is deliberately
    /// absent here**: this node declares the durable owner, it does not
    /// materialize anything. No encoder, no decoder, no second emission
    /// authority.
    pub(super) const fn storage_owner(self) -> AbiStorageOwner {
        match self {
            // Parameters and lexical captures live in the activation's own frame
            // once the boundary transfer completes.
            Self::ValueWord | Self::ResultWord | Self::ControlWord | Self::TrapWord => {
                AbiStorageOwner::ActivationFrame
            }
            // ⭐ The corrected owner. NOT the seed environment.
            Self::GroundValueCarrier => AbiStorageOwner::ArtifactStatic,
            // The store outlives the whole execution, not merely the activation.
            Self::StoreHandle => AbiStorageOwner::PersistentStore,
        }
    }
}

/// **`D4` — the owner of the storage a carrier names.**
///
/// ⛔ Distinct from `AbiOwnership`, which is the *transfer discipline*. Keeping
/// them apart is what makes an impossible borrow expressible-and-rejectable
/// rather than merely unstated: `BorrowedForActivation` is not a claim at all
/// until you can say **borrowed from what**, and the thing it is borrowed from
/// must outlive the activation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub(in crate::cranelift_backend) enum AbiStorageOwner {
    /// The activation frame itself; reclaimed when the activation ends.
    ActivationFrame,
    /// Material minted into the compiled artifact **before execution begins**,
    /// therefore outliving every activation that reads it.
    ///
    /// ⚠ The seed environment is **not** this — it is compilation-only. See
    /// `AbiCarrier::storage_owner`.
    ArtifactStatic,
    /// The persistent store, which outlives the whole execution.
    PersistentStore,
}

/// **`D4` — the stated lifetime/aliasing/transfer/reclamation modes.**
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub(in crate::cranelift_backend) enum AbiOwnership {
    /// The frame owns the value and reclaims it when the activation ends. May
    /// not alias a caller-visible value after return.
    OwnedByFrame,
    /// The activation borrows for its own extent; the producer reclaims. The
    /// borrow may not outlive the activation.
    BorrowedForActivation,
    /// Ownership transfers from callee to caller at return; the callee may not
    /// retain a reference.
    TransferredToCaller,
}

/// The role a slot plays in the activation frame.
///
/// ⛔ Closed on purpose: `AbiFrameHeader` accounts every slot against exactly
/// one of these, so a slot whose role is not named here cannot be laid out.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub(in crate::cranelift_backend) enum AbiSlotKind {
    Parameter,
    Capture,
    Result,
    Control,
    Trap,
    Store,
}

/// **`D3` — which of the two capture provenances a unit's captures arrive by.**
///
/// ⚠ They differ **in kind**, and a pin keyed to one of them is a spelling
/// standing in for a population. Both are closed inputs to layout construction.
///
/// ⭐ This is recovered from `SemanticSourceKind::Expression(shape)` — planner
/// data — and never from source text.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub(in crate::cranelift_backend) enum AbiCaptureProvenance {
    /// `RuntimeExpr::LexicalClosure`. Each capture is an **arbitrary source
    /// expression**, planned as a syntax child of the closure occurrence.
    Lexical,
    /// `RuntimeExpr::Closure`. Each capture is a symbol resolved against the
    /// seed environment to a **JIT-time `RuntimeGroundValue`**.
    Seed,
}

impl AbiCaptureProvenance {
    /// The carrier a capture of this provenance travels in.
    ///
    /// ⛔ **Determined by provenance alone.** There is deliberately no value
    /// parameter: the seed carrier must not be chosen by inspecting the
    /// particular runtime value, and the absence of a value argument is what
    /// makes that unrepresentable rather than merely untested.
    const fn carrier(self) -> AbiCarrier {
        match self {
            Self::Lexical => AbiCarrier::ValueWord,
            Self::Seed => AbiCarrier::GroundValueCarrier,
        }
    }
}

/// How a function unit came to be a function unit.
///
/// ⛔ Closed, and **derived from the graph**: the seed classes are `B2O`'s two,
/// which that node already validated to be disjoint and exhaustive over the
/// partition, plus the planner-interned arms below. A unit that is neither, or
/// both, is a planner error rather than a defaulted arm.
///
/// ⚠ **The "two arms are exhaustive" claim this comment used to make was already
/// false before `RT-DECL-CLOSURE-PORT` touched it** — `ContinuationSpecialization`
/// is a third, planner-interned arm — and `RT-DECL-CLOSURE-PORT` §4 row #24
/// names that stale claim as the thing a new arm must not be smuggled past.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(in crate::cranelift_backend) enum AbiUnitDefinition {
    /// A top-level scheduling entry — the root, or a transparent declaration.
    /// It has no defining closure occurrence and no captures. Only the
    /// explicitly recorded process root receives the closed ingress pair.
    SchedulingEntry {
        ingress: AbiSchedulingIngress,
    },
    /// A retained closure body. Its **defining occurrence** is the source of the
    /// unique `StaticBody` edge whose target is this unit's seed
    /// (`static_transition.rs:858`, `:884` build that edge as
    /// `closure_occurrence.entry -> body.entry`).
    ClosureBody {
        defining_origin: StaticOriginId,
        provenance: AbiCaptureProvenance,
    },
    /// **`RT-DECL-CLOSURE-PORT` `D2` — a planner-owned callable declaration
    /// unit.**
    ///
    /// The body of a transparent declaration whose own body is a closure seed.
    /// Such a declaration is *callable*: it has the closure's parameters and
    /// captures. Before this arm existed the same node was classified
    /// [`AbiUnitDefinition::ClosureBody`], owned by the anonymous closure
    /// occurrence, and the declaration's own entry was a zero-arity
    /// [`AbiUnitDefinition::SchedulingEntry`] — so **no unit was owned by the
    /// declaration**, and `DeclarationRef` had to produce a compiler-only
    /// `Lowered::DeclarationClosure` capsule whose body was then recursively
    /// lowered into the generated root.
    ///
    /// ⛔ **Separately owned, and that is the whole point of the arm.** The
    /// identity is the **declaration's** planned occurrence, not the anonymous
    /// closure occurrence a `ClosureBody` records. ⛔ It is deliberately not
    /// smuggled through `SchedulingEntry` or `ClosureBody`
    /// (`RT-DECL-CLOSURE-PORT` §4, row #24).
    ///
    /// ⚠ `D2` establishes the unit and its ownership **only**. It mints no call
    /// edge (`D4`) and no typed capture/parameter/result transport across the
    /// boundary (`D3`), and it does not retire the selector residual (`D6`).
    CallableDeclaration {
        /// The transparent declaration's planned occurrence — the closure
        /// occurrence that is the source of this unit's `StaticBody` edge.
        declaration_origin: StaticOriginId,
        provenance: AbiCaptureProvenance,
    },
    /// A callable declaration body instantiated for a nonempty vector of
    /// static lexical argument sites. Neither the identity nor those arguments
    /// are runtime slots; only the arguments' capture runs cross the boundary.
    ClosureArgumentSpecialization {
        specialization: super::closure_arguments::ClosureArgumentSpecializationId,
    },
    /// A planner-interned continuation specialization.
    ///
    /// The identity is compiler-only and resolves to the immutable Slice 1
    /// planner key. It is deliberately not a `PredeclaredFunctionId`, callable
    /// word, control word, or runtime selector; Slice 2 gives the unit a checked
    /// representation and no caller.
    ContinuationSpecialization {
        specialization: ContinuationSpecializationId,
    },
    /// **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — a planner-interned static
    /// continuation fusion.**
    ///
    /// Architect ruling `evt_6sk3czsbcr85r`. The identity is `D2h`'s
    /// [`StaticContinuationFusionId`], resolved from the complete fusion key and
    /// from nothing else. It is a **separate** arm rather than a widening of
    /// [`AbiUnitDefinition::ContinuationSpecialization`]: that class is defined
    /// over a real static worker body and this one has none, so reusing it
    /// would give a fusion the invariants of a unit it is not.
    ///
    /// **The class carries ordinary tagged inputs and normal outputs only.**
    /// Activation, cursor, selection, unwind and continuation state never enter
    /// a descriptor, slot, carrier, capture, parameter, tag, or target lane for
    /// this arm. That is the ruling's own stop condition, and the arm is written
    /// so that the disposition of every crossing lane is a spelled decision
    /// rather than an inherited default.
    ///
    /// **This increment establishes the class and its lawful disposition at
    /// every consumer. It emits nothing.** There is no generated definition, no
    /// redirected producer edge, and no source-body emission authority — those
    /// are `D2f`'s emitter half and are the documented successor seam. A
    /// consumer that would need emitter-supplied data (arity, capture carrier,
    /// slot run) therefore **refuses**: until the emitter exists, a site
    /// reaching one has been handed a unit nothing constructs, and defaulting
    /// would invent a shape for a class whose shape is not yet decided.
    StaticContinuationFusion {
        fusion: StaticContinuationFusionId,
    },
}

impl AbiUnitDefinition {
    /// The defining closure occurrence and capture provenance of the arms that
    /// **declare captures off a closure occurrence**, if this is one.
    ///
    /// ⭐ **`RT-DECL-CLOSURE-PORT` `D2` — one predicate, so the two arms cannot
    /// drift apart.** `ClosureBody` and `CallableDeclaration` sit at the same
    /// graph position and differ only in who owns them, so every rule keyed on
    /// "declares captures off a closure occurrence" must reach both. Each such
    /// site asking `match … ClosureBody` separately is precisely how a new arm
    /// inherits none of the invariants the old one carried — a check that then
    /// still passes, on a quietly smaller population.
    const fn closure_shaped_captures(self) -> Option<(StaticOriginId, AbiCaptureProvenance)> {
        match self {
            Self::ClosureBody {
                defining_origin,
                provenance,
            }
            | Self::CallableDeclaration {
                declaration_origin: defining_origin,
                provenance,
            } => Some((defining_origin, provenance)),
            // `D2f`: a fusion region has no defining closure occurrence and
            // declares no captures, so it belongs on this side by a property of
            // the class rather than by omission.
            Self::SchedulingEntry { .. }
            | Self::ClosureArgumentSpecialization { .. }
            | Self::ContinuationSpecialization { .. }
            | Self::StaticContinuationFusion { .. } => None,
        }
    }
}

/// Static compilation mode for the explicitly recorded root scheduling entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum AbiRootIngress {
    Value,
    Process,
    /// The arguments of a library export: ordinary carrier words.
    Arguments(u32),
}

/// The closed source-valued ingress admitted by one scheduling entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum AbiSchedulingIngress {
    Empty,
    ProcessPair,
    /// So many carrier words, in argument order.
    Arguments(u32),
}

/// Role identity for the two process-root parameters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum AbiProcessParameter {
    ProcessInput,
    Capability,
}

impl AbiProcessParameter {
    const ALL: [Self; 2] = [Self::ProcessInput, Self::Capability];

    pub(in crate::cranelift_backend) const fn ordinal(self) -> u32 {
        match self {
            Self::ProcessInput => 0,
            Self::Capability => 1,
        }
    }
}

/// One declared frame slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(in crate::cranelift_backend) struct AbiSlot {
    pub(in crate::cranelift_backend) kind: AbiSlotKind,
    pub(in crate::cranelift_backend) carrier: AbiCarrier,
    pub(in crate::cranelift_backend) ownership: AbiOwnership,
    /// ⭐ Who owns the storage this slot borrows or holds. Recorded per slot so
    /// a borrow's counterparty is part of the ABI rather than prose.
    pub(in crate::cranelift_backend) storage_owner: AbiStorageOwner,
    pub(in crate::cranelift_backend) width_bytes: u16,
    pub(in crate::cranelift_backend) align_bytes: u16,
    /// Position within this slot's own kind-run, so a slot is recoverable
    /// positionally rather than by search.
    pub(in crate::cranelift_backend) ordinal: u32,
}

/// **`D1` — the common activation-frame header.**
///
/// Every unit carries the same header *fields*; the values differ per origin.
/// That is precisely what "one fixed call-ABI scheme, not one fixed byte size"
/// means.
///
/// ⛔ `frame_bytes` is **derived** from the slot run, never recorded
/// independently. A separately-recorded size would need its own agreement
/// checker, which is one more thing that can be green for the wrong reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(in crate::cranelift_backend) struct AbiFrameHeader {
    pub(in crate::cranelift_backend) parameters: u32,
    pub(in crate::cranelift_backend) captures: u32,
    pub(in crate::cranelift_backend) frame_bytes: u32,
    pub(in crate::cranelift_backend) align_bytes: u16,
}

/// The **shape** of a descriptor: everything except its positional identity.
///
/// ⭐ This exists because `AC-2`'s property is about *layout*, not about *where
/// in the node table a unit landed*. Adding an irrelevant binding to the caller
/// renumbers the node table, so `planned_node` and `origin` legitimately move
/// while the layout must not. Comparing whole descriptors would conflate the
/// two and report a false violation; comparing only the header and the slot run
/// asks the question the constraint actually poses.
///
/// ⚠ Recorded before measurement in `docs/program/rt-fnsplit-b2r-predictions.md`
/// (`P2`), so this narrowing is a stated design choice and not a red test
/// trimmed until it passed.
///
/// ⛔ `cfg(test)`: this is **probe infrastructure**, and `AC-6` requires
/// executable probes to be test-only. Production never needs a descriptor's
/// shape in isolation — the validator compares against a re-derivation instead.
#[cfg(test)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct AbiDescriptorShape {
    pub(super) definition_is_closure_body: bool,
    pub(super) provenance: Option<AbiCaptureProvenance>,
    pub(super) header: AbiFrameHeader,
    pub(super) slots: Vec<AbiSlot>,
}

/// A descriptor's own header: the ABI of the function's definition.
///
/// Architect evt_316mna6t0xazs, Wall 3b. A body emitted under a
/// closure-argument root takes its ABI from
/// [`StaticTransitionPlan::effective_abi_header`], not from this. The newtype
/// has no `Deref`, so every read is a visible `raw()` call that the census
/// classifies as either migrated or raw by design.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub(in crate::cranelift_backend) struct RawAbiHeader(AbiFrameHeader);

impl RawAbiHeader {
    pub(super) fn new(header: AbiFrameHeader) -> Self {
        Self(header)
    }

    /// The definition's header. Each caller states why the raw header is
    /// the right one at its site.
    pub(in crate::cranelift_backend) fn raw(&self) -> AbiFrameHeader {
        self.0
    }

    /// Test fixtures that corrupt a descriptor on purpose.
    #[cfg(test)]
    pub(super) fn raw_mut(&mut self) -> &mut AbiFrameHeader {
        &mut self.0
    }
}

/// One function unit's complete representation contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(super) struct AbiDescriptor {
    pub(super) function: PredeclaredFunctionId,
    /// This unit's entry node — its seed in the owner partition.
    pub(super) planned_node: StaticNodeId,
    /// The occurrence ordinary emission lowers as this unit's body.
    ///
    /// Carried, never derived from `planned_node`: the two coincide for
    /// an ordinary body and deliberately differ when the body schedules
    /// something before itself.
    pub(super) body_occurrence: StaticOriginId,
    pub(super) definition: AbiUnitDefinition,
    pub(super) raw_header: RawAbiHeader,
    /// This descriptor's dense run in `AbiPlane::slots`, laid out in kind order:
    /// parameters, captures, result, control, trap, store.
    pub(super) slots: DenseRange,
}

/// One planner-interned continuation specialization's dormant ABI contract.
///
/// Kept outside `AbiPlane::descriptors`: that population is exactly the
/// emittable `PredeclaredFunction` partition, and admitting this compiler-only
/// identity there would activate the unit before Slice 3 owns a caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(super) struct AbiContinuationDescriptor {
    pub(super) definition: AbiUnitDefinition,
    pub(super) header: AbiFrameHeader,
    pub(super) slots: DenseRange,
    pub(super) inputs: DenseRange,
}

/// Exact non-layout authority beside one continuation capture slot.
///
/// Carrier ownership and storage lifetime remain on the `AbiSlot`. This record
/// carries the two axes that are not slot-layout vocabulary: exact semantic
/// owner and the closed set of referent owners admitted by Slice 1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(super) struct AbiContinuationInputAuthority {
    pub(super) ordinal: u32,
    /// **`RT-CONTSRC-PRODUCER-LOCAL` `D3a`** — the provenance owner *with its
    /// coordinate domain retained*. See [`AbiContinuationInputProvenance`];
    /// this replaces a bare `source_owner`, which could not tell the two
    /// domains apart.
    pub(super) provenance: AbiContinuationInputProvenance,
    pub(super) referent_affinity: DenseRange,
}

/// **`RT-CONTSRC-PRODUCER-LOCAL` `D3a` — this plane's provenance-owner axis,
/// with the coordinate domain PRESERVED.**
///
/// ⛔ **Not a bare `PredeclaredFunctionId`.** Both coordinate domains name an
/// owner, so projecting them onto one raw id makes `EntryAbi { source_owner: X }`
/// and `ProducerLocal { binding_owner: X }` the *same value* at this consumer —
/// and an ABI authority would then accept a substitution of either for the
/// other whenever ordinal, owner and affinity happen to agree. That contradicts
/// `D1`'s accepted closed-domain boundary, and the domain being retained by the
/// validator and by the exhaustive coordinate matches elsewhere does not repair
/// this plane's own projection.
///
/// ⛔ **Exactly one field per arm, and it is the owner.** Not an owner beside an
/// independent boolean or tag: that shape can encode a combination no
/// coordinate can produce, so the invalid state would be representable here and
/// nowhere else.
///
/// ⭐ This plane owns *only* the provenance-owner axis. Structural binding
/// identity and immediate availability stay in their accepted planner
/// representations; nothing duplicates the full source coordinate here, and no
/// arm invents an ABI position for a producer-local value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C, u32)]
pub(super) enum AbiContinuationInputProvenance {
    EntryAbi { source_owner: PredeclaredFunctionId },
    ProducerLocal { binding_owner: PredeclaredFunctionId },
}

impl AbiContinuationInputProvenance {
    /// The provenance one source coordinate names.
    ///
    /// ⛔ Exhaustive over the coordinate domain with no wildcard, default or
    /// fallback: a domain added later must be assigned an arm here before it
    /// compiles, which is the whole point of routing every consumer through one
    /// constructor rather than each reading an owner field it likes.
    pub(super) fn of(coordinate: ContinuationSourceCoordinate) -> Self {
        match coordinate {
            ContinuationSourceCoordinate::EntryAbi { source_owner, .. } => {
                Self::EntryAbi { source_owner }
            }
            ContinuationSourceCoordinate::ProducerLocal { binding, .. } => Self::ProducerLocal {
                binding_owner: binding.binding_owner,
            },
        }
    }
}

/// **`RT-DECL-CLOSURE-PORT` `D5a` — one generated producer execution context's
/// ABI contract.**
///
/// Kept in its own arena rather than beside [`AbiContinuationDescriptor`]:
/// that population is exactly the continuation **callee** partition, and a
/// context is the **caller** side. Sharing the arena would make one identity
/// domain indexable as the other, which is the aliasing `evt_609am4v7cdt5b`
/// forbids.
///
/// ⛔ There is deliberately no `AbiUnitDefinition` field. A context is not a
/// `PredeclaredFunction` partition member under any of that enum's classes, and
/// giving it one would let a reader recover a predeclared-unit answer from a
/// context descriptor. Its identity is the `ContinuationContextId`, full stop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(super) struct AbiContinuationContextDescriptor {
    pub(super) context: ContinuationContextId,
    pub(super) header: AbiFrameHeader,
    pub(super) slots: DenseRange,
    pub(super) inputs: DenseRange,
}

/// **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — one interned static continuation
/// fusion's generated-definition ABI contract.**
///
/// Kept in its own arena, for the reason the two sibling generated classes
/// already record and not as a new argument. [`AbiPlane::descriptors`] is
/// **positional** over the `PredeclaredFunction` partition — `build_abi_plane`
/// refuses a descriptor whose id is not its ordinal — so a fusion appended
/// there would have to be given a `PredeclaredFunctionId` it does not have, and
/// the fourth id domain would become readable as the first. That is the
/// aliasing `evt_609am4v7cdt5b` forbids, and it is why
/// [`AbiContinuationDescriptor`] and [`AbiContinuationContextDescriptor`] each
/// took an arena of their own rather than a row in that one.
///
/// The slot run is `[Parameter x producer parameters]
/// ++ [Capture x projected continuation inputs] ++ CONVENTION_SLOTS`. The
/// parameters are the producer invocation's own operands — the redirected edge
/// keeps passing exactly what it passed before — and the captures are the
/// suffix's projected input run, which the redirecting caller has in scope
/// because those coordinates name **its own** entry ABI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(super) struct AbiStaticContinuationFusionDescriptor {
    /// Carries the [`AbiUnitDefinition::StaticContinuationFusion`] arm rather
    /// than a bare id, exactly as [`AbiContinuationDescriptor`] does: the
    /// generated-definition population is then countable by the definition arm
    /// it declares, which is the read `D2f` Deliverable 0's gate performs.
    pub(super) definition: AbiUnitDefinition,
    pub(super) header: AbiFrameHeader,
    pub(super) slots: DenseRange,
    pub(super) inputs: DenseRange,
}

/// The planner-side projection one fusion contributes to the ABI plane.
///
/// Deliberately not the fusion key: the key is `D2h`'s and is a complete
/// identity, while this is the subset the layout is a function of. Passing the
/// key would let a layout decision be made from a member that has nothing to do
/// with layout, and would put the identity plane back inside `D2f`'s reach.
pub(super) struct PlannedStaticContinuationFusionAbi<'plan> {
    pub(super) id: StaticContinuationFusionId,
    /// The producer unit's declared parameter run, read from that unit's own
    /// descriptor. **Not recomputed here** — the redirected invocation must keep
    /// passing the operand count the producer already declares, so the producer's
    /// descriptor is the authority and this carries its answer.
    pub(super) producer_parameters: u32,
    /// The suffix's ordered projected input run, from the complete key.
    pub(super) continuation_inputs: &'plan [ContinuationSourceSlotAuthority],
}

/// The ABI plane: one descriptor per `PredeclaredFunction`, and their slots.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct AbiPlane {
    pub(super) descriptors: Vec<AbiDescriptor>,
    pub(super) slots: Vec<AbiSlot>,
    /// Slice 2's compiler-only descriptor population. No emitter accessor
    /// projects this vector, so construction and validation remain dormant.
    pub(super) closure_argument_descriptors: Vec<AbiDescriptor>,
    pub(super) continuation_descriptors: Vec<AbiContinuationDescriptor>,
    pub(super) continuation_slots: Vec<AbiSlot>,
    pub(super) continuation_inputs: Vec<AbiContinuationInputAuthority>,
    pub(super) continuation_affinities: Vec<BoundaryReferentOwner>,
    /// `D5a`'s generated-context population, in its own arenas.
    pub(super) context_descriptors: Vec<AbiContinuationContextDescriptor>,
    pub(super) context_slots: Vec<AbiSlot>,
    pub(super) context_inputs: Vec<AbiContinuationInputAuthority>,
    pub(super) context_affinities: Vec<BoundaryReferentOwner>,
    /// `D2f`'s generated fusion-definition population, in its own arenas and
    /// installed at the post-planner scope — the only scope where the static
    /// transition plan and the oriented plan are both authoritative at once.
    pub(super) fusion_descriptors: Vec<AbiStaticContinuationFusionDescriptor>,
    pub(super) fusion_slots: Vec<AbiSlot>,
    pub(super) fusion_inputs: Vec<AbiContinuationInputAuthority>,
    pub(super) fusion_affinities: Vec<BoundaryReferentOwner>,
}

/// The fixed per-unit convention slots every activation carries, in layout
/// order after the parameters and captures.
///
/// ⛔ Named as a constant rather than spelled `4` at the arithmetic sites: the
/// "no implicit caller-environment tail" check below is *exactly* the statement
/// that a frame's slot count is `parameters + captures + CONVENTION_SLOTS`, and
/// a bare literal there would be a magic number in the one place the constraint
/// lives.
const CONVENTION_SLOTS: [(AbiSlotKind, AbiCarrier); 4] = [
    (AbiSlotKind::Result, AbiCarrier::ResultWord),
    (AbiSlotKind::Control, AbiCarrier::ControlWord),
    (AbiSlotKind::Trap, AbiCarrier::TrapWord),
    (AbiSlotKind::Store, AbiCarrier::StoreHandle),
];

#[cfg(test)]
impl AbiPlane {
    /// The shape of one descriptor, for the `AC-2`/`AC-4` invariance controls.
    pub(super) fn shape(
        &self,
        descriptor: &AbiDescriptor,
    ) -> Result<AbiDescriptorShape, CraneliftBackendError> {
        let slots = slot_slice(&self.slots, descriptor.slots)?;
        let (definition_is_closure_body, provenance) = match descriptor.definition {
            AbiUnitDefinition::SchedulingEntry { .. } => (false, None),
            AbiUnitDefinition::ClosureBody { provenance, .. } => (true, Some(provenance)),
            // `D2`: a callable declaration unit has a closure body's frame
            // shape, so the `AC-2`/`AC-4` invariance controls must see the same
            // provenance they would have seen before the port reclassified it.
            AbiUnitDefinition::CallableDeclaration { provenance, .. } => (true, Some(provenance)),
            AbiUnitDefinition::ContinuationSpecialization { .. }
            | AbiUnitDefinition::ClosureArgumentSpecialization { .. } => (false, None),
            // `D2f`: not closure-shaped and carrying no capture provenance, by
            // the same property that puts it on the `None` side of
            // `closure_shaped_captures`. This is the class's answer, not a
            // placeholder: a fusion region has no defining closure occurrence
            // for a provenance to come from, so there is nothing an emitter
            // could later supply here.
            AbiUnitDefinition::StaticContinuationFusion { .. } => (false, None),
        };
        Ok(AbiDescriptorShape {
            definition_is_closure_body,
            provenance,
            // Raw by design: a test-only shape projection of the descriptor, not emitted under any owner.
            header: descriptor.raw_header.raw(),
            slots: slots.to_vec(),
        })
    }

    /// Every descriptor's shape, in unit order.
    pub(super) fn shapes(&self) -> Result<Vec<AbiDescriptorShape>, CraneliftBackendError> {
        self.descriptors
            .iter()
            .map(|descriptor| self.shape(descriptor))
            .collect()
    }
}

/// **`D2` — descriptor construction from the owner partition.**
///
/// ⛔ The signature is load-bearing evidence for `AC-3`/`AC-4`. It takes the
/// semantic plane, the planner's source seeds, and the graph — and **nothing
/// that holds a runtime value.** Neither `SemanticPlane` nor
/// `SemanticSourceSeed` contains a `RuntimeGroundValue` or a `Lowered`, so
/// "the descriptor cannot vary with the particular runtime value" is enforced
/// by the type system here rather than observed by a test.
///
/// **MEASURED:** the builder's inputs contain no runtime value.
/// **CLAIMED:** a seed capture's layout is not chosen by inspecting its value.
/// **THE GAP:** this pins the **descriptor**. It does **not** pin that `B2F`'s
/// emission path stays value-independent — that obligation is `B2F`'s, and the
/// residual is recorded here rather than covered.
pub(super) fn build_abi_plane(
    plane: &SemanticPlane,
    nodes: &[StaticNode],
    sources_in: &[SemanticSourceSeed],
    edges: &[StaticEdge],
    entries: &[StaticNodeId],
    declaration_origins: &BTreeSet<StaticOriginId>,
    root_entry: StaticNodeId,
    root_ingress: AbiRootIngress,
) -> Result<AbiPlane, CraneliftBackendError> {
    // ⛔ The planner's `semantic_sources` are in **walk order**, not positional
    // by origin. Reading `sources[origin]` directly returns a plausible seed for
    // the wrong occurrence, so the positioning is done once, here, through the
    // same helper the semantic plane uses.
    let sources = positioned_sources(nodes, sources_in)?;
    let sources = sources.as_slice();

    let definitions = unit_definitions(
        plane,
        sources,
        edges,
        entries,
        declaration_origins,
        root_entry,
        root_ingress,
    )?;

    // `C4`, and deliberately before any descriptor is minted: an imported edge
    // must receive **no** callable descriptor at all, so the exclusion runs
    // before construction rather than as a filter afterwards.
    reject_imported_unit_boundary_values(plane, sources, &definitions)?;

    let mut abi = AbiPlane::default();
    for (ordinal, function) in plane.functions.iter().enumerate() {
        let id = PredeclaredFunctionId(
            u32::try_from(ordinal)
                .map_err(|_| planner_capacity_error("abi descriptor identity exhausted"))?,
        );
        if function.id != id {
            return Err(planner_error("abi descriptor is not positional for its function unit"));
        }
        let definition = definitions[ordinal];
        append_descriptor(
            &mut abi,
            id,
            function.planned_node,
            function.body_occurrence,
            definition,
            declared_arity(plane, sources, definition)?,
        )?;
    }

    // A realized checked-IH recursor has two identities when its retained
    // callable is live: the semantic body remains in its enclosing function,
    // while the first-class path needs an out-of-line worker with the same
    // source-body origin. The checked marker/call spine is compiler-owned and
    // identifies that retained path before lowering; no runtime capture value
    // enters this projection.
    for worker in realized_recursor_workers(plane, sources, edges)? {
        let id = PredeclaredFunctionId(
            u32::try_from(abi.descriptors.len())
                .map_err(|_| planner_capacity_error("worker descriptor identity exhausted"))?,
        );
        let definition = AbiUnitDefinition::ClosureBody {
            defining_origin: worker.closure_origin,
            provenance: worker.provenance,
        };
        require_representable_producers(plane, sources, worker.body_occurrence)?;
        for capture in lexical_capture_origins(plane, worker.closure_origin)? {
            require_representable_producers(plane, sources, capture)?;
        }
        append_descriptor(
            &mut abi,
            id,
            worker.planned_node,
            worker.body_occurrence,
            definition,
            (worker.parameters, worker.captures),
        )?;
    }

    abi.validate(
        plane,
        nodes,
        sources_in,
        edges,
        entries,
        declaration_origins,
        root_entry,
        root_ingress,
    )?;
    Ok(abi)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RealizedRecursorWorker {
    closure_origin: StaticOriginId,
    body_occurrence: StaticOriginId,
    planned_node: StaticNodeId,
    provenance: AbiCaptureProvenance,
    parameters: u32,
    captures: u32,
}

/// Derive the retained-worker half of checked-IH dual realization.
///
/// The innermost callee of the checked application spine is the callable that
/// escapes through the compiler-owned checked recursor envelope. Its ordinary
/// `StaticBody` edge has already been reconciled to
/// `RealizedRecursorTransfer`, so this projection cannot re-wall the semantic
/// graph. It instead issues a second ABI identity for the standalone worker.
fn realized_recursor_workers(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    edges: &[StaticEdge],
) -> Result<Vec<RealizedRecursorWorker>, CraneliftBackendError> {
    let mut workers = Vec::new();
    let mut identities = BTreeSet::new();
    for slots in sources {
        if slots.source
            != SemanticSourceKind::Expression(RuntimeExprShape::CheckedComputationalIHSlots)
        {
            continue;
        }
        let [callee] = plane.child_origins(slots.origin)? else {
            return Err(planner_error(
                "checked-IH slots marker does not have exactly one body child",
            ));
        };
        let mut callee = *callee;
        let mut checked_applications = 0usize;
        loop {
            let source = source_for(sources, callee)?;
            if source.source != SemanticSourceKind::Expression(RuntimeExprShape::Call) {
                break;
            }
            let children = plane.child_origins(callee)?;
            let Some((next_callee, arguments)) = children.split_first() else {
                return Err(planner_error("checked-IH call has no callee child"));
            };
            checked_applications = checked_applications
                .checked_add(
                    arguments
                        .iter()
                        .filter(|argument| {
                            source_for(sources, **argument).is_ok_and(|source| {
                                source.source
                                    == SemanticSourceKind::Expression(
                                        RuntimeExprShape::CheckedComputationalIHInvocation,
                                    )
                            })
                        })
                        .count(),
                )
                .ok_or_else(|| planner_capacity_error("checked-IH call count exhausted"))?;
            callee = *next_callee;
        }
        let mut realized = Vec::with_capacity(checked_applications);
        for _ in 0..checked_applications {
            let source = source_for(sources, callee)?;
            if source.source
                != SemanticSourceKind::Expression(RuntimeExprShape::LexicalClosure)
            {
                // The edge reconciler leaves non-recursor checked-marker
                // populations unchanged. Worker issuance follows exactly that
                // decision and never partially issues a lexical chain.
                realized.clear();
                break;
            }
            let provenance = closure_provenance(source.source)?;
            let body_occurrence = plane.child_origin(callee, 0)?;
            let matching = edges
                .iter()
                .filter(|edge| {
                    edge.from == StaticNodeId(callee.0)
                        && edge.kind == EdgeKind::RealizedRecursorTransfer
                })
                .collect::<Vec<_>>();
            let [edge] = matching.as_slice() else {
                return Err(planner_error(
                    "checked-IH retained worker does not have exactly one realized transfer edge",
                ));
            };
            let definition = AbiUnitDefinition::ClosureBody {
                defining_origin: callee,
                provenance,
            };
            let (parameters, captures) = declared_arity(plane, sources, definition)?;
            realized.push(RealizedRecursorWorker {
                closure_origin: callee,
                body_occurrence,
                planned_node: edge.to,
                provenance,
                parameters,
                captures,
            });
            callee = body_occurrence;
        }
        for worker in realized {
            if !identities.insert((worker.closure_origin, worker.body_occurrence)) {
                return Err(planner_error(
                    "checked-IH retained worker obligation was issued twice",
                ));
            }
            workers.push(worker);
        }
    }
    Ok(workers)
}

/// The capture-run layout of a closure-argument specialization's entry: for
/// each static argument, in `record.arguments` stored order, the capture
/// ordinal its run starts at, and the ordinal one past the last run. Runs are
/// appended after `first`, the source's own captures (Declaration scope) or
/// its retained captures (capturing-closure scope), each starting where the
/// previous one ends. This is the only copy of that arithmetic: the ABI
/// installer and the continuation projection of a static formal both read it.
pub(super) fn closure_argument_capture_runs(
    record: &super::closure_arguments::PlannedClosureArgumentSpecialization,
    first: u32,
) -> Result<(Vec<u32>, u32), CraneliftBackendError> {
    let mut starts = Vec::with_capacity(record.arguments.len());
    let mut next = first;
    for argument in &record.arguments {
        starts.push(next);
        next = next.checked_add(argument.captures)
            .ok_or_else(|| planner_capacity_error("closure argument capture count exhausted"))?;
    }
    Ok((starts, next))
}

/// Clone the source body's entry contract, removing static formal positions
/// from its parameter prefix and appending each lexical capture run. Retain
/// source capture carriers verbatim (a declaration can have seed captures).
pub(super) fn install_closure_argument_abi(
    abi: &mut AbiPlane,
    specializations: &[super::closure_arguments::PlannedClosureArgumentSpecialization],
) -> Result<(), CraneliftBackendError> {
    for record in specializations {
        let base = abi.descriptors.get(record.original_owner.0 as usize).ok_or_else(|| {
            planner_error("closure argument source has no callable declaration ABI")
        })?;
        let start = abi.slots.len();
        let mut slots = Vec::new();
        let (parameters, captures) = match record.scope {
            super::closure_arguments::ClosureArgumentScope::Declaration => {
                if !matches!(base.definition, AbiUnitDefinition::CallableDeclaration { declaration_origin, .. }
                    if declaration_origin == record.declaration_origin)
                {
                    return Err(planner_error("closure argument source ABI names the wrong declaration"));
                }
                // Raw by design: a closure-argument descriptor built from its base declaration, not emitted under any owner.
                let parameters = base.raw_header.raw().parameters.checked_sub(u32::try_from(record.arguments.len())
                    .map_err(|_| planner_capacity_error("closure argument count exhausted"))?)
                    .ok_or_else(|| planner_error("closure argument count exceeds declaration arity"))?;
                let own_captures = base.raw_header.raw().captures;
                let (_, captures) = closure_argument_capture_runs(record, own_captures)?;
                slots.extend((0..parameters).map(|ordinal| slot(AbiSlotKind::Parameter, AbiCarrier::ValueWord, ordinal)));
                slots.extend(slot_slice(&abi.slots, base.slots)?.iter().copied().filter(|slot| slot.kind == AbiSlotKind::Capture));
                slots.extend((own_captures..captures).map(|ordinal| slot(AbiSlotKind::Capture, AbiCarrier::ValueWord, ordinal)));
                (parameters, captures)
            }
            // A capturing closure keeps its parameters and its dynamic
            // captures in source order; each static capture slot is replaced
            // by the static argument's capture run, appended after them.
            super::closure_arguments::ClosureArgumentScope::CapturingClosure { retained, .. } => {
                if !matches!(base.definition, AbiUnitDefinition::ClosureBody {
                    defining_origin, provenance: AbiCaptureProvenance::Lexical,
                } if defining_origin == record.declaration_origin)
                {
                    return Err(planner_error("capturing closure worker source ABI names the wrong closure"));
                }
                let static_slots = record.arguments.iter().map(|argument| argument.position).collect::<Vec<_>>();
                let parameters = base.raw_header.raw().parameters;
                let base_slots = slot_slice(&abi.slots, base.slots)?;
                slots.extend(base_slots.iter().copied().filter(|slot| slot.kind == AbiSlotKind::Parameter));
                let mut ordinal = 0u32;
                for capture in base_slots.iter().filter(|slot| slot.kind == AbiSlotKind::Capture) {
                    if static_slots.contains(&capture.ordinal) {
                        continue;
                    }
                    slots.push(AbiSlot { ordinal, ..*capture });
                    ordinal += 1;
                }
                if ordinal as usize != retained
                    || base.raw_header.raw().captures.checked_sub(u32::try_from(static_slots.len())
                        .map_err(|_| planner_capacity_error("closure argument count exhausted"))?) != Some(ordinal)
                {
                    return Err(planner_error("capturing closure worker retained captures disagree with its source ABI"));
                }
                let (_, captures) = closure_argument_capture_runs(record, ordinal)?;
                slots.extend((ordinal..captures).map(|ordinal| slot(AbiSlotKind::Capture, AbiCarrier::ValueWord, ordinal)));
                (parameters, captures)
            }
        };
        slots.extend(CONVENTION_SLOTS.map(|(kind, carrier)| slot(kind, carrier, 0)));
        let function = PredeclaredFunctionId(u32::try_from(abi.descriptors.len() + abi.closure_argument_descriptors.len())
            .map_err(|_| planner_capacity_error("closure argument unit identity exhausted"))?);
        let descriptor = AbiDescriptor {
            function,
            planned_node: base.planned_node,
            body_occurrence: base.body_occurrence,
            definition: AbiUnitDefinition::ClosureArgumentSpecialization { specialization: record.id },
            raw_header: RawAbiHeader::new(frame_header(&slots, parameters, captures)?),
            slots: DenseRange {
                start: u32::try_from(start).map_err(|_| planner_capacity_error("closure argument ABI slot index exhausted"))?,
                len: u32::try_from(slots.len()).map_err(|_| planner_capacity_error("closure argument ABI slot range exhausted"))?,
            },
        };
        abi.slots.extend(slots);
        abi.closure_argument_descriptors.push(descriptor);
    }
    Ok(())
}

fn append_descriptor(
    abi: &mut AbiPlane,
    function: PredeclaredFunctionId,
    planned_node: StaticNodeId,
    body_occurrence: StaticOriginId,
    definition: AbiUnitDefinition,
    (parameters, captures): (u32, u32),
) -> Result<(), CraneliftBackendError> {
    let slot_start = abi.slots.len();
    push_slots(&mut abi.slots, definition, parameters, captures)?;
    let slots = DenseRange {
        start: u32::try_from(slot_start)
            .map_err(|_| planner_capacity_error("abi slot identity exhausted"))?,
        len: u32::try_from(abi.slots.len() - slot_start)
            .map_err(|_| planner_capacity_error("abi slot range exhausted"))?,
    };
    let header = frame_header(&abi.slots[slot_start..], parameters, captures)?;
    abi.descriptors.push(AbiDescriptor {
        function,
        planned_node,
        body_occurrence,
        definition,
        raw_header: RawAbiHeader::new(header),
        slots,
    });
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// **`RT-DECL-CLOSURE-PORT` `D2` causal control — the PRE-PORT defect.**
    ///
    /// Ignore the declaration-owner discriminator, so every `StaticBody` target
    /// classifies as an anonymous `ClosureBody` exactly as it did before `D2`.
    /// The positive owner assertion must go red under this.
    pub(super) static D2_IGNORE_DECLARATION_OWNERSHIP: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    /// **`RT-DECL-CLOSURE-PORT` `D2` causal control — the OPPOSITE defect.**
    ///
    /// Claim every `StaticBody` target is declaration-owned. ⭐ This is the
    /// control the positive assertion alone cannot catch: a derivation that
    /// simply answers `CallableDeclaration` for everything satisfies "the
    /// declaration's body is declaration-owned" and is still wrong. Only the
    /// anonymous-closure discriminator reds under it.
    pub(super) static D2_CLAIM_ALL_BODIES_DECLARATION_OWNED: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    /// **`RT-DECL-CLOSURE-PORT` `D3` causal control — the SILENT population
    /// shrink.**
    ///
    /// Restore `C4`'s pre-`D2` matching, where the imported-boundary check
    /// recognised `ClosureBody` alone. ⭐ This is the defect no green run can
    /// reveal: the exclusion keeps returning "no violation" for a population
    /// that no longer contains the declaration-owned units, so **every test
    /// stays green while `C4` is simply not enforced for them.** The only
    /// instrument that can see it is a program whose imported capture sits on a
    /// declaration-owned unit, asserted to be REFUSED.
    pub(super) static D3_C4_MATCHES_CLOSURE_BODY_ONLY: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    /// Isolates orthogonal test subjects from C4. The ordinary planner never
    /// disables C4; B2F's causal control and the all-expression source-layout
    /// control use this to test their own mechanisms independently.
    pub(super) static B2O_CHECK_DISABLE_C4: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    /// Compile-preserving D4 mutation: construction begins without the exact
    /// capacity preflight, so the first descriptor grows boundary storage.
    pub(super) static SKIP_CONTINUATION_ABI_PREFLIGHT: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn with_c4_disabled_for_independent_control<T>(
    run: impl FnOnce() -> T,
) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            B2O_CHECK_DISABLE_C4.with(|cell| cell.set(false));
        }
    }
    B2O_CHECK_DISABLE_C4.with(|cell| cell.set(true));
    let _reset = Reset;
    run()
}

/// Installs the complete Slice 1 population as dormant continuation ABI.
///
/// The four backing vectors are reserved to their exact closed populations
/// before the first descriptor is constructed. Capacity growth while appending
/// any descriptor is therefore an observable allocation on the per-boundary
/// path and is refused by D4. The descriptor validator below uses only borrowed
/// slices and the shared offset fold, so its successful path allocates nothing.
pub(super) fn install_continuation_specialization_abi(
    abi: &mut AbiPlane,
    specializations: &[PlannedContinuationSpecialization],
) -> Result<(), CraneliftBackendError> {
    if !abi.continuation_descriptors.is_empty()
        || !abi.continuation_slots.is_empty()
        || !abi.continuation_inputs.is_empty()
        || !abi.continuation_affinities.is_empty()
    {
        return Err(planner_error(
            "continuation ABI may be installed exactly once",
        ));
    }

    let mut slot_count = 0usize;
    let mut input_count = 0usize;
    let mut affinity_count = 0usize;
    for specialization in specializations {
        let parameters = usize::try_from(specialization.key.ordinary_parameters)
            .map_err(|_| planner_capacity_error("continuation ABI parameter count exhausted"))?;
        slot_count = slot_count
            .checked_add(parameters)
            .and_then(|count| count.checked_add(specialization.key.continuation_inputs.len()))
            .and_then(|count| count.checked_add(CONVENTION_SLOTS.len()))
            .ok_or_else(|| planner_capacity_error("continuation ABI slot population exhausted"))?;
        input_count = input_count
            .checked_add(specialization.key.continuation_inputs.len())
            .ok_or_else(|| planner_capacity_error("continuation ABI input population exhausted"))?;
        for projection in &specialization.key.continuation_inputs {
            affinity_count = affinity_count
                .checked_add(projection.referent_affinity.len())
                .ok_or_else(|| {
                    planner_capacity_error("continuation ABI affinity population exhausted")
                })?;
        }
    }

    #[cfg(test)]
    let skip_preflight = SKIP_CONTINUATION_ABI_PREFLIGHT.with(std::cell::Cell::get);
    #[cfg(not(test))]
    let skip_preflight = false;
    if !skip_preflight {
        abi.continuation_descriptors
            .try_reserve_exact(specializations.len())
            .map_err(|_| planner_capacity_error("continuation ABI descriptor allocation failed"))?;
        abi.continuation_slots
            .try_reserve_exact(slot_count)
            .map_err(|_| planner_capacity_error("continuation ABI slot allocation failed"))?;
        abi.continuation_inputs
            .try_reserve_exact(input_count)
            .map_err(|_| planner_capacity_error("continuation ABI input allocation failed"))?;
        abi.continuation_affinities
            .try_reserve_exact(affinity_count)
            .map_err(|_| planner_capacity_error("continuation ABI affinity allocation failed"))?;
    }

    for specialization in specializations {
        let capacities = (
            abi.continuation_descriptors.capacity(),
            abi.continuation_slots.capacity(),
            abi.continuation_inputs.capacity(),
            abi.continuation_affinities.capacity(),
        );
        append_continuation_descriptor(abi, specialization)?;
        if capacities
            != (
                abi.continuation_descriptors.capacity(),
                abi.continuation_slots.capacity(),
                abi.continuation_inputs.capacity(),
                abi.continuation_affinities.capacity(),
            )
        {
            return Err(planner_error(
                "continuation ABI descriptor construction allocated after preflight",
            ));
        }
    }

    abi.validate_continuation_specializations(specializations)
}

fn append_continuation_descriptor(
    abi: &mut AbiPlane,
    specialization: &PlannedContinuationSpecialization,
) -> Result<(), CraneliftBackendError> {
    let expected_id =
        ContinuationSpecializationId(u32::try_from(abi.continuation_descriptors.len()).map_err(
            |_| planner_capacity_error("continuation ABI descriptor identity exhausted"),
        )?);
    if specialization.id != expected_id {
        return Err(planner_error(
            "continuation ABI descriptor identity is not positional",
        ));
    }

    let slot_start = abi.continuation_slots.len();
    for ordinal in 0..specialization.key.ordinary_parameters {
        abi.continuation_slots
            .push(slot(AbiSlotKind::Parameter, AbiCarrier::ValueWord, ordinal));
    }

    let input_start = abi.continuation_inputs.len();
    for (position, projection) in specialization.key.continuation_inputs.iter().enumerate() {
        let ordinal = u32::try_from(position)
            .map_err(|_| planner_capacity_error("continuation ABI input ordinal exhausted"))?;
        if projection.ordinal != ordinal
            || projection.ordinary_abi_position
                != specialization
                    .key
                    .ordinary_parameters
                    .checked_add(ordinal)
                    .ok_or_else(|| planner_capacity_error("continuation ABI position exhausted"))?
        {
            return Err(planner_error(
                "continuation ABI input is not positional in the planner projection",
            ));
        }
        let affinity_start = abi.continuation_affinities.len();
        abi.continuation_affinities
            .extend_from_slice(&projection.referent_affinity);
        let referent_affinity = DenseRange {
            start: u32::try_from(affinity_start).map_err(|_| {
                planner_capacity_error("continuation ABI affinity identity exhausted")
            })?,
            len: u32::try_from(projection.referent_affinity.len())
                .map_err(|_| planner_capacity_error("continuation ABI affinity range exhausted"))?,
        };
        // `RT-CONTSRC-PRODUCER-LOCAL` `D3a` — this plane records the provenance
        // owner WITH its coordinate domain, so both domains are recordable and
        // neither is expressible as the other.
        abi.continuation_inputs.push(AbiContinuationInputAuthority {
            ordinal,
            provenance: AbiContinuationInputProvenance::of(projection.coordinate),
            referent_affinity,
        });
        abi.continuation_slots.push(AbiSlot {
            kind: AbiSlotKind::Capture,
            carrier: projection.carrier,
            ownership: projection.ownership,
            storage_owner: projection.storage_owner,
            width_bytes: projection.carrier.width_bytes(),
            align_bytes: projection.carrier.align_bytes(),
            ordinal,
        });
    }
    for (kind, carrier) in CONVENTION_SLOTS {
        abi.continuation_slots.push(slot(kind, carrier, 0));
    }

    let slots = DenseRange {
        start: u32::try_from(slot_start)
            .map_err(|_| planner_capacity_error("continuation ABI slot identity exhausted"))?,
        len: u32::try_from(abi.continuation_slots.len() - slot_start)
            .map_err(|_| planner_capacity_error("continuation ABI slot range exhausted"))?,
    };
    let inputs = DenseRange {
        start: u32::try_from(input_start)
            .map_err(|_| planner_capacity_error("continuation ABI input identity exhausted"))?,
        len: u32::try_from(abi.continuation_inputs.len() - input_start)
            .map_err(|_| planner_capacity_error("continuation ABI input range exhausted"))?,
    };
    let captures = u32::try_from(specialization.key.continuation_inputs.len())
        .map_err(|_| planner_capacity_error("continuation ABI capture count exhausted"))?;
    let header = frame_header(
        &abi.continuation_slots[slot_start..],
        specialization.key.ordinary_parameters,
        captures,
    )?;
    abi.continuation_descriptors
        .push(AbiContinuationDescriptor {
            definition: AbiUnitDefinition::ContinuationSpecialization {
                specialization: specialization.id,
            },
            header,
            slots,
            inputs,
        });
    Ok(())
}

/// **`RT-DECL-CLOSURE-PORT` `D5a` — install the generated contexts' ABI.**
///
/// Same discipline as [`install_continuation_specialization_abi`]: the arenas
/// are reserved to their exact closed populations before the first descriptor is
/// built, and any capacity growth while appending is refused rather than
/// tolerated, so descriptor construction stays allocation-free.
///
/// The slot run per context is `[Parameter x parameters]
/// ++ [Capture x enclosing continuation inputs] ++ CONVENTION_SLOTS` — the same
/// layout order every other frame in the plane uses, which is what lets the
/// context's body walk its slots with the identical
/// "parameters then captures, in order" rule an ordinary unit body uses.
pub(super) fn install_continuation_context_abi(
    abi: &mut AbiPlane,
    contexts: &[PlannedContinuationContext],
) -> Result<(), CraneliftBackendError> {
    if !abi.context_descriptors.is_empty()
        || !abi.context_slots.is_empty()
        || !abi.context_inputs.is_empty()
        || !abi.context_affinities.is_empty()
    {
        return Err(planner_error(
            "generated context ABI may be installed exactly once",
        ));
    }

    let mut slot_count = 0usize;
    let mut input_count = 0usize;
    let mut affinity_count = 0usize;
    for context in contexts {
        let parameters = usize::try_from(context.parameters()).map_err(|_| {
            planner_capacity_error("generated context ABI parameter count exhausted")
        })?;
        slot_count = slot_count
            .checked_add(parameters)
            .and_then(|count| count.checked_add(context.captures().len()))
            .and_then(|count| count.checked_add(CONVENTION_SLOTS.len()))
            .ok_or_else(|| {
                planner_capacity_error("generated context ABI slot population exhausted")
            })?;
        input_count = input_count
            .checked_add(context.captures().len())
            .ok_or_else(|| {
                planner_capacity_error("generated context ABI input population exhausted")
            })?;
        for projection in context.captures() {
            affinity_count = affinity_count
                .checked_add(projection.referent_affinity.len())
                .ok_or_else(|| {
                    planner_capacity_error(
                        "generated context ABI affinity population exhausted",
                    )
                })?;
        }
    }

    abi.context_descriptors
        .try_reserve_exact(contexts.len())
        .map_err(|_| planner_capacity_error("generated context ABI descriptor allocation failed"))?;
    abi.context_slots
        .try_reserve_exact(slot_count)
        .map_err(|_| planner_capacity_error("generated context ABI slot allocation failed"))?;
    abi.context_inputs
        .try_reserve_exact(input_count)
        .map_err(|_| planner_capacity_error("generated context ABI input allocation failed"))?;
    abi.context_affinities
        .try_reserve_exact(affinity_count)
        .map_err(|_| planner_capacity_error("generated context ABI affinity allocation failed"))?;

    for context in contexts {
        let capacities = (
            abi.context_descriptors.capacity(),
            abi.context_slots.capacity(),
            abi.context_inputs.capacity(),
            abi.context_affinities.capacity(),
        );
        append_continuation_context_descriptor(abi, context)?;
        if capacities
            != (
                abi.context_descriptors.capacity(),
                abi.context_slots.capacity(),
                abi.context_inputs.capacity(),
                abi.context_affinities.capacity(),
            )
        {
            return Err(planner_error(
                "generated context ABI descriptor construction allocated after preflight",
            ));
        }
    }
    Ok(())
}

fn append_continuation_context_descriptor(
    abi: &mut AbiPlane,
    context: &PlannedContinuationContext,
) -> Result<(), CraneliftBackendError> {
    let expected_id = ContinuationContextId::from_position(abi.context_descriptors.len())?;
    if context.id() != expected_id {
        return Err(planner_error(
            "generated context ABI descriptor identity is not positional",
        ));
    }

    let slot_start = abi.context_slots.len();
    for ordinal in 0..context.parameters() {
        abi.context_slots
            .push(slot(AbiSlotKind::Parameter, AbiCarrier::ValueWord, ordinal));
    }

    let input_start = abi.context_inputs.len();
    for (position, projection) in context.captures().iter().enumerate() {
        let ordinal = u32::try_from(position).map_err(|_| {
            planner_capacity_error("generated context ABI input ordinal exhausted")
        })?;
        // The context's capture run IS the enclosing specialization's ordered
        // continuation-input projection, so a projection that is not dense in
        // its own ordinal would silently reorder the values this context exists
        // to keep live.
        if projection.ordinal != ordinal {
            return Err(planner_error(
                "a generated context capture is not positional in the enclosing specialization's \
                 input projection",
            ));
        }
        let affinity_start = abi.context_affinities.len();
        abi.context_affinities
            .extend_from_slice(&projection.referent_affinity);
        let referent_affinity = DenseRange {
            start: u32::try_from(affinity_start).map_err(|_| {
                planner_capacity_error("generated context ABI affinity identity exhausted")
            })?,
            len: u32::try_from(projection.referent_affinity.len()).map_err(|_| {
                planner_capacity_error("generated context ABI affinity range exhausted")
            })?,
        };
        // `RT-CONTSRC-PRODUCER-LOCAL` `D3a` — same domain-preserving provenance
        // as the specialization plane above.
        abi.context_inputs.push(AbiContinuationInputAuthority {
            ordinal,
            // ⚠ ROOT provenance, retained unchanged. The context makes the value
            // *available*; it does not become its origin. That is why this is
            // the coordinate's own provenance and never this context's id.
            provenance: AbiContinuationInputProvenance::of(projection.coordinate),
            referent_affinity,
        });
        abi.context_slots.push(AbiSlot {
            kind: AbiSlotKind::Capture,
            carrier: projection.carrier,
            ownership: projection.ownership,
            storage_owner: projection.storage_owner,
            width_bytes: projection.carrier.width_bytes(),
            align_bytes: projection.carrier.align_bytes(),
            ordinal,
        });
    }
    for (kind, carrier) in CONVENTION_SLOTS {
        abi.context_slots.push(slot(kind, carrier, 0));
    }

    let slots = DenseRange {
        start: u32::try_from(slot_start).map_err(|_| {
            planner_capacity_error("generated context ABI slot identity exhausted")
        })?,
        len: u32::try_from(abi.context_slots.len() - slot_start).map_err(|_| {
            planner_capacity_error("generated context ABI slot range exhausted")
        })?,
    };
    let inputs = DenseRange {
        start: u32::try_from(input_start).map_err(|_| {
            planner_capacity_error("generated context ABI input identity exhausted")
        })?,
        len: u32::try_from(abi.context_inputs.len() - input_start).map_err(|_| {
            planner_capacity_error("generated context ABI input range exhausted")
        })?,
    };
    let captures = u32::try_from(context.captures().len())
        .map_err(|_| planner_capacity_error("generated context ABI capture count exhausted"))?;
    let header = frame_header(
        &abi.context_slots[slot_start..],
        context.parameters(),
        captures,
    )?;
    abi.context_descriptors
        .push(AbiContinuationContextDescriptor {
            context: context.id(),
            header,
            slots,
            inputs,
        });
    Ok(())
}

/// **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` `AC-4` — the carriers a fused
/// region's projected input run may carry, decided ONE input at a time.**
///
/// `AC-4` asks for a property of the *emitted definition*, not of a projection
/// that happened to contain no activation. This is where that property is
/// enforced, because this is the seat that decides what the generated
/// definition's frame declares: a carrier admitted here becomes a slot in the
/// fused frame, and a carrier refused here has no lane into it at all.
///
/// **Exhaustive with no wildcard, no default, and no fallback.** A seventh
/// [`AbiCarrier`] must be assigned an arm here before it compiles. That is the
/// difference between a gate that stays correct as the carrier vocabulary grows
/// and one that silently admits whatever is added next — and the activation
/// carriers below are exactly the ones a future addition would most resemble.
///
/// **The three refused carriers are the activation's own words.**
/// `CONVENTION_SLOTS` gives *every* frame a `ResultWord`, a `ControlWord` and a
/// `TrapWord` as its local tail, so "no activation in a slot" cannot be the
/// claim — every frame has all three and always will. The claim `AC-4` needs is
/// narrower and is the one enforced here: **no activation carrier in the
/// projected input run**, which is the run whose values cross into the fused
/// definition from outside. `StoreHandle` is refused on the same footing: a
/// store handle is the persistent lane, and a fused region exports only
/// closure-free final data.
///
/// **MEASURED:** every projected input's carrier is `ValueWord` or
/// `GroundValueCarrier`.
/// **CLAIMED:** no activation, cursor, selection or unwind state enters the
/// generated definition's slot, carrier or parameter lanes from outside.
/// **THE GAP:** this pins the **input run**. The fused frame's own convention
/// tail still carries the three activation words, and must — they are what the
/// region's local activation is written into. What this forbids is one arriving
/// as an *input*, which is the only direction by which activation state could
/// cross the boundary the ruling's stop condition names.
/// **`D2f` — visible to the parent planning module, because preflight re-reads
/// it.** The installer applies this gate before a slot is inserted; the region
/// claim's preflight applies the identical gate again before any definition
/// exists. Two readings of one function, never two spellings of one rule.
pub(super) fn fusion_input_carrier_admissibility(
    carrier: AbiCarrier,
    ordinal: u32,
) -> Result<(), CraneliftBackendError> {
    match carrier {
        AbiCarrier::ValueWord | AbiCarrier::GroundValueCarrier => Ok(()),
        // The ordinal is named in both refusals rather than dropped: with a
        // multi-input run, "some input is inadmissible" does not say which, and
        // the decision is per input.
        AbiCarrier::ResultWord | AbiCarrier::ControlWord | AbiCarrier::TrapWord => {
            Err(planner_error(format!(
                "static continuation fusion input {ordinal} names an activation carrier \
                 ({carrier:?}); a fused region's activation is local to it, so an activation word \
                 arriving as an input would carry activation state across the boundary this class \
                 forbids"
            )))
        }
        AbiCarrier::StoreHandle => Err(planner_error(format!(
            "static continuation fusion input {ordinal} names a persistent store handle; a fused \
             region exports only closure-free final data and takes no durable lane as an input"
        ))),
    }
}

/// **`D2f` Deliverables 1 and 4 — install the fused regions' generated-definition
/// ABI.**
///
/// Same discipline as [`install_continuation_specialization_abi`] and
/// [`install_continuation_context_abi`], and deliberately not a looser one: the
/// four arenas are reserved to their exact closed populations before the first
/// descriptor is built, capacity growth while appending is refused rather than
/// tolerated, and the identity is required to be positional in its own arena.
///
/// **Installed at the post-planner scope, unlike its two siblings.** Both of
/// those install inside the planner's own finalize, where their planned
/// population already exists. A fusion's population is a function of the static
/// transition plan **and** the oriented plan, and the planner holds only the
/// first — so this installer is called from the one production site where both
/// are authoritative. That is a difference in *when*, not in what is checked.
pub(super) fn install_static_continuation_fusion_abi(
    abi: &mut AbiPlane,
    fusions: &[PlannedStaticContinuationFusionAbi<'_>],
) -> Result<(), CraneliftBackendError> {
    if !abi.fusion_descriptors.is_empty()
        || !abi.fusion_slots.is_empty()
        || !abi.fusion_inputs.is_empty()
        || !abi.fusion_affinities.is_empty()
    {
        return Err(planner_error(
            "static continuation fusion ABI may be installed exactly once",
        ));
    }

    let mut slot_count = 0usize;
    let mut input_count = 0usize;
    let mut affinity_count = 0usize;
    for fusion in fusions {
        let parameters = usize::try_from(fusion.producer_parameters).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI parameter count exhausted")
        })?;
        slot_count = slot_count
            .checked_add(parameters)
            .and_then(|count| count.checked_add(fusion.continuation_inputs.len()))
            .and_then(|count| count.checked_add(CONVENTION_SLOTS.len()))
            .ok_or_else(|| {
                planner_capacity_error("static continuation fusion ABI slot population exhausted")
            })?;
        input_count = input_count
            .checked_add(fusion.continuation_inputs.len())
            .ok_or_else(|| {
                planner_capacity_error("static continuation fusion ABI input population exhausted")
            })?;
        for projection in fusion.continuation_inputs {
            affinity_count = affinity_count
                .checked_add(projection.referent_affinity.len())
                .ok_or_else(|| {
                    planner_capacity_error(
                        "static continuation fusion ABI affinity population exhausted",
                    )
                })?;
        }
    }

    abi.fusion_descriptors
        .try_reserve_exact(fusions.len())
        .map_err(|_| {
            planner_capacity_error("static continuation fusion ABI descriptor allocation failed")
        })?;
    abi.fusion_slots.try_reserve_exact(slot_count).map_err(|_| {
        planner_capacity_error("static continuation fusion ABI slot allocation failed")
    })?;
    abi.fusion_inputs
        .try_reserve_exact(input_count)
        .map_err(|_| {
            planner_capacity_error("static continuation fusion ABI input allocation failed")
        })?;
    abi.fusion_affinities
        .try_reserve_exact(affinity_count)
        .map_err(|_| {
            planner_capacity_error("static continuation fusion ABI affinity allocation failed")
        })?;

    for fusion in fusions {
        let capacities = (
            abi.fusion_descriptors.capacity(),
            abi.fusion_slots.capacity(),
            abi.fusion_inputs.capacity(),
            abi.fusion_affinities.capacity(),
        );
        append_static_continuation_fusion_descriptor(abi, fusion)?;
        if capacities
            != (
                abi.fusion_descriptors.capacity(),
                abi.fusion_slots.capacity(),
                abi.fusion_inputs.capacity(),
                abi.fusion_affinities.capacity(),
            )
        {
            return Err(planner_error(
                "static continuation fusion ABI descriptor construction allocated after preflight",
            ));
        }
    }
    Ok(())
}

fn append_static_continuation_fusion_descriptor(
    abi: &mut AbiPlane,
    fusion: &PlannedStaticContinuationFusionAbi<'_>,
) -> Result<(), CraneliftBackendError> {
    // Constructed positionally here exactly as the specialization installer
    // constructs its own id: this module is a descendant of the module that owns
    // the newtype, so the check compares the planner's issued identity against
    // this arena's ordinal rather than minting a public constructor for it.
    let expected_id = StaticContinuationFusionId(
        u32::try_from(abi.fusion_descriptors.len()).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI descriptor identity exhausted")
        })?,
    );
    if fusion.id != expected_id {
        return Err(planner_error(
            "static continuation fusion ABI descriptor identity is not positional",
        ));
    }

    let slot_start = abi.fusion_slots.len();
    for ordinal in 0..fusion.producer_parameters {
        abi.fusion_slots
            .push(slot(AbiSlotKind::Parameter, AbiCarrier::ValueWord, ordinal));
    }

    let input_start = abi.fusion_inputs.len();
    for (position, projection) in fusion.continuation_inputs.iter().enumerate() {
        let ordinal = u32::try_from(position).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI input ordinal exhausted")
        })?;
        // **There is deliberately no positionality check here, and the
        // asymmetry with the two sibling installers is real rather than an
        // omission.** Each of those receives a projection carrying its own
        // `ordinal` (and, for a specialization, its `ordinary_abi_position`), so
        // it can compare the planner's declared position against the arena's and
        // refuse a disagreement. A `ContinuationSourceSlotAuthority` declares no
        // ordinal: the key's `continuation_inputs` run is ordered **by
        // construction**, and its order is its identity. The ordinal below is
        // therefore *assigned* here, with nothing independent to compare it to,
        // and a check written anyway would compare this loop's counter with
        // itself.
        //
        // `D2j` pinned the members of that run rather than only its length,
        // which is what makes assigning position from it sound.
        //
        // `AC-4`, per input and before the slot exists. Placed ahead of every
        // push so a refused run leaves no partial frame behind.
        fusion_input_carrier_admissibility(projection.carrier, ordinal)?;
        let affinity_start = abi.fusion_affinities.len();
        abi.fusion_affinities
            .extend_from_slice(&projection.referent_affinity);
        let referent_affinity = DenseRange {
            start: u32::try_from(affinity_start).map_err(|_| {
                planner_capacity_error("static continuation fusion ABI affinity identity exhausted")
            })?,
            len: u32::try_from(projection.referent_affinity.len()).map_err(|_| {
                planner_capacity_error("static continuation fusion ABI affinity range exhausted")
            })?,
        };
        abi.fusion_inputs.push(AbiContinuationInputAuthority {
            ordinal,
            // ROOT provenance, retained unchanged, as both sibling planes do:
            // the fused region makes the value available to the suffix; it does
            // not become its origin.
            provenance: AbiContinuationInputProvenance::of(projection.coordinate),
            referent_affinity,
        });
        abi.fusion_slots.push(AbiSlot {
            kind: AbiSlotKind::Capture,
            carrier: projection.carrier,
            ownership: projection.ownership,
            storage_owner: projection.storage_owner,
            width_bytes: projection.carrier.width_bytes(),
            align_bytes: projection.carrier.align_bytes(),
            ordinal,
        });
    }
    for (kind, carrier) in CONVENTION_SLOTS {
        abi.fusion_slots.push(slot(kind, carrier, 0));
    }

    let slots = DenseRange {
        start: u32::try_from(slot_start).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI slot identity exhausted")
        })?,
        len: u32::try_from(abi.fusion_slots.len() - slot_start).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI slot range exhausted")
        })?,
    };
    let inputs = DenseRange {
        start: u32::try_from(input_start).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI input identity exhausted")
        })?,
        len: u32::try_from(abi.fusion_inputs.len() - input_start).map_err(|_| {
            planner_capacity_error("static continuation fusion ABI input range exhausted")
        })?,
    };
    let captures = u32::try_from(fusion.continuation_inputs.len()).map_err(|_| {
        planner_capacity_error("static continuation fusion ABI capture count exhausted")
    })?;
    let header = frame_header(
        &abi.fusion_slots[slot_start..],
        fusion.producer_parameters,
        captures,
    )?;
    abi.fusion_descriptors
        .push(AbiStaticContinuationFusionDescriptor {
            definition: AbiUnitDefinition::StaticContinuationFusion { fusion: fusion.id },
            header,
            slots,
            inputs,
        });
    Ok(())
}

/// **`C4` — cross-module values at unit boundaries are a checked exclusion.**
///
/// This is deliberately per-unit, not a whole-plan search for imported mentions.
/// Every unit's own result is checked, and each lexical capture is followed
/// through the established in-program `If`/`Let` producer relation. An imported
/// declaration that reaches either boundary fails before emission with the
/// existing dependency-linking unsupported result.
///
/// Checked-Ken erasure represents a real outer binding captured by a lambda as a
/// bare `Var`. B2F measures that capture at a genuine `ValueWord` boundary and
/// establishes it is representable, so this checker deliberately accepts the
/// `Var` rather than tracing through its enclosing binding. Resolving the import
/// itself is the separate dependency-linking capability; rejecting every `Var`
/// capture or every plan containing an import would be strictly over-strong.
fn reject_imported_unit_boundary_values(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    definitions: &[AbiUnitDefinition],
) -> Result<(), CraneliftBackendError> {
    #[cfg(test)]
    if B2O_CHECK_DISABLE_C4.with(std::cell::Cell::get) {
        return Ok(());
    }
    for (function, definition) in plane.functions.iter().zip(definitions) {
        // Every function unit has a Result slot, independently of whether its
        // definition is closure-shaped.
        require_representable_producers(plane, sources, function.body_occurrence)?;

        // A callable declaration unit captures exactly as an anonymous closure
        // body does, so both closure-shaped definition arms share this route.
        #[cfg(test)]
        let recognised = if D3_C4_MATCHES_CLOSURE_BODY_ONLY.with(std::cell::Cell::get) {
            match *definition {
                AbiUnitDefinition::ClosureBody {
                    defining_origin,
                    provenance,
                } => Some((defining_origin, provenance)),
                _ => None,
            }
        } else {
            definition.closure_shaped_captures()
        };
        #[cfg(not(test))]
        let recognised = definition.closure_shaped_captures();
        let Some((defining_origin, provenance)) = recognised else {
            continue;
        };
        if provenance != AbiCaptureProvenance::Lexical {
            continue;
        }
        for capture in lexical_capture_origins(plane, defining_origin)? {
            require_representable_producers(plane, sources, capture)?;
        }
    }
    Ok(())
}

/// The origins of a lexical closure's capture children.
///
/// A `LexicalClosure` occurrence's positional children are `[body, captures..]`
/// (`static_transition.rs:884` pushes the body first, then the capture
/// occurrences), so the captures are children `1..`.
fn lexical_capture_origins(
    plane: &SemanticPlane,
    defining_origin: StaticOriginId,
) -> Result<Vec<StaticOriginId>, CraneliftBackendError> {
    let descriptor = plane
        .descriptors
        .get(defining_origin.0 as usize)
        .ok_or_else(|| planner_error("defining occurrence has no semantic descriptor"))?;
    let program = plane
        .programs
        .get(descriptor.program.0 as usize)
        .ok_or_else(|| planner_error("defining occurrence names an unknown semantic program"))?;
    let records = plane
        .records
        .get(program.records.start as usize..range_end(program.records)?)
        .ok_or_else(|| planner_error("semantic program record range is outside the plane"))?;
    let [record] = records else {
        return Err(planner_error(
            "defining occurrence's program does not hold exactly one record",
        ));
    };
    let children = plane
        .child_origins
        .get(record.child_origins.start as usize..range_end(record.child_origins)?)
        .ok_or_else(|| planner_error("semantic child-origin range is outside the plane"))?;
    let [_body, captures @ ..] = children else {
        return Err(planner_error(
            "lexical closure occurrence has no body child origin",
        ));
    };
    Ok(captures.to_vec())
}

/// The carrier an occurrence's result travels in.
///
/// ⛔ Exhaustive over both source kinds with **no `_ =>` arm**. A new
/// `RuntimeExprShape` or `TransitionKind` must state its carrier explicitly; it
/// cannot inherit `ValueWord` by omission, which is how an unrepresentable
/// construct would otherwise acquire a representation silently.
pub(super) fn result_carrier(
    source: SemanticSourceKind,
) -> Result<AbiCarrier, CraneliftBackendError> {
    Ok(match source {
        SemanticSourceKind::Expression(shape) => match shape {
            RuntimeExprShape::ImportedDeclarationRef => {
                // The one unrepresentable shape, and the reason `B2R` scopes to
                // the complete **intra-module** callable bundle.
                return Err(unsupported(LoweringCause::Fragment,
                    "ImportedDeclarationRef",
                    "imported declaration requires dependency linking, so it receives no callable \
                     descriptor in the intra-module representation contract",
                ));
            }
            RuntimeExprShape::CheckedBracketFinalizer
            | RuntimeExprShape::CheckedJoinSite
            | RuntimeExprShape::CheckedSubcontinuationFrame
            | RuntimeExprShape::CheckedRecursiveInvocation
            | RuntimeExprShape::CheckedComputationalIHSlots
            | RuntimeExprShape::CheckedComputationalIHInvocation
            | RuntimeExprShape::Value
            | RuntimeExprShape::Var
            | RuntimeExprShape::Let
            | RuntimeExprShape::If
            | RuntimeExprShape::PrimitiveCall
            | RuntimeExprShape::Construct
            | RuntimeExprShape::Match
            | RuntimeExprShape::ComputationalMatch
            | RuntimeExprShape::Record
            | RuntimeExprShape::Project
            | RuntimeExprShape::Closure
            | RuntimeExprShape::LexicalClosure
            | RuntimeExprShape::DeclarationRef
            | RuntimeExprShape::Call
            | RuntimeExprShape::Effect => AbiCarrier::ValueWord,
            RuntimeExprShape::Trap => AbiCarrier::TrapWord,
        },
        SemanticSourceKind::Control(transition) => match transition {
            TransitionKind::TrapTerminal => AbiCarrier::TrapWord,
            TransitionKind::Terminal
            | TransitionKind::ClosureBody
            | TransitionKind::ProducerTail
            | TransitionKind::CompletedTail => AbiCarrier::ResultWord,
            TransitionKind::Evaluate
            | TransitionKind::Sequence
            | TransitionKind::Branch
            | TransitionKind::CaseTest
            | TransitionKind::ProducerWrapper
            | TransitionKind::SourceReturnResume => AbiCarrier::ControlWord,
        },
    })
}

/// Classifies every function unit into its definition arm, from the graph.
///
/// ⛔ **Derived, never hand-authored.** A unit is a `ClosureBody` iff its seed is
/// the target of a `StaticBody` edge, and a `SchedulingEntry` iff its seed is in
/// `entries`. `B2O` already validates those two classes are disjoint and cover
/// the partition; this function re-derives the classification rather than
/// trusting it, and a seed that is **neither** or **both** is a named planner
/// error instead of a defaulted arm.
///
/// **`RT-DECL-CLOSURE-PORT` `D2`** splits the `StaticBody`-target class in two,
/// again from the graph and not from a list: a body whose defining occurrence is
/// a **transparent declaration's** planned occurrence is that declaration's own
/// callable unit ([`AbiUnitDefinition::CallableDeclaration`]); every other body
/// stays an anonymous [`AbiUnitDefinition::ClosureBody`].
///
/// ⛔ The discriminator is `declaration_origins` — the planner's
/// `declaration_occurrences`, which is populated only by the one loop that plans
/// transparent declarations. It is **not** a source-origin whitelist and not a
/// syntactic test on the body, both of which §4's prohibitions forbid.
fn unit_definitions(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    edges: &[StaticEdge],
    entries: &[StaticNodeId],
    declaration_origins: &BTreeSet<StaticOriginId>,
    root_entry: StaticNodeId,
    root_ingress: AbiRootIngress,
) -> Result<Vec<AbiUnitDefinition>, CraneliftBackendError> {
    // One pass over the edges rather than one per unit: the classification is
    // O(nodes + edges), not O(units × edges).
    let mut body_edge_from = vec![None; plane.descriptors.len()];
    for edge in edges {
        if edge.kind != EdgeKind::StaticBody {
            continue;
        }
        let slot = body_edge_from
            .get_mut(edge.to.0 as usize)
            .ok_or_else(|| planner_error("static body edge target is outside the planned nodes"))?;
        if slot.replace(edge.from).is_some() {
            return Err(planner_error(
                "function unit seed has more than one defining static body edge",
            ));
        }
    }
    let mut is_entry_node = vec![false; plane.descriptors.len()];
    for entry in entries {
        let slot = is_entry_node
            .get_mut(entry.0 as usize)
            .ok_or_else(|| planner_error("scheduling entry is outside the planned nodes"))?;
        *slot = true;
    }

    let mut definitions = Vec::with_capacity(plane.functions.len());
    for function in &plane.functions {
        let index = function.planned_node.0 as usize;
        let is_entry = *is_entry_node
            .get(index)
            .ok_or_else(|| planner_error("function unit seed is outside the planned nodes"))?;
        let body_edge = body_edge_from
            .get(index)
            .copied()
            .ok_or_else(|| planner_error("function unit seed is outside the planned nodes"))?;
        let definition = match (is_entry, body_edge) {
            (true, None) => AbiUnitDefinition::SchedulingEntry {
                ingress: if function.planned_node == root_entry {
                    match root_ingress {
                        AbiRootIngress::Value => AbiSchedulingIngress::Empty,
                        AbiRootIngress::Process => AbiSchedulingIngress::ProcessPair,
                        AbiRootIngress::Arguments(count) => AbiSchedulingIngress::Arguments(count),
                    }
                } else {
                    AbiSchedulingIngress::Empty
                },
            },
            (false, Some(from)) => {
                let defining_origin = StaticOriginId(from.0);
                let seed = source_for(sources, defining_origin)?;
                let provenance = closure_provenance(seed.source)?;
                // `D2`: the same graph position, split by **who owns the
                // defining occurrence**. A transparent declaration's planned
                // occurrence owns a callable declaration unit; anything else
                // owns an anonymous closure body.
                #[cfg(test)]
                let declaration_owned = !D2_IGNORE_DECLARATION_OWNERSHIP
                    .with(std::cell::Cell::get)
                    && (D2_CLAIM_ALL_BODIES_DECLARATION_OWNED.with(std::cell::Cell::get)
                        || declaration_origins.contains(&defining_origin));
                #[cfg(not(test))]
                let declaration_owned = declaration_origins.contains(&defining_origin);
                if declaration_owned {
                    AbiUnitDefinition::CallableDeclaration {
                        declaration_origin: defining_origin,
                        provenance,
                    }
                } else {
                    AbiUnitDefinition::ClosureBody {
                        defining_origin,
                        provenance,
                    }
                }
            }
            (true, Some(_)) => {
                return Err(planner_error(
                    "function unit seed is both a scheduling entry and a static body target",
                ));
            }
            (false, None) => {
                return Err(planner_error(
                    "function unit seed is neither a scheduling entry nor a static body target",
                ));
            }
        };
        definitions.push(definition);
    }
    Ok(definitions)
}

/// **`D3` — the provenance of a defining closure occurrence.**
///
/// ⛔ Read off `SemanticSourceKind`, which is planner data. A `StaticBody`
/// edge whose source is not a closure occurrence is a graph the planner did not
/// build, and is a named error rather than a defaulted provenance.
fn closure_provenance(
    source: SemanticSourceKind,
) -> Result<AbiCaptureProvenance, CraneliftBackendError> {
    match source {
        SemanticSourceKind::Expression(RuntimeExprShape::Closure) => Ok(AbiCaptureProvenance::Seed),
        SemanticSourceKind::Expression(RuntimeExprShape::LexicalClosure) => {
            Ok(AbiCaptureProvenance::Lexical)
        }
        SemanticSourceKind::Expression(_) | SemanticSourceKind::Control(_) => Err(planner_error(
            "static body edge source is not a closure occurrence",
        )),
    }
}

/// A unit's declared parameter and capture counts.
///
/// ⭐ **`C1` lives here.** The counts come from the **defining occurrence's own
/// declaration** — its `ParamName` atoms and its recorded `capture_slots` — and
/// from nothing else. No suffix of any caller's environment is consulted, so
/// caller depth cannot reach these numbers.
///
/// A `SchedulingEntry` unit declares nothing: the root and a transparent
/// declaration take no parameters and capture nothing.
fn declared_arity(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    definition: AbiUnitDefinition,
) -> Result<(u32, u32), CraneliftBackendError> {
    // `D2`: a callable declaration unit's arity comes from its own defining
    // closure occurrence, exactly as a closure body's does — the parameters and
    // captures are the declaration's callable identity.
    let defining_origin = match definition {
        AbiUnitDefinition::ClosureBody {
            defining_origin, ..
        }
        | AbiUnitDefinition::CallableDeclaration {
            declaration_origin: defining_origin,
            ..
        } => defining_origin,
        AbiUnitDefinition::SchedulingEntry { ingress } => {
            return Ok(match ingress {
                AbiSchedulingIngress::Empty => (0, 0),
                AbiSchedulingIngress::Arguments(count) => (count, 0),
                AbiSchedulingIngress::ProcessPair => (
                    u32::try_from(AbiProcessParameter::ALL.len())
                        .map_err(|_| planner_capacity_error("process ingress arity exhausted"))?,
                    0,
                ),
            });
        }
        AbiUnitDefinition::ClosureArgumentSpecialization { .. }
        | AbiUnitDefinition::ContinuationSpecialization { .. } => {
            return Err(planner_error(
                "continuation specialization arity requires its exact planner projection",
            ));
        }
        // `D2f`: a static continuation fusion's arity is the generated
        // definition's — the ordinary producer operands plus the projected
        // suffix inputs — and the emitter that fixes it does not exist yet.
        // Refusing keeps the number the emitter's to supply; a default here
        // would be a shape invented for a class nothing constructs.
        AbiUnitDefinition::StaticContinuationFusion { .. } => {
            return Err(planner_error(
                "static continuation fusion arity requires its generated definition, which \
                 this increment does not emit",
            ));
        }
    };

    let seed = source_for(sources, defining_origin)?;
    let descriptor = plane
        .descriptors
        .get(defining_origin.0 as usize)
        .ok_or_else(|| planner_error("defining occurrence has no semantic descriptor"))?;
    let layout = plane
        .capture_layouts
        .get(descriptor.capture_layout.0 as usize)
        .ok_or_else(|| planner_error("defining occurrence has no capture layout"))?;

    // The recorded layout and the source seed must agree on the capture count.
    // They are written by different code paths, so a disagreement is a real
    // detector rather than a restatement.
    if layout.slots.len != seed.capture_slots {
        return Err(planner_error(
            "capture layout slot count disagrees with its occurrence's declared captures",
        ));
    }

    let (parameters, _) = occurrence_atom_counts(plane, defining_origin)?;
    Ok((parameters, seed.capture_slots))
}

/// One occurrence's own non-child semantic atoms.
///
/// ⛔ Shared by `declared_arity` and `occurrence_atom_counts` so the two cannot
/// disagree about which atoms belong to an occurrence — a disagreement neither
/// would detect, since each would simply be reading its own answer.
fn occurrence_operands<'plane>(
    plane: &'plane SemanticPlane,
    origin: StaticOriginId,
) -> Result<&'plane [SemanticOperandElement], CraneliftBackendError> {
    let descriptor = plane
        .descriptors
        .get(origin.0 as usize)
        .ok_or_else(|| planner_error("defining occurrence has no semantic descriptor"))?;
    let program = plane
        .programs
        .get(descriptor.program.0 as usize)
        .ok_or_else(|| planner_error("defining occurrence names an unknown semantic program"))?;
    let records = plane
        .records
        .get(program.records.start as usize..range_end(program.records)?)
        .ok_or_else(|| planner_error("semantic program record range is outside the plane"))?;
    let [record] = records else {
        return Err(planner_error(
            "defining occurrence's program does not hold exactly one record",
        ));
    };
    plane
        .operands
        .get(record.operands.start as usize..range_end(record.operands)?)
        .ok_or_else(|| planner_error("semantic operand range is outside the plane"))
}

/// Lays one unit's slot run: parameters, then captures, then the fixed
/// convention slots, in that order.
fn push_slots(
    slots: &mut Vec<AbiSlot>,
    definition: AbiUnitDefinition,
    parameters: u32,
    captures: u32,
) -> Result<(), CraneliftBackendError> {
    for ordinal in 0..parameters {
        slots.push(slot(AbiSlotKind::Parameter, AbiCarrier::ValueWord, ordinal));
    }

    // ⛔ The capture carrier is a function of **provenance**, never of a value.
    // A `SchedulingEntry` has no captures at all, so its carrier question does
    // not arise rather than being answered with a default.
    let capture_carrier = match definition {
        AbiUnitDefinition::SchedulingEntry { .. } => {
            if captures != 0 {
                return Err(planner_error(
                    "scheduling entry unit declares captures, which it cannot have",
                ));
            }
            None
        }
        // `D2`: same carrier rule, same provenance question — a callable
        // declaration unit's captures are carried exactly as a closure body's.
        AbiUnitDefinition::ClosureBody { provenance, .. }
        | AbiUnitDefinition::CallableDeclaration { provenance, .. } => Some(provenance.carrier()),
        AbiUnitDefinition::ClosureArgumentSpecialization { .. }
        | AbiUnitDefinition::ContinuationSpecialization { .. } => {
            return Err(planner_error(
                "continuation specialization slots require their exact planner projection",
            ));
        }
        // `D2f`: the fusion class declares no captures, but the question this
        // match answers is which carrier its capture run would take — and that
        // is the emitter's projection. `None` would read as "no captures, carry
        // on"; refusing says the run is not yet decided.
        AbiUnitDefinition::StaticContinuationFusion { .. } => {
            return Err(planner_error(
                "static continuation fusion slots require its generated definition's \
                 projection, which this increment does not emit",
            ));
        }
    };
    if let Some(carrier) = capture_carrier {
        for ordinal in 0..captures {
            slots.push(slot(AbiSlotKind::Capture, carrier, ordinal));
        }
    }

    for (kind, carrier) in CONVENTION_SLOTS {
        slots.push(slot(kind, carrier, 0));
    }
    Ok(())
}

/// **`D7` — the capture slot a unit of this provenance MUST declare at
/// `ordinal`, projected from the authority that lays it.**
///
/// ⭐ **This exists so the consumer-side capture-contract gate has no policy of
/// its own.** The gate must reject a descriptor whose capture slot disagrees on
/// carrier, ownership, storage owner, width, alignment or ordinal — and the only
/// sound way to know what it should have been is to ask the same function
/// [`push_slots`] asked. Re-deriving those six fields in the lowering would be a
/// second authority on the capture ABI, and the two could drift silently in
/// exactly the direction a gate is supposed to catch.
///
/// ⛔ Mints nothing and widens nothing: it is [`slot`] applied to
/// [`AbiCaptureProvenance::carrier`], which is where both facts already live.
pub(in crate::cranelift_backend) const fn expected_capture_slot(
    provenance: AbiCaptureProvenance,
    ordinal: u32,
) -> AbiSlot {
    slot(AbiSlotKind::Capture, provenance.carrier(), ordinal)
}

const fn slot(kind: AbiSlotKind, carrier: AbiCarrier, ordinal: u32) -> AbiSlot {
    AbiSlot {
        kind,
        carrier,
        ownership: carrier.ownership(),
        storage_owner: carrier.storage_owner(),
        width_bytes: carrier.width_bytes(),
        align_bytes: carrier.align_bytes(),
        ordinal,
    }
}

/// **`RT-FNSPLIT-B2F` `D2` — each slot's byte offset in its unit's frame, and
/// the frame's total size, from ONE walk.**
///
/// ⭐ **This exists so the emitter cannot own a second layout derivation.**
/// `B2F` has to know where a slot sits in order to load or store it, and
/// `AbiSlot` records a width but no offset. The obvious repair — let the
/// emitter prefix-sum the widths itself — would put the same arithmetic in two
/// files, where the two can disagree and only a test would notice. ⛔ Instead
/// the walk lives here once, [`frame_header`] totals *through* it, and the
/// emitter reads it. **A divergence is then unrepresentable rather than
/// merely untested.**
///
/// ⚠ There is no inter-slot padding, and that is a *consequence*, not an
/// assumption: `AbiCarrier::width_bytes` and `align_bytes` are `8` for every
/// variant, so each offset is already a multiple of every slot's alignment.
/// ⛔ Do not read this as a licence to assume 8 — if a future carrier is
/// narrower, this walk is the one place that has to learn about padding, which
/// is exactly why it is one place.
pub(in crate::cranelift_backend) fn slot_offsets(
    slots: &[AbiSlot],
) -> Result<(Vec<u32>, u32), CraneliftBackendError> {
    let mut offsets = Vec::with_capacity(slots.len());
    let frame_bytes = walk_slot_offsets(slots, |offset| offsets.push(offset))?;
    Ok((offsets, frame_bytes))
}

/// The single offset/size walk shared by the emitted offset vector and the
/// allocation-free descriptor header derivation.
fn walk_slot_offsets(
    slots: &[AbiSlot],
    mut observe: impl FnMut(u32),
) -> Result<u32, CraneliftBackendError> {
    let mut frame_bytes = 0u32;
    for slot in slots {
        observe(frame_bytes);
        frame_bytes = frame_bytes
            .checked_add(u32::from(slot.width_bytes))
            .ok_or_else(|| planner_capacity_error("abi frame size exhausted"))?;
    }
    Ok(frame_bytes)
}

/// Derives the frame header from the laid slot run.
fn frame_header(
    slots: &[AbiSlot],
    parameters: u32,
    captures: u32,
) -> Result<AbiFrameHeader, CraneliftBackendError> {
    // ⛔ The total comes from the same offset walk as `slot_offsets`, not from a
    // second sum. The continuation descriptor uses the no-observer form so its
    // validation path allocates no temporary offset vector.
    let frame_bytes = walk_slot_offsets(slots, |_| {})?;
    let mut align_bytes = 1u16;
    for slot in slots {
        align_bytes = align_bytes.max(slot.align_bytes);
    }
    Ok(AbiFrameHeader {
        parameters,
        captures,
        frame_bytes,
        align_bytes,
    })
}

// ─── RT-FNSPLIT-B2F AC-11 — per-transfer representability, at the EMITTED slots ─

/// The deepest value-flow chain the producer walk will follow before failing
/// closed.
///
/// ⛔ The origin graph is a tree of positional children, so this cannot be hit
/// by a cycle. It is a capacity guard: exceeding it **rejects**, because a walk
/// that gave up and returned "representable" would be a fail-open default, and
/// a fail-open default is the exact defect the amended `AC-2` was ruled on.
const MAX_PRODUCER_DEPTH: usize = 64;

/// **`AC-11` — every boundary transfer `B2F` emits is representable, established
/// HERE rather than inherited from `C4`.**
///
/// `C4` now uses this same `producers_of` relation for each unit's own result and
/// its in-program lexical capture expressions. That checking-layer exclusion is
/// not a substitute for this emission-boundary proof: this function walks the
/// descriptors and exact slot runs the selected emitter will consume, including
/// the fixed protocol carriers C4 does not inspect.
///
/// A checked-Ken lambda captures an enclosing binding as a bare `Var`. The
/// durable positive control measures that its closure slot is a `ValueWord`, so
/// accepting the `Var` here is the representability result rather than a gap.
/// The imported producer's later dependency-linking refusal is a separate native
/// capability and does not turn this boundary carrier into an invalid one.
///
/// ⛔ **And it runs BEFORE any unit is declared or defined** (clause 3): its call
/// site in `compile_expr_into_module` precedes `declare_unit_bundle`, so no path
/// can treat `AbiPlane::validate`, `C4`, or descriptor existence as a substitute
/// for it.
///
/// **MEASURED:** for every emitted unit, the value-flow producers reaching its
/// `Capture` slots and its `Result` slot all have an admitted carrier; and its
/// `Control` / `Trap` / `Store` slots carry exactly the fixed protocol carrier.
/// **CLAIMED:** every transfer this node emits is representable.
/// **THE GAP:** ⛔ stated as a partition in `producers_of` below — the
/// pass-through relation covers `If` and `Let`, and a `Match` arm is **not**
/// traced.
pub(super) fn validate_emitted_transfers(
    plane: &SemanticPlane,
    nodes: &[StaticNode],
    sources_in: &[SemanticSourceSeed],
    descriptors: &[AbiDescriptor],
    slots: &[AbiSlot],
) -> Result<(), CraneliftBackendError> {
    // ⛔ The seeds must be POSITIONED before `source_for` can index them: it
    // resolves an origin by position and rejects a seed whose recorded origin is
    // not its own index. `build_abi_plane` does the same conversion at its own
    // entry, and skipping it here produced a planner error on every plan with
    // more than a trivial source order -- the failure was loud, but only because
    // `source_for` refuses to guess.
    let sources = &positioned_sources(nodes, sources_in)?;
    for descriptor in descriptors {
        let run = slot_slice(slots, descriptor.slots)?;
        for slot in run {
            match slot.kind {
                // ⭐ Clause 2. Protocol slots are **protocol-produced**, not the
                // result of any source expression, so `result_carrier` is the
                // wrong instrument for them and the AC says so. The expected
                // carrier is written out here rather than read back from
                // `AbiSlotKind`, so this compares two independent statements
                // instead of one statement with itself.
                AbiSlotKind::Control => require_protocol_carrier(slot, AbiCarrier::ControlWord)?,
                AbiSlotKind::Trap => require_protocol_carrier(slot, AbiCarrier::TrapWord)?,
                AbiSlotKind::Store => require_protocol_carrier(slot, AbiCarrier::StoreHandle)?,
                // ⚠ **The emitted population of parameter-argument transfers is
                // EMPTY**, and that is stated rather than passed over: an
                // argument is supplied by a **call site**, and `D4`'s call edges
                // are not emitted yet. ⛔ A vacuous pass is recorded as vacuous —
                // when `S5` emits call edges, each argument's producer joins this
                // walk, and until then there is nothing to trace.
                AbiSlotKind::Parameter => {}
                // Source-valued. Both are traced below, per unit rather than per
                // slot, because a capture's origin comes from the defining
                // occurrence and the result's from the unit's own.
                AbiSlotKind::Capture | AbiSlotKind::Result => {}
            }
        }

        // The unit's own result, independently checked at the emission boundary.
        require_representable_producers(plane, sources, descriptor.body_occurrence)?;

        // Each capture, traced through the admitted in-program wrappers rather
        // than read off the child's own top-level shape.
        if let AbiUnitDefinition::ClosureBody {
            defining_origin,
            provenance,
        } = descriptor.definition
        {
            // ⚠ The **seed** provenance cannot carry an imported value at all:
            // its captures resolve to a `RuntimeGroundValue`, closed at six
            // variants none of which is a declaration reference. The asymmetry
            // is stated rather than left to look like coverage.
            if provenance == AbiCaptureProvenance::Lexical {
                for capture in lexical_capture_origins(plane, defining_origin)? {
                    require_representable_producers(plane, sources, capture)?;
                }
            }
        }
    }
    Ok(())
}

/// A protocol slot must carry exactly the carrier the ABI fixes for its role.
fn require_protocol_carrier(
    slot: &AbiSlot,
    expected: AbiCarrier,
) -> Result<(), CraneliftBackendError> {
    if slot.carrier != expected {
        return Err(planner_error(
            "a protocol slot does not carry the fixed carrier its role declares",
        ));
    }
    Ok(())
}

/// Every value-flow producer reaching `origin` must have an admitted carrier.
fn require_representable_producers(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    origin: StaticOriginId,
) -> Result<(), CraneliftBackendError> {
    for producer in producers_of(plane, sources, origin, 0)? {
        let seed = source_for(sources, producer)?;
        result_carrier(seed.source)?;
    }
    Ok(())
}

/// The set of occurrences whose value can actually **reach** `origin`'s slot.
///
/// ⭐ **The whole content of `AC-11` clause 1 is that this is not the identity
/// function.** Checking `origin`'s own top-level shape is what `C4` does, and a
/// binder-free wrapper defeats it.
///
/// ⛔ **NOT CLAIMED, as a partition with its discriminator.** The pass-through
/// relation below covers `If` and `Let`, whose positional child layout is
/// measured (`If` = `[cond, then, else]`, `Let` = `[value, body]`). ⚠ **A
/// `Match` or `ComputationalMatch` arm is NOT traced** — its case bodies are
/// derived through `case_body_occurrence` rather than `child_occurrence`, and I
/// have not established that they land in `plane.child_origins` at the positions
/// this walk would read. ⇒ **The discriminator: does the value reach the slot
/// through a match arm?** If yes, only the match occurrence's own carrier is
/// checked and the arm is not. ⛔ That is a stated residual, not a covered case,
/// and widening it needs the case-body origin layout established first — over-
/// reading those positions would reject representable programs.
fn producers_of(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    origin: StaticOriginId,
    depth: usize,
) -> Result<Vec<StaticOriginId>, CraneliftBackendError> {
    if depth > MAX_PRODUCER_DEPTH {
        return Err(planner_capacity_error(
            "value-flow producer chain is deeper than the walk admits",
        ));
    }
    let seed = source_for(sources, origin)?;
    let SemanticSourceKind::Expression(shape) = seed.source else {
        // A transition-kind source is protocol-produced, not a source
        // expression; it is its own producer.
        return Ok(vec![origin]);
    };
    // ⛔ The pass-through set is an ALLOW-LIST of relations, not a deny-list of
    // shapes: an unrecognised shape is treated as its own producer and still has
    // its carrier checked, so a new `RuntimeExprShape` cannot acquire a
    // pass-through it was never given.
    let forwarded: &[usize] = match shape {
        // `[cond, then, else]` -- the value is one of the two branches, and
        // neither introduces a binder. This is the Architect's named
        // discriminator, `If { Bool(true), imported, imported }`.
        RuntimeExprShape::If => &[1, 2],
        // `[value, body]` -- the value that flows out is the body's.
        RuntimeExprShape::Let => &[1],
        _ => &[],
    };
    if forwarded.is_empty() {
        return Ok(vec![origin]);
    }
    let children = child_origins_of(plane, origin)?;
    let mut producers = Vec::new();
    for index in forwarded {
        let Some(child) = children.get(*index) else {
            // ⛔ Fails closed. A shape declared pass-through whose children are
            // not where its layout says they are means the two disagree, and
            // treating the occurrence as its own producer here would silently
            // restore exactly the top-level-shape check this walk replaces.
            return Err(planner_error(
                "a pass-through occurrence lacks the child its layout declares",
            ));
        };
        producers.extend(producers_of(plane, sources, *child, depth + 1)?);
    }
    Ok(producers)
}

/// One occurrence's positional syntax-child origins.
fn child_origins_of(
    plane: &SemanticPlane,
    origin: StaticOriginId,
) -> Result<Vec<StaticOriginId>, CraneliftBackendError> {
    let descriptor = plane
        .descriptors
        .get(origin.0 as usize)
        .ok_or_else(|| planner_error("occurrence has no semantic descriptor"))?;
    let program = plane
        .programs
        .get(descriptor.program.0 as usize)
        .ok_or_else(|| planner_error("occurrence names an unknown semantic program"))?;
    let records = plane
        .records
        .get(program.records.start as usize..range_end(program.records)?)
        .ok_or_else(|| planner_error("semantic program record range is outside the plane"))?;
    let [record] = records else {
        return Err(planner_error(
            "occurrence's program does not hold exactly one record",
        ));
    };
    Ok(plane
        .child_origins
        .get(record.child_origins.start as usize..range_end(record.child_origins)?)
        .ok_or_else(|| planner_error("semantic child-origin range is outside the plane"))?
        .to_vec())
}

fn source_for(
    sources: &[SemanticSourceSeed],
    origin: StaticOriginId,
) -> Result<SemanticSourceSeed, CraneliftBackendError> {
    let seed = sources
        .get(origin.0 as usize)
        .ok_or_else(|| planner_error("static origin is outside the planner's source seeds"))?;
    if seed.origin != origin {
        return Err(planner_error(
            "source seed origin is not its preallocated positional identity",
        ));
    }
    Ok(*seed)
}

fn slot_slice(slots: &[AbiSlot], range: DenseRange) -> Result<&[AbiSlot], CraneliftBackendError> {
    slots
        .get(range.start as usize..range_end(range)?)
        .ok_or_else(|| planner_error("abi slot range is outside the plane"))
}

fn continuation_input_slice(
    inputs: &[AbiContinuationInputAuthority],
    range: DenseRange,
) -> Result<&[AbiContinuationInputAuthority], CraneliftBackendError> {
    inputs
        .get(range.start as usize..range_end(range)?)
        .ok_or_else(|| planner_error("continuation ABI input range is outside the plane"))
}

fn continuation_affinity_slice(
    affinities: &[BoundaryReferentOwner],
    range: DenseRange,
) -> Result<&[BoundaryReferentOwner], CraneliftBackendError> {
    affinities
        .get(range.start as usize..range_end(range)?)
        .ok_or_else(|| planner_error("continuation ABI affinity range is outside the plane"))
}

impl AbiPlane {
    /// D1-D3: the dormant descriptor population is an exact projection of the
    /// planner-interned units, and every authority axis is re-compared before a
    /// later slice may expose a caller.
    ///
    /// The successful path allocates no collection: all comparisons are over
    /// already-preflighted dense slices, and header size uses the shared
    /// allocation-free offset fold.
    pub(super) fn validate_continuation_specializations(
        &self,
        specializations: &[PlannedContinuationSpecialization],
    ) -> Result<(), CraneliftBackendError> {
        if self.continuation_descriptors.len() != specializations.len() {
            return Err(planner_error(
                "continuation ABI descriptor population is not exact",
            ));
        }

        let mut next_slot = 0usize;
        let mut next_input = 0usize;
        let mut next_affinity = 0usize;
        for (index, (descriptor, specialization)) in self
            .continuation_descriptors
            .iter()
            .zip(specializations)
            .enumerate()
        {
            let expected_id = ContinuationSpecializationId(u32::try_from(index).map_err(|_| {
                planner_capacity_error("continuation ABI descriptor identity exhausted")
            })?);
            if specialization.id != expected_id
                || descriptor.definition
                    != (AbiUnitDefinition::ContinuationSpecialization {
                        specialization: expected_id,
                    })
            {
                return Err(planner_error(
                    "continuation ABI definition disagrees with its interned identity",
                ));
            }
            if descriptor.slots.start as usize != next_slot
                || descriptor.inputs.start as usize != next_input
            {
                return Err(planner_error(
                    "continuation ABI descriptor ranges are not dense and positional",
                ));
            }

            let slots = slot_slice(&self.continuation_slots, descriptor.slots)?;
            let inputs = continuation_input_slice(&self.continuation_inputs, descriptor.inputs)?;
            let captures = u32::try_from(specialization.key.continuation_inputs.len())
                .map_err(|_| planner_capacity_error("continuation ABI capture count exhausted"))?;
            let expected_slot_count = usize::try_from(specialization.key.ordinary_parameters)
                .map_err(|_| planner_capacity_error("continuation ABI parameter count exhausted"))?
                .checked_add(specialization.key.continuation_inputs.len())
                .and_then(|count| count.checked_add(CONVENTION_SLOTS.len()))
                .ok_or_else(|| planner_capacity_error("continuation ABI slot count exhausted"))?;
            if slots.len() != expected_slot_count || inputs.len() != captures as usize {
                return Err(planner_error(
                    "continuation ABI slot population is not parameters plus captures plus convention",
                ));
            }

            for ordinal in 0..specialization.key.ordinary_parameters {
                let actual = slots
                    .get(ordinal as usize)
                    .ok_or_else(|| planner_error("continuation ABI lacks an ordinary parameter"))?;
                if *actual != slot(AbiSlotKind::Parameter, AbiCarrier::ValueWord, ordinal) {
                    return Err(planner_error(
                        "continuation ABI ordinary parameter slot is not exact",
                    ));
                }
            }

            let parameter_count =
                usize::try_from(specialization.key.ordinary_parameters).map_err(|_| {
                    planner_capacity_error("continuation ABI parameter count exhausted")
                })?;
            for (position, (projection, authority)) in specialization
                .key
                .continuation_inputs
                .iter()
                .zip(inputs)
                .enumerate()
            {
                let ordinal = u32::try_from(position).map_err(|_| {
                    planner_capacity_error("continuation ABI input ordinal exhausted")
                })?;
                // `RT-CONTSRC-PRODUCER-LOCAL` `D3a` — re-derive the provenance
                // from the planner projection and compare the COMPLETE tagged
                // value. ⛔ Not the owner alone: comparing owners would accept
                // an entry-ABI authority standing in for a producer-local one
                // in the same owner, which is exactly the substitution the tag
                // exists to refuse.
                if authority.ordinal != ordinal
                    || authority.provenance
                        != AbiContinuationInputProvenance::of(projection.coordinate)
                {
                    return Err(planner_error(
                        "continuation ABI input provenance disagrees with the planner projection",
                    ));
                }
                if authority.referent_affinity.start as usize != next_affinity {
                    return Err(planner_error(
                        "continuation ABI affinity ranges are not dense and positional",
                    ));
                }
                let affinity = continuation_affinity_slice(
                    &self.continuation_affinities,
                    authority.referent_affinity,
                )?;
                if affinity != projection.referent_affinity.as_slice() {
                    return Err(planner_error(
                        "continuation ABI input referent affinity disagrees with the planner projection",
                    ));
                }
                next_affinity = next_affinity.checked_add(affinity.len()).ok_or_else(|| {
                    planner_capacity_error("continuation ABI affinity population exhausted")
                })?;

                let actual = slots.get(parameter_count + position).ok_or_else(|| {
                    planner_error("continuation ABI lacks a projected capture slot")
                })?;
                if actual.kind != AbiSlotKind::Capture
                    || actual.ordinal != ordinal
                    || actual.carrier != projection.carrier
                    || actual.width_bytes != projection.carrier.width_bytes()
                    || actual.align_bytes != projection.carrier.align_bytes()
                {
                    return Err(planner_error(
                        "continuation ABI input carrier layout disagrees with the planner projection",
                    ));
                }
                if actual.ownership != projection.ownership
                    || actual.storage_owner != projection.storage_owner
                {
                    return Err(planner_error(
                        "continuation ABI input lifetime disagrees with the planner projection",
                    ));
                }
            }

            let convention_start = parameter_count.checked_add(inputs.len()).ok_or_else(|| {
                planner_capacity_error("continuation ABI convention offset exhausted")
            })?;
            for (position, (kind, carrier)) in CONVENTION_SLOTS.iter().copied().enumerate() {
                if slots.get(convention_start + position) != Some(&slot(kind, carrier, 0)) {
                    return Err(planner_error(
                        "continuation ABI convention slot run is not exact",
                    ));
                }
            }

            let derived = frame_header(slots, specialization.key.ordinary_parameters, captures)?;
            if descriptor.header != derived {
                return Err(planner_error(
                    "continuation ABI frame header is not derived from its slot run",
                ));
            }
            next_slot = next_slot.checked_add(slots.len()).ok_or_else(|| {
                planner_capacity_error("continuation ABI slot population exhausted")
            })?;
            next_input = next_input.checked_add(inputs.len()).ok_or_else(|| {
                planner_capacity_error("continuation ABI input population exhausted")
            })?;
        }

        if next_slot != self.continuation_slots.len()
            || next_input != self.continuation_inputs.len()
            || next_affinity != self.continuation_affinities.len()
        {
            return Err(planner_error(
                "continuation ABI contains material outside its descriptor population",
            ));
        }
        Ok(())
    }
}

impl AbiPlane {
    /// **`D5` — the fail-closed pre-emission validator.**
    ///
    /// ⛔ Deliberately **not** one composite check. A single "the ABI is fine"
    /// assertion is discharged by any one of its conjuncts holding, so the
    /// mutations `AC-1`–`AC-5` require would be indistinguishable from each
    /// other. Each law below has its own named failure.
    ///
    /// Everything the builder derived is **re-derived here and compared**. That
    /// is what makes a corrupted descriptor a planner error rather than a
    /// plausible wrong answer — a validator that only re-read what the builder
    /// wrote would be checking its own output against itself.
    ///
    /// ⛔ Failure is a planner error **before emission**. There is no fallback to
    /// the old specializer after partial emission, because nothing here emits at
    /// all.
    pub(super) fn validate(
        &self,
        plane: &SemanticPlane,
        nodes: &[StaticNode],
        sources: &[SemanticSourceSeed],
        edges: &[StaticEdge],
        entries: &[StaticNodeId],
        declaration_origins: &BTreeSet<StaticOriginId>,
        root_entry: StaticNodeId,
        root_ingress: AbiRootIngress,
    ) -> Result<(), CraneliftBackendError> {
        let sources = positioned_sources(nodes, sources)?;
        let sources = sources.as_slice();

        let realized_workers = realized_recursor_workers(plane, sources, edges)?;
        let expected_descriptors = plane
            .functions
            .len()
            .checked_add(realized_workers.len())
            .ok_or_else(|| planner_capacity_error("abi descriptor population exhausted"))?;
        // `AC-1`, direction 1 — every function unit has exactly one descriptor,
        // followed by every checked-IH dual-realization worker obligation.
        if self.descriptors.len() != expected_descriptors {
            return Err(planner_error(
                "abi descriptor population is not exact for the function units and retained workers",
            ));
        }

        let definitions = unit_definitions(
            plane,
            sources,
            edges,
            entries,
            declaration_origins,
            root_entry,
            root_ingress,
        )?;

        for (ordinal, descriptor) in self
            .descriptors
            .iter()
            .take(plane.functions.len())
            .enumerate()
        {
            // `AC-1`, positional identity. The population equality above makes
            // `ordinal` an in-range function index; it already supplies both
            // population directions. What remains live here is a different law:
            // each descriptor must name the function at its own position and
            // repeat that function's exact seed and body occurrence.
            let function = &plane.functions[ordinal];
            let id = PredeclaredFunctionId(
                u32::try_from(ordinal)
                    .map_err(|_| planner_capacity_error("abi descriptor identity exhausted"))?,
            );
            if descriptor.function != id
                || descriptor.planned_node != function.planned_node
                || descriptor.body_occurrence != function.body_occurrence
            {
                return Err(planner_error(
                    "abi descriptor is not positional for its function unit",
                ));
            }

            // The definition arm is re-derived from the graph, not re-read.
            if descriptor.definition != definitions[ordinal] {
                return Err(planner_error(
                    "abi descriptor definition is not the unit's derived definition",
                ));
            }

            let (parameters, captures) = declared_arity(plane, sources, definitions[ordinal])?;
            // Raw by design: descriptor validation against its re-derivation, not emitted under any owner.
            if descriptor.raw_header.raw().parameters != parameters {
                return Err(planner_error(
                    "abi descriptor parameter count is not its origin's declared arity",
                ));
            }
            // `D5` — missing capture slots, and extra capture slots, each named.
            if descriptor.raw_header.raw().captures < captures {
                return Err(planner_error(
                    "abi descriptor is missing a declared capture slot",
                ));
            }
            if descriptor.raw_header.raw().captures > captures {
                return Err(planner_error(
                    "abi descriptor declares a capture slot its origin does not have",
                ));
            }

            let slots = slot_slice(&self.slots, descriptor.slots)?;

            // ⭐ `C1`/`AC-2` — **no implicit caller-environment tail.** A frame is
            // exactly its declared parameters, its declared captures, and the
            // fixed convention slots. Any additional slot is a suffix of
            // something the origin did not declare, which is the dependence on
            // caller depth this node exists to remove.
            let expected = (parameters as usize)
                .checked_add(captures as usize)
                .and_then(|total| total.checked_add(CONVENTION_SLOTS.len()))
                .ok_or_else(|| planner_capacity_error("abi frame slot count exhausted"))?;
            if slots.len() > expected {
                return Err(planner_error(
                    "abi frame carries an implicit caller-environment tail",
                ));
            }
            if slots.len() < expected {
                return Err(planner_error(
                    "abi frame is missing a declared or convention slot",
                ));
            }

            validate_slot_run(slots, parameters, captures, definitions[ordinal])?;

            // The header is derived from the slots, so it must agree with them.
            let derived = frame_header(slots, parameters, captures)?;
            if descriptor.raw_header.raw() != derived {
                return Err(planner_error(
                    "abi frame header is not derived from its own slot run",
                ));
            }
        }

        for (offset, (descriptor, worker)) in self
            .descriptors
            .iter()
            .skip(plane.functions.len())
            .zip(&realized_workers)
            .enumerate()
        {
            let ordinal = plane
                .functions
                .len()
                .checked_add(offset)
                .ok_or_else(|| planner_capacity_error("worker descriptor identity exhausted"))?;
            let expected_id = PredeclaredFunctionId(
                u32::try_from(ordinal)
                    .map_err(|_| planner_capacity_error("worker descriptor identity exhausted"))?,
            );
            let expected_definition = AbiUnitDefinition::ClosureBody {
                defining_origin: worker.closure_origin,
                provenance: worker.provenance,
            };
            if descriptor.function != expected_id
                || descriptor.planned_node != worker.planned_node
                || descriptor.body_occurrence != worker.body_occurrence
                || descriptor.definition != expected_definition
                || descriptor.raw_header.raw().parameters != worker.parameters
                || descriptor.raw_header.raw().captures != worker.captures
            {
                return Err(planner_error(
                    "retained checked-IH worker descriptor disagrees with its compiler-owned obligation",
                ));
            }
            let slots = slot_slice(&self.slots, descriptor.slots)?;
            validate_slot_run(
                slots,
                worker.parameters,
                worker.captures,
                expected_definition,
            )?;
            if descriptor.raw_header.raw()
                != frame_header(slots, worker.parameters, worker.captures)?
            {
                return Err(planner_error(
                    "retained checked-IH worker header is not derived from its slot run",
                ));
            }
            require_representable_producers(plane, sources, worker.body_occurrence)?;
            for capture in lexical_capture_origins(plane, worker.closure_origin)? {
                require_representable_producers(plane, sources, capture)?;
            }
        }

        reject_imported_unit_boundary_values(plane, sources, &definitions)?;
        self.validate_boundary_layouts(plane, sources, edges)?;
        self.validate_declaration_call_targets(plane, edges)?;
        Ok(())
    }

    /// **`RT-DECL-CLOSURE-PORT` `D4` — a `DeclarationCall` edge lands on one of
    /// exactly two unit classes.**
    ///
    /// The planner's selective retarget decides, per declaration, whether the
    /// call edge points at the zero-input scheduling entry or at the
    /// declaration-owned callable unit. This re-reads that decision **through a
    /// different derivation** — the edge's callee resolved to its ABI
    /// descriptor, against the descriptor's own
    /// [`AbiUnitDefinition`] — so a retarget that landed on an anonymous closure
    /// body or a continuation specialization is refused here rather than
    /// emitted.
    ///
    /// ⛔ Fails closed. There is no arm that tolerates an unrecognised
    /// definition: the two admissible classes are named, and everything else is
    /// an error. A `filter`-shaped check would have silently stopped covering
    /// the very nodes `D2` reclassified.
    fn validate_declaration_call_targets(
        &self,
        plane: &SemanticPlane,
        edges: &[StaticEdge],
    ) -> Result<(), CraneliftBackendError> {
        for (_caller, callee, _callee_origin, _call_site) in plane.declaration_call_edges(edges)? {
            let descriptor = self.descriptors.get(callee.0 as usize).ok_or_else(|| {
                planner_error("declaration call callee is not forward-declared in the abi plane")
            })?;
            match descriptor.definition {
                AbiUnitDefinition::SchedulingEntry { .. }
                | AbiUnitDefinition::CallableDeclaration { .. } => {}
                // `D2f`: a fusion region is reached through its redirected
                // producer edge and never as a declaration call target, so it
                // joins the arms already refused here.
                AbiUnitDefinition::ClosureBody { .. }
                | AbiUnitDefinition::ContinuationSpecialization { .. }
                | AbiUnitDefinition::ClosureArgumentSpecialization { .. }
                | AbiUnitDefinition::StaticContinuationFusion { .. } => {
                    return Err(planner_error(
                        "declaration call target is neither a scheduling entry nor a callable \
                         declaration unit",
                    ));
                }
            }
        }
        Ok(())
    }

    /// **`D5` — every dynamic edge agrees on caller/callee LAYOUT.**
    ///
    /// For each `StaticBody` boundary, the caller-side signature is compared
    /// against the callee descriptor **field by field and slot by slot** — kind,
    /// carrier, ownership, storage owner, width, alignment and ordinal — not
    /// merely that the boundary lands on the right frame.
    ///
    /// ⛔ Target identity is a *different* property and is checked elsewhere;
    /// conflating the two is the defect this method exists to repair.
    fn validate_boundary_layouts(
        &self,
        plane: &SemanticPlane,
        sources: &[SemanticSourceSeed],
        edges: &[StaticEdge],
    ) -> Result<(), CraneliftBackendError> {
        for signature in boundary_signatures(plane, sources, edges)? {
            let descriptor = self
                .descriptors
                .get(signature.callee.0 as usize)
                .ok_or_else(|| {
                    planner_error(
                        "static body edge callee is not forward-declared in the abi plane",
                    )
                })?;

            // The provenance the graph says, against the provenance the
            // descriptor recorded.
            //
            // ⭐ `RT-DECL-CLOSURE-PORT` `D2`: the callee of a `StaticBody` edge
            // is a closure body **or** a callable declaration unit — the port
            // reclassified some of these very nodes, and this layout agreement
            // must keep holding across that split. ⛔ The check is not relaxed
            // for the new arm: it compares the identical four axes (defining
            // occurrence, provenance, captures, parameters) against the same
            // caller-side signature.
            let Some((defining_origin, provenance)) =
                descriptor.definition.closure_shaped_captures()
            else {
                return Err(planner_error(
                    "static body edge callee is not a closure-body or callable-declaration unit",
                ));
            };
            if defining_origin != signature.defining_origin {
                return Err(planner_error(
                    "boundary signature and callee descriptor disagree on the defining occurrence",
                ));
            }
            if provenance != signature.provenance {
                return Err(planner_error(
                    "boundary signature and callee descriptor disagree on capture provenance",
                ));
            }

            // ⭐ The independent axis: the caller-side capture count against the
            // callee's declared capture slots.
            // Raw by design: boundary-layout validation of the callee descriptor, not emitted under any owner.
            if descriptor.raw_header.raw().captures != signature.captures {
                return Err(planner_error(
                    "boundary signature and callee descriptor disagree on the transferred capture \
                     count",
                ));
            }
            if descriptor.raw_header.raw().parameters != signature.parameters {
                return Err(planner_error(
                    "boundary signature and callee descriptor disagree on the transferred \
                     parameter count",
                ));
            }

            // The full transfer layout, slot by slot.
            let mut expected = Vec::new();
            push_slots(
                &mut expected,
                descriptor.definition,
                signature.parameters,
                signature.captures,
            )?;
            let actual = slot_slice(&self.slots, descriptor.slots)?;
            if actual != expected.as_slice() {
                return Err(planner_error(
                    "boundary signature and callee descriptor disagree on the transfer slot layout",
                ));
            }
        }
        Ok(())
    }
}

/// **`D5` — the per-boundary ABI reference, derived CALLER-side from the graph.**
///
/// ⛔ **An earlier revision of this node deleted its edge-agreement check and
/// claimed the property was enforced by composition: `B2O` gives
/// `functions[callee].planned_node == edge.to`, this plane gives
/// `descriptors[i].planned_node == functions[i].planned_node`, therefore
/// `descriptors[callee].planned_node == edge.to`. That conclusion is TRUE and it
/// is NOT layout agreement.** It establishes *target identity* — that the
/// boundary lands on the callee's frame entry — and says nothing about parameter
/// count, capture count, slot kinds, carriers, widths, alignment, ownership, or
/// storage owner on the transfer. Two frames can agree on which one is being
/// entered and disagree about every slot in it.
///
/// ⇒ What follows is the actual check: a **signature derived from the caller
/// side of the boundary**, compared field-by-field against the callee's
/// descriptor.
///
/// ⭐ **Why this is not tautological, stated per axis rather than in general:**
///
/// | axis | caller-side source | callee-side source | independent? |
/// |---|---|---|---|
/// | captures | the graph — capture **child origins** for a lexical closure, `CaptureSymbol` **atoms** for a seed closure | the recorded `capture_slots` field | ⭐ **yes** — different encodings, written by different code paths |
/// | provenance | the defining occurrence's `RuntimeExprShape` | the descriptor's recorded `AbiUnitDefinition` | ⭐ **yes** — derived vs recorded |
/// | parameters | `ParamName` atom count | `ParamName` atom count | ⚠ **no** — same source, so this axis is a consistency check, not corroboration |
///
/// ⚠ The parameter row is stated as a limitation rather than left to look like
/// coverage. It cannot disagree, and a reader must not count it as a third
/// independent witness.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub(super) struct AbiBoundarySignature {
    pub(super) edge: StaticEdgeId,
    pub(super) callee: PredeclaredFunctionId,
    pub(super) defining_origin: StaticOriginId,
    pub(super) provenance: AbiCaptureProvenance,
    pub(super) parameters: u32,
    pub(super) captures: u32,
}

/// Derives one boundary signature per `StaticBody` edge, from the graph alone.
fn boundary_signatures(
    plane: &SemanticPlane,
    sources: &[SemanticSourceSeed],
    edges: &[StaticEdge],
) -> Result<Vec<AbiBoundarySignature>, CraneliftBackendError> {
    let mut signatures = Vec::new();
    for edge in edges {
        if edge.kind != EdgeKind::StaticBody {
            continue;
        }
        let defining_origin = StaticOriginId(edge.from.0);
        let seed = source_for(sources, defining_origin)?;
        let provenance = closure_provenance(seed.source)?;

        let (parameters, capture_atoms) = occurrence_atom_counts(plane, defining_origin)?;
        // ⭐ The independent capture count, taken from the CALLER side.
        let captures = match provenance {
            // A lexical closure's captures are planned syntax children, laid out
            // after the body child.
            AbiCaptureProvenance::Lexical => u32::try_from(
                lexical_capture_origins(plane, defining_origin)?.len(),
            )
            .map_err(|_| planner_capacity_error("boundary capture count exhausted"))?,
            // A seed closure's captures are interned symbols, one atom each.
            AbiCaptureProvenance::Seed => capture_atoms,
        };

        let callee_owner = plane
            .descriptors
            .get(edge.to.0 as usize)
            .map(|descriptor| descriptor.owner)
            .ok_or_else(|| planner_error("static body edge target has no semantic descriptor"))?;
        let SemanticOwner::Function(callee) = callee_owner else {
            return Err(planner_error("static body edge targets a shared exit"));
        };

        signatures.push(AbiBoundarySignature {
            edge: edge.id,
            callee,
            defining_origin,
            provenance,
            parameters,
            captures,
        });
    }
    Ok(signatures)
}

/// `(ParamName count, CaptureSymbol count)` for one occurrence's own atoms.
fn occurrence_atom_counts(
    plane: &SemanticPlane,
    origin: StaticOriginId,
) -> Result<(u32, u32), CraneliftBackendError> {
    let operands = occurrence_operands(plane, origin)?;
    let count = |kind: SemanticAtomKind| -> Result<u32, CraneliftBackendError> {
        u32::try_from(operands.iter().filter(|atom| atom.kind == kind).count())
            .map_err(|_| planner_capacity_error("occurrence atom count exhausted"))
    };
    Ok((
        count(SemanticAtomKind::ParamName)?,
        count(SemanticAtomKind::CaptureSymbol)?,
    ))
}

/// Checks the slot run is in canonical kind order with the declared carriers.
///
/// ⛔ Exhaustive over `AbiSlotKind` with no `_ =>`: a new slot kind must be
/// placed in the layout order explicitly.
fn validate_slot_run(
    slots: &[AbiSlot],
    parameters: u32,
    captures: u32,
    definition: AbiUnitDefinition,
) -> Result<(), CraneliftBackendError> {
    let capture_carrier = match definition {
        AbiUnitDefinition::SchedulingEntry { .. } => None,
        // `D2`: same carrier rule, same provenance question — a callable
        // declaration unit's captures are carried exactly as a closure body's.
        AbiUnitDefinition::ClosureBody { provenance, .. }
        | AbiUnitDefinition::CallableDeclaration { provenance, .. } => Some(provenance.carrier()),
        AbiUnitDefinition::ClosureArgumentSpecialization { .. }
        | AbiUnitDefinition::ContinuationSpecialization { .. } => {
            return Err(planner_error(
                "continuation specialization slots require their exact planner projection",
            ));
        }
        // `D2f`: the slot run being validated is the generated definition's, and
        // this increment emits none — so there is no authority to validate
        // against. Refusing is what keeps the validator from certifying a run
        // whose canonical order the emitter has not yet fixed.
        AbiUnitDefinition::StaticContinuationFusion { .. } => {
            return Err(planner_error(
                "static continuation fusion slot run requires its generated definition's \
                 projection, which this increment does not emit",
            ));
        }
    };

    for (position, slot) in slots.iter().enumerate() {
        let position = u32::try_from(position)
            .map_err(|_| planner_capacity_error("abi slot position exhausted"))?;
        let (expected_kind, expected_carrier, expected_ordinal) = if position < parameters {
            (AbiSlotKind::Parameter, AbiCarrier::ValueWord, position)
        } else if position < parameters + captures {
            let carrier = capture_carrier.ok_or_else(|| {
                planner_error("scheduling entry unit declares captures, which it cannot have")
            })?;
            (AbiSlotKind::Capture, carrier, position - parameters)
        } else {
            let index = (position - parameters - captures) as usize;
            let (kind, carrier) = CONVENTION_SLOTS.get(index).copied().ok_or_else(|| {
                planner_error("abi frame carries an implicit caller-environment tail")
            })?;
            (kind, carrier, 0)
        };

        if slot.kind != expected_kind {
            return Err(planner_error("abi frame slot is not in canonical kind order"));
        }
        if slot.carrier != expected_carrier {
            return Err(planner_error(
                "abi frame slot does not carry its kind's declared carrier",
            ));
        }
        if slot.ordinal != expected_ordinal {
            return Err(planner_error("abi frame slot is not positional in its kind run"));
        }
        // `D2` — every slot carries a declared kind, width, alignment and
        // ownership mode, and each is the carrier's own declaration rather than
        // an independently recorded value that could drift from it.
        if slot.ownership != slot.carrier.ownership()
            || slot.storage_owner != slot.carrier.storage_owner()
            || slot.width_bytes != slot.carrier.width_bytes()
            || slot.align_bytes != slot.carrier.align_bytes()
        {
            return Err(planner_error(
                "abi frame slot does not declare its carrier's width, alignment, ownership and \
                 storage owner",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod closure_argument_capture_run_tests {
    use super::super::closure_arguments::{
        ClosureArgumentScope, ClosureArgumentSpecializationId,
        PlannedClosureArgumentSpecialization, StaticClosureArgument,
    };
    use super::super::occurrences::StaticOriginId;
    use super::super::units::PredeclaredFunctionId;
    use super::closure_argument_capture_runs;

    fn argument(position: u32, captures: u32) -> StaticClosureArgument {
        StaticClosureArgument {
            position,
            closure_origin: StaticOriginId(100 + position),
            body_origin: StaticOriginId(200 + position),
            arity: 1,
            captures,
            worker: None,
        }
    }

    // Durable invariant: the capture-run layout law of evt_4am0xtzw1as1j,
    // shared by the ABI installer and the continuation projection of a static
    // formal. MEASURED: the start of each argument's run and the end of the
    // last, for a record whose stored order is not position order, with a
    // closed (zero-capture) argument and runs that start after two source
    // captures. CLAIMED: each run starts at `first` plus the captures of every
    // argument stored before it, in stored order. THE GAP: the sentinels have
    // one static argument per specialization and no source captures, so this
    // constructed record is the only control that sees the preceding-run sum,
    // the stored order and `first`; reverting any of them reddens it.
    #[test]
    fn capture_runs_start_after_every_run_stored_before_them() {
        let record = PlannedClosureArgumentSpecialization {
            id: ClosureArgumentSpecializationId(0),
            original_owner: PredeclaredFunctionId(3),
            declaration_origin: StaticOriginId(1),
            arguments: vec![argument(5, 3), argument(2, 4), argument(7, 0), argument(9, 2)],
            scope: ClosureArgumentScope::Declaration,
        };
        let (starts, end) = closure_argument_capture_runs(&record, 2).unwrap();
        // 2; 2 + 3; 2 + 3 + 4; 2 + 3 + 4 + 0. The closed argument's run is
        // empty: it starts where the next one does.
        assert_eq!(starts, vec![2, 5, 9, 9]);
        assert_eq!(end, 11);
        let (starts, end) = closure_argument_capture_runs(&record, 0).unwrap();
        assert_eq!(starts, vec![0, 3, 7, 7]);
        assert_eq!(end, 9);
    }
}
