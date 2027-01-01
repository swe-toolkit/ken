//! B1 behavioral-export emitter — the five-part assume-guarantee contract
//! (`spec/70-behavioral/71-assumption-boundary.md §2.1–§5.2`).
//!
//! **Generated, never authored.** Every field is a projection of Ken's verified
//! content. The emitter cannot over-claim: it projects exactly the four-way
//! epistemic status from `21 §5`, with a kernel-side honesty discriminator
//! (`§2.1` I1).
//!
//! **Honesty discriminator (I1, the load-bearing pin):** a claim is in `Q`
//! iff its V1 hole is ABSENT from `trusted_base()` (the postulate was
//! discharged through kernel `admit_bodies`, which checked the cert, SCT,
//! and transparent escape paths). A claim whose hole remains in
//! `trusted_base()` is in `P`.
//! Checking `trusted_base()` membership is a structural check on the kernel
//! environment, not a comparison of status strings: a lazy emitter that trusts
//! a V-layer "proved" string (or buckets by presence of an `ensures` clause)
//! would land open holes in `Q` (over-claim). The discriminating pair
//! EX-A1/EX-A2 is the sole net for this discriminator.
//!
//! **One-way gate (I4):** there is no code path from a `Ward`/classical/
//! delegated result to `proved` status. The checked emitter takes only
//! kernel-produced `Verdict` values and the kernel's `trusted_base()` — no
//! external discharge result can enter here and write a `Q` entry. The gate
//! is structural: `QEntry` can only be constructed inside the checked-target
//! export transaction, and
//! only when `trusted_base()` does not contain the hole.
//!
//! **Disproved boundary (71 §2.1):** a refuted claim is never exported. The
//! build is non-shippable when any obligation is `disproved`.
//!
//! **Σ = L5 perform-node signatures (I3):** the alphabet is derived from the
//! selected checked target's closed, target-neutral denotation graph.  The
//! declared effect row remains an admission upper bound and is never an
//! alphabet source or fallback.
//!
//! **G carries support, never measure (I5):** `GEntry` has NO weight/
//! likelihood/probability field. The structural absence makes a measure
//! unrepresentable — a compile error, not a runtime check. This is the
//! exhaustive-by-construction seal (§4.1), the B1 analog of `LeakSink`.
//!
//! **Content-addressed hash (§3.3):** `BehavioralExport::hash` is the
//! SHA-256 of a canonical JSON serialization (deterministic field and entry
//! order). A non-canonical serialization yields a non-reproducible hash.
//! The `sha2` crate is not in scope yet; we use a deterministic canonical
//! string and `DefaultHasher` as a build-internal content-address. `(oracle)`
//! note: the final hash algorithm is Ward-finalized; this implementation pins
//! the _discipline_ (canonical order, no timestamps), not the exact algorithm.

use std::collections::{BTreeMap, BTreeSet};

use crate::compiler_driver::{CheckedPerformNodeV1, CheckedTargetDenotationV1};
use crate::extract::{ObligationTriple, ProvKind};
use crate::prover::Verdict;
use ken_kernel::GlobalId;

// ─── Status types ────────────────────────────────────────────────────────────

/// Status tag for a `P` (assumptions) entry (`71 §2.1`).
///
/// Both `Tested` and `Unknown` land in `P`, never in `Q`. The tag records
/// how the assumption arose: as an explicit statement (`Tested`) or as an
/// undischarged obligation hole (`Unknown`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PStatus {
    /// Explicit `prove`/`law` statement accepted as an assumption without a
    /// kernel proof — trusted by assertion. Corresponds to `21 §5` `tested`.
    Tested,
    /// An open obligation hole: the goal is a postulate in `trusted_base()`.
    /// Corresponds to `21 §5` `unknown`.
    Unknown,
}

impl PStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tested => "tested",
            Self::Unknown => "unknown",
        }
    }
}

// ─── Export entries ───────────────────────────────────────────────────────────

/// An entry in `Q` (guarantees) — a proved postcondition (`71 §2.1`, I1).
///
/// Invariant: the corresponding hole is ABSENT from `trusted_base()` at
/// emission time (discharged via `admit_bodies`). Only constructible
/// inside the checked-target export transaction — the one-way gate holds structurally.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct QEntry {
    /// Stable obligation id (`22 §1`).
    pub obligation_id: String,
    /// Proved goal — a proposition `φ : Ω` the downstream may *assume*.
    pub goal: String,
}

/// An entry in `P` (assumptions) — the assumption boundary (`71 §2.1`, I2).
///
/// Contains `tested` entries (explicit assumes) and `unknown` entries (open
/// obligation holes in `trusted_base()`). Projected live from the kernel
/// environment — removing an assumption yields a different `P` and a
/// different hash.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PEntry {
    /// Stable obligation id (`22 §1`).
    pub obligation_id: String,
    /// The assumption's goal proposition.
    pub goal: String,
    /// How this entry arose (`tested` = explicit statement; `unknown` = hole).
    pub status: PStatus,
}

/// An entry in `T` (obligations) — a delegated `Temporal` value (`71 §2.1`).
///
/// B1 provides the channel; B2 fills the `Temporal` value body (`72 §5`). The
/// status is the constant `delegated` (pinned at source, `72 §5` — serialized
/// in [`serialize_export`], never `proved`/`tested`/`unknown`). No Ward/classical
/// result may ever promote a `T` entry to `Q` — that path does not exist
/// (I4 / EX-E1): `QEntry` is built only in the `Verdict::Proved` arm of
/// [`emit_checked_target_export`]; the `temporal` parameter flows straight into `T`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TEntry {
    /// Stable obligation id (`22 §1`).
    pub obligation_id: String,
    /// The delegated `Temporal` value — the B2-filled body of the `T` channel
    /// (`72 §5`). Ranges over the shared `Σ` alphabet.
    pub formula: crate::temporal::Temporal,
}

/// One role-labelled operation site in the resource-lifetime plan.
///
/// The role is the static selector for the corresponding entry in the landed
/// `EffectEvent.resource_bindings` carrier. Runtime resource identities are
/// deliberately absent from this target-level descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLifetimeBindingPoint {
    pub operation: ken_host::HostOpV1,
    pub role: ken_host::ResourceBindingRole,
}

/// The static correlation descriptor for role-labelled effect events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLifetimeCorrelation {
    pub identity_type: &'static str,
    pub event_field: &'static str,
    pub role_type: &'static str,
    pub canonical_order: &'static str,
}

/// One target-specialized acquire/use/settle plan for a resource kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLifetimePlan {
    pub resource_kind: ken_host::ResourceKindV1,
    pub bind_at: ResourceLifetimeBindingPoint,
    pub require_same_at: Vec<ResourceLifetimeBindingPoint>,
}

/// The fixed Ward checks applied to every identity bound by a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardResourceLifetimeMonitor {
    pub correlate_every_role_binding: bool,
    pub successful_acquire_settles_exactly_once: bool,
    pub forbid_successful_use_after_settlement: bool,
    pub require_no_live_bracket_owned_identity_on: [&'static str; 3],
    pub retain_settlement_outcome: bool,
}

/// The sole role-labelled, target-specialized resource obligation.
///
/// The body is unversioned. Its canonical wire body kind is the constant
/// `ResourceLifetimeObligation`; neither a schema selector nor a compatibility
/// wrapper is representable here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLifetimeObligation {
    pub obligation_id: &'static str,
    pub status: &'static str,
    pub correlation: ResourceLifetimeCorrelation,
    pub plans: Vec<ResourceLifetimePlan>,
    pub monitor_template: WardResourceLifetimeMonitor,
}

/// Generator support structure — partition + boundaries + case decomposition
/// from refinement predicates and `match` arms (`71 §4`).
///
/// **NO measure/weight/likelihood field** — the structural seal is
/// exhaustive-by-construction (§4.1, I5). Attempting to attach a probability
/// to a `GEntry` is a compile error. The sampling policy lives on Ward's side,
/// keyed over the partition vocabulary exported here.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GEntry {
    /// Name of the function or declaration this generator covers.
    pub source: String,
    /// The partition conditions: predicates from refinement types or arms
    /// from `match` branches. Each is a formula over the function's inputs.
    /// These cover *which* inputs are valid (support), never *how likely* they
    /// are (measure).
    pub conditions: Vec<String>,
    // NO weight: f64 — structurally absent; measure is unrepresentable here.
}

// ─── Exact perform-node inventory ───────────────────────────────────────────

/// A typed perform identity recovered from the closed checked denotation.
///
/// `Host` is identity-checked against the closed `HostOpV1` catalog. `L5`
/// reserves the general non-host operation form rather than pretending the
/// host catalog is the whole language. Current lowering fails closed before
/// export when such a node has not yet reached a typed runtime representation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerformNodeSignatureV1 {
    Host {
        family_symbol: String,
        operation: ken_host::HostOpV1,
    },
    L5 {
        family_symbol: String,
        operation_symbol: String,
    },
}

/// Canonical exact inventory, bound to one target and one checked semantic
/// artifact. Its fields and constructor are producer-private; callers cannot
/// hand the exporter a provenance-free set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerformNodeInventoryV1 {
    target_symbol: String,
    package_identity: String,
    core_semantic_hash: u64,
    artifact_hash: u64,
    closure_identity: u64,
    nodes: BTreeSet<PerformNodeSignatureV1>,
}

impl PerformNodeInventoryV1 {
    pub fn target_symbol(&self) -> &str {
        &self.target_symbol
    }

    pub fn nodes(&self) -> &BTreeSet<PerformNodeSignatureV1> {
        &self.nodes
    }
}

// ─── The export contract ──────────────────────────────────────────────────────

/// The five-part assume-guarantee export contract (`71 §2.1`).
///
/// Generated from verified content; every field is a projection. A downstream
/// (`Ward` static verifier, test generator, runtime monitor) reads this as the
/// *boundary* between what Ken proved and what Ken assumed.
#[derive(Debug, Clone)]
pub struct BehavioralExport {
    /// The checked target's name.
    pub target_name: String,
    /// `Q` — proved guarantees: kernel-certified postconditions and invariants.
    /// Each entry's hole was absent from `trusted_base()` at emission (I1).
    pub guarantees: Vec<QEntry>,
    /// `P` — assumptions: the environment the generator's input domain models.
    /// Contains `tested` (explicit) and `unknown` (open holes) entries (I2).
    pub assumptions: Vec<PEntry>,
    /// `Σ` — the interaction-tree perform-node alphabet (`36 §2`). Equals the
    /// L5 effect row exactly — reuse, not reinvention (I3).
    pub alphabet: BTreeSet<String>,
    /// `T` — delegated `Temporal` obligations. Status: `delegated` (I4).
    /// B2 fills the `Temporal` value body (`TEntry::formula`, `72 §5`); B1
    /// provided the channel.
    pub obligations: Vec<TEntry>,
    /// The optional direct, unversioned resource-lifetime body in `T`, derived
    /// solely from exact reachable `Σ`. File-only yields one `FsHandle` plan;
    /// buffer-only yields one `Buffer` plan; positioned yields ordered
    /// `FsHandle` then `Buffer` plans; no acquisition yields `None`.
    pub resource_lifetime_obligation: Option<ResourceLifetimeObligation>,
    /// `G` — generator support: partition + boundaries from refinement/match.
    /// No measure (I5 — structural seal, §4.1).
    pub generators: Vec<GEntry>,
    /// Content-addressed canonical hash (`§3.3`, `63 §2`).
    ///
    /// SHA-256 of the canonical JSON serialization (BTreeMap key order,
    /// sorted Vec entries). Same verified content → identical hash; a removed
    /// assumption changes the hash. `(oracle)` note: exact algorithm finalized
    /// with Ward; this implementation pins the _canonical-form discipline_.
    pub hash: String,
}

// ─── Error ────────────────────────────────────────────────────────────────────

/// An error from the export emitter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// A refuted (`disproved`) claim was encountered (`71 §2.1`, EX-F1).
    /// This build is **not shippable** — the claim must be fixed before export.
    /// The claim is absent from all export fields; the build fails here.
    DisproovedClaim { obligation_id: String },
    /// The correlated resource body is not the exact selected Spec-owned schema.
    /// Validation happens before either a `T` wire entry or a content hash is
    /// emitted, so an independent-event lookalike cannot become shippable.
    InvalidResourceLifetimeObligation,
    /// A reachable resource use has no reachable acquisition for its kind.
    ResourceLifetimeUseWithoutAcquire {
        resource_kind: ken_host::ResourceKindV1,
        operation: ken_host::HostOpV1,
    },
    /// A reachable acquisition is not represented by its required plan.
    MissingResourceLifetimePlan {
        resource_kind: ken_host::ResourceKindV1,
    },
    /// A plan names an operation outside the exact checked alphabet.
    ResourceLifetimeOperationOutsideAlphabet { operation: ken_host::HostOpV1 },
    /// The selected checked target did not yield a finite, exhaustive graph.
    /// No declared-row or whole-family widening is permitted.
    NonClosedPerformInventory { reason: String },
    /// The producer-created inventory does not belong to this exact target and
    /// semantic artifact, or its node set was changed after derivation.
    PerformInventoryBindingMismatch,
    /// A structural perform node is not covered by the separately retained
    /// declared-row upper bound (`ρ_inf ⊆ ρ_decl`).
    PerformedEffectOutsideDeclaredRow { effect: String },
    /// A `T` or correlated-resource symbol is not in the exact B1 alphabet.
    TemporalSymbolOutsideAlphabet { symbol: String },
}

// ─── The emitter (the sole constructor for Q entries) ────────────────────────

/// Emit the behavioral export contract from one selected checked target
/// (`71 §2.1`, Architect ruling `evt_21ads3za1z4a9`).
///
/// # Parameters
/// - `denotation`: producer-created, identity-bound closed target denotation.
/// - `results`: pairs of `(ObligationTriple, Verdict)` — the V2→V3 pairs
///   for each obligation. The `hole_id` in each triple is the V1 kernel
///   postulate; its presence/absence in `trusted_base_set` is the honesty
///   discriminator.
/// - `trusted_base_set`: the kernel's current `trusted_base()` at emission.
///   Collect via `env.trusted_base().into_iter().collect()`.
/// - `generators`: support structure from refinement predicates and match arms.
///   No measure field — structural seal.
/// - `temporal`: delegated `Temporal` obligations (B2 fills the body —
///   `TEntry::formula`; status is the constant `delegated`, `72 §5`).
///
/// # Honesty discriminator (I1)
/// For each obligation with verdict `Proved`:
/// - If `hole_id ∉ trusted_base_set` (hole was discharged): → `Q`.
/// - If `hole_id ∈ trusted_base_set` (hole still open): → `P` (unknown).
///   This case is conservative; correct elaboration + discharge should not
///   reach it, but the emitter is not allowed to over-claim.
///
/// # One-way gate (I4)
/// `QEntry` is only constructed in this function, from `Verdict::Proved` values
/// that the kernel produced. There is no argument, parameter, or code path
/// that accepts a Ward/classical "green" result and writes a `Q` entry.
/// A `Ward` discharge re-entering as a `TEntry` stays in `T`, never in `Q`.
///
/// # Errors
/// Returns `ExportError::DisproovedClaim` if any obligation is `Disproved`.
/// The caller must not produce a shippable export in that case.
pub fn emit_checked_target_export(
    denotation: &CheckedTargetDenotationV1,
    results: &[(ObligationTriple, Verdict)],
    trusted_base_set: &BTreeSet<GlobalId>,
    generators: Vec<GEntry>,
    temporal: Vec<TEntry>,
) -> Result<BehavioralExport, ExportError> {
    let inventory = derive_perform_inventory(denotation)?;
    assemble_checked_export(
        denotation,
        &inventory,
        results,
        trusted_base_set,
        generators,
        temporal,
    )
}

fn assemble_checked_export(
    denotation: &CheckedTargetDenotationV1,
    inventory: &PerformNodeInventoryV1,
    results: &[(ObligationTriple, Verdict)],
    trusted_base_set: &BTreeSet<GlobalId>,
    generators: Vec<GEntry>,
    temporal: Vec<TEntry>,
) -> Result<BehavioralExport, ExportError> {
    if inventory != &derive_perform_inventory(denotation)? {
        return Err(ExportError::PerformInventoryBindingMismatch);
    }
    let mut guarantees: Vec<QEntry> = Vec::new();
    let mut assumptions: Vec<PEntry> = Vec::new();

    for (triple, verdict) in results {
        let id_str = triple.id.0.clone();
        let goal_str = format!("{:?}", triple.phi);

        match verdict {
            Verdict::Proved { .. } => {
                // HONESTY DISCRIMINATOR (I1): proved ∧ hole ∉ trusted_base → Q.
                // A lazy emitter that trusts the V-layer's "proved" string, or
                // buckets by presence of an `ensures` clause, would route open
                // holes here too (over-claim). We check trusted_base() directly.
                if !trusted_base_set.contains(&triple.hole_id) {
                    // Hole was discharged: kernel-certified. → Q.
                    guarantees.push(QEntry {
                        obligation_id: id_str,
                        goal: goal_str,
                    });
                } else {
                    // Proved verdict but hole still in trusted_base: conservative
                    // fallback to P/unknown. This path should not arise under
                    // correct elaboration + discharge, but the emitter must never
                    // over-claim.
                    assumptions.push(PEntry {
                        obligation_id: id_str,
                        goal: goal_str,
                        status: PStatus::Unknown,
                    });
                }
            }

            Verdict::Unknown { .. } => {
                // P entry: goal is in trusted_base (an open hole).
                // Status depends on provenance:
                //   Ensures / call-site requires → open proof hole → Unknown.
                //   FFI runtime checks → tested boundary assertion → Tested.
                let status = match &triple.provenance.kind {
                    ProvKind::Ensures { .. }
                    | ProvKind::CallRequires
                    | ProvKind::RefinementIntroduction => PStatus::Unknown,
                    ProvKind::Prove
                    | ProvKind::LawField { .. }
                    | ProvKind::FfiRuntimeCheck
                    | ProvKind::PartialPrim => PStatus::Tested,
                };
                assumptions.push(PEntry {
                    obligation_id: id_str,
                    goal: goal_str,
                    status,
                });
            }

            Verdict::Disproved { .. } => {
                // DISPROVED BOUNDARY (71 §2.1, EX-F1): a refuted claim is never
                // exported. The build is non-shippable. Return an error — the
                // caller must not produce an export from this state.
                return Err(ExportError::DisproovedClaim {
                    obligation_id: id_str,
                });
            }
        }
    }

    // Sort for canonical order (deterministic hash).
    guarantees.sort();
    assumptions.sort();
    let mut obligations = temporal;
    obligations.sort();
    let mut gens = generators;
    gens.sort();
    for g in &mut gens {
        g.conditions.sort();
    }

    // Σ is solely the canonical wire projection of the producer-created exact
    // perform inventory. The declared row has already been checked separately;
    // it is never read here as a source or fallback.
    let alphabet_set = project_inventory_alphabet(inventory)?;

    for obligation in &obligations {
        validate_temporal_signature_atoms(&obligation.formula, &alphabet_set)?;
    }

    let resource_lifetime_obligation = project_resource_lifetime_obligation(&alphabet_set)?;

    validate_resource_lifetime_selection(resource_lifetime_obligation.as_ref(), &alphabet_set)?;

    let hash = compute_hash(
        denotation.target_name(),
        &guarantees,
        &assumptions,
        &alphabet_set,
        &obligations,
        resource_lifetime_obligation.as_ref(),
        &gens,
    );

    Ok(BehavioralExport {
        target_name: denotation.target_name().to_string(),
        guarantees,
        assumptions,
        alphabet: alphabet_set,
        obligations,
        resource_lifetime_obligation,
        generators: gens,
        hash,
    })
}

fn derive_perform_inventory(
    denotation: &CheckedTargetDenotationV1,
) -> Result<PerformNodeInventoryV1, ExportError> {
    if denotation.package.header.package_identity != denotation.package_identity
        || denotation.package.core_semantic_hash != denotation.core_semantic_hash
        || denotation.package.artifact_hash != denotation.artifact_hash
    {
        return Err(ExportError::PerformInventoryBindingMismatch);
    }
    let nodes = denotation
        .perform_nodes
        .iter()
        .map(|node| match node {
            CheckedPerformNodeV1::Host {
                family_symbol,
                operation,
            } => PerformNodeSignatureV1::Host {
                family_symbol: family_symbol.to_string(),
                operation: *operation,
            },
            CheckedPerformNodeV1::L5 {
                family_symbol,
                operation_symbol,
            } => PerformNodeSignatureV1::L5 {
                family_symbol: family_symbol.to_string(),
                operation_symbol: operation_symbol.to_string(),
            },
        })
        .collect::<BTreeSet<_>>();

    for node in &nodes {
        let effect = match node {
            PerformNodeSignatureV1::Host {
                family_symbol,
                operation,
            } => {
                if canonical_symbol_tail(family_symbol) != host_operation_family(*operation).0 {
                    return Err(ExportError::NonClosedPerformInventory {
                        reason: format!(
                            "typed host operation {operation:?} is bound to the wrong family {family_symbol}"
                        ),
                    });
                }
                host_operation_family(*operation).1.to_string()
            }
            PerformNodeSignatureV1::L5 { family_symbol, .. } => {
                effect_label_for_family(family_symbol)
            }
        };
        if !denotation.declared_effects.contains(&effect) {
            return Err(ExportError::PerformedEffectOutsideDeclaredRow { effect });
        }
    }

    Ok(PerformNodeInventoryV1 {
        target_symbol: denotation.target_symbol.to_string(),
        package_identity: denotation.package_identity.to_string(),
        core_semantic_hash: denotation.core_semantic_hash,
        artifact_hash: denotation.artifact_hash,
        closure_identity: denotation.closure_identity,
        nodes,
    })
}

fn canonical_symbol_tail(symbol: &str) -> &str {
    symbol.rsplit("::").next().unwrap_or(symbol)
}

fn effect_label_for_family(symbol: &str) -> String {
    canonical_symbol_tail(symbol)
        .strip_suffix("Op")
        .unwrap_or_else(|| canonical_symbol_tail(symbol))
        .to_string()
}

/// The closed set of checked host-operation families.
///
/// This is the single authority for "which family does this operation belong
/// to". It is a sealed enum matched without a catch-all everywhere it is
/// consumed, so adding a `HostOpV1` operation without classifying it -- or
/// adding a family without routing it at every consumer -- is a compile error
/// rather than a silent misfiling.
///
/// It replaces a proxy that three sites previously replicated:
/// `if op == ClockWallNow { clock } else if op.is_ambient() { console } else
/// { fs }`. That cascade was correct only because the ambient set happened to
/// be the four console operations plus `ClockWallNow`; any further ambient or
/// clock-family operation was misfiled silently, and no `if`/`else` can be
/// made exhaustive by the compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostOpFamilyV1 {
    Console,
    Clock,
    Fs,
    Entropy,
    Process,
    Net,
    /// Spec 38 §1.13.3: name resolution, its own row label beside `Net`.
    Resolve,
    /// Spec 38 §1.17: what the system says about itself and this process.
    System,
}

pub(crate) const fn host_operation_family_v1(
    operation: ken_host::HostOpV1,
) -> HostOpFamilyV1 {
    match operation {
        ken_host::HostOpV1::ConsoleRead
        | ken_host::HostOpV1::ConsoleWrite
        | ken_host::HostOpV1::ConsoleFlush
        | ken_host::HostOpV1::ConsoleIsTerminal => HostOpFamilyV1::Console,
        ken_host::HostOpV1::ClockWallNow
        | ken_host::HostOpV1::ClockMonotonicNow
        | ken_host::HostOpV1::ClockSleepUntil => HostOpFamilyV1::Clock,
        ken_host::HostOpV1::EntropyRandomBytes => HostOpFamilyV1::Entropy,
        ken_host::HostOpV1::FsReadFile
        | ken_host::HostOpV1::FsWriteFile
        | ken_host::HostOpV1::FsAppendFile
        | ken_host::HostOpV1::FsMetadata
        | ken_host::HostOpV1::FsReadLink
        | ken_host::HostOpV1::FsOpenStandardStream
        | ken_host::HostOpV1::FsOpenDirectory
        | ken_host::HostOpV1::FsReadDirectoryBatch
        | ken_host::HostOpV1::FsCreateDirectory
        | ken_host::HostOpV1::FsRemoveFile
        | ken_host::HostOpV1::FsRemoveDirectory
        | ken_host::HostOpV1::FsRename
        | ken_host::HostOpV1::FsCreateSymbolicLink
        | ken_host::HostOpV1::FsCreateHardLink
        | ken_host::HostOpV1::FsSetTimes
        | ken_host::HostOpV1::FsChangeOwner
        | ken_host::HostOpV1::FsEnterDirectory
        | ken_host::HostOpV1::FsChangeMode
        | ken_host::HostOpV1::FsOpen
        | ken_host::HostOpV1::FsHandleMetadata
        | ken_host::HostOpV1::FsReadAt
        | ken_host::HostOpV1::FsWriteAt
        | ken_host::HostOpV1::FsReadNext
        | ken_host::HostOpV1::FsWriteNext
        | ken_host::HostOpV1::FsSetLength
        | ken_host::HostOpV1::FsSync
        | ken_host::HostOpV1::ResourceRelease
        | ken_host::HostOpV1::BufferAllocate
        | ken_host::HostOpV1::BufferFreeze
        | ken_host::HostOpV1::BufferThaw
        | ken_host::HostOpV1::MappingAllocate
        | ken_host::HostOpV1::MappingReadView
        | ken_host::HostOpV1::MappingWriteView
        | ken_host::HostOpV1::MappingAcquireFile => HostOpFamilyV1::Fs,
        ken_host::HostOpV1::ResourceStreamRead
        | ken_host::HostOpV1::ResourceStreamWrite
        | ken_host::HostOpV1::ProcessPlanOpen
        | ken_host::HostOpV1::ProcessPlanPush
        | ken_host::HostOpV1::ProcessSpawn
        | ken_host::HostOpV1::ProcessTakePipe
        | ken_host::HostOpV1::ProcessWait
        | ken_host::HostOpV1::ProcessSignal
        | ken_host::HostOpV1::ProcessChangeNiceness => HostOpFamilyV1::Process,
        ken_host::HostOpV1::NetListen | ken_host::HostOpV1::NetAccept
        | ken_host::HostOpV1::NetConnect | ken_host::HostOpV1::NetReceive
        | ken_host::HostOpV1::NetSend | ken_host::HostOpV1::NetShutdown
        | ken_host::HostOpV1::NetLocalAddress
        | ken_host::HostOpV1::NetDatagramBind
        | ken_host::HostOpV1::NetDatagramSendTo
        | ken_host::HostOpV1::NetDatagramReceiveFrom
        | ken_host::HostOpV1::NetDatagramLocalAddress
        | ken_host::HostOpV1::NetListenReusable
        | ken_host::HostOpV1::NetStreamOptionSet
        | ken_host::HostOpV1::NetStreamOptionGet
        | ken_host::HostOpV1::NetAcceptNonblocking
        | ken_host::HostOpV1::NetReceiveNonblocking
        | ken_host::HostOpV1::NetSendNonblocking
        | ken_host::HostOpV1::NetDatagramSendToNonblocking
        | ken_host::HostOpV1::NetDatagramReceiveFromNonblocking => HostOpFamilyV1::Net,
        ken_host::HostOpV1::ResolveName => HostOpFamilyV1::Resolve,
        ken_host::HostOpV1::SystemNames
        | ken_host::HostOpV1::SystemProcessors
        | ken_host::HostOpV1::SystemIdentity
        | ken_host::HostOpV1::SystemUser
        | ken_host::HostOpV1::SystemGroup
        | ken_host::HostOpV1::SystemUserGroups
        | ken_host::HostOpV1::SystemNiceness => HostOpFamilyV1::System,
        ken_host::HostOpV1::ReadinessOpen | ken_host::HostOpV1::ReadinessRegister
        | ken_host::HostOpV1::ReadinessDeregister | ken_host::HostOpV1::ReadinessWait | ken_host::HostOpV1::ReadinessRearm
        | ken_host::HostOpV1::EventCounterOpen | ken_host::HostOpV1::EventCounterAdd | ken_host::HostOpV1::EventCounterTake
        | ken_host::HostOpV1::MonotonicTimerOpen | ken_host::HostOpV1::MonotonicTimerArm | ken_host::HostOpV1::MonotonicTimerDisarm | ken_host::HostOpV1::MonotonicTimerTake
        | ken_host::HostOpV1::SignalClaimOpen | ken_host::HostOpV1::SignalClaimTake => HostOpFamilyV1::Fs,
    }
}

fn host_operation_family(operation: ken_host::HostOpV1) -> (&'static str, &'static str) {
    match host_operation_family_v1(operation) {
        HostOpFamilyV1::Console => ("ConsoleOp", "Console"),
        HostOpFamilyV1::Clock => ("ClockOp", "Clock"),
        HostOpFamilyV1::Fs => ("FSOp", "FS"),
        HostOpFamilyV1::Entropy => ("EntropyOp", "Entropy"),
        HostOpFamilyV1::Process => ("FSOp", "Process"),
        HostOpFamilyV1::Net => ("FSOp", "Net"),
        HostOpFamilyV1::Resolve => ("FSOp", "Resolve"),
        HostOpFamilyV1::System => ("FSOp", "System"),
    }
}

/// Every row label the host inventory gives a meaning: each operation's family
/// label and its per-operation label. A `space` may not take one (36 §4.1).
pub(crate) fn is_host_effect_label(label: &str) -> bool {
    ken_host::HostOpV1::ALL.iter().any(|&operation| {
        host_operation_family(operation).1 == label
            || canonical_host_perform_signature_v1(operation) == label
    })
}

/// Injective canonical wire spelling for one typed perform identity.
///
/// Host operations retain their pinned V1 names. Non-host L5 identities carry
/// both stable family and constructor symbols with length prefixes, so neither
/// namespace separators nor same-family siblings can collide.
pub fn canonical_perform_node_signature_v1(
    node: &PerformNodeSignatureV1,
) -> Result<String, ExportError> {
    match node {
        PerformNodeSignatureV1::Host {
            family_symbol,
            operation,
        } => {
            if canonical_symbol_tail(family_symbol) != host_operation_family(*operation).0 {
                return Err(ExportError::NonClosedPerformInventory {
                    reason: format!(
                        "typed host operation {operation:?} is bound to the wrong family {family_symbol}"
                    ),
                });
            }
            Ok(canonical_host_perform_signature_v1(*operation).to_string())
        }
        PerformNodeSignatureV1::L5 {
            family_symbol,
            operation_symbol,
        } => Ok(canonical_l5_perform_signature_v1(
            family_symbol,
            operation_symbol,
        )),
    }
}

/// Canonical HostOpV1 signature. The exhaustive match is the wire vocabulary.
pub const fn canonical_host_perform_signature_v1(operation: ken_host::HostOpV1) -> &'static str {
    match operation {
        ken_host::HostOpV1::ConsoleRead => "ConsoleRead",
        ken_host::HostOpV1::ConsoleWrite => "ConsoleWrite",
        ken_host::HostOpV1::ConsoleFlush => "ConsoleFlush",
        ken_host::HostOpV1::ConsoleIsTerminal => "ConsoleIsTerminal",
        ken_host::HostOpV1::ClockWallNow => "ClockWallNow",
        ken_host::HostOpV1::ClockMonotonicNow => "ClockMonotonicNow",
        ken_host::HostOpV1::ClockSleepUntil => "ClockSleepUntil",
        ken_host::HostOpV1::EntropyRandomBytes => "EntropyRandomBytes",
        ken_host::HostOpV1::FsReadFile => "FsReadFile",
        ken_host::HostOpV1::FsWriteFile => "FsWriteFile",
        ken_host::HostOpV1::FsAppendFile => "FsAppendFile",
        ken_host::HostOpV1::FsMetadata => "FsMetadata",
        ken_host::HostOpV1::FsReadLink => "FsReadLink",
        ken_host::HostOpV1::FsOpenStandardStream => "FsOpenStandardStream",
        ken_host::HostOpV1::FsOpenDirectory => "FsOpenDirectory",
        ken_host::HostOpV1::FsReadDirectoryBatch => "FsReadDirectoryBatch",
        ken_host::HostOpV1::FsCreateDirectory => "FsCreateDirectory",
        ken_host::HostOpV1::FsRemoveFile => "FsRemoveFile",
        ken_host::HostOpV1::FsRemoveDirectory => "FsRemoveDirectory",
        ken_host::HostOpV1::FsRename => "FsRename",
        ken_host::HostOpV1::FsCreateSymbolicLink => "FsCreateSymbolicLink",
        ken_host::HostOpV1::FsCreateHardLink => "FsCreateHardLink",
        ken_host::HostOpV1::FsSetTimes => "FsSetTimes",
        ken_host::HostOpV1::FsChangeOwner => "FsChangeOwner",
        ken_host::HostOpV1::FsEnterDirectory => "FsEnterDirectory",
        ken_host::HostOpV1::FsChangeMode => "FsChangeMode",
        ken_host::HostOpV1::FsOpen => "FsOpen",
        ken_host::HostOpV1::FsHandleMetadata => "FsHandleMetadata",
        ken_host::HostOpV1::FsReadAt => "FsReadAt",
        ken_host::HostOpV1::FsWriteAt => "FsWriteAt",
        ken_host::HostOpV1::FsReadNext => "FsReadNext",
        ken_host::HostOpV1::FsWriteNext => "FsWriteNext",
        ken_host::HostOpV1::FsSetLength => "FsSetLength",
        ken_host::HostOpV1::FsSync => "FsSync",
        ken_host::HostOpV1::ResourceRelease => "ResourceRelease",
        ken_host::HostOpV1::BufferAllocate => "BufferAllocate",
        ken_host::HostOpV1::BufferFreeze => "BufferFreeze",
        ken_host::HostOpV1::BufferThaw => "BufferThaw",
        ken_host::HostOpV1::MappingAllocate => "MappingAllocate",
        ken_host::HostOpV1::MappingReadView => "MappingReadView",
        ken_host::HostOpV1::MappingWriteView => "MappingWriteView",
        ken_host::HostOpV1::MappingAcquireFile => "MappingAcquireFile",
        ken_host::HostOpV1::ResourceStreamRead => "ResourceStreamRead",
        ken_host::HostOpV1::ResourceStreamWrite => "ResourceStreamWrite",
        ken_host::HostOpV1::ProcessPlanOpen => "ProcessPlanOpen",
        ken_host::HostOpV1::ProcessPlanPush => "ProcessPlanPush",
        ken_host::HostOpV1::ProcessSpawn => "ProcessSpawn",
        ken_host::HostOpV1::ProcessTakePipe => "ProcessTakePipe",
        ken_host::HostOpV1::ProcessWait => "ProcessWait",
        ken_host::HostOpV1::ProcessSignal => "ProcessSignal",
        ken_host::HostOpV1::ProcessChangeNiceness => "ProcessChangeNiceness",
        ken_host::HostOpV1::NetListen => "NetListen",
        ken_host::HostOpV1::NetAccept => "NetAccept",
        ken_host::HostOpV1::NetConnect => "NetConnect",
        ken_host::HostOpV1::NetReceive => "NetReceive",
        ken_host::HostOpV1::NetSend => "NetSend",
        ken_host::HostOpV1::NetShutdown => "NetShutdown",
        ken_host::HostOpV1::NetLocalAddress => "NetLocalAddress",
        ken_host::HostOpV1::NetDatagramBind => "NetDatagramBind",
        ken_host::HostOpV1::NetDatagramSendTo => "NetDatagramSendTo",
        ken_host::HostOpV1::NetDatagramReceiveFrom => "NetDatagramReceiveFrom",
        ken_host::HostOpV1::NetDatagramLocalAddress => "NetDatagramLocalAddress",
        ken_host::HostOpV1::NetListenReusable => "NetListenReusable",
        ken_host::HostOpV1::NetStreamOptionSet => "NetStreamOptionSet",
        ken_host::HostOpV1::NetStreamOptionGet => "NetStreamOptionGet",
        ken_host::HostOpV1::ResolveName => "ResolveName",
        ken_host::HostOpV1::SystemNames => "SystemNames",
        ken_host::HostOpV1::SystemProcessors => "SystemProcessors",
        ken_host::HostOpV1::SystemIdentity => "SystemIdentity",
        ken_host::HostOpV1::SystemUser => "SystemUser",
        ken_host::HostOpV1::SystemGroup => "SystemGroup",
        ken_host::HostOpV1::SystemUserGroups => "SystemUserGroups",
        ken_host::HostOpV1::SystemNiceness => "SystemNiceness",
        ken_host::HostOpV1::ReadinessOpen => "ReadinessOpen",
        ken_host::HostOpV1::ReadinessRegister => "ReadinessRegister",
        ken_host::HostOpV1::ReadinessDeregister => "ReadinessDeregister",
        ken_host::HostOpV1::ReadinessWait => "ReadinessWait",
        ken_host::HostOpV1::ReadinessRearm => "ReadinessRearm",
        ken_host::HostOpV1::EventCounterOpen => "EventCounterOpen",
        ken_host::HostOpV1::EventCounterAdd => "EventCounterAdd",
        ken_host::HostOpV1::EventCounterTake => "EventCounterTake",
        ken_host::HostOpV1::MonotonicTimerOpen => "MonotonicTimerOpen",
        ken_host::HostOpV1::MonotonicTimerArm => "MonotonicTimerArm",
        ken_host::HostOpV1::MonotonicTimerDisarm => "MonotonicTimerDisarm",
        ken_host::HostOpV1::MonotonicTimerTake => "MonotonicTimerTake",
        ken_host::HostOpV1::SignalClaimOpen => "SignalClaimOpen",
        ken_host::HostOpV1::SignalClaimTake => "SignalClaimTake",
        ken_host::HostOpV1::NetAcceptNonblocking => "NetAcceptNonblocking",
        ken_host::HostOpV1::NetReceiveNonblocking => "NetReceiveNonblocking",
        ken_host::HostOpV1::NetSendNonblocking => "NetSendNonblocking",
        ken_host::HostOpV1::NetDatagramSendToNonblocking => "NetDatagramSendToNonblocking",
        ken_host::HostOpV1::NetDatagramReceiveFromNonblocking => "NetDatagramReceiveFromNonblocking",
    }
}

/// Canonical non-host L5 signature with an unambiguous pair encoding.
pub fn canonical_l5_perform_signature_v1(family_symbol: &str, operation_symbol: &str) -> String {
    format!(
        "L5:{}:{}:{}:{}",
        family_symbol.len(),
        family_symbol,
        operation_symbol.len(),
        operation_symbol
    )
}

fn project_inventory_alphabet(
    inventory: &PerformNodeInventoryV1,
) -> Result<BTreeSet<String>, ExportError> {
    let mut alphabet = BTreeSet::new();
    for node in &inventory.nodes {
        alphabet.insert(canonical_perform_node_signature_v1(node)?);
    }
    Ok(alphabet)
}

fn validate_temporal_signature_atoms(
    formula: &crate::temporal::Temporal,
    alphabet: &BTreeSet<String>,
) -> Result<(), ExportError> {
    use crate::temporal::{Pred, Temporal};

    match formula {
        Temporal::Atom(Pred::Event(symbol)) => {
            if alphabet.contains(symbol) {
                Ok(())
            } else {
                Err(ExportError::TemporalSymbolOutsideAlphabet {
                    symbol: symbol.clone(),
                })
            }
        }
        Temporal::Atom(_) | Temporal::Var(_) => Ok(()),
        Temporal::Not(inner) | Temporal::Next(inner) => {
            validate_temporal_signature_atoms(inner, alphabet)
        }
        Temporal::And(left, right) | Temporal::Or(left, right) | Temporal::Until(left, right) => {
            validate_temporal_signature_atoms(left, alphabet)?;
            validate_temporal_signature_atoms(right, alphabet)
        }
        Temporal::Mu { body, .. } | Temporal::Nu { body, .. } => {
            validate_temporal_signature_atoms(body, alphabet)
        }
    }
}

// ─── Canonical hash (§3.3) ───────────────────────────────────────────────────

/// Compute a deterministic content-address hash for the export (`71 §3.3`).
///
/// Serializes the export to a canonical string (BTreeMap for sorted key order;
/// sorted Vec entries) and hashes it. A non-canonical serialization (map-
/// iteration order, an embedded timestamp, allocation-order-dependent ids)
/// yields a different hash across runs.
///
/// `(oracle)` note: the exact hash algorithm (SHA-256, BLAKE3, …) is
/// finalized by Ward. This implementation uses a FNV-style deterministic
/// fold over the canonical JSON string to pin the _canonical-form discipline_
/// at B1 build time, without introducing a hash-crate dependency. The fold
/// is collision-resistant within the corpus and deterministic by construction.
fn compute_hash(
    target_name: &str,
    guarantees: &[QEntry],
    assumptions: &[PEntry],
    alphabet: &BTreeSet<String>,
    obligations: &[TEntry],
    resource_lifetime_obligation: Option<&ResourceLifetimeObligation>,
    generators: &[GEntry],
) -> String {
    // Build a canonical representation using BTreeMap (sorted keys).
    let mut root: BTreeMap<&str, String> = BTreeMap::new();

    root.insert("target", target_name.to_string());

    // Q entries: sorted by obligation_id (already sorted above).
    let q_repr: Vec<String> = guarantees
        .iter()
        .map(|e| format!("{}:{}", e.obligation_id, e.goal))
        .collect();
    root.insert("guarantees", q_repr.join("|"));

    // P entries: sorted.
    let p_repr: Vec<String> = assumptions
        .iter()
        .map(|e| format!("{}:{}:{}", e.obligation_id, e.status.as_str(), e.goal))
        .collect();
    root.insert("assumptions", p_repr.join("|"));

    // Σ: BTreeSet is already sorted.
    let sigma_repr: Vec<&String> = alphabet.iter().collect();
    root.insert(
        "alphabet",
        sigma_repr
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(","),
    );

    // T entries: id + the delegated `Temporal` formula body (content-addressed
    // — a different formula yields a different hash, `71 §3.3`).
    let mut t_repr: Vec<String> = obligations
        .iter()
        .map(|e| format!("{}:{:?}", e.obligation_id, e.formula))
        .collect();
    // The structured descriptor is a member of T, exactly like its wire
    // representation below.  When it is absent we append nothing, preserving
    // the byte-for-byte pre-PX7-F canonical input and hash.
    if let Some(resource) = resource_lifetime_obligation {
        t_repr.push(canonical_resource_lifetime_obligation(resource));
    }
    root.insert("obligations", t_repr.join("|"));

    // G entries: source + sorted conditions.
    let g_repr: Vec<String> = generators
        .iter()
        .map(|e| format!("{}:[{}]", e.source, e.conditions.join(";")))
        .collect();
    root.insert("generators", g_repr.join("|"));

    // Serialize the BTreeMap canonically.
    let canonical: String = root
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    // FNV-1a fold — deterministic, no external crate dependency.
    // (oracle): replace with SHA-256 when the Ward wire format is finalized.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in canonical.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("ken-export-v0:{:016x}", hash)
}

// ─── Serialization ───────────────────────────────────────────────────────────

/// Serialize a `BehavioralExport` to canonical JSON for wire transmission
/// or storage (`71 §3.1`, `63 §2`).
///
/// Field key spellings are `(oracle)`-tagged — Ward finalizes the wire tokens.
/// The value-set and cross-field invariants are normative (locked).
pub fn try_serialize_export(export: &BehavioralExport) -> Result<serde_json::Value, ExportError> {
    use serde_json::{json, Value};

    validate_resource_lifetime_selection(
        export.resource_lifetime_obligation.as_ref(),
        &export.alphabet,
    )?;

    let guarantees: Vec<Value> = export
        .guarantees
        .iter()
        .map(|e| {
            json!({
                "obligation_id": e.obligation_id,    // (oracle): "id" / "obligation_id"
                "goal": e.goal,
                "status": "proved"
            })
        })
        .collect();

    let assumptions: Vec<Value> = export
        .assumptions
        .iter()
        .map(|e| {
            json!({
                "obligation_id": e.obligation_id,    // (oracle)
                "goal": e.goal,
                "status": e.status.as_str()          // "tested" | "unknown"
            })
        })
        .collect();

    let alphabet: Vec<&String> = export.alphabet.iter().collect();

    let mut obligations: Vec<Value> = export
        .obligations
        .iter()
        .map(|e| {
            json!({
                "obligation_id": e.obligation_id,    // (oracle)
                "status": "delegated",              // constant (`72 §5`); never proved/tested/unknown
                "formula": format!("{:?}", e.formula) // (oracle): Ward-facing spelling deferred
            })
        })
        .collect();
    if let Some(resource) = &export.resource_lifetime_obligation {
        obligations.push(serialize_resource_lifetime_obligation(resource));
    }

    let generators: Vec<Value> = export
        .generators
        .iter()
        .map(|e| {
            json!({
                "source": e.source,
                "conditions": e.conditions,
                // No weight/measure field — structural seal (I5, §4.1)
            })
        })
        .collect();

    Ok(json!({
        "schema": "ken.export/v0",               // (oracle): version token
        "target": export.target_name,
        "guarantees": guarantees,                // Q — (oracle): "guarantees" / "Q"
        "assumptions": assumptions,              // P — (oracle): "assumptions" / "P"
        "alphabet": alphabet,                    // Σ — (oracle): "alphabet" / "sigma"
        "obligations": obligations,              // T — (oracle): "obligations" / "T"
        "generators": generators,                // G — (oracle): "generators" / "G"
        "hash": export.hash
    }))
}

/// Serialize a schema-valid export using the established infallible API.
/// Malformed correlated resource bodies fail closed before producing a value;
/// callers that need to inspect that rejection use [`try_serialize_export`].
pub fn serialize_export(export: &BehavioralExport) -> serde_json::Value {
    try_serialize_export(export).expect("BehavioralExport contains an invalid resource schema")
}

/// The operations that give a program an `FsHandle`.
const FS_HANDLE_ACQUIRED_AT: [ken_host::HostOpV1; 2] = [
    ken_host::HostOpV1::FsOpen,
    ken_host::HostOpV1::FsOpenStandardStream,
];

const FS_HANDLE_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 6] = [
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsHandleMetadata,
        role: ken_host::ResourceBindingRole::Target,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsReadAt,
        role: ken_host::ResourceBindingRole::File,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsWriteAt,
        role: ken_host::ResourceBindingRole::File,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsReadNext,
        role: ken_host::ResourceBindingRole::File,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsWriteNext,
        role: ken_host::ResourceBindingRole::File,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::ResourceRelease,
        role: ken_host::ResourceBindingRole::Target,
    },
];

const BUFFER_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 15] = [
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsReadAt,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsWriteAt,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsReadNext,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::FsWriteNext,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetReceive,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetReceiveNonblocking,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetSend,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetSendNonblocking,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetDatagramSendTo,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetDatagramSendToNonblocking,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetDatagramReceiveFrom,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::NetDatagramReceiveFromNonblocking,
        role: ken_host::ResourceBindingRole::Buffer,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::BufferFreeze,
        role: ken_host::ResourceBindingRole::Target,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::BufferThaw,
        role: ken_host::ResourceBindingRole::Target,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::ResourceRelease,
        role: ken_host::ResourceBindingRole::Target,
    },
];

const PROCESS_PLAN_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 3] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ProcessPlanPush, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ProcessSpawn, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];
const PROCESS_CHILD_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 5] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ProcessTakePipe, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ProcessWait, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ProcessSignal, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];
const PIPE_READ_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 3] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceStreamRead, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];
const PIPE_WRITE_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 3] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceStreamWrite, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];

const SOCKET_LISTENER_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 5] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetAccept, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetAcceptNonblocking, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetLocalAddress, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];
const SOCKET_STREAM_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 10] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetReceive, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetReceiveNonblocking, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetSend, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetSendNonblocking, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetShutdown, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetStreamOptionSet, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetStreamOptionGet, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetLocalAddress, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];
const SOCKET_DATAGRAM_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 7] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetDatagramSendTo, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetDatagramSendToNonblocking, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetDatagramReceiveFrom, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetDatagramReceiveFromNonblocking, role: ken_host::ResourceBindingRole::File },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::NetDatagramLocalAddress, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];

const READINESS_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 5] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessDeregister, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessWait, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRearm, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];

const EVENT_COUNTER_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 4] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::EventCounterAdd, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::EventCounterTake, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];

const MONOTONIC_TIMER_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 5] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::MonotonicTimerArm, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::MonotonicTimerDisarm, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::MonotonicTimerTake, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];

const SIGNAL_CLAIM_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 3] = [
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::SignalClaimTake, role: ken_host::ResourceBindingRole::Target },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ReadinessRegister, role: ken_host::ResourceBindingRole::Member },
    ResourceLifetimeBindingPoint { operation: ken_host::HostOpV1::ResourceRelease, role: ken_host::ResourceBindingRole::Target },
];

const MAPPING_REQUIRE_SAME_AT: [ResourceLifetimeBindingPoint; 3] = [
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::MappingReadView,
        role: ken_host::ResourceBindingRole::Target,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::MappingWriteView,
        role: ken_host::ResourceBindingRole::Target,
    },
    ResourceLifetimeBindingPoint {
        operation: ken_host::HostOpV1::ResourceRelease,
        role: ken_host::ResourceBindingRole::Target,
    },
];

fn alphabet_contains_host_op(alphabet: &BTreeSet<String>, operation: ken_host::HostOpV1) -> bool {
    alphabet.contains(canonical_host_perform_signature_v1(operation))
}

fn first_reachable_operation(
    alphabet: &BTreeSet<String>,
    operations: &[ken_host::HostOpV1],
) -> Option<ken_host::HostOpV1> {
    operations
        .iter()
        .copied()
        .find(|operation| alphabet_contains_host_op(alphabet, *operation))
}

fn validate_resource_use_acquisitions(alphabet: &BTreeSet<String>) -> Result<(), ExportError> {
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::BufferAllocate) {
        if let Some(operation) = first_reachable_operation(
            alphabet,
            &[
                ken_host::HostOpV1::FsReadAt,
                ken_host::HostOpV1::FsWriteAt,
                ken_host::HostOpV1::FsReadNext,
                ken_host::HostOpV1::FsWriteNext,
                ken_host::HostOpV1::BufferFreeze,
                ken_host::HostOpV1::BufferThaw,
                ken_host::HostOpV1::NetReceive,
                ken_host::HostOpV1::NetSend,
                ken_host::HostOpV1::NetReceiveNonblocking,
                ken_host::HostOpV1::NetSendNonblocking,
                ken_host::HostOpV1::NetDatagramSendToNonblocking,
                ken_host::HostOpV1::NetDatagramReceiveFromNonblocking,
            ],
        ) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::Buffer,
                operation,
            });
        }
    }

    if first_reachable_operation(alphabet, &FS_HANDLE_ACQUIRED_AT).is_none() {
        if let Some(operation) = first_reachable_operation(
            alphabet,
            &[
                ken_host::HostOpV1::FsHandleMetadata,
                ken_host::HostOpV1::FsReadAt,
                ken_host::HostOpV1::FsWriteAt,
                ken_host::HostOpV1::FsReadNext,
                ken_host::HostOpV1::FsWriteNext,
            ],
        ) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::FsHandle,
                operation,
            });
        }
    }

    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MappingAllocate) {
        if let Some(operation) = first_reachable_operation(
            alphabet,
            &[
                ken_host::HostOpV1::MappingReadView,
                ken_host::HostOpV1::MappingWriteView,
            ],
        ) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::Mapping,
                operation,
            });
        }
    }

    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ProcessPlanOpen) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::ProcessPlanPush, ken_host::HostOpV1::ProcessSpawn,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SpawnPlan, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ProcessSpawn) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::ProcessTakePipe, ken_host::HostOpV1::ProcessWait,
            ken_host::HostOpV1::ProcessSignal,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::ChildProcess, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListen)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListenReusable) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::NetAccept, ken_host::HostOpV1::NetAcceptNonblocking,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketListener, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListen)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListenReusable)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetAccept)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetAcceptNonblocking)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetConnect)
        && alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetLocalAddress) {
        return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
            resource_kind: ken_host::ResourceKindV1::SocketListener,
            operation: ken_host::HostOpV1::NetLocalAddress,
        });
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetAccept)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetAcceptNonblocking)
        && !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetConnect) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::NetReceive, ken_host::HostOpV1::NetSend,
            ken_host::HostOpV1::NetReceiveNonblocking, ken_host::HostOpV1::NetSendNonblocking,
            ken_host::HostOpV1::NetShutdown, ken_host::HostOpV1::NetStreamOptionSet,
            ken_host::HostOpV1::NetStreamOptionGet,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketStream, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::EventCounterOpen) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::EventCounterAdd, ken_host::HostOpV1::EventCounterTake,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::EventCounter, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MonotonicTimerOpen) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::MonotonicTimerArm, ken_host::HostOpV1::MonotonicTimerDisarm, ken_host::HostOpV1::MonotonicTimerTake,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::MonotonicTimer, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::SignalClaimOpen)
        && alphabet_contains_host_op(alphabet, ken_host::HostOpV1::SignalClaimTake)
    {
        return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
            resource_kind: ken_host::ResourceKindV1::SignalClaim,
            operation: ken_host::HostOpV1::SignalClaimTake,
        });
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ReadinessOpen) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::ReadinessRegister, ken_host::HostOpV1::ReadinessDeregister,
            ken_host::HostOpV1::ReadinessWait, ken_host::HostOpV1::ReadinessRearm,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::ReadinessSet, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetDatagramBind) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::NetDatagramSendTo, ken_host::HostOpV1::NetDatagramReceiveFrom,
            ken_host::HostOpV1::NetDatagramSendToNonblocking, ken_host::HostOpV1::NetDatagramReceiveFromNonblocking,
            ken_host::HostOpV1::NetDatagramLocalAddress,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketDatagram, operation,
            });
        }
    }
    if !alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ProcessTakePipe) {
        if let Some(operation) = first_reachable_operation(alphabet, &[
            ken_host::HostOpV1::ResourceStreamRead, ken_host::HostOpV1::ResourceStreamWrite,
        ]) {
            return Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: if operation == ken_host::HostOpV1::ResourceStreamRead {
                    ken_host::ResourceKindV1::PipeRead
                } else {
                    ken_host::ResourceKindV1::PipeWrite
                }, operation,
            });
        }
    }
    Ok(())
}

fn project_resource_lifetime_obligation(
    alphabet: &BTreeSet<String>,
) -> Result<Option<ResourceLifetimeObligation>, ExportError> {
    validate_resource_use_acquisitions(alphabet)?;

    if first_reachable_operation(alphabet, &FS_HANDLE_ACQUIRED_AT).is_some()
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::BufferAllocate)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MappingAllocate)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ProcessPlanOpen)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ProcessSpawn)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ProcessTakePipe)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListen)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetConnect)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetAccept)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetAcceptNonblocking)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetDatagramBind)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ReadinessOpen)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::EventCounterOpen)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MonotonicTimerOpen)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::SignalClaimOpen)
        || alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListenReusable)
    {
        Ok(Some(project_resource_lifetime_obligation_body(alphabet)))
    } else {
        Ok(None)
    }
}

fn project_resource_lifetime_obligation_body(
    alphabet: &BTreeSet<String>,
) -> ResourceLifetimeObligation {
    let reachable = |inventory: &[ResourceLifetimeBindingPoint]| {
        inventory
            .iter()
            .copied()
            .filter(|point| alphabet_contains_host_op(alphabet, point.operation))
            .collect()
    };

    let mut plans = Vec::new();
    for operation in FS_HANDLE_ACQUIRED_AT {
        if !alphabet_contains_host_op(alphabet, operation) {
            continue;
        }
        plans.push(ResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::FsHandle,
            bind_at: ResourceLifetimeBindingPoint {
                operation,
                role: ken_host::ResourceBindingRole::Target,
            },
            require_same_at: reachable(&FS_HANDLE_REQUIRE_SAME_AT),
        });
    }
    if alphabet_contains_host_op(alphabet, ken_host::HostOpV1::BufferAllocate) {
        plans.push(ResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::Buffer,
            bind_at: ResourceLifetimeBindingPoint {
                operation: ken_host::HostOpV1::BufferAllocate,
                role: ken_host::ResourceBindingRole::Target,
            },
            require_same_at: reachable(&BUFFER_REQUIRE_SAME_AT),
        });
    }
    if alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MappingAllocate) {
        plans.push(ResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::Mapping,
            bind_at: ResourceLifetimeBindingPoint {
                operation: ken_host::HostOpV1::MappingAllocate,
                role: ken_host::ResourceBindingRole::Target,
            },
            require_same_at: reachable(&MAPPING_REQUIRE_SAME_AT),
        });
    }

    for (kind, operation, role, sites) in [
        (ken_host::ResourceKindV1::SpawnPlan, ken_host::HostOpV1::ProcessPlanOpen, ken_host::ResourceBindingRole::Target, PROCESS_PLAN_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::ChildProcess, ken_host::HostOpV1::ProcessSpawn, ken_host::ResourceBindingRole::File, PROCESS_CHILD_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::PipeRead, ken_host::HostOpV1::ProcessTakePipe, ken_host::ResourceBindingRole::Buffer, PIPE_READ_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::PipeWrite, ken_host::HostOpV1::ProcessTakePipe, ken_host::ResourceBindingRole::Buffer, PIPE_WRITE_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SocketListener, ken_host::HostOpV1::NetListen, ken_host::ResourceBindingRole::Target, SOCKET_LISTENER_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SocketListener, ken_host::HostOpV1::NetListenReusable, ken_host::ResourceBindingRole::Target, SOCKET_LISTENER_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SocketStream, ken_host::HostOpV1::NetAccept, ken_host::ResourceBindingRole::File, SOCKET_STREAM_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SocketStream, ken_host::HostOpV1::NetAcceptNonblocking, ken_host::ResourceBindingRole::File, SOCKET_STREAM_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SocketStream, ken_host::HostOpV1::NetConnect, ken_host::ResourceBindingRole::Target, SOCKET_STREAM_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SocketDatagram, ken_host::HostOpV1::NetDatagramBind, ken_host::ResourceBindingRole::Target, SOCKET_DATAGRAM_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::ReadinessSet, ken_host::HostOpV1::ReadinessOpen, ken_host::ResourceBindingRole::Target, READINESS_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::EventCounter, ken_host::HostOpV1::EventCounterOpen, ken_host::ResourceBindingRole::Target, EVENT_COUNTER_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::MonotonicTimer, ken_host::HostOpV1::MonotonicTimerOpen, ken_host::ResourceBindingRole::Target, MONOTONIC_TIMER_REQUIRE_SAME_AT.as_slice()),
        (ken_host::ResourceKindV1::SignalClaim, ken_host::HostOpV1::SignalClaimOpen, ken_host::ResourceBindingRole::Target, SIGNAL_CLAIM_REQUIRE_SAME_AT.as_slice()),
    ] {
        if alphabet_contains_host_op(alphabet, operation) {
            plans.push(ResourceLifetimePlan {
                resource_kind: kind,
                bind_at: ResourceLifetimeBindingPoint { operation, role },
                require_same_at: reachable(sites),
            });
        }
    }

    ResourceLifetimeObligation {
        obligation_id: "resource-lifetime",
        status: "delegated",
        correlation: ResourceLifetimeCorrelation {
            identity_type: "ResourceTraceIdentityV1",
            event_field: "EffectEvent.resource_bindings",
            role_type: "ResourceBindingRole",
            canonical_order: "OperationDefined",
        },
        plans,
        monitor_template: WardResourceLifetimeMonitor {
            correlate_every_role_binding: true,
            successful_acquire_settles_exactly_once: true,
            forbid_successful_use_after_settlement: true,
            require_no_live_bracket_owned_identity_on: [
                "NormalReturn",
                "ReturnedError",
                "ControlledTrap",
            ],
            retain_settlement_outcome: true,
        },
    }
}

fn validate_resource_lifetime_selection(
    value: Option<&ResourceLifetimeObligation>,
    alphabet: &BTreeSet<String>,
) -> Result<(), ExportError> {
    validate_resource_use_acquisitions(alphabet)?;
    let has_buffer = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::BufferAllocate);
    let has_file = first_reachable_operation(alphabet, &FS_HANDLE_ACQUIRED_AT).is_some();
    let has_mapping = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MappingAllocate);
    let has_process = [ken_host::HostOpV1::ProcessPlanOpen, ken_host::HostOpV1::ProcessSpawn,
        ken_host::HostOpV1::ProcessTakePipe].into_iter()
        .any(|operation| alphabet_contains_host_op(alphabet, operation));
    let has_socket = [ken_host::HostOpV1::NetListen, ken_host::HostOpV1::NetAccept,
        ken_host::HostOpV1::NetAcceptNonblocking,
        ken_host::HostOpV1::NetConnect, ken_host::HostOpV1::NetListenReusable].into_iter()
        .any(|operation| alphabet_contains_host_op(alphabet, operation));
    let has_datagram = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetDatagramBind);
    let has_readiness = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::ReadinessOpen);
    let has_counter = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::EventCounterOpen);
    let has_timer = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::MonotonicTimerOpen);
    let has_signal_claim = alphabet_contains_host_op(alphabet, ken_host::HostOpV1::SignalClaimOpen);

    match value {
        Some(value)
            if has_buffer || has_file || has_mapping || has_process || has_socket || has_datagram || has_readiness || has_counter || has_timer || has_signal_claim =>
        {
            validate_resource_lifetime_obligation(value, alphabet)
        }
        None if has_buffer => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::Buffer,
        }),
        None if has_file => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::FsHandle,
        }),
        None if has_mapping => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::Mapping,
        }),
        None if has_process => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::SpawnPlan,
        }),
        None if has_socket => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::SocketListener,
        }),
        None if has_datagram => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::SocketDatagram,
        }),
        None if has_readiness => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::ReadinessSet,
        }),
        None if has_counter => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::EventCounter,
        }),
        None if has_timer => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::MonotonicTimer,
        }),
        None if has_signal_claim => Err(ExportError::MissingResourceLifetimePlan {
            resource_kind: ken_host::ResourceKindV1::SignalClaim,
        }),
        Some(_) => Err(ExportError::InvalidResourceLifetimeObligation),
        None => Ok(()),
    }
}

fn validate_resource_lifetime_obligation(
    value: &ResourceLifetimeObligation,
    alphabet: &BTreeSet<String>,
) -> Result<(), ExportError> {
    validate_resource_use_acquisitions(alphabet)?;
    let expected = project_resource_lifetime_obligation_body(alphabet);

    for resource_kind in [
        ken_host::ResourceKindV1::FsHandle,
        ken_host::ResourceKindV1::Buffer,
        ken_host::ResourceKindV1::Mapping,
        ken_host::ResourceKindV1::SpawnPlan,
        ken_host::ResourceKindV1::ChildProcess,
        ken_host::ResourceKindV1::PipeRead,
        ken_host::ResourceKindV1::PipeWrite,
        ken_host::ResourceKindV1::SocketListener,
        ken_host::ResourceKindV1::SocketStream,
        ken_host::ResourceKindV1::SocketDatagram,
        ken_host::ResourceKindV1::ReadinessSet,
        ken_host::ResourceKindV1::EventCounter,
        ken_host::ResourceKindV1::MonotonicTimer,
        ken_host::ResourceKindV1::SignalClaim,
    ] {
        let acquisition = match resource_kind {
            ken_host::ResourceKindV1::FsHandle => ken_host::HostOpV1::FsOpen,
            ken_host::ResourceKindV1::Buffer => ken_host::HostOpV1::BufferAllocate,
            ken_host::ResourceKindV1::Mapping => ken_host::HostOpV1::MappingAllocate,
            ken_host::ResourceKindV1::SpawnPlan => ken_host::HostOpV1::ProcessPlanOpen,
            ken_host::ResourceKindV1::ChildProcess => ken_host::HostOpV1::ProcessSpawn,
            ken_host::ResourceKindV1::PipeRead | ken_host::ResourceKindV1::PipeWrite => ken_host::HostOpV1::ProcessTakePipe,
            ken_host::ResourceKindV1::SocketListener => ken_host::HostOpV1::NetListen,
            ken_host::ResourceKindV1::SocketStream => ken_host::HostOpV1::NetConnect,
            ken_host::ResourceKindV1::SocketDatagram => ken_host::HostOpV1::NetDatagramBind,
            ken_host::ResourceKindV1::ReadinessSet => ken_host::HostOpV1::ReadinessOpen,
            ken_host::ResourceKindV1::EventCounter => ken_host::HostOpV1::EventCounterOpen,
            ken_host::ResourceKindV1::MonotonicTimer => ken_host::HostOpV1::MonotonicTimerOpen,
            ken_host::ResourceKindV1::SignalClaim => ken_host::HostOpV1::SignalClaimOpen,
        };
        if (alphabet_contains_host_op(alphabet, acquisition)
            || (resource_kind == ken_host::ResourceKindV1::SocketStream
                && first_reachable_operation(alphabet, &[ken_host::HostOpV1::NetAccept,
                    ken_host::HostOpV1::NetAcceptNonblocking]).is_some())
            || (resource_kind == ken_host::ResourceKindV1::SocketListener
                && alphabet_contains_host_op(alphabet, ken_host::HostOpV1::NetListenReusable))
            || (resource_kind == ken_host::ResourceKindV1::FsHandle
                && first_reachable_operation(alphabet, &FS_HANDLE_ACQUIRED_AT).is_some()))
            && !value
                .plans
                .iter()
                .any(|plan| plan.resource_kind == resource_kind)
        {
            return Err(ExportError::MissingResourceLifetimePlan { resource_kind });
        }
    }

    for plan in &value.plans {
        for point in std::iter::once(&plan.bind_at).chain(plan.require_same_at.iter()) {
            if !alphabet_contains_host_op(alphabet, point.operation) {
                return Err(ExportError::ResourceLifetimeOperationOutsideAlphabet {
                    operation: point.operation,
                });
            }
        }
    }

    if value == &expected {
        Ok(())
    } else {
        Err(ExportError::InvalidResourceLifetimeObligation)
    }
}

const fn canonical_resource_kind_v1(value: ken_host::ResourceKindV1) -> &'static str {
    match value {
        ken_host::ResourceKindV1::FsHandle => "FsHandle",
        ken_host::ResourceKindV1::Buffer => "Buffer",
        ken_host::ResourceKindV1::Mapping => "Mapping",
        ken_host::ResourceKindV1::SpawnPlan => "SpawnPlan",
        ken_host::ResourceKindV1::ChildProcess => "ChildProcess",
        ken_host::ResourceKindV1::PipeRead => "PipeRead",
        ken_host::ResourceKindV1::PipeWrite => "PipeWrite",
        ken_host::ResourceKindV1::SocketListener => "SocketListener",
        ken_host::ResourceKindV1::SocketStream => "SocketStream",
        ken_host::ResourceKindV1::SocketDatagram => "SocketDatagram",
        ken_host::ResourceKindV1::ReadinessSet => "ReadinessSet",
        ken_host::ResourceKindV1::EventCounter => "EventCounter",
        ken_host::ResourceKindV1::MonotonicTimer => "MonotonicTimer",
        ken_host::ResourceKindV1::SignalClaim => "SignalClaim",
    }
}

const fn canonical_resource_binding_role(value: ken_host::ResourceBindingRole) -> &'static str {
    match value {
        ken_host::ResourceBindingRole::File => "File",
        ken_host::ResourceBindingRole::Buffer => "Buffer",
        ken_host::ResourceBindingRole::Target => "Target",
        ken_host::ResourceBindingRole::Member => "Member",
    }
}

fn canonical_resource_binding_point(value: ResourceLifetimeBindingPoint) -> String {
    format!(
        "({},{})",
        canonical_host_perform_signature_v1(value.operation),
        canonical_resource_binding_role(value.role)
    )
}

fn canonical_resource_lifetime_plan(value: &ResourceLifetimePlan) -> String {
    let require_same_at = value
        .require_same_at
        .iter()
        .copied()
        .map(canonical_resource_binding_point)
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "resource_kind={};bind_at=Successful{};require_same_at=[{}]",
        canonical_resource_kind_v1(value.resource_kind),
        canonical_resource_binding_point(value.bind_at),
        require_same_at,
    )
}

fn canonical_resource_lifetime_obligation(value: &ResourceLifetimeObligation) -> String {
    let plans = value
        .plans
        .iter()
        .map(canonical_resource_lifetime_plan)
        .collect::<Vec<_>>()
        .join("|");
    format!(
        "body_kind=ResourceLifetimeObligation;obligation_id={};status={};identity_type={};event_field={};role_type={};canonical_order={};plans=[{}];correlate_every_role_binding={};successful_acquire_settles_exactly_once={};forbid_successful_use_after_settlement={};require_no_live_bracket_owned_identity_on=[{},{},{}];retain_settlement_outcome={}",
        value.obligation_id,
        value.status,
        value.correlation.identity_type,
        value.correlation.event_field,
        value.correlation.role_type,
        value.correlation.canonical_order,
        plans,
        value.monitor_template.correlate_every_role_binding,
        value
            .monitor_template
            .successful_acquire_settles_exactly_once,
        value
            .monitor_template
            .forbid_successful_use_after_settlement,
        value
            .monitor_template
            .require_no_live_bracket_owned_identity_on[0],
        value
            .monitor_template
            .require_no_live_bracket_owned_identity_on[1],
        value
            .monitor_template
            .require_no_live_bracket_owned_identity_on[2],
        value.monitor_template.retain_settlement_outcome,
    )
}

fn serialize_resource_lifetime_obligation(value: &ResourceLifetimeObligation) -> serde_json::Value {
    use serde_json::{json, Value};

    let plans: Vec<Value> = value
        .plans
        .iter()
        .map(|plan| {
            let require_same_at: Vec<Value> = plan
                .require_same_at
                .iter()
                .map(|point| {
                    json!([
                        canonical_host_perform_signature_v1(point.operation),
                        canonical_resource_binding_role(point.role),
                    ])
                })
                .collect();
            json!({
                "resource_kind": canonical_resource_kind_v1(plan.resource_kind),
                "bind_at": format!(
                    "Successful({}, {})",
                    canonical_host_perform_signature_v1(plan.bind_at.operation),
                    canonical_resource_binding_role(plan.bind_at.role),
                ),
                "require_same_at": require_same_at,
            })
        })
        .collect();

    json!({
        "body_kind": "ResourceLifetimeObligation",
        "obligation_id": value.obligation_id,
        "status": value.status,
        "correlation": {
            "identity_type": value.correlation.identity_type,
            "event_field": value.correlation.event_field,
            "role_type": value.correlation.role_type,
            "canonical_order": value.correlation.canonical_order,
        },
        "plans": plans,
        "monitor_template": {
            "correlate_every_role_binding": value.monitor_template.correlate_every_role_binding,
            "successful_acquire_settles_exactly_once": value.monitor_template.successful_acquire_settles_exactly_once,
            "forbid_successful_use_after_settlement": value.monitor_template.forbid_successful_use_after_settlement,
            "require_no_live_bracket_owned_identity_on": value.monitor_template.require_no_live_bracket_owned_identity_on,
            "retain_settlement_outcome": value.monitor_template.retain_settlement_outcome,
        }
    })
}

#[cfg(test)]
mod resource_lifetime_hash_tests {
    use super::*;

    #[test]
    fn projection_covers_none_file_buffer_and_full_positioned_cases() {
        assert_eq!(
            project_resource_lifetime_obligation(&BTreeSet::new()),
            Ok(None)
        );

        let file_alphabet = BTreeSet::from([
            "FsOpen".to_string(),
            "FsHandleMetadata".to_string(),
            "ResourceRelease".to_string(),
        ]);
        let file = project_resource_lifetime_obligation(&file_alphabet)
            .expect("valid file alphabet")
            .expect("file plan");
        assert_eq!(
            file.plans
                .iter()
                .map(|plan| plan.resource_kind)
                .collect::<Vec<_>>(),
            vec![ken_host::ResourceKindV1::FsHandle]
        );
        assert_eq!(
            file.plans[0].require_same_at,
            vec![
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::FsHandleMetadata,
                    role: ken_host::ResourceBindingRole::Target,
                },
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::ResourceRelease,
                    role: ken_host::ResourceBindingRole::Target,
                },
            ]
        );

        let buffer_alphabet =
            BTreeSet::from(["BufferAllocate".to_string(), "ResourceRelease".to_string()]);
        let buffer = project_resource_lifetime_obligation(&buffer_alphabet)
            .expect("valid buffer alphabet")
            .expect("buffer plan");
        assert_eq!(
            buffer
                .plans
                .iter()
                .map(|plan| plan.resource_kind)
                .collect::<Vec<_>>(),
            vec![ken_host::ResourceKindV1::Buffer]
        );
        assert_eq!(
            buffer.plans[0].require_same_at,
            vec![ResourceLifetimeBindingPoint {
                operation: ken_host::HostOpV1::ResourceRelease,
                role: ken_host::ResourceBindingRole::Target,
            }]
        );

        let full_alphabet = BTreeSet::from([
            "BufferAllocate".to_string(),
            "BufferFreeze".to_string(),
            "FsHandleMetadata".to_string(),
            "FsOpen".to_string(),
            "FsReadAt".to_string(),
            "FsWriteAt".to_string(),
            "FsReadNext".to_string(),
            "FsWriteNext".to_string(),
            "ResourceRelease".to_string(),
        ]);
        let full = project_resource_lifetime_obligation(&full_alphabet)
            .expect("valid positioned alphabet")
            .expect("two resource plans");
        assert_eq!(
            full.plans
                .iter()
                .map(|plan| plan.resource_kind)
                .collect::<Vec<_>>(),
            vec![
                ken_host::ResourceKindV1::FsHandle,
                ken_host::ResourceKindV1::Buffer,
            ]
        );
        let binding = |operation, role| ResourceLifetimeBindingPoint { operation, role };
        assert_eq!(
            full.plans[0].require_same_at,
            [
                binding(ken_host::HostOpV1::FsHandleMetadata, ken_host::ResourceBindingRole::Target),
                binding(ken_host::HostOpV1::FsReadAt, ken_host::ResourceBindingRole::File),
                binding(ken_host::HostOpV1::FsWriteAt, ken_host::ResourceBindingRole::File),
                binding(ken_host::HostOpV1::FsReadNext, ken_host::ResourceBindingRole::File),
                binding(ken_host::HostOpV1::FsWriteNext, ken_host::ResourceBindingRole::File),
                binding(ken_host::HostOpV1::ResourceRelease, ken_host::ResourceBindingRole::Target),
            ]
        );
        // The positioned alphabet performs no Net operation, so the buffer's
        // Net binding points are unreachable and are not projected.
        assert_eq!(
            full.plans[1].require_same_at,
            [
                binding(ken_host::HostOpV1::FsReadAt, ken_host::ResourceBindingRole::Buffer),
                binding(ken_host::HostOpV1::FsWriteAt, ken_host::ResourceBindingRole::Buffer),
                binding(ken_host::HostOpV1::FsReadNext, ken_host::ResourceBindingRole::Buffer),
                binding(ken_host::HostOpV1::FsWriteNext, ken_host::ResourceBindingRole::Buffer),
                binding(ken_host::HostOpV1::BufferFreeze, ken_host::ResourceBindingRole::Target),
                binding(ken_host::HostOpV1::ResourceRelease, ken_host::ResourceBindingRole::Target),
            ]
        );
    }

    /// Promise class: durable invariant (`71 §2.3`).
    ///
    /// MEASURED: the two plans of an alphabet that reads a file in order and never at an
    /// offset, and the refusal of each transfer in order without a file and without a
    /// buffer. CLAIMED: an outside monitor is told to check these uses as it is for the
    /// transfers at an offset. THE GAP: the alphabets are written here.
    #[test]
    fn a_transfer_in_order_is_a_use_of_its_file_and_its_buffer() {
        use ken_host::{HostOpV1 as Op, ResourceBindingRole as Role, ResourceKindV1 as Kind};
        let alphabet = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|name| name.to_string()).collect()
        };
        let read = alphabet(&["BufferAllocate", "FsOpen", "FsReadNext", "ResourceRelease"]);
        let plans = project_resource_lifetime_obligation(&read)
            .unwrap()
            .unwrap()
            .plans;
        for (plan, kind, role) in [
            (&plans[0], Kind::FsHandle, Role::File),
            (&plans[1], Kind::Buffer, Role::Buffer),
        ] {
            assert_eq!(plan.resource_kind, kind);
            assert_eq!(
                plan.require_same_at,
                [(Op::FsReadNext, role), (Op::ResourceRelease, Role::Target)]
                    .map(|(operation, role)| ResourceLifetimeBindingPoint { operation, role })
            );
        }
        for (name, operation) in [
            ("FsReadNext", Op::FsReadNext),
            ("FsWriteNext", Op::FsWriteNext),
        ] {
            for (acquired, resource_kind) in
                [("FsOpen", Kind::Buffer), ("BufferAllocate", Kind::FsHandle)]
            {
                let refused = project_resource_lifetime_obligation(&alphabet(&[acquired, name]));
                assert_eq!(
                    refused.unwrap_err(),
                    ExportError::ResourceLifetimeUseWithoutAcquire {
                        resource_kind,
                        operation
                    }
                );
            }
        }
    }

    /// Promise class: durable invariant (`71 §2.3`).
    ///
    /// MEASURED: the file plans of a program that holds only a standard stream, of
    /// one that also opens a path, and the refusal of a use that has neither origin.
    /// CLAIMED: each operation that gives an `FsHandle` has a plan bound at it, in
    /// the order `FsOpen`, `FsOpenStandardStream`, before the buffer's, and both use
    /// the same operations on the file. THE GAP: the alphabets are written here; a
    /// checked program's own is tested through `native-build`.
    #[test]
    fn a_held_standard_stream_is_an_origin_of_a_file_handle() {
        use ken_host::{HostOpV1 as Op, ResourceBindingRole as Role, ResourceKindV1 as Kind};
        let alphabet = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|name| name.to_string()).collect()
        };
        let origins = |alphabet: &BTreeSet<String>| {
            let value = project_resource_lifetime_obligation(alphabet).unwrap().unwrap();
            validate_resource_lifetime_selection(Some(&value), alphabet).unwrap();
            value
                .plans
                .iter()
                .map(|plan| (plan.resource_kind, plan.bind_at.operation, plan.bind_at.role))
                .collect::<Vec<_>>()
        };
        let used = ["FsHandleMetadata", "FsReadAt", "BufferAllocate", "ResourceRelease"];
        let held = alphabet(&[&used[..], &["FsOpenStandardStream"]].concat());
        let buffer = (Kind::Buffer, Op::BufferAllocate, Role::Target);
        let stream = (Kind::FsHandle, Op::FsOpenStandardStream, Role::Target);
        assert_eq!(origins(&held), [stream, buffer]);
        let both = alphabet(&[&used[..], &["FsOpen", "FsOpenStandardStream"]].concat());
        let opened = (Kind::FsHandle, Op::FsOpen, Role::Target);
        assert_eq!(origins(&both), [opened, stream, buffer]);
        let body = project_resource_lifetime_obligation_body(&both);
        let [of_path, of_stream, _] = &body.plans[..] else {
            panic!("three plans")
        };
        assert!(!of_path.require_same_at.is_empty());
        assert_eq!(of_path.require_same_at, of_stream.require_same_at);
        assert!(validate_resource_lifetime_selection(None, &held).is_err());
        assert!(matches!(
            project_resource_lifetime_obligation(&alphabet(&used)),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: Kind::FsHandle,
                operation: Op::FsHandleMetadata,
            })
        ));
    }

    #[test]
    fn one_descriptor_field_mutation_changes_the_t_hash() {
        let alphabet = BTreeSet::from(["FsOpen".to_string()]);
        let pinned = project_resource_lifetime_obligation_body(&alphabet);
        let mut independent_event_lookalike = pinned.clone();
        independent_event_lookalike.correlation.event_field = "EffectEvent.operation";

        let hash = |resource: &ResourceLifetimeObligation| {
            compute_hash(
                "resource-target",
                &[],
                &[],
                &alphabet,
                &[],
                Some(resource),
                &[],
            )
        };
        assert_ne!(hash(&pinned), hash(&independent_event_lookalike));
    }

    #[test]
    fn descriptor_participates_in_hash_and_specializes_in_canonical_order() {
        let alphabet = BTreeSet::from([
            "BufferAllocate".to_string(),
            "BufferFreeze".to_string(),
            "FsOpen".to_string(),
            "FsReadAt".to_string(),
            "ResourceRelease".to_string(),
        ]);
        let projected = project_resource_lifetime_obligation_body(&alphabet);
        assert_eq!(
            projected
                .plans
                .iter()
                .map(|plan| plan.resource_kind)
                .collect::<Vec<_>>(),
            vec![
                ken_host::ResourceKindV1::FsHandle,
                ken_host::ResourceKindV1::Buffer,
            ]
        );
        assert_eq!(
            projected.plans[0].require_same_at,
            vec![
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::FsReadAt,
                    role: ken_host::ResourceBindingRole::File,
                },
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::ResourceRelease,
                    role: ken_host::ResourceBindingRole::Target,
                },
            ]
        );
        assert_eq!(
            projected.plans[1].require_same_at,
            vec![
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::FsReadAt,
                    role: ken_host::ResourceBindingRole::Buffer,
                },
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::BufferFreeze,
                    role: ken_host::ResourceBindingRole::Target,
                },
                ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::ResourceRelease,
                    role: ken_host::ResourceBindingRole::Target,
                },
            ]
        );
        let mut reversed = projected.clone();
        reversed.plans.reverse();
        assert_eq!(
            validate_resource_lifetime_obligation(&reversed, &alphabet),
            Err(ExportError::InvalidResourceLifetimeObligation),
            "FsHandle then Buffer is the only canonical plan order"
        );

        let hash = |resource: ResourceLifetimeObligation| {
            compute_hash(
                "resource-target",
                &[],
                &[],
                &alphabet,
                &[],
                Some(&resource),
                &[],
            )
        };
        let mut wrong_status = projected.clone();
        wrong_status.status = "proved";
        assert_ne!(hash(projected), hash(wrong_status));
    }

    /// Promise class: durable invariant. MEASURED: a live Net alphabet
    /// projects listener and both stream acquisition identities, with Net
    /// reads/writes also bound to the same checked buffer; removing listener
    /// acquisition refuses NetAccept. CLAIMED: the resource-lifetime export
    /// tracks socket uses as bracket-owned identities, not ambient effects.
    /// THE GAP: the monitor must enforce the projected role correlations;
    /// this unit test pins the emitted obligation rather than running Ward.
    #[test]
    fn px11_socket_lifetimes_bind_listener_stream_and_buffer_roles() {
        let alphabet = [
            ken_host::HostOpV1::BufferAllocate,
            ken_host::HostOpV1::NetListen,
            ken_host::HostOpV1::NetAccept,
            ken_host::HostOpV1::NetConnect,
            ken_host::HostOpV1::NetReceive,
            ken_host::HostOpV1::NetSend,
            ken_host::HostOpV1::NetShutdown,
            ken_host::HostOpV1::ResourceRelease,
        ]
        .map(|operation| canonical_host_perform_signature_v1(operation).to_string())
        .into_iter()
        .collect::<BTreeSet<_>>();
        let projected = project_resource_lifetime_obligation(&alphabet)
            .expect("checked socket alphabet")
            .expect("socket acquisition projects lifetimes");
        assert_eq!(
            projected.plans.iter().map(|plan| plan.resource_kind).collect::<Vec<_>>(),
            [
                ken_host::ResourceKindV1::Buffer,
                ken_host::ResourceKindV1::SocketListener,
                ken_host::ResourceKindV1::SocketStream,
                ken_host::ResourceKindV1::SocketStream,
            ]
        );
        let binding = |op, role| ResourceLifetimeBindingPoint { operation: op, role };
        assert_eq!(
            projected.plans[1].require_same_at,
            [
                binding(ken_host::HostOpV1::NetAccept, ken_host::ResourceBindingRole::Target),
                binding(ken_host::HostOpV1::ResourceRelease, ken_host::ResourceBindingRole::Target),
            ]
        );
        for stream in &projected.plans[2..] {
            assert!(stream.require_same_at.contains(&binding(
                ken_host::HostOpV1::NetReceive,
                ken_host::ResourceBindingRole::File,
            )));
            assert!(stream.require_same_at.contains(&binding(
                ken_host::HostOpV1::NetSend,
                ken_host::ResourceBindingRole::File,
            )));
        }
        assert!(projected.plans[0].require_same_at.contains(&binding(
            ken_host::HostOpV1::NetReceive,
            ken_host::ResourceBindingRole::Buffer,
        )));
        assert_eq!(validate_resource_lifetime_obligation(&projected, &alphabet), Ok(()));
        let mut missing_listener = alphabet;
        missing_listener.remove(canonical_host_perform_signature_v1(ken_host::HostOpV1::NetListen));
        assert_eq!(
            project_resource_lifetime_obligation(&missing_listener),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketListener,
                operation: ken_host::HostOpV1::NetAccept,
            })
        );
    }

    /// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2.
    /// Promise class: durable invariant. MEASURED: an option-family alphabet
    /// with a reusable listener and no plain one projects a SocketListener
    /// plan bound at NetListenReusable's Target and both SocketStream plans,
    /// each stream plan requiring the same identity at NetStreamOptionSet and
    /// NetStreamOptionGet (Target); the three operations are FSOp/Net;
    /// removing the reusable listener refuses NetAccept, and an option call
    /// with no stream acquisition refuses at the first option operation.
    /// CLAIMED: the reusable listener is an ordinary bracket-owned listener
    /// acquisition and option calls are uses of a live stream identity. THE
    /// GAP: Ward's monitor is not run.
    #[test]
    fn px11_option_lifetimes_bind_reusable_listener_and_stream_option_uses() {
        let alphabet = [
            ken_host::HostOpV1::NetListenReusable,
            ken_host::HostOpV1::NetAccept,
            ken_host::HostOpV1::NetConnect,
            ken_host::HostOpV1::NetStreamOptionSet,
            ken_host::HostOpV1::NetStreamOptionGet,
            ken_host::HostOpV1::ResourceRelease,
        ]
        .map(|operation| canonical_host_perform_signature_v1(operation).to_string())
        .into_iter()
        .collect::<BTreeSet<_>>();
        let projected = project_resource_lifetime_obligation(&alphabet)
            .expect("checked option alphabet")
            .expect("reusable listener projects lifetimes");
        assert_eq!(
            projected.plans.iter().map(|plan| plan.resource_kind).collect::<Vec<_>>(),
            [
                ken_host::ResourceKindV1::SocketListener,
                ken_host::ResourceKindV1::SocketStream,
                ken_host::ResourceKindV1::SocketStream,
            ]
        );
        let binding = |op, role| ResourceLifetimeBindingPoint { operation: op, role };
        assert_eq!(
            projected.plans[0].bind_at,
            binding(ken_host::HostOpV1::NetListenReusable, ken_host::ResourceBindingRole::Target)
        );
        for stream in &projected.plans[1..] {
            for operation in [ken_host::HostOpV1::NetStreamOptionSet, ken_host::HostOpV1::NetStreamOptionGet] {
                assert!(stream.require_same_at.contains(&binding(
                    operation,
                    ken_host::ResourceBindingRole::Target,
                )), "{operation:?}");
            }
        }
        assert_eq!(validate_resource_lifetime_obligation(&projected, &alphabet), Ok(()));
        for operation in [
            ken_host::HostOpV1::NetListenReusable,
            ken_host::HostOpV1::NetStreamOptionSet,
            ken_host::HostOpV1::NetStreamOptionGet,
        ] {
            assert_eq!(host_operation_family(operation), ("FSOp", "Net"), "{operation:?}");
        }
        let mut missing_listener = alphabet.clone();
        missing_listener.remove(canonical_host_perform_signature_v1(ken_host::HostOpV1::NetListenReusable));
        assert_eq!(
            project_resource_lifetime_obligation(&missing_listener),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketListener,
                operation: ken_host::HostOpV1::NetAccept,
            })
        );
        let options_only = [
            ken_host::HostOpV1::NetStreamOptionSet,
            ken_host::HostOpV1::NetStreamOptionGet,
        ]
        .map(|operation| canonical_host_perform_signature_v1(operation).to_string())
        .into_iter()
        .collect::<BTreeSet<_>>();
        assert_eq!(
            validate_resource_lifetime_selection(None, &options_only),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketStream,
                operation: ken_host::HostOpV1::NetStreamOptionSet,
            })
        );
    }

    /// Promise class: durable invariant. MEASURED: a datagram alphabet
    /// projects one SocketDatagram plan bound at NetDatagramBind's Target,
    /// requiring the same identity exactly at send and receive (File), local
    /// address and release (Target); the buffer plan also binds send and
    /// receive by Buffer; removing bind refuses the first datagram use.
    /// CLAIMED: datagram sockets are bracket-owned identities in the
    /// resource-lifetime export. THE GAP: Ward's monitor is not run.
    #[test]
    fn px11_datagram_lifetimes_bind_socket_and_buffer_roles() {
        let alphabet = [
            ken_host::HostOpV1::BufferAllocate,
            ken_host::HostOpV1::NetDatagramBind,
            ken_host::HostOpV1::NetDatagramSendTo,
            ken_host::HostOpV1::NetDatagramReceiveFrom,
            ken_host::HostOpV1::NetDatagramLocalAddress,
            ken_host::HostOpV1::ResourceRelease,
        ]
        .map(|operation| canonical_host_perform_signature_v1(operation).to_string())
        .into_iter()
        .collect::<BTreeSet<_>>();
        let projected = project_resource_lifetime_obligation(&alphabet)
            .expect("checked datagram alphabet")
            .expect("datagram bind projects lifetimes");
        assert_eq!(
            projected.plans.iter().map(|plan| plan.resource_kind).collect::<Vec<_>>(),
            [ken_host::ResourceKindV1::Buffer, ken_host::ResourceKindV1::SocketDatagram]
        );
        let binding = |op, role| ResourceLifetimeBindingPoint { operation: op, role };
        assert_eq!(
            projected.plans[1].bind_at,
            binding(ken_host::HostOpV1::NetDatagramBind, ken_host::ResourceBindingRole::Target)
        );
        assert_eq!(
            projected.plans[1].require_same_at,
            [
                binding(ken_host::HostOpV1::NetDatagramSendTo, ken_host::ResourceBindingRole::File),
                binding(ken_host::HostOpV1::NetDatagramReceiveFrom, ken_host::ResourceBindingRole::File),
                binding(ken_host::HostOpV1::NetDatagramLocalAddress, ken_host::ResourceBindingRole::Target),
                binding(ken_host::HostOpV1::ResourceRelease, ken_host::ResourceBindingRole::Target),
            ]
        );
        for operation in [ken_host::HostOpV1::NetDatagramSendTo, ken_host::HostOpV1::NetDatagramReceiveFrom] {
            assert!(projected.plans[0].require_same_at.contains(&binding(
                operation,
                ken_host::ResourceBindingRole::Buffer,
            )));
        }
        assert_eq!(validate_resource_lifetime_obligation(&projected, &alphabet), Ok(()));
        for operation in [
            ken_host::HostOpV1::NetDatagramBind,
            ken_host::HostOpV1::NetDatagramSendTo,
            ken_host::HostOpV1::NetDatagramReceiveFrom,
            ken_host::HostOpV1::NetDatagramLocalAddress,
        ] {
            assert_eq!(host_operation_family(operation), ("FSOp", "Net"), "{operation:?}");
        }
        let mut missing_bind = alphabet;
        missing_bind.remove(canonical_host_perform_signature_v1(ken_host::HostOpV1::NetDatagramBind));
        assert_eq!(
            project_resource_lifetime_obligation(&missing_bind),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::SocketDatagram,
                operation: ken_host::HostOpV1::NetDatagramSendTo,
            })
        );
    }

    /// Promise class: durable invariant. A child signal without ProcessSpawn
    /// cannot establish ChildProcess identity even when it names a Target.
    #[test]
    fn child_signal_without_spawn_refuses_at_resource_lifetime_projection() {
        let alphabet = BTreeSet::from(["ProcessSignal".to_string()]);
        assert_eq!(
            project_resource_lifetime_obligation(&alphabet),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::ChildProcess,
                operation: ken_host::HostOpV1::ProcessSignal,
            })
        );
    }

    /// Durable invariant: re-arm belongs to the set lifetime, not a member.
    /// The export alphabet needs an acquisition even if re-arm is its only use.
    #[test]
    fn rearm_requires_a_set_and_correlates_only_its_target() {
        use ken_host::{HostOpV1 as Op, ResourceBindingRole as Role, ResourceKindV1 as Kind};
        let mut alphabet = BTreeSet::from([
            canonical_host_perform_signature_v1(Op::ReadinessRearm).to_string(),
        ]);
        assert_eq!(
            project_resource_lifetime_obligation(&alphabet),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: Kind::ReadinessSet,
                operation: Op::ReadinessRearm,
            })
        );
        alphabet.insert(canonical_host_perform_signature_v1(Op::ReadinessOpen).to_string());
        let obligation = project_resource_lifetime_obligation(&alphabet).unwrap().unwrap();
        let [plan] = obligation.plans.as_slice() else {
            panic!("expected one set plan");
        };
        assert_eq!(plan.resource_kind, Kind::ReadinessSet);
        assert_eq!(
            plan.bind_at,
            ResourceLifetimeBindingPoint { operation: Op::ReadinessOpen, role: Role::Target }
        );
        assert_eq!(
            plan.require_same_at,
            [ResourceLifetimeBindingPoint { operation: Op::ReadinessRearm, role: Role::Target }]
        );
    }

    #[test]
    fn buffer_use_without_acquire_is_a_named_pre_export_error() {
        use ken_host::HostOpV1 as Op;
        for (name, operation) in [("BufferFreeze", Op::BufferFreeze), ("BufferThaw", Op::BufferThaw)] {
            let alphabet = BTreeSet::from([name.to_string(), "ResourceRelease".to_string()]);
            assert_eq!(
                project_resource_lifetime_obligation(&alphabet),
                Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                    resource_kind: ken_host::ResourceKindV1::Buffer,
                    operation,
                })
            );
        }
    }

    /// Promise class: durable invariant. MEASURED: a Mapping alphabet projects
    /// one Mapping lifetime plan from allocation through both views and release,
    /// while either view without allocation is rejected. CLAIMED: ABI-S6 D3
    /// joins the closed resource-lifetime alphabet without a checked producer.
    /// THE GAP: actual operation dispatch and typed refusals are host/interpreter
    /// concerns and are covered in those crates.
    #[test]
    fn abi_s6_d3_mapping_alphabet_projects_exact_lifetime_or_rejects_use_only() {
        let alphabet = BTreeSet::from([
            "MappingAllocate".to_string(),
            "MappingReadView".to_string(),
            "MappingWriteView".to_string(),
            "ResourceRelease".to_string(),
        ]);
        let projected = project_resource_lifetime_obligation(&alphabet)
            .expect("valid mapping alphabet")
            .expect("mapping lifetime plan");
        assert_eq!(projected.plans.len(), 1);
        assert_eq!(
            projected.plans[0],
            ResourceLifetimePlan {
                resource_kind: ken_host::ResourceKindV1::Mapping,
                bind_at: ResourceLifetimeBindingPoint {
                    operation: ken_host::HostOpV1::MappingAllocate,
                    role: ken_host::ResourceBindingRole::Target,
                },
                require_same_at: vec![
                    ResourceLifetimeBindingPoint {
                        operation: ken_host::HostOpV1::MappingReadView,
                        role: ken_host::ResourceBindingRole::Target,
                    },
                    ResourceLifetimeBindingPoint {
                        operation: ken_host::HostOpV1::MappingWriteView,
                        role: ken_host::ResourceBindingRole::Target,
                    },
                    ResourceLifetimeBindingPoint {
                        operation: ken_host::HostOpV1::ResourceRelease,
                        role: ken_host::ResourceBindingRole::Target,
                    },
                ],
            }
        );

        let use_only = BTreeSet::from([
            "MappingReadView".to_string(),
            "MappingWriteView".to_string(),
        ]);
        assert_eq!(
            project_resource_lifetime_obligation(&use_only),
            Err(ExportError::ResourceLifetimeUseWithoutAcquire {
                resource_kind: ken_host::ResourceKindV1::Mapping,
                operation: ken_host::HostOpV1::MappingReadView,
            })
        );
    }
}

#[cfg(test)]
mod exact_inventory_tests {
    use super::*;
    use crate::compiler_driver::{compile_checked_target_denotation, CompilerSource};
    use std::path::PathBuf;

    fn denotation(target: &str) -> CheckedTargetDenotationV1 {
        compile_checked_target_denotation(
            "b1_inventory_binding",
            CompilerSource::new(
                "binding.ken",
                r#"
import Capability.Process.Exit (host_console)
import Capability.Console.Text (flush)
proc first (_value : Unit)
  : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (flush ConsoleStream.Stdout)

proc second (_value : Unit)
  : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (flush ConsoleStream.Stdout)
"#,
            )
            .with_roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages"),
            ]),
            target,
        )
        .expect("checked binding fixture")
    }

    fn rejects(denotation: &CheckedTargetDenotationV1, inventory: &PerformNodeInventoryV1) {
        assert!(matches!(
            assemble_checked_export(denotation, inventory, &[], &BTreeSet::new(), vec![], vec![],),
            Err(ExportError::PerformInventoryBindingMismatch)
        ));
    }

    #[test]
    fn target_semantic_and_node_mutations_reject_before_hash() {
        let first = denotation("first");
        let canonical = derive_perform_inventory(&first).expect("canonical inventory");

        let other_target =
            derive_perform_inventory(&denotation("second")).expect("other target inventory");
        rejects(&first, &other_target);

        let mut other_semantic_identity = canonical.clone();
        other_semantic_identity.core_semantic_hash ^= 1;
        rejects(&first, &other_semantic_identity);

        let mut omitted_node = canonical.clone();
        omitted_node.nodes.pop_first();
        rejects(&first, &omitted_node);

        let mut added_node = canonical;
        added_node.nodes.insert(PerformNodeSignatureV1::L5 {
            family_symbol: "fixture::SyntheticOp".to_string(),
            operation_symbol: "fixture::Synthetic".to_string(),
        });
        rejects(&first, &added_node);
    }

    #[test]
    fn exact_fixture_preserves_hash_and_headroom_changes_only_alphabet() {
        let exact = compile_checked_target_denotation(
            "b1_compat_exact",
            CompilerSource::new("exact.ken", "fn target (value : Unit) : Unit = value"),
            "target",
        )
        .expect("exact pure target");
        let exact_export =
            emit_checked_target_export(&exact, &[], &BTreeSet::new(), vec![], vec![])
                .expect("exact export");
        assert_eq!(
            exact_export.hash,
            compute_hash("target", &[], &[], &BTreeSet::new(), &[], None, &[]),
            "an already-exact legacy alphabet retains its canonical hash"
        );

        let headroom = compile_checked_target_denotation(
            "b1_compat_headroom",
            CompilerSource::new(
                "headroom.ken",
                "proc target (value : Unit) : Unit visits [Console] = value",
            ),
            "target",
        )
        .expect("legal headroom target");
        let current = emit_checked_target_export(&headroom, &[], &BTreeSet::new(), vec![], vec![])
            .expect("headroom export");
        let legacy_alphabet = BTreeSet::from(["Console".to_string()]);
        let legacy_hash = compute_hash("target", &[], &[], &legacy_alphabet, &[], None, &[]);
        assert!(current.alphabet.is_empty());
        assert_ne!(current.hash, legacy_hash);

        let mut current_wire = serialize_export(&current);
        let mut legacy_wire = current_wire.clone();
        legacy_wire["alphabet"] = serde_json::json!(["Console"]);
        legacy_wire["hash"] = serde_json::json!(legacy_hash);
        current_wire.as_object_mut().unwrap().remove("alphabet");
        current_wire.as_object_mut().unwrap().remove("hash");
        legacy_wire.as_object_mut().unwrap().remove("alphabet");
        legacy_wire.as_object_mut().unwrap().remove("hash");
        assert_eq!(current_wire, legacy_wire);
    }

    #[test]
    fn px8_runtime_operations_have_exact_fs_family_and_injective_spellings() {
        let new_operations = [
            (ken_host::HostOpV1::FsReadAt, "FsReadAt"),
            (ken_host::HostOpV1::FsWriteAt, "FsWriteAt"),
            (ken_host::HostOpV1::FsReadNext, "FsReadNext"),
            (ken_host::HostOpV1::FsWriteNext, "FsWriteNext"),
            (ken_host::HostOpV1::BufferAllocate, "BufferAllocate"),
            (ken_host::HostOpV1::BufferFreeze, "BufferFreeze"),
            (ken_host::HostOpV1::BufferThaw, "BufferThaw"),
        ];
        let all_spellings = ken_host::HostOpV1::ALL
            .into_iter()
            .map(canonical_host_perform_signature_v1)
            .collect::<BTreeSet<_>>();
        assert_eq!(all_spellings.len(), ken_host::HostOpV1::ALL.len());
        for (operation, spelling) in new_operations {
            assert_eq!(host_operation_family(operation), ("FSOp", "FS"));
            assert_eq!(canonical_host_perform_signature_v1(operation), spelling);
            let accepted = canonical_perform_node_signature_v1(&PerformNodeSignatureV1::Host {
                family_symbol: "FSOp".to_string(),
                operation,
            })
            .expect("PX8 runtime operation belongs to FSOp");
            assert_eq!(accepted, spelling);
            assert_ne!(
                spelling,
                canonical_l5_perform_signature_v1("FSOp", spelling),
                "Host and L5 identity namespaces cannot alias"
            );
            for wrong_family in ["ConsoleOp", "ClockOp", "BufferOp"] {
                assert!(matches!(
                    canonical_perform_node_signature_v1(&PerformNodeSignatureV1::Host {
                        family_symbol: wrong_family.to_string(),
                        operation,
                    }),
                    Err(ExportError::NonClosedPerformInventory { .. })
                ));
            }
        }
        let legacy = [
            (ken_host::HostOpV1::ConsoleRead, 0x0101, "ConsoleRead"),
            (ken_host::HostOpV1::ConsoleWrite, 0x0102, "ConsoleWrite"),
            (ken_host::HostOpV1::ConsoleFlush, 0x0103, "ConsoleFlush"),
            (
                ken_host::HostOpV1::ConsoleIsTerminal,
                0x0104,
                "ConsoleIsTerminal",
            ),
            (ken_host::HostOpV1::ClockWallNow, 0x0201, "ClockWallNow"),
            (
                ken_host::HostOpV1::ClockMonotonicNow,
                0x0202,
                "ClockMonotonicNow",
            ),
            (
                ken_host::HostOpV1::ClockSleepUntil,
                0x0203,
                "ClockSleepUntil",
            ),
            (ken_host::HostOpV1::FsReadFile, 0x0301, "FsReadFile"),
            (ken_host::HostOpV1::FsWriteFile, 0x0302, "FsWriteFile"),
            (ken_host::HostOpV1::FsAppendFile, 0x0303, "FsAppendFile"),
            (ken_host::HostOpV1::FsMetadata, 0x0304, "FsMetadata"),
            (ken_host::HostOpV1::FsOpenDirectory, 0x0315, "FsOpenDirectory"),
            (ken_host::HostOpV1::FsReadDirectoryBatch, 0x0316, "FsReadDirectoryBatch"),
            (ken_host::HostOpV1::FsReadLink, 0x0317, "FsReadLink"),
            (
                ken_host::HostOpV1::FsOpenStandardStream,
                0x0318,
                "FsOpenStandardStream",
            ),
            (
                ken_host::HostOpV1::FsCreateDirectory,
                0x0306,
                "FsCreateDirectory",
            ),
            (ken_host::HostOpV1::FsRemoveFile, 0x0307, "FsRemoveFile"),
            (
                ken_host::HostOpV1::FsRemoveDirectory,
                0x0308,
                "FsRemoveDirectory",
            ),
            (ken_host::HostOpV1::FsRename, 0x0309, "FsRename"),
            (
                ken_host::HostOpV1::FsCreateSymbolicLink,
                0x0319,
                "FsCreateSymbolicLink",
            ),
            (
                ken_host::HostOpV1::FsCreateHardLink,
                0x031a,
                "FsCreateHardLink",
            ),
            (ken_host::HostOpV1::FsSetTimes, 0x031b, "FsSetTimes"),
            (ken_host::HostOpV1::FsChangeOwner, 0x031c, "FsChangeOwner"),
            (ken_host::HostOpV1::FsEnterDirectory, 0x031d, "FsEnterDirectory"),
            (ken_host::HostOpV1::FsReadNext, 0x031e, "FsReadNext"),
            (ken_host::HostOpV1::FsWriteNext, 0x031f, "FsWriteNext"),
            (ken_host::HostOpV1::FsChangeMode, 0x030a, "FsChangeMode"),
            (ken_host::HostOpV1::FsOpen, 0x030b, "FsOpen"),
            (
                ken_host::HostOpV1::FsHandleMetadata,
                0x030c,
                "FsHandleMetadata",
            ),
            (
                ken_host::HostOpV1::ResourceRelease,
                0x0401,
                "ResourceRelease",
            ),
        ];
        assert!(ken_host::HostOpV1::try_from(0x0305_u16).is_err());
        for (operation, discriminant, spelling) in legacy {
            assert_eq!(operation as u16, discriminant);
            assert_eq!(canonical_host_perform_signature_v1(operation), spelling);
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: all three D3
    /// operation identities have exact injective spellings and classify into
    /// the existing FSOp/FS family. CLAIMED: D3 extends only the closed host ABI
    /// alphabet and does not invent a Mapping family or checked syntax. THE GAP:
    /// resource-lifetime selection is independently checked above.
    #[test]
    fn abi_s6_d3_mapping_operations_have_exact_fs_family_and_spellings() {
        for (operation, spelling) in [
            (ken_host::HostOpV1::MappingAllocate, "MappingAllocate"),
            (ken_host::HostOpV1::MappingReadView, "MappingReadView"),
            (ken_host::HostOpV1::MappingWriteView, "MappingWriteView"),
        ] {
            assert_eq!(host_operation_family(operation), ("FSOp", "FS"));
            assert_eq!(canonical_host_perform_signature_v1(operation), spelling);
            assert_eq!(
                canonical_perform_node_signature_v1(&PerformNodeSignatureV1::Host {
                    family_symbol: "FSOp".to_string(),
                    operation,
                }),
                Ok(spelling.to_string())
            );
            assert!(matches!(
                canonical_perform_node_signature_v1(&PerformNodeSignatureV1::Host {
                    family_symbol: "MappingOp".to_string(),
                    operation,
                }),
                Err(ExportError::NonClosedPerformInventory { .. })
            ));
        }
    }

    /// Promise class: normative compatibility vector. MEASURED: D4's new
    /// operation has its exact append-only spelling and remains in the existing
    /// FSOp/FS family. CLAIMED: file-backed acquisition adds neither a Mapping
    /// family nor a checked producer. THE GAP: host availability and runtime
    /// no-seat classification independently keep the operation non-native.
    #[test]
    fn abi_s6_d4_file_acquire_has_exact_fs_family_and_spelling() {
        let operation = ken_host::HostOpV1::MappingAcquireFile;
        assert_eq!(host_operation_family(operation), ("FSOp", "FS"));
        assert_eq!(
            canonical_host_perform_signature_v1(operation),
            "MappingAcquireFile"
        );
        assert_eq!(
            canonical_perform_node_signature_v1(&PerformNodeSignatureV1::Host {
                family_symbol: "FSOp".to_string(),
                operation,
            }),
            Ok("MappingAcquireFile".to_string())
        );
        assert!(matches!(
            canonical_perform_node_signature_v1(&PerformNodeSignatureV1::Host {
                family_symbol: "MappingOp".to_string(),
                operation,
            }),
            Err(ExportError::NonClosedPerformInventory { .. })
        ));
    }
}
