//! Checked-core stable identity and canonical semantic encoding.
//!
//! NC2 lives after elaboration and kernel admission, but before erasure/runtime
//! IR. This module deliberately stays on the elaborator/package-emitter side:
//! it maps producer-local kernel ids to stable package symbols and encodes the
//! checked-core semantic inputs without making module paths kernel features.

mod given_arguments;
mod lifted_ih;
mod same_form;

pub use given_arguments::MatchArgument;
pub(crate) use lifted_ih::project_lifted_ih_uses;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ken_kernel::env::{Decl, PrimReduction};
use ken_kernel::{GlobalId, Level, Term};
use num_bigint::BigInt;

use crate::temporal::{Pred, Temporal};

pub const CHECKED_CORE_PACKAGE_KIND: &str = "CheckedCorePackage";
pub const CHECKED_CORE_SCHEMA_VERSION: u32 = 0;

/// The semantic role of a stable checked-core identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SymbolNamespace {
    Declaration,
    Constructor,
    Primitive,
    Module,
    Metadata,
    Obligation,
    Assumption,
    Dependency,
    Unsupported,
}

impl SymbolNamespace {
    fn as_str(self) -> &'static str {
        match self {
            SymbolNamespace::Declaration => "decl",
            SymbolNamespace::Constructor => "ctor",
            SymbolNamespace::Primitive => "prim",
            SymbolNamespace::Module => "module",
            SymbolNamespace::Metadata => "meta",
            SymbolNamespace::Obligation => "obl",
            SymbolNamespace::Assumption => "assume",
            SymbolNamespace::Dependency => "dep",
            SymbolNamespace::Unsupported => "unsupported",
        }
    }
}

/// Artifact-level identity for checked-core references.
///
/// A local [`GlobalId`] may point at a stable symbol while emitting a package,
/// but the stable symbol is the only identity serialized into canonical
/// checked-core references. Components are already canonical package/module
/// path atoms; the kernel never sees them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StableSymbol {
    pub namespace: SymbolNamespace,
    pub components: Vec<String>,
}

impl StableSymbol {
    pub fn new(namespace: SymbolNamespace, components: impl IntoIterator<Item = String>) -> Self {
        Self {
            namespace,
            components: components.into_iter().collect(),
        }
    }

    pub fn declaration(
        package: impl Into<String>,
        module: &[&str],
        name: impl Into<String>,
    ) -> Self {
        let mut components = vec![package.into()];
        components.extend(module.iter().map(|part| (*part).to_string()));
        components.push(name.into());
        Self::new(SymbolNamespace::Declaration, components)
    }

    pub fn constructor(parent: &StableSymbol, name: impl Into<String>) -> Self {
        let mut components = parent.components.clone();
        components.push(name.into());
        Self::new(SymbolNamespace::Constructor, components)
    }

    pub fn primitive(symbol: impl Into<String>) -> Self {
        Self::new(SymbolNamespace::Primitive, vec![symbol.into()])
    }

    pub fn obligation(id: impl Into<String>) -> Self {
        Self::new(SymbolNamespace::Obligation, vec![id.into()])
    }

    pub fn assumption(target: &StableSymbol, kind: impl Into<String>) -> Self {
        let mut components = target.components.clone();
        components.push(kind.into());
        Self::new(SymbolNamespace::Assumption, components)
    }

    pub(crate) fn encode(&self, out: &mut CanonicalSink) {
        out.tag("symbol");
        out.str(self.namespace.as_str());
        out.seq_len(self.components.len());
        for component in &self.components {
            out.str(component);
        }
    }
}

impl fmt::Display for StableSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:", self.namespace.as_str())?;
        for (i, component) in self.components.iter().enumerate() {
            if i > 0 {
                write!(f, "::")?;
            }
            write!(f, "{component}")?;
        }
        Ok(())
    }
}

pub fn canonical_symbol_bytes(symbol: &StableSymbol) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    symbol.encode(&mut out);
    out.finish()
}

/// The value of a literal as 46 §1.3 writes it (*Literal payloads*).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiteralPayload {
    pub kind: String,
    pub octets: Vec<u8>,
}

/// Producer-local mapping from kernel ids to stable symbols, and of literals to their
/// values, which the kernel's declarations do not hold.
#[derive(Clone, Debug, Default)]
pub struct StableSymbolTable {
    globals: BTreeMap<GlobalId, StableSymbol>,
    literals: BTreeMap<GlobalId, LiteralPayload>,
}

impl StableSymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_global(&mut self, id: GlobalId, symbol: StableSymbol) -> Option<StableSymbol> {
        self.globals.insert(id, symbol)
    }

    pub fn insert_literal(&mut self, id: GlobalId, value: LiteralPayload) {
        self.literals.insert(id, value);
    }

    /// This table without `ids`.
    pub(crate) fn without(&self, ids: &BTreeSet<GlobalId>) -> Self {
        let mut rest = self.clone();
        rest.globals.retain(|id, _| !ids.contains(id));
        rest.literals.retain(|id, _| !ids.contains(id));
        rest
    }

    pub fn resolve_global(&self, id: GlobalId) -> Result<&StableSymbol, CanonicalEncodingError> {
        self.globals
            .get(&id)
            .ok_or(CanonicalEncodingError::MissingStableSymbol(id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalEncodingError {
    MissingStableSymbol(GlobalId),
    /// The table has no value for this literal.
    MissingLiteralValue(StableSymbol),
}

impl fmt::Display for CanonicalEncodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanonicalEncodingError::MissingStableSymbol(id) => {
                write!(f, "missing stable symbol for local {id}")
            }
            CanonicalEncodingError::MissingLiteralValue(symbol) => {
                write!(f, "the literal {symbol} has no value that can be written")
            }
        }
    }
}

impl std::error::Error for CanonicalEncodingError {}

/// Inputs that participate in `core_semantic_hash`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckedCoreSemanticInputs {
    pub symbols: BTreeSet<StableSymbol>,
    pub declarations: BTreeMap<StableSymbol, Vec<u8>>,
    /// Kernel-classified, preorder body plans; absent plans block erasure.
    pub omega_erasure_plans: BTreeMap<StableSymbol, crate::omega_erasure::OmegaErasurePlan>,
    pub primitive_refs: BTreeMap<StableSymbol, String>,
    pub primitive_metadata: BTreeMap<StableSymbol, PrimitiveMetadata>,
    pub data_metadata: BTreeMap<StableSymbol, DataMetadata>,
    /// Kernel-recorded source family for each generated terminal `All` support.
    pub all_support_origins: BTreeMap<StableSymbol, StableSymbol>,
    pub record_sigma_metadata: BTreeMap<StableSymbol, RecordSigmaMetadata>,
    pub class_instance_metadata: BTreeMap<StableSymbol, ClassInstanceMetadata>,
    pub recursion_metadata: BTreeMap<StableSymbol, RecursionMetadata>,
    pub effects_foreign_metadata: BTreeMap<StableSymbol, EffectsForeignMetadata>,
    pub metadata: BTreeMap<StableSymbol, Vec<u8>>,
    pub lowerability: BTreeMap<StableSymbol, LowerabilityStatus>,
    pub obligation_metadata: BTreeMap<StableSymbol, ObligationMetadata>,
    pub assumption_trust_metadata: BTreeMap<StableSymbol, AssumptionTrustMetadata>,
    pub obligations: BTreeMap<StableSymbol, Vec<u8>>,
    pub assumptions: BTreeMap<StableSymbol, Vec<u8>>,
    pub trusted_base_delta: BTreeMap<StableSymbol, Vec<u8>>,
    pub dependency_semantic_hashes: BTreeMap<StableSymbol, String>,
    pub dependency_declaration_refs: BTreeMap<StableSymbol, StableSymbol>,
    pub unsupported: BTreeMap<StableSymbol, Vec<u8>>,
}

/// Non-semantic envelope inputs for `artifact_hash`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckedCoreArtifactInputs {
    pub semantic: CheckedCoreSemanticInputs,
    pub source_identity: BTreeMap<String, String>,
    pub annotations: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCorePackageHeader {
    pub package_kind: String,
    pub version: Option<u32>,
    pub producer: String,
    pub kernel_ref: String,
    pub spec_ref: String,
    pub primitive_registry_ref: String,
    pub package_identity: StableSymbol,
    pub dependency_semantic_hashes: BTreeMap<StableSymbol, String>,
}

impl CheckedCorePackageHeader {
    pub fn v0(
        producer: impl Into<String>,
        kernel_ref: impl Into<String>,
        spec_ref: impl Into<String>,
        primitive_registry_ref: impl Into<String>,
        package_identity: StableSymbol,
    ) -> Self {
        Self {
            package_kind: CHECKED_CORE_PACKAGE_KIND.to_string(),
            version: Some(CHECKED_CORE_SCHEMA_VERSION),
            producer: producer.into(),
            kernel_ref: kernel_ref.into(),
            spec_ref: spec_ref.into(),
            primitive_registry_ref: primitive_registry_ref.into(),
            package_identity,
            dependency_semantic_hashes: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCorePackage {
    pub header: CheckedCorePackageHeader,
    pub artifact: CheckedCoreArtifactInputs,
    pub core_semantic_hash: u64,
    pub artifact_hash: u64,
}

impl CheckedCorePackage {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        canonical_package_bytes(
            &self.header,
            &self.artifact,
            self.core_semantic_hash,
            self.artifact_hash,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumedCheckedCorePackage {
    pub package_identity: StableSymbol,
    pub core_semantic_hash: u64,
    pub artifact_hash: u64,
    pub symbols: BTreeSet<StableSymbol>,
}

/// Package-authoritative closure facts needed before exposing body views.
///
/// The producer is expected to fill this from the selected checked-core target
/// closure/report. This type deliberately carries only package and closure
/// identity facts, not source declarations or compiler-driver side tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreBodyViewSelection {
    pub package_identity: StableSymbol,
    pub package_core_semantic_hash: u64,
    pub package_artifact_hash: u64,
    pub target_symbol: StableSymbol,
    pub reachable_declarations: BTreeSet<StableSymbol>,
    pub external_symbols: BTreeSet<StableSymbol>,
    pub dependency_semantic_hashes: BTreeMap<StableSymbol, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreBodyView {
    pub package_identity: StableSymbol,
    pub package_core_semantic_hash: u64,
    pub package_artifact_hash: u64,
    pub target_symbol: StableSymbol,
    pub declarations: BTreeMap<StableSymbol, CheckedCoreDeclarationBodyView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreDeclarationBodyView {
    pub symbol: StableSymbol,
    pub level_params: Vec<u64>,
    pub checked_type: Vec<u8>,
    pub body: CheckedCoreBodyTerm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreConstructorView {
    /// Decoder-only identity of this constructor reference in the checked
    /// body's canonical preorder. Not encoded or included in its hash.
    pub checked_node_id: Option<u32>,
    pub symbol: StableSymbol,
    pub family_symbol: StableSymbol,
    pub level_args: Vec<CheckedCoreLevelView>,
    pub family_parameter_count: usize,
    pub family_index_count: usize,
    pub argument_count: usize,
    pub target_index_count: usize,
    pub recursive_positions: Vec<usize>,
    pub lifted_ih_positions: Vec<usize>,
    pub support_evidence: Vec<SupportEvidence>,
    pub constructor_lowerability: LowerabilityStatus,
    pub family_lowerability: LowerabilityStatus,
}

impl CheckedCoreConstructorView {
    /// The two sets in checked metadata partition the kernel telescope, whose
    /// entries are appended in constructor argument order (not by IH kind).
    pub(crate) fn ih_positions(&self) -> Vec<usize> {
        let mut positions = self.recursive_positions.clone();
        positions.extend(&self.lifted_ih_positions);
        positions.sort_unstable();
        positions
    }

    /// One method binder per kernel `recursive_shapes` entry, after the fields.
    pub fn ih_binder_count(&self) -> usize {
        self.recursive_positions.len() + self.lifted_ih_positions.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreMatchView {
    pub family_symbol: StableSymbol,
    pub level_args: Vec<CheckedCoreLevelView>,
    pub parameters: Vec<Vec<u8>>,
    pub motive: Vec<u8>,
    pub indices: Vec<Vec<u8>>,
    pub scrutinee: Box<CheckedCoreBodyTerm>,
    pub branches: Vec<CheckedCoreMatchBranchView>,
    /// The eliminator motive is classified in `Type`, so recursive induction
    /// hypotheses are computational runtime values rather than erased proofs.
    pub computational_recursive_hypotheses: bool,
    /// A motive dependent only through one erased proof domain; its branch
    /// methods carry an extra Ω binder after the constructor telescope.
    pub convoy_erased_proof_binder: bool,
    /// The arguments that the match still takes, if it answers a function whose type names
    /// the matched value. The decoder hands each into the arms ([`given_arguments`]).
    pub arguments: Vec<MatchArgument>,
    // Erasure-only projection. Never serialized, and absent on a public
    // checked body view until direct elimination has validated the source pair.
    pub(crate) support_elimination: Option<CheckedSupportElimination>,
    /// Owner-local checked match preorder, set only when a projected leaf
    /// needs this exact host match as a re-entry target.
    pub(crate) lifted_host_match_ordinal: Option<u64>,
    /// The eliminator's id in the owner's checked body preorder, when an Ω
    /// erasure plan numbers the body. Erasure finds the fold's slots by it.
    pub(crate) checked_node_id: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckedSupportElimination {
    pub family: StableSymbol,
    pub constructors: Vec<CheckedCoreConstructorView>,
    pub lifted_host_positions: Vec<Vec<CheckedLiftedHostPosition>>,
}

/// One part of a pair: the runtime record field that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PairPart {
    First,
    Second,
}

impl PairPart {
    pub(crate) fn runtime_field(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Second => "second",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckedLiftedHostPosition {
    /// Source method binder ordinal, before the kernel's own IH telescope. The children
    /// in one field share it, and their entries stand next to each other.
    pub evidence_binder: usize,
    /// This child's number among those that share `evidence_binder`.
    pub child: usize,
    pub source_position: usize,
    /// The parts to read from the evidence to this child's result. Empty where it is the
    /// result: the kernel keeps no part for a part that holds no child.
    pub result_path: Vec<PairPart>,
    /// The parts to read from that field to the child. Empty where it is the child.
    pub child_path: Vec<PairPart>,
    pub host_match_ordinal: u64,
}

impl CheckedCoreMatchView {
    pub(crate) fn lifted_host_positions(&self, branch: usize) -> &[CheckedLiftedHostPosition] {
        self.support_elimination.as_ref().map_or(&[], |support| {
            support.lifted_host_positions[branch].as_slice()
        })
    }

    /// The binder, the child, the field and the target of each slot of a branch.
    ///
    /// Keep ordinary slots first, in their existing runtime order. A case
    /// carrying a Direct leaf includes the erased support evidence in its
    /// source IH suffix, so both kinds of slot share one binder morphism.
    pub(crate) fn computational_slots(
        &self,
        branch: usize,
        owner: &StableSymbol,
    ) -> Vec<(usize, usize, usize, ken_runtime::CheckedComputationalIHSlotTarget)> {
        use ken_runtime::CheckedComputationalIHSlotTarget::{LiftedHost, SameFrame};
        let source = &self.branches[branch].constructor;
        let runtime = self.runtime_constructor(branch);
        let lifted = self.lifted_host_positions(branch);
        let suffix_start = if lifted.is_empty() {
            source.argument_count
        } else {
            runtime.argument_count
        };
        source.ih_positions().into_iter().enumerate()
            .filter(|(_, position)| source.recursive_positions.contains(position))
            .zip(runtime.recursive_positions.iter().copied())
            .map(|((ordinal, _), position)| {
                (source.argument_count - suffix_start + ordinal, 0, position, SameFrame)
            })
            .chain(lifted.iter().map(|leaf| {
                (leaf.evidence_binder - suffix_start, leaf.child, leaf.source_position, LiftedHost {
                    owner: owner.to_string(),
                    host_match_ordinal: leaf.host_match_ordinal,
                    child: leaf.child as u64,
                })
            }))
            .collect()
    }

    pub(crate) fn runtime_constructor(&self, branch: usize) -> &CheckedCoreConstructorView {
        match &self.support_elimination {
            Some(elimination) => &elimination.constructors[branch],
            None => &self.branches[branch].constructor,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreMatchBranchView {
    pub constructor: CheckedCoreConstructorView,
    pub method: CheckedCoreBodyTerm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCorePrimitiveView {
    pub symbol: StableSymbol,
    pub registry_symbol: String,
    pub registry_ref: String,
    pub reduction: PrimitiveReductionMetadata,
    pub partiality: PartialityMetadata,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCorePrimitiveApplicationView {
    pub primitive: CheckedCorePrimitiveView,
    pub arguments: Vec<CheckedCoreBodyTerm>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreRecursiveCallView {
    /// Decoder-only identity of this recursive `const` reference in the
    /// checked body's canonical preorder. Not encoded or included in its hash.
    pub checked_node_id: Option<u32>,
    pub symbol: StableSymbol,
    pub level_args: Vec<CheckedCoreLevelView>,
    pub group_symbol: StableSymbol,
    pub group_members: Vec<StableSymbol>,
    pub admission: RecursionAdmission,
    pub scc_index: usize,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreImportedDeclarationCallView {
    pub symbol: StableSymbol,
    pub level_args: Vec<CheckedCoreLevelView>,
    pub dependency: StableSymbol,
    pub dependency_semantic_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreRecordSigmaView {
    pub symbol: StableSymbol,
    pub kind: RecordSigmaKind,
    pub fields: Vec<CheckedCoreRecordSigmaFieldView>,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreRecordSigmaFieldView {
    pub position: usize,
    pub name: String,
    pub ty: StableSymbol,
    pub runtime: RuntimeFieldStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreRecordSigmaConstructionView {
    pub record: CheckedCoreRecordSigmaView,
    pub fields: Vec<CheckedCoreRecordSigmaFieldValue>,
    pub terminator: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedCoreRecordSigmaFieldValue {
    Runtime {
        field: CheckedCoreRecordSigmaFieldView,
        value: Box<CheckedCoreBodyTerm>,
    },
    Erased {
        field: CheckedCoreRecordSigmaFieldView,
        term: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreRecordSigmaProjectionView {
    pub record: CheckedCoreRecordSigmaView,
    pub field: CheckedCoreRecordSigmaFieldView,
    pub base: Box<CheckedCoreBodyTerm>,
    pub skipped_fields: Vec<CheckedCoreRecordSigmaFieldView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreDictionaryView {
    pub symbol: StableSymbol,
    pub class_symbol: Option<StableSymbol>,
    pub dictionary_symbol: Option<StableSymbol>,
    pub head_symbol: Option<StableSymbol>,
    pub fields: Vec<CheckedCoreDictionaryFieldView>,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreDictionaryFieldView {
    pub position: usize,
    pub name: String,
    pub runtime: DictionaryFieldRuntimeStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DictionaryFieldRuntimeStatus {
    Runtime,
    ErasedLawProof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreDictionaryConstructionView {
    pub dictionary: CheckedCoreDictionaryView,
    pub fields: Vec<CheckedCoreDictionaryFieldValue>,
    pub terminator: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedCoreDictionaryFieldValue {
    Runtime {
        field: CheckedCoreDictionaryFieldView,
        value: Box<CheckedCoreBodyTerm>,
    },
    Erased {
        field: CheckedCoreDictionaryFieldView,
        term: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedCoreBodyTerm {
    Variable {
        de_bruijn_index: usize,
        /// Decoder-only identity of this variable in the checked body's
        /// canonical preorder. Not encoded or included in its hash.
        checked_node_id: Option<u32>,
    },
    /// The result for one child of a pair. `de_bruijn_index` is the result for the whole
    /// pair and `child` counts the children that have one. Only the erasure projection
    /// writes it, in place of the projections that read the part.
    ChildResult {
        de_bruijn_index: usize,
        child: usize,
        checked_node_id: Option<u32>,
    },
    IntegerLiteral {
        value: BigInt,
    },
    DirectDeclarationCall {
        symbol: StableSymbol,
        level_args: Vec<CheckedCoreLevelView>,
    },
    RecursiveDeclarationCall(CheckedCoreRecursiveCallView),
    ImportedDeclarationCall(CheckedCoreImportedDeclarationCallView),
    PrimitiveLiteral(CheckedCorePrimitiveView),
    PrimitiveApplication(CheckedCorePrimitiveApplicationView),
    ConstructorReference(CheckedCoreConstructorView),
    ErasedConstructorArgument {
        term: Vec<u8>,
    },
    /// A type-level application argument. Its checked bytes stay hash-covered;
    /// at runtime it is a placeholder that no well-typed term can eliminate.
    CarriedTypeArgument {
        term: Vec<u8>,
    },
    ErasedOmegaSubterm,
    /// An absurd elimination whose checked proof child is erased.
    Unreachable,
    Lambda {
        parameter_type: Vec<u8>,
        erased_parameter: bool,
        body: Box<CheckedCoreBodyTerm>,
    },
    Application {
        function: Box<CheckedCoreBodyTerm>,
        argument: Box<CheckedCoreBodyTerm>,
    },
    Let {
        value_type: Vec<u8>,
        erased_value: bool,
        value: Box<CheckedCoreBodyTerm>,
        body: Box<CheckedCoreBodyTerm>,
    },
    Match(CheckedCoreMatchView),
    /// A relevant kernel Σ with no named record metadata. A checked Ω field
    /// remains a decoded marker so native lowering can omit its runtime slot.
    StructuralPair {
        first: Box<CheckedCoreBodyTerm>,
        second: Box<CheckedCoreBodyTerm>,
    },
    StructuralFirstProjection(Box<CheckedCoreBodyTerm>),
    StructuralSecondProjection(Box<CheckedCoreBodyTerm>),
    RecordSigmaConstruction(CheckedCoreRecordSigmaConstructionView),
    RecordSigmaProjection(CheckedCoreRecordSigmaProjectionView),
    DictionaryConstruction(CheckedCoreDictionaryConstructionView),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedCoreLevelView {
    Zero,
    Suc(Box<CheckedCoreLevelView>),
    Max(Box<CheckedCoreLevelView>, Box<CheckedCoreLevelView>),
    Var(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedCoreBodyViewError {
    InvalidPackage(CheckedCorePackageError),
    MismatchedPackageIdentity {
        expected: StableSymbol,
        found: StableSymbol,
    },
    MismatchedCoreSemanticHash {
        expected: u64,
        found: u64,
    },
    MismatchedArtifactHash {
        expected: u64,
        found: u64,
    },
    TargetOutsideSelectedClosure {
        target: StableSymbol,
    },
    RequestedBodyOutsideSelectedClosure {
        target: StableSymbol,
        symbol: StableSymbol,
    },
    MissingDeclarationBody {
        symbol: StableSymbol,
    },
    MismatchedDeclarationSymbol {
        expected: StableSymbol,
        found: StableSymbol,
    },
    UnsupportedDeclarationKind {
        symbol: StableSymbol,
        kind: String,
    },
    UnsupportedTermShape {
        symbol: StableSymbol,
        tag: String,
    },
    StaleConstructorIdentity {
        owner: StableSymbol,
        constructor: StableSymbol,
    },
    MissingMatchBranchData {
        symbol: StableSymbol,
        family: StableSymbol,
        expected: usize,
        found: usize,
    },
    UnsupportedDependentMotive {
        symbol: StableSymbol,
        family: StableSymbol,
    },
    UnsupportedProofOnlyMatch {
        symbol: StableSymbol,
        family: StableSymbol,
    },
    UnreadableMatchMotiveSort {
        symbol: StableSymbol,
        family: StableSymbol,
    },
    UnsupportedEliminatorShape {
        symbol: StableSymbol,
        family: StableSymbol,
        reason: String,
    },
    UnsupportedDependentFieldShape {
        symbol: StableSymbol,
        reason: String,
    },
    NonExecutableErasedFieldProjection {
        symbol: StableSymbol,
        record: StableSymbol,
        field: String,
    },
    StaleFieldIdentityOrder {
        symbol: StableSymbol,
        record: StableSymbol,
        reason: String,
    },
    UnsupportedRecordProjectionShape {
        symbol: StableSymbol,
        reason: String,
    },
    StalePrimitiveMetadata {
        symbol: StableSymbol,
        primitive: StableSymbol,
        reason: String,
    },
    UnsupportedPrimitiveName {
        symbol: StableSymbol,
        primitive: StableSymbol,
    },
    HostDependentPrimitiveAttempt {
        symbol: StableSymbol,
        primitive: StableSymbol,
        reason: String,
    },
    UnjustifiedPrimitivePartiality {
        symbol: StableSymbol,
        primitive: StableSymbol,
        reason: String,
    },
    UnsupportedRecursiveShape {
        symbol: StableSymbol,
        referenced: StableSymbol,
        reason: String,
    },
    MissingDependencyIdentity {
        owner: StableSymbol,
        referenced: StableSymbol,
    },
    StaleDependencyIdentity {
        owner: StableSymbol,
        referenced: StableSymbol,
        dependency: StableSymbol,
        reason: String,
    },
    NonExecutableDictionaryFieldUse {
        symbol: StableSymbol,
        dictionary: StableSymbol,
        field: String,
    },
    StaleDictionaryFieldSelection {
        symbol: StableSymbol,
        dictionary: StableSymbol,
        reason: String,
    },
    UnjustifiedImpossibleBranch {
        symbol: StableSymbol,
    },
    BodyReferenceOutsideSelectedClosure {
        owner: StableSymbol,
        referenced: StableSymbol,
    },
    BodyReferenceWithoutDeclaration {
        owner: StableSymbol,
        referenced: StableSymbol,
    },
    MalformedCanonicalBytes {
        symbol: StableSymbol,
        reason: String,
    },
    TrailingCanonicalBytes {
        symbol: StableSymbol,
        remaining: usize,
    },
}

impl CheckedCoreBodyViewError {
    /// Whether the body has a form that is not supported. Every other error says that the
    /// package does not hold what it has to.
    pub(crate) fn refuses_the_form(&self) -> bool {
        match self {
            Self::UnsupportedDeclarationKind { .. }
            | Self::UnsupportedTermShape { .. }
            | Self::UnsupportedDependentMotive { .. }
            | Self::UnsupportedProofOnlyMatch { .. }
            | Self::UnreadableMatchMotiveSort { .. }
            | Self::UnsupportedEliminatorShape { .. }
            | Self::UnsupportedDependentFieldShape { .. }
            | Self::NonExecutableErasedFieldProjection { .. }
            | Self::UnsupportedRecordProjectionShape { .. }
            | Self::UnsupportedPrimitiveName { .. }
            | Self::HostDependentPrimitiveAttempt { .. }
            | Self::UnjustifiedPrimitivePartiality { .. }
            | Self::UnsupportedRecursiveShape { .. }
            | Self::NonExecutableDictionaryFieldUse { .. }
            | Self::UnjustifiedImpossibleBranch { .. } => true,
            Self::InvalidPackage(_)
            | Self::MismatchedPackageIdentity { .. }
            | Self::MismatchedCoreSemanticHash { .. }
            | Self::MismatchedArtifactHash { .. }
            | Self::TargetOutsideSelectedClosure { .. }
            | Self::RequestedBodyOutsideSelectedClosure { .. }
            | Self::MissingDeclarationBody { .. }
            | Self::MismatchedDeclarationSymbol { .. }
            | Self::StaleConstructorIdentity { .. }
            | Self::MissingMatchBranchData { .. }
            | Self::StaleFieldIdentityOrder { .. }
            | Self::StalePrimitiveMetadata { .. }
            | Self::MissingDependencyIdentity { .. }
            | Self::StaleDependencyIdentity { .. }
            | Self::StaleDictionaryFieldSelection { .. }
            | Self::BodyReferenceOutsideSelectedClosure { .. }
            | Self::BodyReferenceWithoutDeclaration { .. }
            | Self::MalformedCanonicalBytes { .. }
            | Self::TrailingCanonicalBytes { .. } => false,
        }
    }

    pub fn lane(&self) -> &'static str {
        match self {
            CheckedCoreBodyViewError::InvalidPackage(_) => "invalid_checked_core_package",
            CheckedCoreBodyViewError::MismatchedPackageIdentity { .. } => {
                "body_view_package_identity_mismatch"
            }
            CheckedCoreBodyViewError::MismatchedCoreSemanticHash { .. } => {
                "body_view_semantic_hash_mismatch"
            }
            CheckedCoreBodyViewError::MismatchedArtifactHash { .. } => {
                "body_view_artifact_hash_mismatch"
            }
            CheckedCoreBodyViewError::TargetOutsideSelectedClosure { .. } => {
                "target_outside_selected_closure"
            }
            CheckedCoreBodyViewError::RequestedBodyOutsideSelectedClosure { .. } => {
                "body_outside_selected_closure"
            }
            CheckedCoreBodyViewError::MissingDeclarationBody { .. } => {
                "missing_checked_declaration_body"
            }
            CheckedCoreBodyViewError::MismatchedDeclarationSymbol { .. } => {
                "mismatched_checked_declaration_symbol"
            }
            CheckedCoreBodyViewError::UnsupportedDeclarationKind { .. } => {
                "unsupported_checked_declaration_kind"
            }
            CheckedCoreBodyViewError::UnsupportedTermShape { .. } => {
                "unsupported_checked_body_shape"
            }
            CheckedCoreBodyViewError::StaleConstructorIdentity { .. } => {
                "stale_constructor_identity"
            }
            CheckedCoreBodyViewError::MissingMatchBranchData { .. } => "missing_match_branch_data",
            CheckedCoreBodyViewError::UnsupportedDependentMotive { .. } => {
                "unsupported_dependent_motive"
            }
            CheckedCoreBodyViewError::UnsupportedProofOnlyMatch { .. } => {
                "unsupported_proof_only_match"
            }
            CheckedCoreBodyViewError::UnreadableMatchMotiveSort { .. } => {
                "unreadable_match_motive_sort"
            }
            CheckedCoreBodyViewError::UnsupportedEliminatorShape { .. } => {
                "unsupported_eliminator_shape"
            }
            CheckedCoreBodyViewError::UnsupportedDependentFieldShape { .. } => {
                "unsupported_dependent_field_shape"
            }
            CheckedCoreBodyViewError::NonExecutableErasedFieldProjection { .. } => {
                "non_executable_erased_field_projection"
            }
            CheckedCoreBodyViewError::StaleFieldIdentityOrder { .. } => {
                "stale_field_identity_order"
            }
            CheckedCoreBodyViewError::UnsupportedRecordProjectionShape { .. } => {
                "unsupported_record_projection_shape"
            }
            CheckedCoreBodyViewError::StalePrimitiveMetadata { .. } => "stale_primitive_metadata",
            CheckedCoreBodyViewError::UnsupportedPrimitiveName { .. } => {
                "unsupported_primitive_name"
            }
            CheckedCoreBodyViewError::HostDependentPrimitiveAttempt { .. } => {
                "host_dependent_primitive_attempt"
            }
            CheckedCoreBodyViewError::UnjustifiedPrimitivePartiality { .. } => {
                "unjustified_primitive_partiality"
            }
            CheckedCoreBodyViewError::UnsupportedRecursiveShape { .. } => {
                "unsupported_recursive_shape"
            }
            CheckedCoreBodyViewError::MissingDependencyIdentity { .. } => {
                "missing_dependency_identity"
            }
            CheckedCoreBodyViewError::StaleDependencyIdentity { .. } => "stale_dependency_identity",
            CheckedCoreBodyViewError::NonExecutableDictionaryFieldUse { .. } => {
                "non_executable_dictionary_field_use"
            }
            CheckedCoreBodyViewError::StaleDictionaryFieldSelection { .. } => {
                "stale_dictionary_field_selection"
            }
            CheckedCoreBodyViewError::UnjustifiedImpossibleBranch { .. } => {
                "unjustified_impossible_branch"
            }
            CheckedCoreBodyViewError::BodyReferenceOutsideSelectedClosure { .. } => {
                "body_reference_outside_selected_closure"
            }
            CheckedCoreBodyViewError::BodyReferenceWithoutDeclaration { .. } => {
                "body_reference_without_declaration"
            }
            CheckedCoreBodyViewError::MalformedCanonicalBytes { .. } => {
                "malformed_checked_declaration_body"
            }
            CheckedCoreBodyViewError::TrailingCanonicalBytes { .. } => {
                "trailing_checked_declaration_body_bytes"
            }
        }
    }
}

impl fmt::Display for CheckedCoreBodyViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckedCoreBodyViewError::InvalidPackage(err) => err.fmt(f),
            CheckedCoreBodyViewError::MismatchedPackageIdentity { expected, found } => {
                write!(
                    f,
                    "body view package identity mismatch: expected {expected}, got {found}"
                )
            }
            CheckedCoreBodyViewError::MismatchedCoreSemanticHash { expected, found } => write!(
                f,
                "body view semantic hash mismatch: expected {expected:#x}, got {found:#x}"
            ),
            CheckedCoreBodyViewError::MismatchedArtifactHash { expected, found } => write!(
                f,
                "body view artifact hash mismatch: expected {expected:#x}, got {found:#x}"
            ),
            CheckedCoreBodyViewError::TargetOutsideSelectedClosure { target } => {
                write!(f, "target {target} is outside the selected closure")
            }
            CheckedCoreBodyViewError::RequestedBodyOutsideSelectedClosure { target, symbol } => {
                write!(
                    f,
                    "requested body {symbol} is outside selected target {target} closure"
                )
            }
            CheckedCoreBodyViewError::MissingDeclarationBody { symbol } => {
                write!(f, "selected declaration {symbol} has no checked body bytes")
            }
            CheckedCoreBodyViewError::MismatchedDeclarationSymbol { expected, found } => write!(
                f,
                "checked declaration bytes identify {found}, expected {expected}"
            ),
            CheckedCoreBodyViewError::UnsupportedDeclarationKind { symbol, kind } => {
                write!(
                    f,
                    "declaration {symbol} has unsupported body-view kind {kind}"
                )
            }
            CheckedCoreBodyViewError::UnsupportedTermShape { symbol, tag } => {
                write!(f, "declaration {symbol} uses unsupported body term {tag}")
            }
            CheckedCoreBodyViewError::StaleConstructorIdentity { owner, constructor } => {
                write!(
                    f,
                    "declaration {owner} references stale constructor identity {constructor}"
                )
            }
            CheckedCoreBodyViewError::MissingMatchBranchData {
                symbol,
                family,
                expected,
                found,
            } => write!(
                f,
                "declaration {symbol} match for {family} has {found} branches, expected {expected}"
            ),
            CheckedCoreBodyViewError::UnsupportedDependentMotive { symbol, family } => write!(
                f,
                "declaration {symbol} uses unsupported dependent motive for {family}"
            ),
            CheckedCoreBodyViewError::UnsupportedProofOnlyMatch { symbol, family } => write!(
                f,
                "declaration {symbol} uses unsupported proof-only match for {family}"
            ),
            CheckedCoreBodyViewError::UnreadableMatchMotiveSort { symbol, family } => write!(
                f,
                "declaration {symbol} match for {family}: motive result sort is not readable from delivered declarations"
            ),
            CheckedCoreBodyViewError::UnsupportedEliminatorShape {
                symbol,
                family,
                reason,
            } => write!(
                f,
                "declaration {symbol} uses unsupported eliminator shape for {family}: {reason}"
            ),
            CheckedCoreBodyViewError::UnsupportedDependentFieldShape { symbol, reason } => write!(
                f,
                "declaration {symbol} uses unsupported dependent record/Sigma field shape: {reason}"
            ),
            CheckedCoreBodyViewError::NonExecutableErasedFieldProjection {
                symbol,
                record,
                field,
            } => write!(
                f,
                "declaration {symbol} projects erased field {record}.{field} as a runtime value"
            ),
            CheckedCoreBodyViewError::StaleFieldIdentityOrder {
                symbol,
                record,
                reason,
            } => write!(
                f,
                "declaration {symbol} has stale field identity/order for {record}: {reason}"
            ),
            CheckedCoreBodyViewError::UnsupportedRecordProjectionShape { symbol, reason } => {
                write!(
                    f,
                    "declaration {symbol} uses unsupported record/Sigma projection shape: {reason}"
                )
            }
            CheckedCoreBodyViewError::StalePrimitiveMetadata {
                symbol,
                primitive,
                reason,
            } => write!(
                f,
                "declaration {symbol} has stale primitive metadata for {primitive}: {reason}"
            ),
            CheckedCoreBodyViewError::UnsupportedPrimitiveName { symbol, primitive } => write!(
                f,
                "declaration {symbol} references unsupported primitive {primitive}"
            ),
            CheckedCoreBodyViewError::HostDependentPrimitiveAttempt {
                symbol,
                primitive,
                reason,
            } => write!(
                f,
                "declaration {symbol} references host-dependent primitive {primitive}: {reason}"
            ),
            CheckedCoreBodyViewError::UnjustifiedPrimitivePartiality {
                symbol,
                primitive,
                reason,
            } => write!(
                f,
                "declaration {symbol} references primitive {primitive} without justified partiality: {reason}"
            ),
            CheckedCoreBodyViewError::UnsupportedRecursiveShape {
                symbol,
                referenced,
                reason,
            } => write!(
                f,
                "declaration {symbol} references recursive declaration {referenced} through an unsupported shape: {reason}"
            ),
            CheckedCoreBodyViewError::MissingDependencyIdentity { owner, referenced } => write!(
                f,
                "declaration {owner} references imported declaration {referenced} without package dependency identity"
            ),
            CheckedCoreBodyViewError::StaleDependencyIdentity {
                owner,
                referenced,
                dependency,
                reason,
            } => write!(
                f,
                "declaration {owner} references imported declaration {referenced} through stale dependency {dependency}: {reason}"
            ),
            CheckedCoreBodyViewError::NonExecutableDictionaryFieldUse {
                symbol,
                dictionary,
                field,
            } => write!(
                f,
                "declaration {symbol} attempts to expose non-executable dictionary field {dictionary}.{field} as a runtime value"
            ),
            CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
                symbol,
                dictionary,
                reason,
            } => write!(
                f,
                "declaration {symbol} has stale dictionary field selection for {dictionary}: {reason}"
            ),
            CheckedCoreBodyViewError::UnjustifiedImpossibleBranch { symbol } => write!(
                f,
                "declaration {symbol} uses an impossible branch without package evidence"
            ),
            CheckedCoreBodyViewError::BodyReferenceOutsideSelectedClosure { owner, referenced } => {
                write!(
                    f,
                    "declaration {owner} references {referenced} outside selected closure"
                )
            }
            CheckedCoreBodyViewError::BodyReferenceWithoutDeclaration { owner, referenced } => {
                write!(
                    f,
                    "declaration {owner} references {referenced} without a package body"
                )
            }
            CheckedCoreBodyViewError::MalformedCanonicalBytes { symbol, reason } => {
                write!(
                    f,
                    "malformed checked declaration bytes for {symbol}: {reason}"
                )
            }
            CheckedCoreBodyViewError::TrailingCanonicalBytes { symbol, remaining } => write!(
                f,
                "checked declaration bytes for {symbol} have {remaining} trailing bytes"
            ),
        }
    }
}

impl std::error::Error for CheckedCoreBodyViewError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCoreFixture {
    pub name: String,
    pub package: CheckedCorePackage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckedCorePackageError {
    UnsupportedPackageKind {
        found: String,
    },
    MissingVersion,
    UnsupportedVersion {
        found: u32,
    },
    EmptyHeaderField {
        field: &'static str,
    },
    MissingSymbol {
        section: &'static str,
        symbol: StableSymbol,
    },
    MissingLowerability {
        symbol: StableSymbol,
    },
    UnsupportedEntryNotBlocking {
        symbol: StableSymbol,
    },
    MalformedOmegaErasurePlan {
        symbol: StableSymbol,
        reason: String,
    },
    DependencySemanticHashesMismatch,
    SemanticHashMismatch {
        expected: u64,
        actual: u64,
    },
    ArtifactHashMismatch {
        expected: u64,
        actual: u64,
    },
    LoweringReadiness(LoweringReadinessError),
}

impl fmt::Display for CheckedCorePackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckedCorePackageError::UnsupportedPackageKind { found } => {
                write!(f, "unsupported checked-core package kind {found:?}")
            }
            CheckedCorePackageError::MissingVersion => {
                write!(f, "missing checked-core package version")
            }
            CheckedCorePackageError::UnsupportedVersion { found } => {
                write!(f, "unsupported checked-core package version {found}")
            }
            CheckedCorePackageError::EmptyHeaderField { field } => {
                write!(f, "empty checked-core package header field {field}")
            }
            CheckedCorePackageError::MissingSymbol { section, symbol } => {
                write!(f, "{section} references undeclared stable symbol {symbol}")
            }
            CheckedCorePackageError::MissingLowerability { symbol } => {
                write!(f, "missing lowerability metadata for {symbol}")
            }
            CheckedCorePackageError::UnsupportedEntryNotBlocking { symbol } => write!(
                f,
                "unsupported entry for {symbol} must also have blocking lowerability"
            ),
            CheckedCorePackageError::MalformedOmegaErasurePlan { symbol, reason } => {
                write!(f, "malformed Ω erasure plan for {symbol}: {reason}")
            }
            CheckedCorePackageError::DependencySemanticHashesMismatch => write!(
                f,
                "header dependency semantic hashes must match semantic dependency hashes"
            ),
            CheckedCorePackageError::SemanticHashMismatch { expected, actual } => write!(
                f,
                "checked-core semantic hash mismatch: expected {expected:#x}, got {actual:#x}"
            ),
            CheckedCorePackageError::ArtifactHashMismatch { expected, actual } => write!(
                f,
                "checked-core artifact hash mismatch: expected {expected:#x}, got {actual:#x}"
            ),
            CheckedCorePackageError::LoweringReadiness(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for CheckedCorePackageError {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LowerabilityStatus {
    Supported,
    Unsupported { reason: String },
    Deferred { later_stage: String, reason: String },
    RequiresFeature { feature: String, reason: String },
    Explicit { state: String, reason: String },
}

impl LowerabilityStatus {
    pub fn blocks_lowering(&self) -> bool {
        matches!(
            self,
            LowerabilityStatus::Unsupported { .. }
                | LowerabilityStatus::Deferred { .. }
                | LowerabilityStatus::RequiresFeature { .. }
                | LowerabilityStatus::Explicit { .. }
        )
    }

    fn encode(&self, out: &mut CanonicalSink) {
        match self {
            LowerabilityStatus::Supported => out.tag("supported"),
            LowerabilityStatus::Unsupported { reason } => {
                out.tag("unsupported");
                out.str(reason);
            }
            LowerabilityStatus::Deferred {
                later_stage,
                reason,
            } => {
                out.tag("deferred");
                out.str(later_stage);
                out.str(reason);
            }
            LowerabilityStatus::RequiresFeature { feature, reason } => {
                out.tag("requires_feature");
                out.str(feature);
                out.str(reason);
            }
            LowerabilityStatus::Explicit { state, reason } => {
                out.tag("explicit");
                out.str(state);
                out.str(reason);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoweringReadinessError {
    MissingLowerability {
        symbol: StableSymbol,
    },
    Blocked {
        symbol: StableSymbol,
        status: LowerabilityStatus,
    },
}

impl fmt::Display for LoweringReadinessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoweringReadinessError::MissingLowerability { symbol } => {
                write!(f, "missing lowerability metadata for {symbol}")
            }
            LoweringReadinessError::Blocked { symbol, status } => {
                write!(f, "lowering blocked for {symbol}: {status:?}")
            }
        }
    }
}

impl std::error::Error for LoweringReadinessError {}

pub fn ensure_lowerable_for_target<'a>(
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
    lowerability: &BTreeMap<StableSymbol, LowerabilityStatus>,
) -> Result<(), LoweringReadinessError> {
    for symbol in target_closure {
        let status = lowerability.get(symbol).ok_or_else(|| {
            LoweringReadinessError::MissingLowerability {
                symbol: symbol.clone(),
            }
        })?;
        if status.blocks_lowering() {
            return Err(LoweringReadinessError::Blocked {
                symbol: symbol.clone(),
                status: status.clone(),
            });
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimitiveMetadata {
    pub registry_symbol: String,
    pub reduction: PrimitiveReductionMetadata,
    pub partiality: PartialityMetadata,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrimitiveReductionMetadata {
    OpaqueType,
    Literal,
    Op,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartialityMetadata {
    Total,
    CheckedPartial { obligation: StableSymbol },
    TrustedPartial { assumption: StableSymbol },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataMetadata {
    pub parameter_count: usize,
    pub index_count: usize,
    pub constructors: Vec<ConstructorMetadata>,
    pub eliminator: LowerabilityStatus,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstructorMetadata {
    pub symbol: StableSymbol,
    pub argument_count: usize,
    pub target_index_count: usize,
    pub recursive_positions: Vec<usize>,
    /// Kernel IH positions that do not have direct runtime slots.
    pub lifted_ih_positions: Vec<usize>,
    /// Fields whose checked kernel recursive shape is `RecursiveShape::Pi`.
    pub binder_ih_positions: Vec<usize>,
    /// In generated support evidence order; empty for ordinary constructors.
    pub support_evidence: Vec<SupportEvidence>,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportEvidence {
    pub source_position: usize,
    pub direct_leaf: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordSigmaMetadata {
    pub kind: RecordSigmaKind,
    pub fields: Vec<FieldMetadata>,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordSigmaKind {
    Record,
    Sigma,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldMetadata {
    pub name: String,
    pub ty: StableSymbol,
    pub runtime: RuntimeFieldStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeFieldStatus {
    Runtime,
    ErasedLaw,
    ErasedProof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassInstanceMetadata {
    pub kind: ClassInstanceKind,
    pub class_symbol: Option<StableSymbol>,
    pub dictionary_symbol: Option<StableSymbol>,
    pub head_symbol: Option<StableSymbol>,
    pub field_order: Vec<String>,
    pub runtime_fields: BTreeSet<String>,
    pub law_fields: BTreeSet<String>,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassInstanceKind {
    Class,
    Instance,
    Dictionary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecursionMetadata {
    pub group_members: Vec<StableSymbol>,
    pub admission: RecursionAdmission,
    pub scc_index: usize,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecursionAdmission {
    NonRecursive,
    AcceptedStructural,
    AcceptedSizeChange,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectsForeignMetadata {
    pub declared_effects: BTreeSet<String>,
    pub capabilities: BTreeSet<StableSymbol>,
    pub foreign_symbol: Option<String>,
    pub boundary: EffectBoundary,
    pub runtime_checks: BTreeSet<StableSymbol>,
    pub lowerability: LowerabilityStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectBoundary {
    Pure,
    Effectful,
    Foreign,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObligationMetadata {
    pub status: ObligationStatus,
    pub origin: StableSymbol,
    pub affects_runtime_meaning: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObligationStatus {
    Proved,
    Tested,
    Delegated,
    Unknown,
    Disproved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssumptionTrustMetadata {
    pub kind: AssumptionTrustKind,
    pub target: StableSymbol,
    pub affects_runtime_meaning: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssumptionTrustKind {
    Postulate,
    Hole,
    Foreign,
    Declassify,
    PrimitiveAssumption,
}

pub fn canonical_level_bytes(level: &Level) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    encode_level(&level.normalize(), &mut out);
    out.finish()
}

pub fn canonical_term_bytes(
    term: &Term,
    symbols: &StableSymbolTable,
) -> Result<Vec<u8>, CanonicalEncodingError> {
    let mut out = CanonicalSink::new();
    encode_term(term, symbols, &mut out)?;
    Ok(out.finish())
}

/// The octets of a delegated formula: its nodes in preorder, each with its tag.
/// Every tag has a fixed number of operands, so no two formulas share octets.
/// A formula may be nested deeper than the stack allows, so this is a loop.
pub fn canonical_temporal_bytes(formula: &Temporal) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    out.tag("Temporal");
    let mut waiting = vec![formula];
    while let Some(formula) = waiting.pop() {
        match formula {
            Temporal::Atom(Pred::Top) => out.tag("top"),
            Temporal::Atom(Pred::Event(name)) => {
                out.tag("event");
                out.str(name);
            }
            Temporal::Not(inner) => {
                out.tag("not");
                waiting.push(inner);
            }
            Temporal::Next(inner) => {
                out.tag("next");
                waiting.push(inner);
            }
            Temporal::And(first, second) => {
                out.tag("and");
                waiting.extend([&**second, &**first]);
            }
            Temporal::Or(first, second) => {
                out.tag("or");
                waiting.extend([&**second, &**first]);
            }
            Temporal::Until(first, second) => {
                out.tag("until");
                waiting.extend([&**second, &**first]);
            }
            Temporal::Mu { var, body } => {
                out.tag("mu");
                out.str(&var.0);
                waiting.push(body);
            }
            Temporal::Nu { var, body } => {
                out.tag("nu");
                out.str(&var.0);
                waiting.push(body);
            }
            Temporal::Var(var) => {
                out.tag("var");
                out.str(&var.0);
            }
        }
    }
    out.finish()
}

pub fn canonical_decl_bytes(
    decl: &Decl,
    symbols: &StableSymbolTable,
) -> Result<Vec<u8>, CanonicalEncodingError> {
    let mut out = CanonicalSink::new();
    encode_decl(decl, symbols, &mut out)?;
    Ok(out.finish())
}

/// The payload of an operation whose name is known only at run time, in the form that
/// [`canonical_decl_bytes`] gives the operations of the registry.
pub(crate) fn canonical_operation_bytes(
    symbol: &StableSymbol,
    ty: &Term,
    operation: &str,
    symbols: &StableSymbolTable,
) -> Result<Vec<u8>, CanonicalEncodingError> {
    let mut out = CanonicalSink::new();
    out.tag("primitive");
    symbol.encode(&mut out);
    encode_level_params(&[], &mut out);
    encode_term(ty, symbols, &mut out)?;
    out.tag("op");
    out.str(operation);
    Ok(out.finish())
}

pub fn canonical_semantic_bytes(inputs: &CheckedCoreSemanticInputs) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    out.tag("CheckedCorePackage");
    out.u64(0);
    encode_symbol_set("symbols", &inputs.symbols, &mut out);
    encode_bytes_map("declarations", &inputs.declarations, &mut out);
    // An empty plan map is the earlier v0 semantic encoding, which remains
    // valid for inspection but cannot lower a checked body through Ω erasure.
    // Nonempty W3 maps are a semantic hash input; do not encode an empty tag
    // that would silently change the identity of every earlier v0 package.
    if !inputs.omega_erasure_plans.is_empty() {
        out.tag("omega_erasure_plans");
        out.seq_len(inputs.omega_erasure_plans.len());
        for (symbol, plan) in &inputs.omega_erasure_plans {
            symbol.encode(&mut out);
            for (tag, indices) in [
                ("erased_subterms", &plan.erased_subterms),
                ("erased_binders", &plan.erased_binders),
                ("collapsed_sigmas", &plan.collapsed_sigmas),
            ] {
                out.tag(tag);
                out.seq_len(indices.len());
                for index in indices {
                    out.u64(u64::from(*index));
                }
            }
        }
    }
    encode_string_map("primitive_refs", &inputs.primitive_refs, &mut out);
    encode_primitive_metadata_map("primitive_metadata", &inputs.primitive_metadata, &mut out);
    encode_data_metadata_map("data_metadata", &inputs.data_metadata, &mut out);
    encode_symbol_map("all_support_origins", &inputs.all_support_origins, &mut out);
    encode_record_sigma_metadata_map(
        "record_sigma_metadata",
        &inputs.record_sigma_metadata,
        &mut out,
    );
    encode_class_instance_metadata_map(
        "class_instance_metadata",
        &inputs.class_instance_metadata,
        &mut out,
    );
    encode_recursion_metadata_map("recursion_metadata", &inputs.recursion_metadata, &mut out);
    encode_effects_foreign_metadata_map(
        "effects_foreign_metadata",
        &inputs.effects_foreign_metadata,
        &mut out,
    );
    encode_bytes_map("metadata", &inputs.metadata, &mut out);
    encode_lowerability_map("lowerability", &inputs.lowerability, &mut out);
    encode_obligation_metadata_map("obligation_metadata", &inputs.obligation_metadata, &mut out);
    encode_assumption_trust_metadata_map(
        "assumption_trust_metadata",
        &inputs.assumption_trust_metadata,
        &mut out,
    );
    encode_bytes_map("obligations", &inputs.obligations, &mut out);
    encode_bytes_map("assumptions", &inputs.assumptions, &mut out);
    encode_bytes_map("trusted_base_delta", &inputs.trusted_base_delta, &mut out);
    encode_string_map(
        "dependency_semantic_hashes",
        &inputs.dependency_semantic_hashes,
        &mut out,
    );
    encode_symbol_map(
        "dependency_declaration_refs",
        &inputs.dependency_declaration_refs,
        &mut out,
    );
    encode_bytes_map("unsupported", &inputs.unsupported, &mut out);
    out.finish()
}

pub fn canonical_artifact_bytes(inputs: &CheckedCoreArtifactInputs) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    out.tag("CheckedCoreArtifact");
    out.bytes(&canonical_semantic_bytes(&inputs.semantic));
    out.tag("source_identity");
    out.seq_len(inputs.source_identity.len());
    for (key, value) in &inputs.source_identity {
        out.str(key);
        out.str(value);
    }
    out.tag("annotations");
    out.seq_len(inputs.annotations.len());
    for (key, value) in &inputs.annotations {
        out.str(key);
        out.bytes(value);
    }
    out.finish()
}

/// Deterministic non-cryptographic fingerprint for tests and internal
/// comparison. The production hash algorithm is selected by the package
/// contract; the load-bearing property here is the canonical byte input.
pub fn semantic_fingerprint(inputs: &CheckedCoreSemanticInputs) -> u64 {
    fingerprint(&canonical_semantic_bytes(inputs))
}

pub fn artifact_fingerprint(inputs: &CheckedCoreArtifactInputs) -> u64 {
    fingerprint(&canonical_artifact_bytes(inputs))
}

pub fn emit_checked_core_package(
    header: CheckedCorePackageHeader,
    mut artifact: CheckedCoreArtifactInputs,
) -> Result<CheckedCorePackage, CheckedCorePackageError> {
    validate_header(&header)?;
    materialize_emitter_completeness(&mut artifact.semantic);

    let core_semantic_hash = semantic_fingerprint(&artifact.semantic);
    let artifact_hash = package_artifact_fingerprint(&header, &artifact, core_semantic_hash);
    let package = CheckedCorePackage {
        header,
        artifact,
        core_semantic_hash,
        artifact_hash,
    };
    validate_checked_core_package(&package)?;
    Ok(package)
}

#[cfg(test)]
thread_local! {
    static PACKAGE_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TRAVERSAL_CHECKS: std::cell::RefCell<Vec<(&'static str, usize)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// How often this thread has checked a package.
#[cfg(test)]
pub(crate) fn package_checks_for_test() -> usize {
    PACKAGE_CHECKS.with(std::cell::Cell::get)
}

/// One traversal of a package's declarations, from its start to the drop of
/// this value. The drop records how often the package was checked in between.
#[cfg(test)]
pub(crate) struct TraversalChecks(&'static str, usize);

#[cfg(test)]
impl TraversalChecks {
    pub(crate) fn start(traversal: &'static str) -> Self {
        Self(traversal, package_checks_for_test())
    }

    /// The traversals this thread has ended since the last call, in order.
    pub(crate) fn take() -> Vec<(&'static str, usize)> {
        TRAVERSAL_CHECKS.with(std::cell::RefCell::take)
    }
}

#[cfg(test)]
impl Drop for TraversalChecks {
    fn drop(&mut self) {
        let checks = package_checks_for_test() - self.1;
        TRAVERSAL_CHECKS.with(|ended| ended.borrow_mut().push((self.0, checks)));
    }
}

pub fn validate_checked_core_package(
    package: &CheckedCorePackage,
) -> Result<(), CheckedCorePackageError> {
    #[cfg(test)]
    PACKAGE_CHECKS.with(|checks| checks.set(checks.get() + 1));
    validate_header(&package.header)?;
    validate_semantic_contract(&package.artifact.semantic)?;
    validate_dependency_hash_lane_coherence(package)?;

    let expected_semantic = semantic_fingerprint(&package.artifact.semantic);
    if package.core_semantic_hash != expected_semantic {
        return Err(CheckedCorePackageError::SemanticHashMismatch {
            expected: expected_semantic,
            actual: package.core_semantic_hash,
        });
    }

    let expected_artifact = package_artifact_fingerprint(
        &package.header,
        &package.artifact,
        package.core_semantic_hash,
    );
    if package.artifact_hash != expected_artifact {
        return Err(CheckedCorePackageError::ArtifactHashMismatch {
            expected: expected_artifact,
            actual: package.artifact_hash,
        });
    }

    Ok(())
}

fn validate_dependency_hash_lane_coherence(
    package: &CheckedCorePackage,
) -> Result<(), CheckedCorePackageError> {
    if package.header.dependency_semantic_hashes
        != package.artifact.semantic.dependency_semantic_hashes
    {
        return Err(CheckedCorePackageError::DependencySemanticHashesMismatch);
    }
    Ok(())
}

/// A checked-core package that `validate_checked_core_package` accepted.
/// The field is private, so code outside this module cannot construct
/// one without validating.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ValidatedCheckedCorePackage<'a>(&'a CheckedCorePackage);

impl<'a> ValidatedCheckedCorePackage<'a> {
    pub(crate) fn package(self) -> &'a CheckedCorePackage {
        self.0
    }
}

pub(crate) fn validated_checked_core_package(
    package: &CheckedCorePackage,
) -> Result<ValidatedCheckedCorePackage<'_>, CheckedCorePackageError> {
    validate_checked_core_package(package)?;
    Ok(ValidatedCheckedCorePackage(package))
}

pub fn consume_checked_core_package_for_target<'a>(
    package: &CheckedCorePackage,
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
) -> Result<ConsumedCheckedCorePackage, CheckedCorePackageError> {
    validate_checked_core_package(package)?;
    ensure_lowerable_for_target(target_closure, &package.artifact.semantic.lowerability)
        .map_err(CheckedCorePackageError::LoweringReadiness)?;

    Ok(ConsumedCheckedCorePackage {
        package_identity: package.header.package_identity.clone(),
        core_semantic_hash: package.core_semantic_hash,
        artifact_hash: package.artifact_hash,
        symbols: package.artifact.semantic.symbols.clone(),
    })
}

pub fn checked_core_body_view_for_selection(
    package: &CheckedCorePackage,
    selection: &CheckedCoreBodyViewSelection,
) -> Result<CheckedCoreBodyView, CheckedCoreBodyViewError> {
    let semantic = validate_body_view_selection(package, selection)?;
    let mut declarations = BTreeMap::new();

    for symbol in &selection.reachable_declarations {
        declarations.insert(
            symbol.clone(),
            decode_declaration_body_view(
                semantic,
                selection,
                symbol,
                BodyTypeArguments::Carry,
                BodyMatchArguments::InTheArms,
            )?,
        );
    }

    Ok(CheckedCoreBodyView {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: selection.target_symbol.clone(),
        declarations,
    })
}

pub fn checked_core_declaration_body_view(
    package: &CheckedCorePackage,
    selection: &CheckedCoreBodyViewSelection,
    symbol: &StableSymbol,
) -> Result<CheckedCoreDeclarationBodyView, CheckedCoreBodyViewError> {
    let validated = validated_checked_core_package(package)
        .map_err(CheckedCoreBodyViewError::InvalidPackage)?;
    validated_declaration_body_view(validated, selection, symbol)
}

pub(crate) fn validated_declaration_body_view(
    validated: ValidatedCheckedCorePackage<'_>,
    selection: &CheckedCoreBodyViewSelection,
    symbol: &StableSymbol,
) -> Result<CheckedCoreDeclarationBodyView, CheckedCoreBodyViewError> {
    validated_declaration_body_view_with_type_arguments(
        validated,
        selection,
        symbol,
        BodyTypeArguments::Carry,
    )
}

/// The body as it is written, for a reader that walks the checked term beside it. The
/// arguments of a match stand around the match, and nothing is asked of them here.
pub(crate) fn validated_declaration_body_view_as_written(
    validated: ValidatedCheckedCorePackage<'_>,
    selection: &CheckedCoreBodyViewSelection,
    symbol: &StableSymbol,
) -> Result<CheckedCoreDeclarationBodyView, CheckedCoreBodyViewError> {
    selected_declaration_body_view(
        validated,
        selection,
        symbol,
        BodyTypeArguments::Carry,
        BodyMatchArguments::AsWritten,
    )
}

/// Where the arguments of a match that answers a function stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BodyMatchArguments {
    InTheArms,
    AsWritten,
}

#[derive(Clone, Copy)]
pub(crate) enum BodyTypeArguments {
    Carry,
    /// Source denotation coverage must not mistake a native placeholder for
    /// a structural traversal of its checked term.
    Structural,
}

pub(crate) fn validated_declaration_body_view_with_type_arguments(
    validated: ValidatedCheckedCorePackage<'_>,
    selection: &CheckedCoreBodyViewSelection,
    symbol: &StableSymbol,
    type_arguments: BodyTypeArguments,
) -> Result<CheckedCoreDeclarationBodyView, CheckedCoreBodyViewError> {
    selected_declaration_body_view(
        validated,
        selection,
        symbol,
        type_arguments,
        BodyMatchArguments::InTheArms,
    )
}

fn selected_declaration_body_view(
    validated: ValidatedCheckedCorePackage<'_>,
    selection: &CheckedCoreBodyViewSelection,
    symbol: &StableSymbol,
    type_arguments: BodyTypeArguments,
    match_arguments: BodyMatchArguments,
) -> Result<CheckedCoreDeclarationBodyView, CheckedCoreBodyViewError> {
    let semantic = check_selection_against_package(validated.package(), selection)?;
    if !selection.reachable_declarations.contains(symbol) {
        return Err(
            CheckedCoreBodyViewError::RequestedBodyOutsideSelectedClosure {
                target: selection.target_symbol.clone(),
                symbol: symbol.clone(),
            },
        );
    }
    decode_declaration_body_view(semantic, selection, symbol, type_arguments, match_arguments)
}

/// Decide whether a checked runtime match actually consumes a computational
/// induction hypothesis. Both checked-plan production and erasure call this
/// exact predicate.
#[derive(Debug)]
pub(crate) enum CheckedComputationalIHClassificationError {
    MissingBinder {
        constructor: StableSymbol,
        position: usize,
        binders: usize,
    },
    NestedLiftedIHUse { constructor: StableSymbol },
    /// A method that stops short at a nested constructor sub-pattern reads one
    /// of its constructor's IH binders, or sits in a match that is
    /// computational. Native erasure realizes neither.
    NestedPatternIHUse { constructor: StableSymbol },
}

/// Shared branch treatment for the checked-IH classifier and erasure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiftedIHBranchTreatment {
    /// No lifted IH is referenced, or the caller must diagnose method arity.
    PeelAll,
    /// A referenced lifted IH, which native erasure cannot realize.
    Refuse,
}

pub(crate) fn lifted_ih_branch_treatment(
    method: &CheckedCoreBodyTerm,
    constructor: &CheckedCoreConstructorView,
    inherited_binders: usize,
) -> LiftedIHBranchTreatment {
    if constructor.lifted_ih_positions.is_empty() {
        return LiftedIHBranchTreatment::PeelAll;
    }
    let ih_count = constructor.ih_binder_count();
    let binders = constructor.argument_count + ih_count + inherited_binders;
    let mut body = method;
    for _ in 0..binders {
        let CheckedCoreBodyTerm::Lambda { body: next, .. } = body else {
            return LiftedIHBranchTreatment::PeelAll;
        };
        body = next.as_ref();
    }
    // Deferred tail binders are innermost, after the constructor telescope.
    for (ordinal, field) in constructor.ih_positions().iter().enumerate() {
        if constructor.lifted_ih_positions.contains(field) {
            let index = inherited_binders + ih_count - 1 - ordinal;
            if runtime_body_references_outer_binder_range(body, index, index + 1, 0) {
                return LiftedIHBranchTreatment::Refuse;
            }
        }
    }
    LiftedIHBranchTreatment::PeelAll
}

pub(crate) fn checked_match_uses_computational_recursive_hypothesis(
    view: &CheckedCoreMatchView,
) -> Result<bool, CheckedComputationalIHClassificationError> {
    if !view.computational_recursive_hypotheses {
        return Ok(false);
    }
    let mut uses_computational_ih = false;
    let mut short_branch = None;
    for branch in &view.branches {
        match lifted_ih_branch_treatment(&branch.method, &branch.constructor, 0) {
            LiftedIHBranchTreatment::Refuse => {
                return Err(CheckedComputationalIHClassificationError::NestedLiftedIHUse {
                    constructor: branch.constructor.symbol.clone(),
                });
            }
            LiftedIHBranchTreatment::PeelAll => {}
        }
        let recursive_count = branch.constructor.ih_binder_count();
        if recursive_count == 0 {
            continue;
        }
        let binders = branch.constructor.argument_count + recursive_count;
        let mut body = &branch.method;
        let mut peeled = 0;
        while peeled < binders {
            let CheckedCoreBodyTerm::Lambda { body: next, .. } = body else {
                break;
            };
            body = next.as_ref();
            peeled += 1;
        }
        if peeled < binders {
            let telescope = (0..binders)
                .map(|position| position >= branch.constructor.argument_count)
                .collect::<Vec<_>>();
            match nested_split_reads_tail(body, &branch.constructor, peeled, &telescope) {
                None => {
                    return Err(CheckedComputationalIHClassificationError::MissingBinder {
                        constructor: branch.constructor.symbol.clone(),
                        position: peeled,
                        binders,
                    });
                }
                Some(true) => {
                    return Err(CheckedComputationalIHClassificationError::NestedPatternIHUse {
                        constructor: branch.constructor.symbol.clone(),
                    });
                }
                Some(false) => {
                    short_branch.get_or_insert_with(|| branch.constructor.symbol.clone());
                    continue;
                }
            }
        }
        for (ordinal, field) in branch.constructor.ih_positions().iter().enumerate() {
            let index = recursive_count - 1 - ordinal;
            if branch.constructor.recursive_positions.contains(field)
                && runtime_body_references_outer_binder_range(body, index, index + 1, 0)
            {
                uses_computational_ih = true;
            }
        }
    }
    let computational = uses_computational_ih
        || view.lifted_host_match_ordinal.is_some()
        || view.branches.iter().enumerate().any(|(index, _)| !view.lifted_host_positions(index).is_empty());
    if let (true, Some(constructor)) = (computational, short_branch) {
        return Err(CheckedComputationalIHClassificationError::NestedPatternIHUse { constructor });
    }
    Ok(computational)
}

/// Whether `method` binds fewer than its constructor's telescope and stops at a
/// nested constructor sub-pattern (the shape `nested_split_reads_tail` reads).
pub(crate) fn method_stops_at_nested_split(
    method: &CheckedCoreBodyTerm,
    constructor: &CheckedCoreConstructorView,
) -> bool {
    let binders = constructor.argument_count + constructor.ih_binder_count();
    let mut body = method;
    let mut peeled = 0;
    while peeled < binders {
        let CheckedCoreBodyTerm::Lambda { body: next, .. } = body else {
            break;
        };
        body = next.as_ref();
        peeled += 1;
    }
    let telescope = vec![false; binders];
    peeled < binders && nested_split_reads_tail(body, constructor, peeled, &telescope).is_some()
}

/// Whether a method that binds only `peeled` of its `telescope` stops at a
/// nested constructor sub-pattern, and if so whether that chain reads a
/// marked telescope entry. `None` means the shape is not that one.
///
/// The elaborator compiles a sub-pattern nested in a bound field as: bind a
/// prefix of the telescope, then match binder 0 with a motive that abstracts
/// the rest. Each method of that match binds its own constructor telescope and
/// then the unbound rest, in telescope order, and may stop short again the
/// same way. An IH-bearing method may stop only at one of its own fields; the
/// split must not be convoyed. A leaf binds its whole extended telescope, and
/// any lambdas inside it belong to enclosing deferrals, which the de Bruijn
/// walk shifts past.
pub(crate) fn nested_split_reads_tail(
    body: &CheckedCoreBodyTerm,
    constructor: &CheckedCoreConstructorView,
    peeled: usize,
    telescope: &[bool],
) -> Option<bool> {
    if peeled == 0
        || (constructor.ih_binder_count() != 0 && peeled > constructor.argument_count)
    {
        return None;
    }
    let CheckedCoreBodyTerm::Match(nested) = body else {
        return None;
    };
    if nested.convoy_erased_proof_binder
        || !matches!(*nested.scrutinee, CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, .. })
    {
        return None;
    }
    if telescope[peeled - 1] {
        return Some(true);
    }
    let tail = &telescope[peeled..];
    let mut reads = false;
    for branch in &nested.branches {
        let own = branch.constructor.argument_count + branch.constructor.ih_binder_count();
        let extended = std::iter::repeat(false)
            .take(own)
            .chain(tail.iter().copied())
            .collect::<Vec<_>>();
        let mut method = &branch.method;
        let mut bound = 0;
        while bound < extended.len() {
            let CheckedCoreBodyTerm::Lambda { body: next, .. } = method else {
                break;
            };
            method = next.as_ref();
            bound += 1;
        }
        reads |= if bound == extended.len() {
            extended.iter().rev().enumerate().any(|(index, marked)| {
                *marked && runtime_body_references_outer_binder_range(method, index, index + 1, 0)
            })
        } else {
            nested_split_reads_tail(method, &branch.constructor, bound, &extended)?
        };
    }
    Some(reads)
}

/// One match occurrence in the exact child domain retained by checked Runtime
/// erasure. Opaque type/proof metadata is deliberately absent from this census.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CheckedRuntimeMatchOccurrence {
    pub computational_ordinal: Option<u64>,
}

pub(crate) fn checked_runtime_match_census(
    term: &CheckedCoreBodyTerm,
) -> Result<Vec<CheckedRuntimeMatchOccurrence>, CheckedComputationalIHClassificationError> {
    fn visit(
        term: &CheckedCoreBodyTerm,
        next_computational_ordinal: &mut u64,
        occurrences: &mut Vec<CheckedRuntimeMatchOccurrence>,
    ) -> Result<(), CheckedComputationalIHClassificationError> {
        match term {
            CheckedCoreBodyTerm::Variable { .. }
            | CheckedCoreBodyTerm::ChildResult { .. }
            | CheckedCoreBodyTerm::IntegerLiteral { .. }
            | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
            | CheckedCoreBodyTerm::RecursiveDeclarationCall(_)
            | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
            | CheckedCoreBodyTerm::PrimitiveLiteral(_)
            | CheckedCoreBodyTerm::ConstructorReference(_)
            | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
            | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
            | CheckedCoreBodyTerm::ErasedOmegaSubterm
            | CheckedCoreBodyTerm::Unreachable => {}
            CheckedCoreBodyTerm::PrimitiveApplication(view) => {
                for argument in &view.arguments {
                    visit(argument, next_computational_ordinal, occurrences)?;
                }
            }
            CheckedCoreBodyTerm::Lambda { body, .. } => {
                visit(body, next_computational_ordinal, occurrences)?;
            }
            CheckedCoreBodyTerm::Application { function, argument } => {
                visit(function, next_computational_ordinal, occurrences)?;
                visit(argument, next_computational_ordinal, occurrences)?;
            }
            CheckedCoreBodyTerm::Let { value, body, .. } => {
                visit(value, next_computational_ordinal, occurrences)?;
                visit(body, next_computational_ordinal, occurrences)?;
            }
            CheckedCoreBodyTerm::Match(view) => {
                let computational = checked_match_uses_computational_recursive_hypothesis(view)?;
                let computational_ordinal = computational.then(|| {
                    let ordinal = *next_computational_ordinal;
                    *next_computational_ordinal = next_computational_ordinal
                        .checked_add(1)
                        .expect("compiler-private computational match ordinal exhausted");
                    ordinal
                });
                occurrences.push(CheckedRuntimeMatchOccurrence {
                    computational_ordinal,
                });
                visit(&view.scrutinee, next_computational_ordinal, occurrences)?;
                for branch in &view.branches {
                    visit(&branch.method, next_computational_ordinal, occurrences)?;
                }
            }
            CheckedCoreBodyTerm::StructuralPair { first, second } => {
                visit(first, next_computational_ordinal, occurrences)?;
                visit(second, next_computational_ordinal, occurrences)?;
            }
            CheckedCoreBodyTerm::StructuralFirstProjection(pair)
            | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
                visit(pair, next_computational_ordinal, occurrences)?;
            }
            CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
                for field in &view.fields {
                    if let CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } = field {
                        visit(value, next_computational_ordinal, occurrences)?;
                    }
                }
            }
            CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
                visit(&view.base, next_computational_ordinal, occurrences)?;
            }
            CheckedCoreBodyTerm::DictionaryConstruction(view) => {
                for field in &view.fields {
                    if let CheckedCoreDictionaryFieldValue::Runtime { value, .. } = field {
                        visit(value, next_computational_ordinal, occurrences)?;
                    }
                }
            }
        }
        Ok(())
    }

    let mut occurrences = Vec::new();
    let mut next_computational_ordinal = 0;
    visit(term, &mut next_computational_ordinal, &mut occurrences)?;
    Ok(occurrences)
}

pub(crate) fn runtime_body_references_outer_binder_range(
    term: &CheckedCoreBodyTerm,
    start: usize,
    end: usize,
    local_depth: usize,
) -> bool {
    match term {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, .. }
        | CheckedCoreBodyTerm::ChildResult { de_bruijn_index, .. } => {
            (local_depth + start..local_depth + end).contains(de_bruijn_index)
        }
        CheckedCoreBodyTerm::IntegerLiteral { .. }
        | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
        | CheckedCoreBodyTerm::RecursiveDeclarationCall(_)
        | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
        | CheckedCoreBodyTerm::PrimitiveLiteral(_)
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm
        | CheckedCoreBodyTerm::Unreachable => false,
        CheckedCoreBodyTerm::PrimitiveApplication(view) => view.arguments.iter().any(|child| {
            runtime_body_references_outer_binder_range(child, start, end, local_depth)
        }),
        CheckedCoreBodyTerm::Lambda { body, .. } => {
            runtime_body_references_outer_binder_range(body, start, end, local_depth + 1)
        }
        CheckedCoreBodyTerm::Application { function, argument } => {
            runtime_body_references_outer_binder_range(function, start, end, local_depth)
                || runtime_body_references_outer_binder_range(argument, start, end, local_depth)
        }
        CheckedCoreBodyTerm::Let { value, body, .. } => {
            runtime_body_references_outer_binder_range(value, start, end, local_depth)
                || runtime_body_references_outer_binder_range(body, start, end, local_depth + 1)
        }
        CheckedCoreBodyTerm::Match(view) => {
            runtime_body_references_outer_binder_range(&view.scrutinee, start, end, local_depth)
                || view.branches.iter().any(|branch| {
                    runtime_body_references_outer_binder_range(
                        &branch.method,
                        start,
                        end,
                        local_depth,
                    )
                })
        }
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            runtime_body_references_outer_binder_range(first, start, end, local_depth)
                || runtime_body_references_outer_binder_range(second, start, end, local_depth)
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair)
        | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
            runtime_body_references_outer_binder_range(pair, start, end, local_depth)
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
            view.fields.iter().any(|field| match field {
                CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } => {
                    runtime_body_references_outer_binder_range(value, start, end, local_depth)
                }
                CheckedCoreRecordSigmaFieldValue::Erased { .. } => false,
            })
        }
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
            runtime_body_references_outer_binder_range(&view.base, start, end, local_depth)
        }
        CheckedCoreBodyTerm::DictionaryConstruction(view) => {
            view.fields.iter().any(|field| match field {
                CheckedCoreDictionaryFieldValue::Runtime { value, .. } => {
                    runtime_body_references_outer_binder_range(value, start, end, local_depth)
                }
                CheckedCoreDictionaryFieldValue::Erased { .. } => false,
            })
        }
    }
}

fn validate_body_view_selection<'a>(
    package: &'a CheckedCorePackage,
    selection: &CheckedCoreBodyViewSelection,
) -> Result<&'a CheckedCoreSemanticInputs, CheckedCoreBodyViewError> {
    validate_checked_core_package(package).map_err(CheckedCoreBodyViewError::InvalidPackage)?;
    check_selection_against_package(package, selection)
}

fn check_selection_against_package<'a>(
    package: &'a CheckedCorePackage,
    selection: &CheckedCoreBodyViewSelection,
) -> Result<&'a CheckedCoreSemanticInputs, CheckedCoreBodyViewError> {
    if selection.package_identity != package.header.package_identity {
        return Err(CheckedCoreBodyViewError::MismatchedPackageIdentity {
            expected: package.header.package_identity.clone(),
            found: selection.package_identity.clone(),
        });
    }
    if selection.package_core_semantic_hash != package.core_semantic_hash {
        return Err(CheckedCoreBodyViewError::MismatchedCoreSemanticHash {
            expected: package.core_semantic_hash,
            found: selection.package_core_semantic_hash,
        });
    }
    if selection.package_artifact_hash != package.artifact_hash {
        return Err(CheckedCoreBodyViewError::MismatchedArtifactHash {
            expected: package.artifact_hash,
            found: selection.package_artifact_hash,
        });
    }
    if !selection
        .reachable_declarations
        .contains(&selection.target_symbol)
    {
        return Err(CheckedCoreBodyViewError::TargetOutsideSelectedClosure {
            target: selection.target_symbol.clone(),
        });
    }
    Ok(&package.artifact.semantic)
}

fn decode_declaration_body_view(
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    symbol: &StableSymbol,
    type_arguments: BodyTypeArguments,
    match_arguments: BodyMatchArguments,
) -> Result<CheckedCoreDeclarationBodyView, CheckedCoreBodyViewError> {
    let bytes = semantic.declarations.get(symbol).ok_or_else(|| {
        CheckedCoreBodyViewError::MissingDeclarationBody {
            symbol: symbol.clone(),
        }
    })?;
    let mut cursor = CanonicalCursor::new(bytes);
    cursor.body_type_arguments = type_arguments;
    cursor.body_match_arguments = match_arguments;
    let kind = cursor
        .read_tag()
        .map_err(|reason| malformed_body(symbol, reason))?;
    if kind != "transparent" {
        return Err(CheckedCoreBodyViewError::UnsupportedDeclarationKind {
            symbol: symbol.clone(),
            kind,
        });
    }

    let encoded_symbol =
        decode_stable_symbol(&mut cursor).map_err(|reason| malformed_body(symbol, reason))?;
    if &encoded_symbol != symbol {
        return Err(CheckedCoreBodyViewError::MismatchedDeclarationSymbol {
            expected: symbol.clone(),
            found: encoded_symbol,
        });
    }
    let level_params =
        decode_level_params(&mut cursor).map_err(|reason| malformed_body(symbol, reason))?;
    let checked_type =
        capture_canonical_term(&mut cursor).map_err(|reason| malformed_body(symbol, reason))?;
    let decode_plan = semantic
        .omega_erasure_plans
        .get(symbol)
        .map(|plan| {
            let nodes =
                canonical_body_nodes(bytes).map_err(|reason| malformed_body(symbol, reason))?;
            Ok::<_, CheckedCoreBodyViewError>(ErasureDecodeContext {
                plan,
                indices: nodes
                    .into_iter()
                    .enumerate()
                    .map(|(i, (offset, _, _))| (offset, i as u32))
                    .collect(),
            })
        })
        .transpose()?;
    let body = decode_supported_body_term(
        &mut cursor,
        semantic,
        selection,
        symbol,
        &[],
        Some(&checked_type),
        decode_plan.as_ref(),
    )?;
    if cursor.remaining() != 0 {
        return Err(CheckedCoreBodyViewError::TrailingCanonicalBytes {
            symbol: symbol.clone(),
            remaining: cursor.remaining(),
        });
    }
    if let Some(family) = given_arguments::waits_for_a_proof(&body) {
        return Err(CheckedCoreBodyViewError::UnsupportedDependentMotive {
            symbol: symbol.clone(),
            family: family.clone(),
        });
    }

    Ok(CheckedCoreDeclarationBodyView {
        symbol: symbol.clone(),
        level_params,
        checked_type,
        body,
    })
}

fn malformed_body(symbol: &StableSymbol, reason: String) -> CheckedCoreBodyViewError {
    CheckedCoreBodyViewError::MalformedCanonicalBytes {
        symbol: symbol.clone(),
        reason,
    }
}

pub fn representative_checked_core_fixtures(
) -> Result<Vec<CheckedCoreFixture>, CheckedCorePackageError> {
    Ok(vec![CheckedCoreFixture {
        name: "bool-nat-option-list-dictionary-effects".to_string(),
        package: emit_checked_core_package(
            fixture_header("bool_nat_option_list_dictionary_effects"),
            CheckedCoreArtifactInputs {
                semantic: representative_fixture_semantic_inputs(),
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )?,
    }])
}

fn validate_header(header: &CheckedCorePackageHeader) -> Result<(), CheckedCorePackageError> {
    if header.package_kind != CHECKED_CORE_PACKAGE_KIND {
        return Err(CheckedCorePackageError::UnsupportedPackageKind {
            found: header.package_kind.clone(),
        });
    }
    match header.version {
        Some(CHECKED_CORE_SCHEMA_VERSION) => {}
        Some(found) => return Err(CheckedCorePackageError::UnsupportedVersion { found }),
        None => return Err(CheckedCorePackageError::MissingVersion),
    }
    for (field, value) in [
        ("producer", &header.producer),
        ("kernel_ref", &header.kernel_ref),
        ("spec_ref", &header.spec_ref),
        ("primitive_registry_ref", &header.primitive_registry_ref),
    ] {
        if value.is_empty() {
            return Err(CheckedCorePackageError::EmptyHeaderField { field });
        }
    }
    Ok(())
}

fn validate_semantic_contract(
    semantic: &CheckedCoreSemanticInputs,
) -> Result<(), CheckedCorePackageError> {
    for (section, symbol) in semantic_symbol_references(semantic) {
        if !semantic.symbols.contains(&symbol) {
            return Err(CheckedCorePackageError::MissingSymbol { section, symbol });
        }
    }

    for symbol in compiler_relevant_symbols(semantic) {
        if !semantic.lowerability.contains_key(&symbol) {
            return Err(CheckedCorePackageError::MissingLowerability { symbol });
        }
    }

    for (symbol, plan) in &semantic.omega_erasure_plans {
        validate_omega_erasure_plan(semantic, symbol, plan)?;
    }

    for symbol in semantic.unsupported.keys() {
        match semantic.lowerability.get(symbol) {
            Some(status) if status.blocks_lowering() => {}
            _ => {
                return Err(CheckedCorePackageError::UnsupportedEntryNotBlocking {
                    symbol: symbol.clone(),
                })
            }
        }
    }

    Ok(())
}

fn materialize_emitter_completeness(semantic: &mut CheckedCoreSemanticInputs) {
    for (_, symbol) in semantic_symbol_references(semantic) {
        semantic.symbols.insert(symbol);
    }

    for symbol in compiler_relevant_symbols(semantic) {
        semantic.symbols.insert(symbol.clone());
        semantic.lowerability.entry(symbol.clone()).or_insert_with(|| {
            let reason = format!(
                "NC4 emitter has no compiler-relevant metadata for {symbol}; explicit unsupported entry materialized instead of omitting it"
            );
            semantic
                .unsupported
                .entry(symbol.clone())
                .or_insert_with(|| reason.as_bytes().to_vec());
            LowerabilityStatus::Unsupported { reason }
        });
    }
}

fn compiler_relevant_symbols(semantic: &CheckedCoreSemanticInputs) -> BTreeSet<StableSymbol> {
    let mut symbols = BTreeSet::new();
    symbols.extend(semantic.declarations.keys().cloned());
    symbols.extend(semantic.primitive_refs.keys().cloned());
    symbols.extend(semantic.primitive_metadata.keys().cloned());
    symbols.extend(semantic.data_metadata.keys().cloned());
    for meta in semantic.data_metadata.values() {
        for ctor in &meta.constructors {
            symbols.insert(ctor.symbol.clone());
        }
    }
    symbols.extend(semantic.all_support_origins.keys().cloned());
    symbols.extend(semantic.all_support_origins.values().cloned());
    symbols.extend(semantic.record_sigma_metadata.keys().cloned());
    symbols.extend(semantic.class_instance_metadata.keys().cloned());
    symbols.extend(semantic.recursion_metadata.keys().cloned());
    for meta in semantic.recursion_metadata.values() {
        symbols.extend(meta.group_members.iter().cloned());
    }
    symbols.extend(semantic.effects_foreign_metadata.keys().cloned());
    symbols.extend(semantic.dependency_declaration_refs.keys().cloned());
    symbols
}

fn semantic_symbol_references(
    semantic: &CheckedCoreSemanticInputs,
) -> Vec<(&'static str, StableSymbol)> {
    let mut refs = Vec::new();
    refs.extend(
        semantic
            .declarations
            .keys()
            .cloned()
            .map(|symbol| ("declarations", symbol)),
    );
    refs.extend(
        semantic
            .primitive_refs
            .keys()
            .cloned()
            .map(|symbol| ("primitive_refs", symbol)),
    );
    refs.extend(
        semantic
            .primitive_metadata
            .keys()
            .cloned()
            .map(|symbol| ("primitive_metadata", symbol)),
    );
    for (symbol, meta) in &semantic.primitive_metadata {
        refs.push(("primitive_metadata", symbol.clone()));
        match &meta.partiality {
            PartialityMetadata::Total => {}
            PartialityMetadata::CheckedPartial { obligation } => {
                refs.push(("primitive_metadata.partiality", obligation.clone()));
            }
            PartialityMetadata::TrustedPartial { assumption } => {
                refs.push(("primitive_metadata.partiality", assumption.clone()));
            }
        }
    }
    for (symbol, meta) in &semantic.data_metadata {
        refs.push(("data_metadata", symbol.clone()));
        for ctor in &meta.constructors {
            refs.push(("data_metadata.constructors", ctor.symbol.clone()));
        }
    }
    for (support, origin) in &semantic.all_support_origins {
        refs.push(("all_support_origins", support.clone()));
        refs.push(("all_support_origins.origin", origin.clone()));
    }
    for (symbol, meta) in &semantic.record_sigma_metadata {
        refs.push(("record_sigma_metadata", symbol.clone()));
        for field in &meta.fields {
            refs.push(("record_sigma_metadata.fields", field.ty.clone()));
        }
    }
    for (symbol, meta) in &semantic.class_instance_metadata {
        refs.push(("class_instance_metadata", symbol.clone()));
        if let Some(class_symbol) = &meta.class_symbol {
            refs.push(("class_instance_metadata.class", class_symbol.clone()));
        }
        if let Some(dictionary_symbol) = &meta.dictionary_symbol {
            refs.push((
                "class_instance_metadata.dictionary",
                dictionary_symbol.clone(),
            ));
        }
        if let Some(head_symbol) = &meta.head_symbol {
            refs.push(("class_instance_metadata.head", head_symbol.clone()));
        }
    }
    for (symbol, meta) in &semantic.recursion_metadata {
        refs.push(("recursion_metadata", symbol.clone()));
        for member in &meta.group_members {
            refs.push(("recursion_metadata.group_members", member.clone()));
        }
    }
    for (symbol, meta) in &semantic.effects_foreign_metadata {
        refs.push(("effects_foreign_metadata", symbol.clone()));
        for capability in &meta.capabilities {
            refs.push(("effects_foreign_metadata.capabilities", capability.clone()));
        }
        for runtime_check in &meta.runtime_checks {
            refs.push((
                "effects_foreign_metadata.runtime_checks",
                runtime_check.clone(),
            ));
        }
    }
    for (symbol, meta) in &semantic.obligation_metadata {
        refs.push(("obligation_metadata", symbol.clone()));
        refs.push(("obligation_metadata.origin", meta.origin.clone()));
    }
    for (symbol, meta) in &semantic.assumption_trust_metadata {
        refs.push(("assumption_trust_metadata", symbol.clone()));
        refs.push(("assumption_trust_metadata.target", meta.target.clone()));
    }
    refs.extend(
        semantic
            .obligations
            .keys()
            .cloned()
            .map(|symbol| ("obligations", symbol)),
    );
    refs.extend(
        semantic
            .assumptions
            .keys()
            .cloned()
            .map(|symbol| ("assumptions", symbol)),
    );
    refs.extend(
        semantic
            .trusted_base_delta
            .keys()
            .cloned()
            .map(|symbol| ("trusted_base_delta", symbol)),
    );
    refs.extend(
        semantic
            .dependency_semantic_hashes
            .keys()
            .cloned()
            .map(|symbol| ("dependency_semantic_hashes", symbol)),
    );
    for (declaration, dependency) in &semantic.dependency_declaration_refs {
        refs.push(("dependency_declaration_refs", declaration.clone()));
        refs.push(("dependency_declaration_refs.dependency", dependency.clone()));
    }
    refs.extend(
        semantic
            .unsupported
            .keys()
            .cloned()
            .map(|symbol| ("unsupported", symbol)),
    );
    refs.extend(
        semantic
            .lowerability
            .keys()
            .cloned()
            .map(|symbol| ("lowerability", symbol)),
    );
    refs
}

fn package_artifact_fingerprint(
    header: &CheckedCorePackageHeader,
    artifact: &CheckedCoreArtifactInputs,
    core_semantic_hash: u64,
) -> u64 {
    fingerprint(&canonical_package_envelope_bytes(
        header,
        artifact,
        core_semantic_hash,
    ))
}

fn canonical_package_bytes(
    header: &CheckedCorePackageHeader,
    artifact: &CheckedCoreArtifactInputs,
    core_semantic_hash: u64,
    artifact_hash: u64,
) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    out.bytes(&canonical_package_envelope_bytes(
        header,
        artifact,
        core_semantic_hash,
    ));
    out.tag("artifact_hash");
    out.u64(artifact_hash);
    out.finish()
}

fn canonical_package_envelope_bytes(
    header: &CheckedCorePackageHeader,
    artifact: &CheckedCoreArtifactInputs,
    core_semantic_hash: u64,
) -> Vec<u8> {
    let mut out = CanonicalSink::new();
    out.tag("CheckedCorePackageEnvelope");
    encode_package_header(header, &mut out);
    out.tag("core_semantic_hash");
    out.u64(core_semantic_hash);
    out.bytes(&canonical_artifact_bytes(artifact));
    out.finish()
}

fn encode_package_header(header: &CheckedCorePackageHeader, out: &mut CanonicalSink) {
    out.tag("header");
    out.str(&header.package_kind);
    match header.version {
        Some(version) => {
            out.tag("version_some");
            out.u64(u64::from(version));
        }
        None => out.tag("version_none"),
    }
    out.str(&header.producer);
    out.str(&header.kernel_ref);
    out.str(&header.spec_ref);
    out.str(&header.primitive_registry_ref);
    header.package_identity.encode(out);
    encode_string_map(
        "dependency_semantic_hashes",
        &header.dependency_semantic_hashes,
        out,
    );
}

fn fixture_header(name: &str) -> CheckedCorePackageHeader {
    CheckedCorePackageHeader::v0(
        "ken-elaborator:checked-core-emitter",
        "ken-kernel:current",
        "spec/40-runtime/46-checked-core-package.md:v0",
        "spec/10-kernel/18a-primitive-registry.md:current",
        StableSymbol::new(
            SymbolNamespace::Module,
            vec!["fixture".to_string(), name.to_string()],
        ),
    )
}

fn representative_fixture_semantic_inputs() -> CheckedCoreSemanticInputs {
    let bool_ty = StableSymbol::declaration("fixture", &["Core"], "Bool");
    let false_ctor = StableSymbol::constructor(&bool_ty, "False");
    let true_ctor = StableSymbol::constructor(&bool_ty, "True");
    let nat_ty = StableSymbol::declaration("fixture", &["Core"], "Nat");
    let zero_ctor = StableSymbol::constructor(&nat_ty, "Zero");
    let succ_ctor = StableSymbol::constructor(&nat_ty, "Succ");
    let option_ty = StableSymbol::declaration("fixture", &["Core"], "Option");
    let none_ctor = StableSymbol::constructor(&option_ty, "None");
    let some_ctor = StableSymbol::constructor(&option_ty, "Some");
    let list_ty = StableSymbol::declaration("fixture", &["Core"], "List");
    let nil_ctor = StableSymbol::constructor(&list_ty, "Nil");
    let cons_ctor = StableSymbol::constructor(&list_ty, "Cons");
    let eq_class = StableSymbol::declaration("fixture", &["Classes"], "Eq");
    let eq_bool_dict = StableSymbol::declaration("fixture", &["Classes"], "EqBoolDict");
    let add_nat = StableSymbol::primitive("nat_add");
    let append_group = StableSymbol::declaration("fixture", &["Core"], "List.append.group");
    let effectful = StableSymbol::declaration("fixture", &["Effects"], "print_line");
    let cap = StableSymbol::new(
        SymbolNamespace::Metadata,
        vec!["fixture".to_string(), "ConsoleCap".to_string()],
    );

    let mut inputs = CheckedCoreSemanticInputs::default();
    for symbol in [
        bool_ty.clone(),
        false_ctor.clone(),
        true_ctor.clone(),
        nat_ty.clone(),
        zero_ctor.clone(),
        succ_ctor.clone(),
        option_ty.clone(),
        none_ctor.clone(),
        some_ctor.clone(),
        list_ty.clone(),
        nil_ctor.clone(),
        cons_ctor.clone(),
        eq_class.clone(),
        eq_bool_dict.clone(),
        add_nat.clone(),
        append_group.clone(),
        effectful.clone(),
        cap.clone(),
    ] {
        inputs.symbols.insert(symbol);
    }

    for symbol in [
        bool_ty.clone(),
        nat_ty.clone(),
        option_ty.clone(),
        list_ty.clone(),
        eq_class.clone(),
        eq_bool_dict.clone(),
        append_group.clone(),
        effectful.clone(),
    ] {
        inputs.declarations.insert(
            symbol.clone(),
            format!("checked-decl:{symbol}").into_bytes(),
        );
    }

    inputs.data_metadata.insert(
        bool_ty.clone(),
        DataMetadata {
            parameter_count: 0,
            index_count: 0,
            constructors: vec![
                ConstructorMetadata {
                    symbol: false_ctor.clone(),
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
                ConstructorMetadata {
                    symbol: true_ctor.clone(),
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
            ],
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs.data_metadata.insert(
        nat_ty.clone(),
        DataMetadata {
            parameter_count: 0,
            index_count: 0,
            constructors: vec![
                ConstructorMetadata {
                    symbol: zero_ctor.clone(),
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
                ConstructorMetadata {
                    symbol: succ_ctor.clone(),
                    argument_count: 1,
                    target_index_count: 0,
                    recursive_positions: vec![0],
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
            ],
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs.data_metadata.insert(
        option_ty.clone(),
        DataMetadata {
            parameter_count: 1,
            index_count: 0,
            constructors: vec![
                ConstructorMetadata {
                    symbol: none_ctor.clone(),
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
                ConstructorMetadata {
                    symbol: some_ctor.clone(),
                    argument_count: 1,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
            ],
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs.data_metadata.insert(
        list_ty.clone(),
        DataMetadata {
            parameter_count: 1,
            index_count: 0,
            constructors: vec![
                ConstructorMetadata {
                    symbol: nil_ctor.clone(),
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
                ConstructorMetadata {
                    symbol: cons_ctor.clone(),
                    argument_count: 2,
                    target_index_count: 0,
                    recursive_positions: vec![1],
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
            ],
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs.class_instance_metadata.insert(
        eq_bool_dict.clone(),
        ClassInstanceMetadata {
            kind: ClassInstanceKind::Dictionary,
            class_symbol: Some(eq_class.clone()),
            dictionary_symbol: Some(eq_bool_dict.clone()),
            head_symbol: Some(bool_ty.clone()),
            field_order: vec!["eq".to_string(), "refl".to_string()],
            runtime_fields: BTreeSet::from(["eq".to_string()]),
            law_fields: BTreeSet::from(["refl".to_string()]),
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs
        .primitive_refs
        .insert(add_nat.clone(), "primitive-registry:nat_add".to_string());
    inputs.primitive_metadata.insert(
        add_nat.clone(),
        PrimitiveMetadata {
            registry_symbol: "nat_add".to_string(),
            reduction: PrimitiveReductionMetadata::Op,
            partiality: PartialityMetadata::Total,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs.recursion_metadata.insert(
        append_group.clone(),
        RecursionMetadata {
            group_members: vec![append_group.clone()],
            admission: RecursionAdmission::AcceptedStructural,
            scc_index: 0,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    inputs.effects_foreign_metadata.insert(
        effectful.clone(),
        EffectsForeignMetadata {
            declared_effects: BTreeSet::from(["Console".to_string()]),
            capabilities: BTreeSet::from([cap.clone()]),
            foreign_symbol: None,
            boundary: EffectBoundary::Effectful,
            runtime_checks: BTreeSet::new(),
            lowerability: LowerabilityStatus::Supported,
        },
    );

    for symbol in compiler_relevant_symbols(&inputs) {
        inputs
            .lowerability
            .insert(symbol, LowerabilityStatus::Supported);
    }

    inputs
}

fn encode_decl(
    decl: &Decl,
    symbols: &StableSymbolTable,
    out: &mut CanonicalSink,
) -> Result<(), CanonicalEncodingError> {
    match decl {
        Decl::Transparent {
            id,
            level_params,
            ty,
            body,
        } => {
            out.tag("transparent");
            encode_global(*id, symbols, out)?;
            encode_level_params(level_params, out);
            encode_term(ty, symbols, out)?;
            encode_term(body, symbols, out)?;
        }
        Decl::Opaque {
            id,
            name,
            level_params,
            ty,
        } => {
            out.tag("opaque");
            encode_global(*id, symbols, out)?;
            out.str(name);
            encode_level_params(level_params, out);
            encode_term(ty, symbols, out)?;
        }
        Decl::Primitive {
            id,
            level_params,
            ty,
            reduction,
        } => {
            out.tag("primitive");
            encode_global(*id, symbols, out)?;
            encode_level_params(level_params, out);
            encode_term(ty, symbols, out)?;
            match reduction {
                PrimReduction::OpaqueType => out.tag("opaque_type"),
                PrimReduction::Literal => {
                    let Some(value) = symbols.literals.get(id) else {
                        let symbol = symbols.resolve_global(*id)?.clone();
                        return Err(CanonicalEncodingError::MissingLiteralValue(symbol));
                    };
                    out.tag("literal");
                    out.str(&value.kind);
                    out.bytes(&value.octets);
                }
                PrimReduction::Op { symbol } => {
                    out.tag("op");
                    out.str(symbol);
                }
            }
        }
        Decl::Inductive(ind) => {
            out.tag("inductive");
            encode_global(ind.id, symbols, out)?;
            encode_level_params(&ind.level_params, out);
            encode_terms(&ind.params, symbols, out)?;
            encode_terms(&ind.indices, symbols, out)?;
            encode_level(&ind.level, out);
            encode_term(&ind.former_type, symbols, out)?;
            out.tag("constructors");
            out.seq_len(ind.constructors.len());
            for ctor in &ind.constructors {
                out.tag("constructor");
                encode_global(ctor.id, symbols, out)?;
                encode_terms(&ctor.args, symbols, out)?;
                encode_terms(&ctor.target_indices, symbols, out)?;
                encode_term(&ctor.type_, symbols, out)?;
                out.tag("recursive_positions");
                out.seq_len(ctor.recursive_positions.len());
                for pos in &ctor.recursive_positions {
                    out.u64(*pos as u64);
                }
            }
        }
    }
    Ok(())
}

fn encode_terms(
    terms: &[Term],
    symbols: &StableSymbolTable,
    out: &mut CanonicalSink,
) -> Result<(), CanonicalEncodingError> {
    out.seq_len(terms.len());
    for term in terms {
        encode_term(term, symbols, out)?;
    }
    Ok(())
}

fn encode_term(
    term: &Term,
    symbols: &StableSymbolTable,
    out: &mut CanonicalSink,
) -> Result<(), CanonicalEncodingError> {
    match term {
        Term::Type(level) => {
            out.tag("type");
            encode_level(level, out);
        }
        Term::Omega(level) => {
            out.tag("omega");
            encode_level(level, out);
        }
        Term::Var(index) => {
            out.tag("var");
            out.u64(*index as u64);
        }
        Term::IntLit(value) => {
            out.tag("int_lit");
            out.bytes(&value.to_signed_bytes_be());
        }
        Term::Const { id, level_args } => {
            out.tag("const");
            encode_global(*id, symbols, out)?;
            encode_levels(level_args, out);
        }
        Term::IndFormer { id, level_args } => {
            out.tag("ind_former");
            encode_global(*id, symbols, out)?;
            encode_levels(level_args, out);
        }
        Term::Constructor { id, level_args } => {
            out.tag("constructor_ref");
            encode_global(*id, symbols, out)?;
            encode_levels(level_args, out);
        }
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => {
            out.tag("elim");
            encode_global(*fam, symbols, out)?;
            encode_levels(level_args, out);
            encode_terms(params, symbols, out)?;
            encode_term(motive, symbols, out)?;
            encode_terms(methods, symbols, out)?;
            encode_terms(indices, symbols, out)?;
            encode_term(scrut, symbols, out)?;
        }
        Term::Pi(a, b) => encode_binary("pi", a, b, symbols, out)?,
        Term::Lam(a, b) => encode_binary("lam", a, b, symbols, out)?,
        Term::App(f, a) => encode_binary("app", f, a, symbols, out)?,
        Term::Sigma(a, b) => encode_binary("sigma", a, b, symbols, out)?,
        Term::Pair(a, b) => encode_binary("pair", a, b, symbols, out)?,
        Term::Proj1(p) => encode_unary("proj1", p, symbols, out)?,
        Term::Proj2(p) => encode_unary("proj2", p, symbols, out)?,
        Term::Let { ty, val, body } => {
            out.tag("let");
            encode_term(ty, symbols, out)?;
            encode_term(val, symbols, out)?;
            encode_term(body, symbols, out)?;
        }
        Term::Ascript(t, a) => encode_binary("ascript", t, a, symbols, out)?,
        Term::Eq(a, t, u) => {
            out.tag("eq");
            encode_term(a, symbols, out)?;
            encode_term(t, symbols, out)?;
            encode_term(u, symbols, out)?;
        }
        Term::Refl(t) => encode_unary("refl", t, symbols, out)?,
        Term::Cast(a, b, e, t) => {
            out.tag("cast");
            encode_term(a, symbols, out)?;
            encode_term(b, symbols, out)?;
            encode_term(e, symbols, out)?;
            encode_term(t, symbols, out)?;
        }
        Term::J(m, d, e) => {
            out.tag("j");
            encode_term(m, symbols, out)?;
            encode_term(d, symbols, out)?;
            encode_term(e, symbols, out)?;
        }
        Term::Quot(a, r, e) => {
            out.tag("quot");
            encode_term(a, symbols, out)?;
            encode_term(r, symbols, out)?;
            encode_term(e, symbols, out)?;
        }
        Term::QuotClass(t) => encode_unary("quot_class", t, symbols, out)?,
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => {
            out.tag("quot_elim");
            encode_term(motive, symbols, out)?;
            encode_term(method, symbols, out)?;
            encode_term(respect, symbols, out)?;
            encode_term(scrut, symbols, out)?;
        }
        Term::Trunc(t) => encode_unary("trunc", t, symbols, out)?,
        Term::TruncProj(t) => encode_unary("trunc_proj", t, symbols, out)?,
        Term::Absurd(motive, proof) => encode_binary("absurd", motive, proof, symbols, out)?,
    }
    Ok(())
}

fn encode_unary(
    tag: &'static str,
    term: &Term,
    symbols: &StableSymbolTable,
    out: &mut CanonicalSink,
) -> Result<(), CanonicalEncodingError> {
    out.tag(tag);
    encode_term(term, symbols, out)
}

fn encode_binary(
    tag: &'static str,
    left: &Term,
    right: &Term,
    symbols: &StableSymbolTable,
    out: &mut CanonicalSink,
) -> Result<(), CanonicalEncodingError> {
    out.tag(tag);
    encode_term(left, symbols, out)?;
    encode_term(right, symbols, out)
}

fn encode_global(
    id: GlobalId,
    symbols: &StableSymbolTable,
    out: &mut CanonicalSink,
) -> Result<(), CanonicalEncodingError> {
    symbols.resolve_global(id)?.encode(out);
    Ok(())
}

fn encode_level_params(params: &[ken_kernel::LevelVar], out: &mut CanonicalSink) {
    out.tag("level_params");
    out.seq_len(params.len());
    for param in params {
        out.u64(param.0 as u64);
    }
}

fn encode_levels(levels: &[Level], out: &mut CanonicalSink) {
    out.seq_len(levels.len());
    for level in levels {
        encode_level(level, out);
    }
}

fn encode_level(level: &Level, out: &mut CanonicalSink) {
    match level.normalize() {
        Level::Zero => out.tag("level_zero"),
        Level::Suc(inner) => {
            out.tag("level_suc");
            encode_level(&inner, out);
        }
        Level::Max(left, right) => {
            out.tag("level_max");
            encode_level(&left, out);
            encode_level(&right, out);
        }
        Level::Var(var) => {
            out.tag("level_var");
            out.u64(var.0 as u64);
        }
    }
}

fn encode_symbol_set(tag: &'static str, set: &BTreeSet<StableSymbol>, out: &mut CanonicalSink) {
    out.tag(tag);
    out.seq_len(set.len());
    for symbol in set {
        symbol.encode(out);
    }
}

fn encode_bytes_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, Vec<u8>>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, value) in map {
        symbol.encode(out);
        out.bytes(value);
    }
}

fn encode_string_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, String>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, value) in map {
        symbol.encode(out);
        out.str(value);
    }
}

fn encode_symbol_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, StableSymbol>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, value) in map {
        symbol.encode(out);
        value.encode(out);
    }
}

fn encode_lowerability_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, LowerabilityStatus>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, status) in map {
        symbol.encode(out);
        status.encode(out);
    }
}

fn encode_primitive_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, PrimitiveMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        out.str(&meta.registry_symbol);
        encode_primitive_reduction_metadata(&meta.reduction, out);
        encode_partiality_metadata(&meta.partiality, out);
        meta.lowerability.encode(out);
    }
}

fn encode_primitive_reduction_metadata(meta: &PrimitiveReductionMetadata, out: &mut CanonicalSink) {
    match meta {
        PrimitiveReductionMetadata::OpaqueType => out.tag("opaque_type"),
        PrimitiveReductionMetadata::Literal => out.tag("literal"),
        PrimitiveReductionMetadata::Op => out.tag("op"),
    }
}

fn encode_partiality_metadata(meta: &PartialityMetadata, out: &mut CanonicalSink) {
    match meta {
        PartialityMetadata::Total => out.tag("total"),
        PartialityMetadata::CheckedPartial { obligation } => {
            out.tag("checked_partial");
            obligation.encode(out);
        }
        PartialityMetadata::TrustedPartial { assumption } => {
            out.tag("trusted_partial");
            assumption.encode(out);
        }
    }
}

fn encode_data_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, DataMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        out.u64(meta.parameter_count as u64);
        out.u64(meta.index_count as u64);
        out.tag("constructors");
        out.seq_len(meta.constructors.len());
        for ctor in &meta.constructors {
            ctor.symbol.encode(out);
            out.u64(ctor.argument_count as u64);
            out.u64(ctor.target_index_count as u64);
            out.tag("recursive_positions");
            out.seq_len(ctor.recursive_positions.len());
            for pos in &ctor.recursive_positions {
                out.u64(*pos as u64);
            }
            if !ctor.lifted_ih_positions.is_empty() {
                out.tag("lifted_ih_positions");
                out.seq_len(ctor.lifted_ih_positions.len());
                for pos in &ctor.lifted_ih_positions {
                    out.u64(*pos as u64);
                }
            }
            if !ctor.binder_ih_positions.is_empty() {
                out.tag("binder_ih_positions");
                out.seq_len(ctor.binder_ih_positions.len());
                for pos in &ctor.binder_ih_positions {
                    out.u64(*pos as u64);
                }
            }
            if !ctor.support_evidence.is_empty() {
                out.tag("support_evidence");
                out.seq_len(ctor.support_evidence.len());
                for evidence in &ctor.support_evidence {
                    out.u64(evidence.source_position as u64);
                    out.u64(u64::from(evidence.direct_leaf));
                }
            }
            ctor.lowerability.encode(out);
        }
        meta.eliminator.encode(out);
        meta.lowerability.encode(out);
    }
}

fn encode_record_sigma_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, RecordSigmaMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        match meta.kind {
            RecordSigmaKind::Record => out.tag("record"),
            RecordSigmaKind::Sigma => out.tag("sigma"),
        }
        out.tag("fields");
        out.seq_len(meta.fields.len());
        for field in &meta.fields {
            out.str(&field.name);
            field.ty.encode(out);
            match field.runtime {
                RuntimeFieldStatus::Runtime => out.tag("runtime"),
                RuntimeFieldStatus::ErasedLaw => out.tag("erased_law"),
                RuntimeFieldStatus::ErasedProof => out.tag("erased_proof"),
            }
        }
        meta.lowerability.encode(out);
    }
}

fn encode_class_instance_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, ClassInstanceMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        match meta.kind {
            ClassInstanceKind::Class => out.tag("class"),
            ClassInstanceKind::Instance => out.tag("instance"),
            ClassInstanceKind::Dictionary => out.tag("dictionary"),
        }
        encode_optional_symbol(&meta.class_symbol, out);
        encode_optional_symbol(&meta.dictionary_symbol, out);
        encode_optional_symbol(&meta.head_symbol, out);
        out.tag("field_order");
        out.seq_len(meta.field_order.len());
        for field in &meta.field_order {
            out.str(field);
        }
        out.tag("runtime_fields");
        out.seq_len(meta.runtime_fields.len());
        for field in &meta.runtime_fields {
            out.str(field);
        }
        out.tag("law_fields");
        out.seq_len(meta.law_fields.len());
        for field in &meta.law_fields {
            out.str(field);
        }
        meta.lowerability.encode(out);
    }
}

fn encode_recursion_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, RecursionMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        out.tag("group_members");
        out.seq_len(meta.group_members.len());
        for member in &meta.group_members {
            member.encode(out);
        }
        match meta.admission {
            RecursionAdmission::NonRecursive => out.tag("non_recursive"),
            RecursionAdmission::AcceptedStructural => out.tag("accepted_structural"),
            RecursionAdmission::AcceptedSizeChange => out.tag("accepted_size_change"),
            RecursionAdmission::Rejected => out.tag("rejected"),
        }
        out.u64(meta.scc_index as u64);
        meta.lowerability.encode(out);
    }
}

fn encode_effects_foreign_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, EffectsForeignMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        out.tag("declared_effects");
        out.seq_len(meta.declared_effects.len());
        for effect in &meta.declared_effects {
            out.str(effect);
        }
        encode_symbol_set("capabilities", &meta.capabilities, out);
        match &meta.foreign_symbol {
            Some(symbol) => {
                out.tag("foreign_symbol_some");
                out.str(symbol);
            }
            None => out.tag("foreign_symbol_none"),
        }
        match meta.boundary {
            EffectBoundary::Pure => out.tag("pure"),
            EffectBoundary::Effectful => out.tag("effectful"),
            EffectBoundary::Foreign => out.tag("foreign"),
        }
        encode_symbol_set("runtime_checks", &meta.runtime_checks, out);
        meta.lowerability.encode(out);
    }
}

fn encode_obligation_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, ObligationMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        match meta.status {
            ObligationStatus::Proved => out.tag("proved"),
            ObligationStatus::Tested => out.tag("tested"),
            ObligationStatus::Delegated => out.tag("delegated"),
            ObligationStatus::Unknown => out.tag("unknown"),
            ObligationStatus::Disproved => out.tag("disproved"),
        }
        meta.origin.encode(out);
        out.u64(if meta.affects_runtime_meaning { 1 } else { 0 });
    }
}

fn encode_assumption_trust_metadata_map(
    tag: &'static str,
    map: &BTreeMap<StableSymbol, AssumptionTrustMetadata>,
    out: &mut CanonicalSink,
) {
    out.tag(tag);
    out.seq_len(map.len());
    for (symbol, meta) in map {
        symbol.encode(out);
        match meta.kind {
            AssumptionTrustKind::Postulate => out.tag("postulate"),
            AssumptionTrustKind::Hole => out.tag("hole"),
            AssumptionTrustKind::Foreign => out.tag("foreign"),
            AssumptionTrustKind::Declassify => out.tag("declassify"),
            AssumptionTrustKind::PrimitiveAssumption => out.tag("primitive_assumption"),
        }
        meta.target.encode(out);
        out.u64(if meta.affects_runtime_meaning { 1 } else { 0 });
    }
}

fn encode_optional_symbol(symbol: &Option<StableSymbol>, out: &mut CanonicalSink) {
    match symbol {
        Some(symbol) => {
            out.tag("some");
            symbol.encode(out);
        }
        None => out.tag("none"),
    }
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) struct CanonicalSink {
    bytes: Vec<u8>,
}

impl CanonicalSink {
    pub(crate) fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.bytes
    }

    pub(crate) fn tag(&mut self, tag: &'static str) {
        self.str(tag);
    }

    pub(crate) fn str(&mut self, value: &str) {
        self.bytes
            .extend_from_slice(&(value.len() as u64).to_be_bytes());
        self.bytes.extend_from_slice(value.as_bytes());
    }

    pub(crate) fn bytes(&mut self, value: &[u8]) {
        self.bytes
            .extend_from_slice(&(value.len() as u64).to_be_bytes());
        self.bytes.extend_from_slice(value);
    }

    /// Octets of a length that the format fixes.
    pub(crate) fn raw(&mut self, value: &[u8]) {
        self.bytes.extend_from_slice(value);
    }

    pub(crate) fn seq_len(&mut self, len: usize) {
        self.u64(len as u64);
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CanonicalCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
    body_type_arguments: BodyTypeArguments,
    body_match_arguments: BodyMatchArguments,
}

impl<'a> CanonicalCursor<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            body_type_arguments: BodyTypeArguments::Carry,
            body_match_arguments: BodyMatchArguments::InTheArms,
        }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn read_tag(&mut self) -> Result<String, String> {
        self.read_str()
    }

    pub(crate) fn read_tag_ref(&mut self) -> Result<&'a str, String> {
        self.read_str_ref()
    }

    fn read_str_ref(&mut self) -> Result<&'a str, String> {
        let len = self.read_len()?;
        std::str::from_utf8(self.read_exact(len)?)
            .map_err(|err| format!("invalid UTF-8 string: {err}"))
    }

    pub(crate) fn expect_tag(&mut self, expected: &'static str) -> Result<(), String> {
        let found = self.read_tag()?;
        if found == expected {
            Ok(())
        } else {
            Err(format!("expected tag {expected:?}, found {found:?}"))
        }
    }

    pub(crate) fn read_str(&mut self) -> Result<String, String> {
        let len = self.read_len()?;
        let bytes = self.read_exact(len)?;
        let value =
            std::str::from_utf8(bytes).map_err(|err| format!("invalid UTF-8 string: {err}"))?;
        Ok(value.to_string())
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, String> {
        let bytes = self.read_exact(8)?;
        let mut value = [0_u8; 8];
        value.copy_from_slice(bytes);
        Ok(u64::from_be_bytes(value))
    }

    pub(crate) fn read_len(&mut self) -> Result<usize, String> {
        let raw = self.read_u64()?;
        usize::try_from(raw).map_err(|_| format!("length {raw} does not fit usize"))
    }

    /// The number of entries that follow. Each takes at least one octet, so a
    /// larger number than the octets that remain is refused before anything is
    /// reserved for it.
    pub(crate) fn read_count(&mut self) -> Result<usize, String> {
        let count = self.read_len()?;
        if count > self.remaining() {
            return Err(format!(
                "{count} entries cannot stand in the {} octets that remain",
                self.remaining()
            ));
        }
        Ok(count)
    }

    pub(crate) fn read_exact(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| format!("canonical byte offset overflow at {}", self.pos))?;
        if end > self.bytes.len() {
            return Err(format!(
                "unexpected end of canonical bytes: need {len}, have {}",
                self.remaining()
            ));
        }
        let bytes = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(bytes)
    }
}

pub(crate) fn decode_stable_symbol(cursor: &mut CanonicalCursor<'_>) -> Result<StableSymbol, String> {
    cursor.expect_tag("symbol")?;
    let namespace = match cursor.read_str()?.as_str() {
        "decl" => SymbolNamespace::Declaration,
        "ctor" => SymbolNamespace::Constructor,
        "prim" => SymbolNamespace::Primitive,
        "module" => SymbolNamespace::Module,
        "meta" => SymbolNamespace::Metadata,
        "obl" => SymbolNamespace::Obligation,
        "assume" => SymbolNamespace::Assumption,
        "dep" => SymbolNamespace::Dependency,
        "unsupported" => SymbolNamespace::Unsupported,
        other => return Err(format!("unknown stable symbol namespace {other:?}")),
    };
    let len = cursor.read_count()?;
    let mut components = Vec::with_capacity(len);
    for _ in 0..len {
        components.push(cursor.read_str()?);
    }
    Ok(StableSymbol {
        namespace,
        components,
    })
}

fn decode_level_params(cursor: &mut CanonicalCursor<'_>) -> Result<Vec<u64>, String> {
    cursor.expect_tag("level_params")?;
    let len = cursor.read_count()?;
    let mut params = Vec::with_capacity(len);
    for _ in 0..len {
        params.push(cursor.read_u64()?);
    }
    Ok(params)
}

fn capture_canonical_term(cursor: &mut CanonicalCursor<'_>) -> Result<Vec<u8>, String> {
    let start = cursor.pos;
    skip_term(cursor)?;
    Ok(cursor.bytes[start..cursor.pos].to_vec())
}

struct ErasureDecodeContext<'a> {
    plan: &'a crate::omega_erasure::OmegaErasurePlan,
    indices: BTreeMap<usize, u32>,
}

fn decode_supported_body_term(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    expected_type: Option<&[u8]>,
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let start = cursor.pos;
    let tag = cursor
        .read_tag()
        .map_err(|reason| malformed_body(owner, reason))?;
    decode_supported_body_term_after_tag(
        tag,
        cursor,
        semantic,
        selection,
        owner,
        type_context,
        expected_type,
        plan,
        start,
    )
}

// Keep arm-local work out of this shared recursive frame. At opt-level 0 even
// a different arm's temporaries add to the stack at every decoded node. The
// preparation and finish helpers return before (or run after) child decoding.
fn decode_supported_body_term_after_tag(
    tag: String,
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    expected_type: Option<&[u8]>,
    plan: Option<&ErasureDecodeContext<'_>>,
    start: usize,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let node_id = plan
        .map(|ctx| {
            ctx.indices.get(&start).copied().ok_or_else(|| {
                malformed_body(
                    owner,
                    format!("Ω erasure plan has no body node at byte offset {start}"),
                )
            })
        })
        .transpose()?;
    if node_id.is_some_and(|id| plan.is_some_and(|ctx| ctx.plan.erased_subterms.contains(&id))) {
        // The bytes remain checked and hash-covered, but an Ω subterm must
        // never enter the executable decoder (refl/proj2 are not runtime IR).
        cursor.pos = start;
        decode_body_canonical_term(cursor, owner)?;
        return Ok(CheckedCoreBodyTerm::ErasedOmegaSubterm);
    }
    let collapsed_sigma =
        node_id.is_some_and(|id| plan.is_some_and(|ctx| ctx.plan.collapsed_sigmas.contains(&id)));
    let children = match tag.as_str() {
        "var" => return decode_body_var(cursor, owner, node_id),
        "int_lit" => return decode_body_int_lit(cursor, owner),
        "const" => return decode_body_const(cursor, semantic, selection, owner, node_id),
        "constructor_ref" => return decode_body_constructor_ref(cursor, semantic, owner, node_id),
        "elim" => {
            return decode_supported_match_view(
                cursor,
                semantic,
                selection,
                owner,
                type_context,
                plan,
                node_id,
            );
        }
        "absurd" => return decode_body_absurd(cursor, owner, plan),
        "pair" if collapsed_sigma => {
            BodyChildren::CollapsedPair(decode_body_first_type(semantic, owner, expected_type)?)
        }
        "pair" => {
            return decode_supported_pair_construction(
                cursor,
                semantic,
                selection,
                owner,
                type_context,
                expected_type,
                plan,
            );
        }
        "proj1" if collapsed_sigma => BodyChildren::Identity(None),
        "proj1" | "proj2" => {
            return decode_supported_record_sigma_projection(
                tag,
                cursor,
                semantic,
                selection,
                owner,
                type_context,
                plan,
            );
        }
        "cast" => BodyChildren::Identity(Some(decode_body_cast_prefix(
            tag,
            cursor,
            semantic,
            owner,
            type_context,
        )?)),
        "lam" => BodyChildren::Lambda(decode_body_lambda_header(
            cursor,
            semantic,
            owner,
            type_context,
            expected_type,
        )?),
        "app" => BodyChildren::Application {
            function_start: cursor.pos,
        },
        "let" => BodyChildren::Let(decode_body_canonical_term(cursor, owner)?),
        _ => {
            return Err(CheckedCoreBodyViewError::UnsupportedTermShape {
                symbol: owner.clone(),
                tag,
            });
        }
    };
    let (child_context, child_expected) = children.first_child(type_context);
    let first = decode_supported_body_term(
        cursor,
        semantic,
        selection,
        owner,
        child_context,
        child_expected,
        plan,
    )?;
    let mut argument_start = 0;
    let second = match children {
        BodyChildren::Identity(_) => return Ok(first),
        BodyChildren::CollapsedPair(_) => {
            decode_body_canonical_term(cursor, owner)?;
            return Ok(first);
        }
        BodyChildren::Lambda(header) => {
            return Ok(finish_body_lambda(
                header.parameter_type,
                erased_binder(plan, node_id),
                first,
            ));
        }
        BodyChildren::Application { function_start } => {
            argument_start = cursor.pos;
            match prepare_body_argument(
                cursor,
                semantic,
                owner,
                type_context,
                function_start,
                &first,
            )? {
                BodyArgument::Value(value) => {
                    let term = &cursor.bytes[argument_start..cursor.pos];
                    return finish_body_application(semantic, owner, first, value, term);
                }
                BodyArgument::Decode(expected) => BodySecondChild::Argument(expected),
            }
        }
        BodyChildren::Let(value_type) => BodySecondChild::Let {
            inner_context: extend_body_type_context(&value_type, type_context),
            expected: expected_type_in_a_let(owner, expected_type)?,
            value_type,
        },
    };
    let (child_context, child_expected) = match &second {
        BodySecondChild::Argument(expected) => (type_context, expected.as_deref()),
        BodySecondChild::Let {
            inner_context,
            expected,
            ..
        } => (inner_context.as_slice(), expected.as_deref()),
    };
    let child = decode_supported_body_term(
        cursor,
        semantic,
        selection,
        owner,
        child_context,
        child_expected,
        plan,
    )?;
    match second {
        BodySecondChild::Argument(_) => {
            let term = &cursor.bytes[argument_start..cursor.pos];
            finish_body_application(semantic, owner, first, child, term)
        }
        BodySecondChild::Let { value_type, .. } => Ok(finish_body_let(
            value_type,
            erased_binder(plan, node_id),
            first,
            child,
        )),
    }
}

// The non-leaf arms that decode one or two immediate children share the
// recursive call sites, not the work of interpreting the enclosing node.
enum BodyChildren {
    Identity(Option<Vec<u8>>),
    /// The first part has this type, and the second is a proof.
    CollapsedPair(Option<Vec<u8>>),
    Lambda(BodyLambdaHeader),
    Application { function_start: usize },
    Let(Vec<u8>),
}

impl BodyChildren {
    fn first_child<'a>(&'a self, type_context: &'a [Vec<u8>]) -> (&'a [Vec<u8>], Option<&'a [u8]>) {
        match self {
            Self::Identity(expected) | Self::CollapsedPair(expected) => {
                (type_context, expected.as_deref())
            }
            Self::Lambda(header) => (&header.inner_context, header.body_expected.as_deref()),
            Self::Let(value_type) => (type_context, Some(value_type)),
            Self::Application { .. } => (type_context, None),
        }
    }
}

enum BodySecondChild {
    Argument(Option<Vec<u8>>),
    Let {
        value_type: Vec<u8>,
        inner_context: Vec<Vec<u8>>,
        expected: Option<Vec<u8>>,
    },
}

/// An expected type stands in the scope of its term, and the body of a `let` stands one
/// binder deeper than the `let`.
#[inline(never)]
fn expected_type_in_a_let(
    owner: &StableSymbol,
    expected_type: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, CheckedCoreBodyViewError> {
    expected_type
        .map(|ty| rewrite_canonical_term(ty, CanonicalTypeEdit::Lift(1)))
        .transpose()
        .map_err(|reason| malformed_body(owner, reason))
}

#[inline(never)]
fn decode_body_first_type(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    expected_type: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, CheckedCoreBodyViewError> {
    let Some(expected_type) = expected_type else {
        return Ok(None);
    };
    let first = |sigma: Vec<u8>| {
        let mut cursor = CanonicalCursor::new(&sigma);
        cursor.expect_tag("sigma")?;
        capture_canonical_term(&mut cursor)
    };
    structural_sigma_type(semantic, expected_type)
        .and_then(|sigma| sigma.map(first).transpose())
        .map_err(|reason| malformed_body(owner, reason))
}

#[inline(never)]
fn decode_body_var(
    cursor: &mut CanonicalCursor<'_>,
    owner: &StableSymbol,
    checked_node_id: Option<u32>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let raw = cursor
        .read_u64()
        .map_err(|reason| malformed_body(owner, reason))?;
    let de_bruijn_index = usize::try_from(raw)
        .map_err(|_| malformed_body(owner, format!("variable index {raw} does not fit usize")))?;
    Ok(CheckedCoreBodyTerm::Variable {
        de_bruijn_index,
        checked_node_id,
    })
}

#[inline(never)]
fn decode_body_int_lit(
    cursor: &mut CanonicalCursor<'_>,
    owner: &StableSymbol,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let len = cursor
        .read_len()
        .map_err(|reason| malformed_body(owner, reason))?;
    let bytes = cursor
        .read_exact(len)
        .map_err(|reason| malformed_body(owner, reason))?;
    let value = BigInt::from_signed_bytes_be(bytes);
    Ok(CheckedCoreBodyTerm::IntegerLiteral { value })
}

#[inline(never)]
fn decode_body_const(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    node_id: Option<u32>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let symbol = decode_stable_symbol(cursor).map_err(|reason| malformed_body(owner, reason))?;
    let level_args = decode_levels(cursor).map_err(|reason| malformed_body(owner, reason))?;
    if semantic.primitive_metadata.contains_key(&symbol)
        || semantic.primitive_refs.contains_key(&symbol)
        || symbol.namespace == SymbolNamespace::Primitive
    {
        reject_primitive_level_args(owner, &symbol, &level_args)?;
        let primitive = checked_primitive_view(semantic, owner, &symbol)?;
        return match primitive.reduction {
            PrimitiveReductionMetadata::Literal => {
                Ok(CheckedCoreBodyTerm::PrimitiveLiteral(primitive))
            }
            PrimitiveReductionMetadata::Op => Ok(CheckedCoreBodyTerm::PrimitiveApplication(
                CheckedCorePrimitiveApplicationView {
                    primitive,
                    arguments: Vec::new(),
                },
            )),
            PrimitiveReductionMetadata::OpaqueType => {
                Err(CheckedCoreBodyViewError::UnsupportedPrimitiveName {
                    symbol: owner.clone(),
                    primitive: symbol,
                })
            }
        };
    }
    if &symbol == owner || is_same_recursive_group_reference(semantic, owner, &symbol) {
        let mut view = checked_recursive_call_view(semantic, selection, owner, symbol, level_args)?;
        view.checked_node_id = node_id;
        return Ok(CheckedCoreBodyTerm::RecursiveDeclarationCall(view));
    }
    if !selection.reachable_declarations.contains(&symbol) {
        if selection.external_symbols.contains(&symbol) {
            return checked_imported_declaration_call_view(
                semantic, selection, owner, symbol, level_args,
            )
            .map(CheckedCoreBodyTerm::ImportedDeclarationCall);
        }
        return Err(
            CheckedCoreBodyViewError::BodyReferenceOutsideSelectedClosure {
                owner: owner.clone(),
                referenced: symbol,
            },
        );
    }
    if !semantic.declarations.contains_key(&symbol) {
        return Err(CheckedCoreBodyViewError::BodyReferenceWithoutDeclaration {
            owner: owner.clone(),
            referenced: symbol,
        });
    }
    Ok(CheckedCoreBodyTerm::DirectDeclarationCall { symbol, level_args })
}

#[inline(never)]
fn decode_body_constructor_ref(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    node_id: Option<u32>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let symbol = decode_stable_symbol(cursor).map_err(|reason| malformed_body(owner, reason))?;
    let level_args = decode_levels(cursor).map_err(|reason| malformed_body(owner, reason))?;
    let mut constructor = checked_constructor_view(semantic, owner, &symbol, level_args)?;
    constructor.checked_node_id = node_id;
    Ok(CheckedCoreBodyTerm::ConstructorReference(constructor))
}

#[inline(never)]
fn decode_body_absurd(
    cursor: &mut CanonicalCursor<'_>,
    owner: &StableSymbol,
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    skip_term(cursor).map_err(|reason| malformed_body(owner, reason))?; // motive
    let erased_proof = plan.is_some_and(|ctx| {
        ctx.indices
            .get(&cursor.pos)
            .is_some_and(|id| ctx.plan.erased_subterms.contains(id))
    });
    if !erased_proof {
        return Err(CheckedCoreBodyViewError::UnjustifiedImpossibleBranch {
            symbol: owner.clone(),
        });
    }
    skip_term(cursor).map_err(|reason| malformed_body(owner, reason))?;
    Ok(CheckedCoreBodyTerm::Unreachable)
}

struct BodyLambdaHeader {
    parameter_type: Vec<u8>,
    body_expected: Option<Vec<u8>>,
    inner_context: Vec<Vec<u8>>,
}

fn extend_body_type_context(parameter_type: &[u8], type_context: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut inner_context = Vec::with_capacity(type_context.len() + 1);
    inner_context.push(parameter_type.to_vec());
    inner_context.extend_from_slice(type_context);
    inner_context
}

fn erased_binder(plan: Option<&ErasureDecodeContext<'_>>, node_id: Option<u32>) -> bool {
    node_id.is_some_and(|id| plan.is_some_and(|ctx| ctx.plan.erased_binders.contains(&id)))
}

#[inline(never)]
fn decode_body_lambda_header(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    expected_type: Option<&[u8]>,
) -> Result<BodyLambdaHeader, CheckedCoreBodyViewError> {
    let parameter_type = decode_body_canonical_term(cursor, owner)?;
    let body_expected = expected_type
        .map(|ty| function_answer_type(semantic, ty))
        .transpose()
        .map_err(|reason| malformed_body(owner, reason))?
        .flatten();
    let inner_context = extend_body_type_context(&parameter_type, type_context);
    Ok(BodyLambdaHeader {
        parameter_type,
        body_expected,
        inner_context,
    })
}

#[inline(never)]
fn finish_body_lambda(
    parameter_type: Vec<u8>,
    erased_parameter: bool,
    body: CheckedCoreBodyTerm,
) -> CheckedCoreBodyTerm {
    CheckedCoreBodyTerm::Lambda {
        parameter_type,
        erased_parameter,
        body: Box::new(body),
    }
}

enum BodyArgument {
    Value(CheckedCoreBodyTerm),
    Decode(Option<Vec<u8>>),
}

#[inline(never)]
fn prepare_body_argument(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    function_start: usize,
    function: &CheckedCoreBodyTerm,
) -> Result<BodyArgument, CheckedCoreBodyViewError> {
    if constructor_spine_needs_erased_family_argument(function) {
        return Ok(BodyArgument::Value(
            CheckedCoreBodyTerm::ErasedConstructorArgument {
                term: decode_body_canonical_term(cursor, owner)?,
            },
        ));
    }
    if let Some(term) = carried_type_argument(cursor, semantic, type_context)
        .map_err(|reason| malformed_body(owner, reason))?
    {
        return Ok(BodyArgument::Value(
            CheckedCoreBodyTerm::CarriedTypeArgument { term },
        ));
    }
    let function = &cursor.bytes[function_start..cursor.pos];
    let expected = match builds_a_pair(*cursor) {
        Ok(true) => pair_argument_expected_type(semantic, type_context, function),
        Ok(false) => Ok(None),
        Err(reason) => Err(reason),
    };
    expected
        .map(BodyArgument::Decode)
        .map_err(|reason| malformed_body(owner, reason))
}

/// `term` is the checked term of the argument.
#[inline(never)]
fn finish_body_application(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    function: CheckedCoreBodyTerm,
    argument: CheckedCoreBodyTerm,
    term: &[u8],
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let function = match function {
        CheckedCoreBodyTerm::PrimitiveApplication(mut view) => {
            view.arguments.push(argument);
            return Ok(CheckedCoreBodyTerm::PrimitiveApplication(view));
        }
        CheckedCoreBodyTerm::Match(view) if !view.arguments.is_empty() => {
            let family = view.family_symbol.clone();
            return given_arguments::give(semantic, view, &argument, term)
                .map_err(|reason| malformed_body(owner, reason))?
                .map(CheckedCoreBodyTerm::Match)
                .ok_or_else(|| CheckedCoreBodyViewError::UnsupportedDependentMotive {
                    symbol: owner.clone(),
                    family,
                });
        }
        function => function,
    };
    Ok(CheckedCoreBodyTerm::Application {
        function: Box::new(function),
        argument: Box::new(argument),
    })
}

#[inline(never)]
fn finish_body_let(
    value_type: Vec<u8>,
    erased_value: bool,
    value: CheckedCoreBodyTerm,
    body: CheckedCoreBodyTerm,
) -> CheckedCoreBodyTerm {
    CheckedCoreBodyTerm::Let {
        value_type,
        erased_value,
        value: Box::new(value),
        body: Box::new(body),
    }
}

#[inline(never)]
fn decode_body_cast_prefix(
    tag: String,
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
) -> Result<Vec<u8>, CheckedCoreBodyViewError> {
    // Nothing is done at run time, so the value must fit both types as it is stored.
    let source = decode_body_canonical_term(cursor, owner)?;
    let target = decode_body_canonical_term(cursor, owner)?;
    if !same_form::have_the_same_form(semantic, type_context, &source, &target)
        .map_err(|reason| malformed_body(owner, reason))?
    {
        return Err(CheckedCoreBodyViewError::UnsupportedTermShape {
            symbol: owner.clone(),
            tag,
        });
    }
    skip_term(cursor).map_err(|reason| malformed_body(owner, reason))?; // evidence
    Ok(source)
}

#[inline(never)]
fn decode_body_canonical_term(
    cursor: &mut CanonicalCursor<'_>,
    owner: &StableSymbol,
) -> Result<Vec<u8>, CheckedCoreBodyViewError> {
    capture_canonical_term(cursor).map_err(|reason| malformed_body(owner, reason))
}

fn constructor_spine_needs_erased_family_argument(term: &CheckedCoreBodyTerm) -> bool {
    let mut applied_args = 0usize;
    let mut current = term;
    while let CheckedCoreBodyTerm::Application { function, .. } = current {
        applied_args += 1;
        current = function;
    }
    let CheckedCoreBodyTerm::ConstructorReference(constructor) = current else {
        return false;
    };
    applied_args < constructor.family_parameter_count
}

fn is_same_recursive_group_reference(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    referenced: &StableSymbol,
) -> bool {
    semantic.recursion_metadata.values().any(|meta| {
        meta.group_members.iter().any(|member| member == owner)
            && meta.group_members.iter().any(|member| member == referenced)
    })
}

fn checked_recursive_call_view(
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    referenced: StableSymbol,
    level_args: Vec<CheckedCoreLevelView>,
) -> Result<CheckedCoreRecursiveCallView, CheckedCoreBodyViewError> {
    if !selection.reachable_declarations.contains(&referenced) {
        return Err(
            CheckedCoreBodyViewError::BodyReferenceOutsideSelectedClosure {
                owner: owner.clone(),
                referenced,
            },
        );
    }
    if !semantic.declarations.contains_key(&referenced) {
        return Err(CheckedCoreBodyViewError::BodyReferenceWithoutDeclaration {
            owner: owner.clone(),
            referenced,
        });
    }
    let (group_symbol, meta) = semantic
        .recursion_metadata
        .iter()
        .find(|(_, meta)| {
            meta.group_members.iter().any(|member| member == owner)
                && meta
                    .group_members
                    .iter()
                    .any(|member| member == &referenced)
        })
        .ok_or_else(|| CheckedCoreBodyViewError::UnsupportedRecursiveShape {
            symbol: owner.clone(),
            referenced: referenced.clone(),
            reason: "missing recursive-group metadata for declaration reference".to_string(),
        })?;
    match meta.admission {
        RecursionAdmission::AcceptedStructural | RecursionAdmission::AcceptedSizeChange => {}
        RecursionAdmission::NonRecursive | RecursionAdmission::Rejected => {
            return Err(CheckedCoreBodyViewError::UnsupportedRecursiveShape {
                symbol: owner.clone(),
                referenced,
                reason: format!("recursive-group admission is {:?}", meta.admission),
            });
        }
    }
    if meta.lowerability.blocks_lowering() {
        return Err(CheckedCoreBodyViewError::UnsupportedRecursiveShape {
            symbol: owner.clone(),
            referenced,
            reason: format!(
                "recursive-group lowerability blocks runtime use: {:?}",
                meta.lowerability
            ),
        });
    }
    Ok(CheckedCoreRecursiveCallView {
        checked_node_id: None,
        symbol: referenced,
        level_args,
        group_symbol: group_symbol.clone(),
        group_members: meta.group_members.clone(),
        admission: meta.admission.clone(),
        scc_index: meta.scc_index,
        lowerability: meta.lowerability.clone(),
    })
}

fn checked_imported_declaration_call_view(
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    referenced: StableSymbol,
    level_args: Vec<CheckedCoreLevelView>,
) -> Result<CheckedCoreImportedDeclarationCallView, CheckedCoreBodyViewError> {
    let dependency = semantic
        .dependency_declaration_refs
        .get(&referenced)
        .cloned()
        .ok_or_else(|| CheckedCoreBodyViewError::MissingDependencyIdentity {
            owner: owner.clone(),
            referenced: referenced.clone(),
        })?;
    let semantic_hash = semantic
        .dependency_semantic_hashes
        .get(&dependency)
        .ok_or_else(|| CheckedCoreBodyViewError::StaleDependencyIdentity {
            owner: owner.clone(),
            referenced: referenced.clone(),
            dependency: dependency.clone(),
            reason: "dependency declaration ref names a dependency without semantic hash"
                .to_string(),
        })?;
    let selection_hash = selection
        .dependency_semantic_hashes
        .get(&dependency)
        .ok_or_else(|| CheckedCoreBodyViewError::StaleDependencyIdentity {
            owner: owner.clone(),
            referenced: referenced.clone(),
            dependency: dependency.clone(),
            reason: "selected closure omits dependency semantic hash".to_string(),
        })?;
    if selection_hash != semantic_hash {
        return Err(CheckedCoreBodyViewError::StaleDependencyIdentity {
            owner: owner.clone(),
            referenced: referenced.clone(),
            dependency,
            reason: format!(
                "selected dependency hash {selection_hash:?} does not match package hash {semantic_hash:?}"
            ),
        });
    }
    Ok(CheckedCoreImportedDeclarationCallView {
        symbol: referenced,
        level_args,
        dependency,
        dependency_semantic_hash: semantic_hash.clone(),
    })
}

fn checked_primitive_view(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    symbol: &StableSymbol,
) -> Result<CheckedCorePrimitiveView, CheckedCoreBodyViewError> {
    let Some(meta) = semantic.primitive_metadata.get(symbol) else {
        return Err(CheckedCoreBodyViewError::UnsupportedPrimitiveName {
            symbol: owner.clone(),
            primitive: symbol.clone(),
        });
    };
    let registry_ref = semantic.primitive_refs.get(symbol).ok_or_else(|| {
        CheckedCoreBodyViewError::StalePrimitiveMetadata {
            symbol: owner.clone(),
            primitive: symbol.clone(),
            reason: "missing primitive_refs entry".to_string(),
        }
    })?;
    let expected_ref = format!("primitive-registry:{}", meta.registry_symbol);
    if registry_ref != &expected_ref {
        return Err(CheckedCoreBodyViewError::StalePrimitiveMetadata {
            symbol: owner.clone(),
            primitive: symbol.clone(),
            reason: format!(
                "primitive_refs entry {registry_ref:?} does not match {expected_ref:?}"
            ),
        });
    }
    if symbol.namespace != SymbolNamespace::Primitive
        || symbol.components.len() != 1
        || symbol.components[0] != meta.registry_symbol
    {
        return Err(CheckedCoreBodyViewError::StalePrimitiveMetadata {
            symbol: owner.clone(),
            primitive: symbol.clone(),
            reason: format!(
                "stable primitive identity must be prim:{}",
                meta.registry_symbol
            ),
        });
    }
    reject_unsupported_primitive_lowerability(owner, symbol, &meta.lowerability)?;
    justify_primitive_partiality(semantic, owner, symbol, &meta.partiality)?;

    Ok(CheckedCorePrimitiveView {
        symbol: symbol.clone(),
        registry_symbol: meta.registry_symbol.clone(),
        registry_ref: registry_ref.clone(),
        reduction: meta.reduction.clone(),
        partiality: meta.partiality.clone(),
        lowerability: meta.lowerability.clone(),
    })
}

fn reject_primitive_level_args(
    owner: &StableSymbol,
    primitive: &StableSymbol,
    level_args: &[CheckedCoreLevelView],
) -> Result<(), CheckedCoreBodyViewError> {
    if level_args.is_empty() {
        Ok(())
    } else {
        Err(CheckedCoreBodyViewError::StalePrimitiveMetadata {
            symbol: owner.clone(),
            primitive: primitive.clone(),
            reason: "primitive body-view terms do not support level arguments".to_string(),
        })
    }
}

fn reject_unsupported_primitive_lowerability(
    owner: &StableSymbol,
    primitive: &StableSymbol,
    lowerability: &LowerabilityStatus,
) -> Result<(), CheckedCoreBodyViewError> {
    match lowerability {
        LowerabilityStatus::Supported => Ok(()),
        LowerabilityStatus::RequiresFeature { feature, reason }
            if feature.contains("host") || reason.contains("host") =>
        {
            Err(CheckedCoreBodyViewError::HostDependentPrimitiveAttempt {
                symbol: owner.clone(),
                primitive: primitive.clone(),
                reason: reason.clone(),
            })
        }
        LowerabilityStatus::Unsupported { .. }
        | LowerabilityStatus::Deferred { .. }
        | LowerabilityStatus::RequiresFeature { .. }
        | LowerabilityStatus::Explicit { .. } => {
            Err(CheckedCoreBodyViewError::UnsupportedPrimitiveName {
                symbol: owner.clone(),
                primitive: primitive.clone(),
            })
        }
    }
}

fn justify_primitive_partiality(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    primitive: &StableSymbol,
    partiality: &PartialityMetadata,
) -> Result<(), CheckedCoreBodyViewError> {
    match partiality {
        PartialityMetadata::Total => Ok(()),
        PartialityMetadata::CheckedPartial { obligation } => {
            if semantic.obligations.contains_key(obligation)
                && semantic.obligation_metadata.contains_key(obligation)
            {
                Ok(())
            } else {
                Err(CheckedCoreBodyViewError::UnjustifiedPrimitivePartiality {
                    symbol: owner.clone(),
                    primitive: primitive.clone(),
                    reason: format!("missing checked-partial obligation {obligation}"),
                })
            }
        }
        PartialityMetadata::TrustedPartial { assumption } => {
            if semantic.assumptions.contains_key(assumption)
                && semantic.assumption_trust_metadata.contains_key(assumption)
            {
                Ok(())
            } else {
                Err(CheckedCoreBodyViewError::UnjustifiedPrimitivePartiality {
                    symbol: owner.clone(),
                    primitive: primitive.clone(),
                    reason: format!("missing trusted-partial assumption {assumption}"),
                })
            }
        }
    }
}

fn decode_supported_record_sigma_construction(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    expected_type: Option<&[u8]>,
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let Some(expected_type) = expected_type else {
        return Err(CheckedCoreBodyViewError::StaleFieldIdentityOrder {
            symbol: owner.clone(),
            record: owner.clone(),
            reason: "pair body has no package-owned expected record/Sigma type".to_string(),
        });
    };
    if type_has_dependent_sigma(expected_type).map_err(|reason| malformed_body(owner, reason))? {
        return Err(CheckedCoreBodyViewError::UnsupportedDependentFieldShape {
            symbol: owner.clone(),
            reason: "expected type contains a dependent Sigma field".to_string(),
        });
    }

    let record_symbol = record_head_symbol_from_type(expected_type)
        .map_err(|reason| malformed_body(owner, reason))?
        .ok_or_else(|| CheckedCoreBodyViewError::StaleFieldIdentityOrder {
            symbol: owner.clone(),
            record: owner.clone(),
            reason: "expected type has no stable record/Sigma metadata head".to_string(),
        })?;
    let record = checked_record_sigma_view(semantic, owner, &record_symbol)?;
    if record.fields.is_empty() {
        return Err(CheckedCoreBodyViewError::StaleFieldIdentityOrder {
            symbol: owner.clone(),
            record: record.symbol,
            reason: "pair body cannot construct a zero-field record/Sigma".to_string(),
        });
    }

    let mut fields = Vec::with_capacity(record.fields.len());
    for (index, field) in record.fields.iter().enumerate() {
        if index > 0 {
            let tag = cursor
                .read_tag()
                .map_err(|reason| malformed_body(owner, reason))?;
            if tag != "pair" {
                return Err(CheckedCoreBodyViewError::StaleFieldIdentityOrder {
                    symbol: owner.clone(),
                    record: record.symbol.clone(),
                    reason: format!("field {} expected nested pair, found {tag:?}", field.name),
                });
            }
        }

        match field.runtime {
            RuntimeFieldStatus::Runtime => {
                let value = Box::new(decode_supported_body_term(
                    cursor,
                    semantic,
                    selection,
                    owner,
                    type_context,
                    None,
                    plan,
                )?);
                fields.push(CheckedCoreRecordSigmaFieldValue::Runtime {
                    field: field.clone(),
                    value,
                });
            }
            RuntimeFieldStatus::ErasedLaw | RuntimeFieldStatus::ErasedProof => {
                let term = capture_canonical_term(cursor)
                    .map_err(|reason| malformed_body(owner, reason))?;
                fields.push(CheckedCoreRecordSigmaFieldValue::Erased {
                    field: field.clone(),
                    term,
                });
            }
        }
    }

    let terminator_start = cursor.pos;
    let terminator_tag = cursor
        .read_tag()
        .map_err(|reason| malformed_body(owner, reason))?;
    cursor.pos = terminator_start;
    if terminator_tag == "pair" {
        return Err(CheckedCoreBodyViewError::StaleFieldIdentityOrder {
            symbol: owner.clone(),
            record: record.symbol.clone(),
            reason: "pair body carries more fields than package metadata".to_string(),
        });
    }
    let terminator =
        capture_canonical_term(cursor).map_err(|reason| malformed_body(owner, reason))?;

    Ok(CheckedCoreBodyTerm::RecordSigmaConstruction(
        CheckedCoreRecordSigmaConstructionView {
            record,
            fields,
            terminator,
        },
    ))
}

fn decode_supported_record_sigma_projection(
    first_tag: String,
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    if let Some(projection) = decode_structural_sigma_projection(
        &first_tag,
        cursor,
        semantic,
        selection,
        owner,
        type_context,
        plan,
    )? {
        return Ok(projection);
    }
    if first_tag == "proj2" {
        return Err(CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
            symbol: owner.clone(),
            reason: "bare proj2 exposes a record/Sigma tail, not an executable field".to_string(),
        });
    }

    let mut skipped_count = 0usize;
    let mut base_start = cursor.pos;
    let mut base_tag = cursor
        .read_tag()
        .map_err(|reason| malformed_body(owner, reason))?;
    while base_tag == "proj2" {
        skipped_count += 1;
        base_start = cursor.pos;
        base_tag = cursor
            .read_tag()
            .map_err(|reason| malformed_body(owner, reason))?;
    }

    let base = decode_supported_body_term_after_tag(
        base_tag,
        cursor,
        semantic,
        selection,
        owner,
        type_context,
        None,
        plan,
        base_start,
    )?;
    let record_symbol = record_symbol_for_projection_base(semantic, owner, &base, type_context)?;
    let record = checked_record_sigma_view(semantic, owner, &record_symbol)?;
    let field = record.fields.get(skipped_count).cloned().ok_or_else(|| {
        CheckedCoreBodyViewError::StaleFieldIdentityOrder {
            symbol: owner.clone(),
            record: record.symbol.clone(),
            reason: format!(
                "projection skipped {skipped_count} fields but metadata has {}",
                record.fields.len()
            ),
        }
    })?;
    if field.runtime != RuntimeFieldStatus::Runtime {
        return Err(
            CheckedCoreBodyViewError::NonExecutableErasedFieldProjection {
                symbol: owner.clone(),
                record: record.symbol,
                field: field.name,
            },
        );
    }
    let skipped_fields = record.fields[..skipped_count].to_vec();

    Ok(CheckedCoreBodyTerm::RecordSigmaProjection(
        CheckedCoreRecordSigmaProjectionView {
            record,
            field,
            base: Box::new(base),
            skipped_fields,
        },
    ))
}

/// Only a variable, a checked direct declaration, a call of one, a match with one answer
/// type or a projection of these can supply the exact Sigma head for structural projection. Other bases retain the record decoder's
/// existing refusal rather than guessing a type from their runtime shape.
fn decode_structural_sigma_projection(
    tag: &str,
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<Option<CheckedCoreBodyTerm>, CheckedCoreBodyViewError> {
    let start = cursor.pos;
    let mut probe = *cursor;
    let base_tag = probe
        .read_tag()
        .map_err(|reason| malformed_body(owner, reason))?;
    let mut end = *cursor;
    skip_term(&mut end).map_err(|reason| malformed_body(owner, reason))?;
    // The type comes first: a base that has none is not decoded here as well as by the
    // ordinary route, which would double the work of each projection around it.
    if checked_type(semantic, type_context, &cursor.bytes[start..end.pos])
        .and_then(|ty| ty.map_or(Ok(None), |ty| structural_sigma_type(semantic, &ty)))
        .map_err(|reason| malformed_body(owner, reason))?
        .is_none()
    {
        return Ok(None);
    }
    let Ok(base) = decode_supported_body_term_after_tag(
        base_tag,
        &mut probe,
        semantic,
        selection,
        owner,
        type_context,
        None,
        plan,
        start,
    ) else {
        // The ordinary record route still owns its diagnostic for this base.
        return Ok(None);
    };
    cursor.pos = probe.pos;
    Ok(Some(match tag {
        "proj1" => CheckedCoreBodyTerm::StructuralFirstProjection(Box::new(base)),
        "proj2" => CheckedCoreBodyTerm::StructuralSecondProjection(Box::new(base)),
        _ => unreachable!("only Sigma projections use this decoder"),
    }))
}

/// The checked type of a term as far as its head goes: a variable, a constant, a
/// constructor, a match with one answer type or a projection, each with its arguments.
fn checked_type(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    term: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let mut cursor = CanonicalCursor::new(term);
    let tag = cursor.read_tag_ref()?;
    match tag {
        "app" => {
            let mut arity = 1;
            let mut head = cursor.pos;
            while cursor.read_tag_ref()? == "app" {
                arity += 1;
                head = cursor.pos;
            }
            cursor.pos = head;
            skip_term(&mut cursor)?;
            let Some(ty) = checked_type(semantic, type_context, &term[head..cursor.pos])? else {
                return Ok(None);
            };
            let mut arguments = Vec::with_capacity(arity);
            for _ in 0..arity {
                let start = cursor.pos;
                skip_term(&mut cursor)?;
                arguments.push(&term[start..cursor.pos]);
            }
            canonical_applied_type(semantic, &ty, &BTreeMap::new(), &arguments)
        }
        "var" => {
            let index = cursor.read_u64()?;
            let ty = usize::try_from(index)
                .ok()
                .and_then(|index| type_context.get(index));
            // A binder's type names the binders outside of it.
            ty.map(|ty| rewrite_canonical_term(ty, CanonicalTypeEdit::Lift(index + 1)))
                .transpose()
        }
        "const" | "constructor_ref" => applied_type(semantic, term),
        "elim" => {
            let family = decode_stable_symbol(&mut cursor)?;
            let Some(data) = semantic.data_metadata.get(&family) else {
                return Ok(None);
            };
            skip_levels(&mut cursor)?;
            skip_terms(&mut cursor)?; // parameters
            let motive = capture_canonical_term(&mut cursor)?;
            constant_motive_answer(&motive, data.index_count + 1)
        }
        "proj1" | "proj2" => {
            let ty = checked_type(semantic, type_context, &term[cursor.pos..])?;
            let sigma = ty.map_or(Ok(None), |ty| structural_sigma_type(semantic, &ty))?;
            let Some(sigma) = sigma else {
                return Ok(None);
            };
            let mut parts = CanonicalCursor::new(&sigma);
            parts.expect_tag("sigma")?;
            let first = capture_canonical_term(&mut parts)?;
            if tag == "proj1" {
                return Ok(Some(first));
            }
            // The value of the first part cannot change the head of a pair's type.
            let any = canonical_smallest_type();
            let second = &sigma[parts.pos..];
            rewrite_canonical_term(second, CanonicalTypeEdit::Substitute(&any)).map(Some)
        }
        _ => Ok(None),
    }
}

/// The Sigma that a checked type is, or that a name stands for, bare or with arguments:
/// a `def`, a record or a class. Its parts are known by their places. A name with
/// metadata of its own is not taken for a pair.
fn structural_sigma_type(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let mut current = ty.to_vec();
    let mut unfolded = BTreeSet::new();
    loop {
        if CanonicalCursor::new(&current).read_tag_ref()? == "sigma" {
            return Ok(Some(current));
        }
        let Some(spine) = checked_head_spine(&current)? else {
            return Ok(None);
        };
        if spine.head != "const"
            || semantic.class_instance_metadata.contains_key(&spine.symbol)
            || semantic.record_sigma_metadata.contains_key(&spine.symbol)
        {
            return Ok(None);
        }
        let Some((level_params, body)) = delivered_definition(semantic, &spine.symbol)? else {
            return Ok(None);
        };
        let levels = spine.level_arguments(level_params)?;
        let Some(next) = applied_body(&body, &levels, &spine.arguments)? else {
            return Ok(None);
        };
        // No declaration of a checked package reaches itself with the same arguments.
        if !unfolded.insert(current) {
            return Ok(None);
        }
        current = next;
    }
}

/// The body of a declaration with its arguments in the place of its binders.
fn applied_body(
    body: &[u8],
    levels: &BTreeMap<u64, &[u8]>,
    arguments: &[&[u8]],
) -> Result<Option<Vec<u8>>, String> {
    let mut body = rewrite_canonical_term(body, CanonicalTypeEdit::Levels(levels))?;
    for argument in arguments {
        let mut cursor = CanonicalCursor::new(&body);
        if cursor.read_tag_ref()? != "lam" {
            return Ok(None);
        }
        skip_term(&mut cursor)?; // domain
        body =
            rewrite_canonical_term(&body[cursor.pos..], CanonicalTypeEdit::Substitute(argument))?;
    }
    Ok(Some(body))
}

fn checked_record_sigma_view(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    symbol: &StableSymbol,
) -> Result<CheckedCoreRecordSigmaView, CheckedCoreBodyViewError> {
    let meta = semantic.record_sigma_metadata.get(symbol).ok_or_else(|| {
        CheckedCoreBodyViewError::StaleFieldIdentityOrder {
            symbol: owner.clone(),
            record: symbol.clone(),
            reason: "missing package record/Sigma metadata".to_string(),
        }
    })?;
    if meta.lowerability.blocks_lowering() {
        return Err(CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
            symbol: owner.clone(),
            reason: format!("record/Sigma {symbol} lowerability blocks runtime use"),
        });
    }

    Ok(CheckedCoreRecordSigmaView {
        symbol: symbol.clone(),
        kind: meta.kind.clone(),
        fields: meta
            .fields
            .iter()
            .enumerate()
            .map(|(position, field)| CheckedCoreRecordSigmaFieldView {
                position,
                name: field.name.clone(),
                ty: field.ty.clone(),
                runtime: field.runtime.clone(),
            })
            .collect(),
        lowerability: meta.lowerability.clone(),
    })
}

fn checked_dictionary_view(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    symbol: &StableSymbol,
) -> Result<CheckedCoreDictionaryView, CheckedCoreBodyViewError> {
    let meta = semantic
        .class_instance_metadata
        .get(symbol)
        .ok_or_else(|| CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
            symbol: owner.clone(),
            dictionary: symbol.clone(),
            reason: "missing package dictionary metadata".to_string(),
        })?;
    if meta.kind != ClassInstanceKind::Dictionary {
        return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
            symbol: owner.clone(),
            dictionary: symbol.clone(),
            reason: "class/instance metadata entry is not a dictionary".to_string(),
        });
    }
    if meta.lowerability.blocks_lowering() {
        return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
            symbol: owner.clone(),
            dictionary: symbol.clone(),
            reason: format!(
                "dictionary lowerability blocks runtime use: {:?}",
                meta.lowerability
            ),
        });
    }

    let mut fields = Vec::with_capacity(meta.field_order.len());
    for (position, name) in meta.field_order.iter().enumerate() {
        if meta.runtime_fields.contains(name) && meta.law_fields.contains(name) {
            return Err(CheckedCoreBodyViewError::NonExecutableDictionaryFieldUse {
                symbol: owner.clone(),
                dictionary: symbol.clone(),
                field: name.clone(),
            });
        }
        let runtime = if meta.runtime_fields.contains(name) {
            DictionaryFieldRuntimeStatus::Runtime
        } else {
            DictionaryFieldRuntimeStatus::ErasedLawProof
        };
        fields.push(CheckedCoreDictionaryFieldView {
            position,
            name: name.clone(),
            runtime,
        });
    }

    for field in meta.runtime_fields.union(&meta.law_fields) {
        if !meta.field_order.iter().any(|candidate| candidate == field) {
            return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
                symbol: owner.clone(),
                dictionary: symbol.clone(),
                reason: format!("field classification {field:?} is absent from field_order"),
            });
        }
    }

    Ok(CheckedCoreDictionaryView {
        symbol: symbol.clone(),
        class_symbol: meta.class_symbol.clone(),
        dictionary_symbol: meta.dictionary_symbol.clone(),
        head_symbol: meta.head_symbol.clone(),
        fields,
        lowerability: meta.lowerability.clone(),
    })
}

fn record_symbol_for_projection_base(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    base: &CheckedCoreBodyTerm,
    type_context: &[Vec<u8>],
) -> Result<StableSymbol, CheckedCoreBodyViewError> {
    match base {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } => {
            let ty = type_context.get(*de_bruijn_index).ok_or_else(|| {
                CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
                    symbol: owner.clone(),
                    reason: format!(
                        "projection base variable {de_bruijn_index} has no checked type context"
                    ),
                }
            })?;
            record_head_symbol_from_type(ty)
                .map_err(|reason| malformed_body(owner, reason))?
                .ok_or_else(
                    || CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
                        symbol: owner.clone(),
                        reason: "projection base variable is not record/Sigma typed".to_string(),
                    },
                )
        }
        CheckedCoreBodyTerm::DirectDeclarationCall { symbol, .. } => {
            let ty = declaration_checked_type_bytes(semantic, symbol).map_err(|reason| {
                CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
                    symbol: owner.clone(),
                    reason,
                }
            })?;
            record_head_symbol_from_type(&ty)
                .map_err(|reason| malformed_body(owner, reason))?
                .ok_or_else(
                    || CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
                        symbol: owner.clone(),
                        reason: format!("direct call {symbol} is not record/Sigma typed"),
                    },
                )
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => Ok(view.record.symbol.clone()),
        _ => Err(CheckedCoreBodyViewError::UnsupportedRecordProjectionShape {
            symbol: owner.clone(),
            reason: "projection base shape has no package-owned record/Sigma type".to_string(),
        }),
    }
}

fn declaration_checked_type_bytes(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Vec<u8>, String> {
    let bytes = semantic
        .declarations
        .get(symbol)
        .ok_or_else(|| format!("projection base {symbol} has no checked declaration bytes"))?;
    let mut cursor = CanonicalCursor::new(bytes);
    let kind = cursor.read_tag()?;
    if kind != "transparent" {
        return Err(format!(
            "projection base {symbol} has unsupported declaration kind {kind}"
        ));
    }
    let encoded_symbol = decode_stable_symbol(&mut cursor)?;
    if &encoded_symbol != symbol {
        return Err(format!(
            "projection base declaration bytes identify {encoded_symbol}, expected {symbol}"
        ));
    }
    decode_level_params(&mut cursor)?;
    capture_canonical_term(&mut cursor)
}

fn decode_supported_pair_construction(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    expected_type: Option<&[u8]>,
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    if let Some(expected_type) = expected_type {
        let sigma = match plan {
            Some(_) => structural_sigma_type(semantic, expected_type)
                .map_err(|reason| malformed_body(owner, reason))?,
            None => None,
        };
        if let Some(sigma) = sigma {
            let mut expected = CanonicalCursor::new(&sigma);
            expected
                .expect_tag("sigma")
                .map_err(|reason| malformed_body(owner, reason))?;
            let first_expected = capture_canonical_term(&mut expected)
                .map_err(|reason| malformed_body(owner, reason))?;
            let first_start = cursor.pos;
            let first = decode_supported_body_term(
                cursor,
                semantic,
                selection,
                owner,
                type_context,
                Some(&first_expected),
                plan,
            )?;
            // The second part may be a pair too, as in a record of three fields.
            let second_expected = rewrite_canonical_term(
                &sigma[expected.pos..],
                CanonicalTypeEdit::Substitute(&cursor.bytes[first_start..cursor.pos]),
            )
            .map_err(|reason| malformed_body(owner, reason))?;
            let second = decode_supported_body_term(
                cursor,
                semantic,
                selection,
                owner,
                type_context,
                Some(&second_expected),
                plan,
            )?;
            return Ok(CheckedCoreBodyTerm::StructuralPair {
                first: Box::new(first),
                second: Box::new(second),
            });
        }
        if let Some(symbol) = record_head_symbol_from_type(expected_type)
            .map_err(|reason| malformed_body(owner, reason))?
        {
            if semantic.class_instance_metadata.contains_key(&symbol) {
                return decode_supported_dictionary_construction(
                    cursor,
                    semantic,
                    selection,
                    owner,
                    type_context,
                    expected_type,
                    symbol,
                    plan,
                );
            }
        }
    }
    decode_supported_record_sigma_construction(
        cursor,
        semantic,
        selection,
        owner,
        type_context,
        expected_type,
        plan,
    )
}

fn decode_supported_dictionary_construction(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    expected_type: &[u8],
    dictionary_symbol: StableSymbol,
    plan: Option<&ErasureDecodeContext<'_>>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    if type_has_dependent_sigma(expected_type).map_err(|reason| malformed_body(owner, reason))? {
        return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
            symbol: owner.clone(),
            dictionary: dictionary_symbol,
            reason: "dictionary expected type contains a dependent Sigma field".to_string(),
        });
    }
    let dictionary = checked_dictionary_view(semantic, owner, &dictionary_symbol)?;
    if dictionary.fields.is_empty() {
        return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
            symbol: owner.clone(),
            dictionary: dictionary.symbol,
            reason: "dictionary body cannot construct a zero-field dictionary".to_string(),
        });
    }

    let mut fields = Vec::with_capacity(dictionary.fields.len());
    for (index, field) in dictionary.fields.iter().enumerate() {
        if index > 0 {
            let tag = cursor
                .read_tag()
                .map_err(|reason| malformed_body(owner, reason))?;
            if tag != "pair" {
                return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
                    symbol: owner.clone(),
                    dictionary: dictionary.symbol.clone(),
                    reason: format!("field {} expected nested pair, found {tag:?}", field.name),
                });
            }
        }

        match field.runtime {
            DictionaryFieldRuntimeStatus::Runtime => {
                let value = Box::new(decode_supported_body_term(
                    cursor,
                    semantic,
                    selection,
                    owner,
                    type_context,
                    None,
                    plan,
                )?);
                fields.push(CheckedCoreDictionaryFieldValue::Runtime {
                    field: field.clone(),
                    value,
                });
            }
            DictionaryFieldRuntimeStatus::ErasedLawProof => {
                let term = capture_canonical_term(cursor)
                    .map_err(|reason| malformed_body(owner, reason))?;
                fields.push(CheckedCoreDictionaryFieldValue::Erased {
                    field: field.clone(),
                    term,
                });
            }
        }
    }

    let terminator_start = cursor.pos;
    let terminator_tag = cursor
        .read_tag()
        .map_err(|reason| malformed_body(owner, reason))?;
    cursor.pos = terminator_start;
    if terminator_tag == "pair" {
        return Err(CheckedCoreBodyViewError::StaleDictionaryFieldSelection {
            symbol: owner.clone(),
            dictionary: dictionary.symbol.clone(),
            reason: "dictionary body carries more fields than package metadata".to_string(),
        });
    }
    let terminator =
        capture_canonical_term(cursor).map_err(|reason| malformed_body(owner, reason))?;

    Ok(CheckedCoreBodyTerm::DictionaryConstruction(
        CheckedCoreDictionaryConstructionView {
            dictionary,
            fields,
            terminator,
        },
    ))
}

/// The function type that `ty` is, or that a name with its arguments stands for, as in
/// `def Handler = Int → Hidden`. `None` if `ty` needs another step than putting in such a
/// name.
fn function_type<'a>(
    semantic: &CheckedCoreSemanticInputs,
    ty: &'a [u8],
) -> Result<Option<std::borrow::Cow<'a, [u8]>>, String> {
    // No checked type has a cycle of names; a limit ends one all the same.
    const NAMES: usize = 1 << 10;
    let mut current = std::borrow::Cow::Borrowed(ty);
    for _ in 0..NAMES {
        if CanonicalCursor::new(&current).read_tag_ref()? == "pi" {
            return Ok(Some(current));
        }
        let Some(unfolded) = unfold_type_name(semantic, &current)? else {
            return Ok(None);
        };
        current = std::borrow::Cow::Owned(unfolded);
    }
    Ok(None)
}

/// The type of the parameter of a [`function_type`].
fn function_parameter_type(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let function = function_type(semantic, ty)?;
    function.map_or(Ok(None), |function| canonical_pi_domain(&function))
}

/// The type of the answer of a [`function_type`].
fn function_answer_type(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let function = function_type(semantic, ty)?;
    function.map_or(Ok(None), |function| canonical_pi_codomain(&function))
}

/// A transparent constant at the head of a type, unfolded once, with its arguments
/// put in. An argument that its body does not bind stays applied to it.
fn unfold_type_name(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let Some(spine) = checked_head_spine(ty)? else {
        return Ok(None);
    };
    if spine.head != "const" {
        return Ok(None);
    }
    let Some((level_params, _)) = delivered_declaration_signature(semantic, &spine.symbol)? else {
        return Ok(None);
    };
    let Some(body) = delivered_transparent_body(semantic, &spine.symbol)? else {
        return Ok(None);
    };
    let levels = spine.level_arguments(level_params)?;
    let mut body = rewrite_canonical_term(&body, CanonicalTypeEdit::Levels(&levels))?;
    for argument in &spine.arguments {
        let mut cursor = CanonicalCursor::new(&body);
        body = if cursor.read_tag_ref()? == "lam" {
            skip_term(&mut cursor)?; // domain
            rewrite_canonical_term(&body[cursor.pos..], CanonicalTypeEdit::Substitute(argument))?
        } else {
            let mut applied = CanonicalSink::new();
            applied.str("app");
            applied.bytes.extend_from_slice(&body);
            applied.bytes.extend_from_slice(argument);
            applied.bytes
        };
    }
    Ok(Some(body))
}

fn canonical_pi_codomain(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let mut cursor = CanonicalCursor::new(bytes);
    if cursor.read_tag()?.as_str() != "pi" {
        return Ok(None);
    }
    skip_term(&mut cursor)?;
    let codomain = capture_canonical_term(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(format!(
            "function type bytes have {} trailing bytes",
            cursor.remaining()
        ));
    }
    Ok(Some(codomain))
}

fn record_head_symbol_from_type(bytes: &[u8]) -> Result<Option<StableSymbol>, String> {
    Ok(head_and_arity(&mut CanonicalCursor::new(bytes))?.map(|(symbol, _)| symbol))
}

/// The declaration or the family at the head of a type, with the number of its arguments.
/// Another head is not read further: the cursor then stands inside it.
fn head_and_arity(
    cursor: &mut CanonicalCursor<'_>,
) -> Result<Option<(StableSymbol, usize)>, String> {
    let mut arity = 0;
    let symbol = loop {
        match cursor.read_tag_ref()? {
            "app" => arity += 1,
            "const" | "ind_former" => break decode_stable_symbol(cursor)?,
            _ => return Ok(None),
        }
    };
    skip_levels(cursor)?;
    for _ in 0..arity {
        skip_term(cursor)?;
    }
    Ok(Some((symbol, arity)))
}

fn type_has_dependent_sigma(bytes: &[u8]) -> Result<bool, String> {
    let mut cursor = CanonicalCursor::new(bytes);
    let found = term_has_dependent_sigma(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(format!(
            "type bytes have {} trailing bytes",
            cursor.remaining()
        ));
    }
    Ok(found)
}

fn term_has_dependent_sigma(cursor: &mut CanonicalCursor<'_>) -> Result<bool, String> {
    match cursor.read_tag()?.as_str() {
        "sigma" => {
            if term_has_dependent_sigma(cursor)? {
                return Ok(true);
            }
            let codomain_start = cursor.pos;
            if term_contains_free_var(cursor, 0)? {
                return Ok(true);
            }
            let codomain = &cursor.bytes[codomain_start..cursor.pos];
            canonical_term_contains_free_var(codomain, 0)
        }
        "pi" | "lam" => {
            let left = term_has_dependent_sigma(cursor)?;
            let right = term_has_dependent_sigma(cursor)?;
            Ok(left || right)
        }
        "app" | "pair" | "ascript" | "absurd" => {
            let left = term_has_dependent_sigma(cursor)?;
            let right = term_has_dependent_sigma(cursor)?;
            Ok(left || right)
        }
        "quot" => {
            let carrier = term_has_dependent_sigma(cursor)?;
            let relation = term_has_dependent_sigma(cursor)?;
            let equivalence = term_has_dependent_sigma(cursor)?;
            Ok(carrier || relation || equivalence)
        }
        "proj1" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => {
            term_has_dependent_sigma(cursor)
        }
        "let" | "eq" | "j" => {
            let a = term_has_dependent_sigma(cursor)?;
            let b = term_has_dependent_sigma(cursor)?;
            let c = term_has_dependent_sigma(cursor)?;
            Ok(a || b || c)
        }
        "cast" | "quot_elim" => {
            let a = term_has_dependent_sigma(cursor)?;
            let b = term_has_dependent_sigma(cursor)?;
            let c = term_has_dependent_sigma(cursor)?;
            let d = term_has_dependent_sigma(cursor)?;
            Ok(a || b || c || d)
        }
        "type" | "omega" => {
            skip_level(cursor)?;
            Ok(false)
        }
        "var" => {
            cursor.read_u64()?;
            Ok(false)
        }
        "int_lit" => {
            let len = cursor.read_len()?;
            cursor.read_exact(len)?;
            Ok(false)
        }
        "const" | "ind_former" | "constructor_ref" => {
            decode_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            Ok(false)
        }
        "elim" => {
            decode_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            if terms_have_dependent_sigma(cursor)? {
                return Ok(true);
            }
            if term_has_dependent_sigma(cursor)? {
                return Ok(true);
            }
            if terms_have_dependent_sigma(cursor)? {
                return Ok(true);
            }
            if terms_have_dependent_sigma(cursor)? {
                return Ok(true);
            }
            term_has_dependent_sigma(cursor)
        }
        other => Err(format!("unsupported term tag {other:?}")),
    }
}

fn terms_have_dependent_sigma(cursor: &mut CanonicalCursor<'_>) -> Result<bool, String> {
    let len = cursor.read_len()?;
    for _ in 0..len {
        if term_has_dependent_sigma(cursor)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn decode_supported_match_view(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
    plan: Option<&ErasureDecodeContext<'_>>,
    node_id: Option<u32>,
) -> Result<CheckedCoreBodyTerm, CheckedCoreBodyViewError> {
    let mut header = decode_match_header(cursor, semantic, owner, type_context)?;
    let answer = match_pair_answer(semantic, &header)
        .map_err(|reason| malformed_body(owner, reason))?;
    let mut branches = Vec::with_capacity(header.method_count);
    for ctor in &header.data.constructors {
        let constructor = decode_match_constructor(&header, ctor, owner)?;
        let method_type = answer
            .as_deref()
            .map(|answer| match_method_type(&constructor, answer))
            .transpose()
            .map_err(|reason| malformed_body(owner, reason))?;
        let method = decode_supported_body_term(
            cursor,
            semantic,
            selection,
            owner,
            type_context,
            method_type.as_deref(),
            plan,
        )?;
        branches.push(CheckedCoreMatchBranchView {
            constructor,
            method,
        });
    }
    if header.convoy_erased_proof_binder && !branches.iter().all(takes_a_proof_itself) {
        header.convoy_erased_proof_binder = false;
        // In the body as it is written nothing is asked of the arguments of a match.
        if cursor.body_match_arguments == BodyMatchArguments::InTheArms {
            header.arguments = arguments_of_a_proof_form(semantic, type_context, &header)
                .map_err(|reason| malformed_body(owner, reason))?
                .ok_or_else(|| CheckedCoreBodyViewError::UnsupportedDependentMotive {
                    symbol: owner.clone(),
                    family: header.family_symbol.clone(),
                })?;
        }
    }
    let indices = decode_match_indices(cursor, owner, &header)?;
    let scrutinee =
        decode_supported_body_term(cursor, semantic, selection, owner, type_context, None, plan)?;
    let view = finish_match_view(header, indices, scrutinee, branches, node_id);
    if !given_arguments::can_be_given(&view) {
        return Err(CheckedCoreBodyViewError::UnsupportedDependentMotive {
            symbol: owner.clone(),
            family: view.family_symbol,
        });
    }
    Ok(CheckedCoreBodyTerm::Match(view))
}

struct MatchDecodeHeader<'a> {
    family_symbol: StableSymbol,
    data: &'a DataMetadata,
    level_args: Vec<CheckedCoreLevelView>,
    parameters: Vec<Vec<u8>>,
    motive: Vec<u8>,
    computational_recursive_hypotheses: bool,
    convoy_erased_proof_binder: bool,
    arguments: Vec<MatchArgument>,
    method_count: usize,
}

#[inline(never)]
fn decode_match_header<'a>(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &'a CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    type_context: &[Vec<u8>],
) -> Result<MatchDecodeHeader<'a>, CheckedCoreBodyViewError> {
    let family_symbol =
        decode_stable_symbol(cursor).map_err(|reason| malformed_body(owner, reason))?;
    let data = semantic.data_metadata.get(&family_symbol).ok_or_else(|| {
        CheckedCoreBodyViewError::UnsupportedEliminatorShape {
            symbol: owner.clone(),
            family: family_symbol.clone(),
            reason: "missing package data metadata".to_string(),
        }
    })?;
    if data.eliminator.blocks_lowering() {
        return Err(CheckedCoreBodyViewError::UnsupportedEliminatorShape {
            symbol: owner.clone(),
            family: family_symbol,
            reason: "eliminator lowerability blocks runtime use".to_string(),
        });
    }

    let level_args = decode_levels(cursor).map_err(|reason| malformed_body(owner, reason))?;
    let parameters =
        capture_canonical_terms(cursor).map_err(|reason| malformed_body(owner, reason))?;
    if parameters.len() != data.parameter_count {
        return Err(CheckedCoreBodyViewError::UnsupportedEliminatorShape {
            symbol: owner.clone(),
            family: family_symbol,
            reason: format!(
                "expected {} family parameters, got {}",
                data.parameter_count,
                parameters.len()
            ),
        });
    }

    let motive = capture_canonical_term(cursor).map_err(|reason| malformed_body(owner, reason))?;
    let shape = inspect_non_dependent_motive(semantic, type_context, &motive, data.index_count + 1)
        .map_err(|reason| malformed_body(owner, reason))?;
    let computational_recursive_hypotheses =
        validate_supported_match_motive(semantic, owner, &family_symbol, shape)?;
    let convoy_erased_proof_binder = matches!(
        shape,
        Some(MotiveShape::Convoyed | MotiveShape::IndexConvoyed)
    );
    let arguments = if shape == Some(MotiveShape::OneForm)
        && cursor.body_match_arguments == BodyMatchArguments::InTheArms
    {
        given_arguments::of_motive(semantic, type_context, &motive, data.index_count + 1)
            .map_err(|reason| malformed_body(owner, reason))?
            .ok_or_else(|| CheckedCoreBodyViewError::UnsupportedDependentMotive {
                symbol: owner.clone(),
                family: family_symbol.clone(),
            })?
    } else {
        Vec::new()
    };

    let method_count = cursor
        .read_len()
        .map_err(|reason| malformed_body(owner, reason))?;
    if method_count != data.constructors.len() {
        return Err(CheckedCoreBodyViewError::MissingMatchBranchData {
            symbol: owner.clone(),
            family: family_symbol,
            expected: data.constructors.len(),
            found: method_count,
        });
    }
    Ok(MatchDecodeHeader {
        family_symbol,
        data,
        level_args,
        parameters,
        motive,
        computational_recursive_hypotheses,
        convoy_erased_proof_binder,
        arguments,
        method_count,
    })
}

#[inline(never)]
/// The answer of a match, if it is a pair: an arm that builds the pair cannot say what
/// it is of.
#[inline(never)]
fn match_pair_answer(
    semantic: &CheckedCoreSemanticInputs,
    header: &MatchDecodeHeader<'_>,
) -> Result<Option<Vec<u8>>, String> {
    let Some(answer) = constant_motive_answer(&header.motive, header.data.index_count + 1)? else {
        return Ok(None);
    };
    let is_pair = structural_sigma_type(semantic, &answer)?.is_some();
    Ok(is_pair.then_some(answer))
}

/// The answer that a motive gives for every scrutinee, outside of the motive's binders.
fn constant_motive_answer(motive: &[u8], binders: usize) -> Result<Option<Vec<u8>>, String> {
    let mut cursor = CanonicalCursor::new(motive);
    let mut peek = cursor;
    if peek.read_tag_ref()? == "ascript" {
        cursor = peek; // a normalized motive has none
    }
    for _ in 0..binders {
        if cursor.read_tag_ref()? != "lam" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
    }
    let mut answer = capture_canonical_term(&mut cursor)?;
    if mentions_motive_binder(&answer, binders)? {
        return Ok(None);
    }
    // No binder occurs, so what is put in its place does not matter.
    let any = canonical_smallest_type();
    for _ in 0..binders {
        answer = rewrite_canonical_term(&answer, CanonicalTypeEdit::Substitute(&any))?;
    }
    Ok(Some(answer))
}

/// A function type with the binders of an arm of `constructor` before `answer`. Only the
/// answer is read from it, not the types of the binders.
#[inline(never)]
fn match_method_type(
    constructor: &CheckedCoreConstructorView,
    answer: &[u8],
) -> Result<Vec<u8>, String> {
    let binders = constructor.argument_count + constructor.ih_binder_count();
    let mut ty = CanonicalSink::new();
    for _ in 0..binders {
        ty.tag("pi");
        ty.raw(&canonical_smallest_type());
    }
    ty.raw(&rewrite_canonical_term(answer, CanonicalTypeEdit::Lift(binders as u64))?);
    Ok(ty.finish())
}

fn canonical_smallest_type() -> Vec<u8> {
    let mut out = CanonicalSink::new();
    out.tag("type");
    encode_level(&Level::zero(), &mut out);
    out.finish()
}

fn decode_match_constructor(
    header: &MatchDecodeHeader<'_>,
    ctor: &ConstructorMetadata,
    owner: &StableSymbol,
) -> Result<CheckedCoreConstructorView, CheckedCoreBodyViewError> {
    checked_constructor_view_from_metadata(
        &header.family_symbol,
        header.data,
        ctor,
        header.level_args.clone(),
    )
    .map_err(
        |constructor| CheckedCoreBodyViewError::StaleConstructorIdentity {
            owner: owner.clone(),
            constructor,
        },
    )
}

/// Whether the arm is a function of the fields of its constructor and then of a proof. An
/// arm that answers such a function through a match or a `let` of its own is not. Nor is one
/// that no run reaches. Whether it is does not change when an argument goes into the arm.
fn takes_a_proof_itself(branch: &CheckedCoreMatchBranchView) -> bool {
    let mut rest = &branch.method;
    for _ in 0..branch.constructor.argument_count + branch.constructor.ih_binder_count() {
        let CheckedCoreBodyTerm::Lambda { body, .. } = rest else {
            return false;
        };
        rest = body;
    }
    matches!(
        rest,
        CheckedCoreBodyTerm::Lambda {
            erased_parameter: true,
            ..
        }
    )
}

/// The arguments that a match takes whose motive has one of the two forms for a proof, if its
/// arms do not take the proof themselves. `None` if it can't be said that the first one is a
/// proof.
fn arguments_of_a_proof_form(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    header: &MatchDecodeHeader<'_>,
) -> Result<Option<Vec<MatchArgument>>, String> {
    let binders = header.data.index_count + 1;
    let arguments = given_arguments::of_motive(semantic, type_context, &header.motive, binders)?;
    // What stands behind the proof names no binder of the motive. Or it is one value of a
    // family that names them in an index, of which nothing is stored, and then that.
    debug_assert!(
        arguments.is_none()
            || given_arguments::has_one_form(semantic, type_context, &header.motive, binders)?,
        "the answer of {} depends on what is matched on",
        header.family_symbol
    );
    Ok(arguments)
}

#[inline(never)]
fn decode_match_indices(
    cursor: &mut CanonicalCursor<'_>,
    owner: &StableSymbol,
    header: &MatchDecodeHeader<'_>,
) -> Result<Vec<Vec<u8>>, CheckedCoreBodyViewError> {
    let indices =
        capture_canonical_terms(cursor).map_err(|reason| malformed_body(owner, reason))?;
    if indices.len() != header.data.index_count {
        return Err(CheckedCoreBodyViewError::UnsupportedEliminatorShape {
            symbol: owner.clone(),
            family: header.family_symbol.clone(),
            reason: format!(
                "expected {} family indices, got {}",
                header.data.index_count,
                indices.len()
            ),
        });
    }

    Ok(indices)
}

#[inline(never)]
fn finish_match_view(
    header: MatchDecodeHeader<'_>,
    indices: Vec<Vec<u8>>,
    scrutinee: CheckedCoreBodyTerm,
    branches: Vec<CheckedCoreMatchBranchView>,
    checked_node_id: Option<u32>,
) -> CheckedCoreMatchView {
    let MatchDecodeHeader {
        family_symbol,
        level_args,
        parameters,
        motive,
        computational_recursive_hypotheses,
        convoy_erased_proof_binder,
        arguments,
        ..
    } = header;
    CheckedCoreMatchView {
        family_symbol,
        level_args,
        parameters,
        motive,
        indices,
        scrutinee: Box::new(scrutinee),
        branches,
        computational_recursive_hypotheses,
        convoy_erased_proof_binder,
        arguments,
        support_elimination: None,
        lifted_host_match_ordinal: None,
        checked_node_id,
    }
}

fn checked_constructor_view(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    symbol: &StableSymbol,
    level_args: Vec<CheckedCoreLevelView>,
) -> Result<CheckedCoreConstructorView, CheckedCoreBodyViewError> {
    for (family_symbol, data) in &semantic.data_metadata {
        for ctor in &data.constructors {
            if &ctor.symbol == symbol {
                return checked_constructor_view_from_metadata(
                    family_symbol,
                    data,
                    ctor,
                    level_args,
                )
                .map_err(|constructor| {
                    CheckedCoreBodyViewError::StaleConstructorIdentity {
                        owner: owner.clone(),
                        constructor,
                    }
                });
            }
        }
    }
    Err(CheckedCoreBodyViewError::StaleConstructorIdentity {
        owner: owner.clone(),
        constructor: symbol.clone(),
    })
}

pub(crate) fn checked_constructor_view_from_metadata(
    family_symbol: &StableSymbol,
    data: &DataMetadata,
    ctor: &ConstructorMetadata,
    level_args: Vec<CheckedCoreLevelView>,
) -> Result<CheckedCoreConstructorView, StableSymbol> {
    if ctor.symbol.namespace != SymbolNamespace::Constructor
        || !constructor_parent_matches_family(&ctor.symbol, family_symbol)
    {
        return Err(ctor.symbol.clone());
    }
    Ok(CheckedCoreConstructorView {
        checked_node_id: None,
        symbol: ctor.symbol.clone(),
        family_symbol: family_symbol.clone(),
        level_args,
        family_parameter_count: data.parameter_count,
        family_index_count: data.index_count,
        argument_count: ctor.argument_count,
        target_index_count: ctor.target_index_count,
        recursive_positions: ctor.recursive_positions.clone(),
        lifted_ih_positions: ctor.lifted_ih_positions.clone(),
        support_evidence: ctor.support_evidence.clone(),
        constructor_lowerability: ctor.lowerability.clone(),
        family_lowerability: data.lowerability.clone(),
    })
}

fn constructor_parent_matches_family(constructor: &StableSymbol, family: &StableSymbol) -> bool {
    constructor.components.len() == family.components.len() + 1
        && constructor.components[..family.components.len()] == family.components[..]
}

fn validate_supported_match_motive(
    semantic: &CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    family: &StableSymbol,
    shape: Option<MotiveShape>,
) -> Result<bool, CheckedCoreBodyViewError> {
    // A generated terminal `All` family is the kernel-proven lockstep carrier
    // for a source recursive field. Its motive necessarily depends on the
    // source index; no shape-based dependent-motive admission is permitted.
    if semantic.all_support_origins.contains_key(family) {
        return Ok(true);
    }
    match shape {
        Some(
            MotiveShape::ConstantType
            | MotiveShape::Convoyed
            | MotiveShape::IndexConvoyed
            | MotiveShape::OneForm,
        ) => Ok(true),
        Some(MotiveShape::Dependent) => Err(CheckedCoreBodyViewError::UnsupportedDependentMotive {
            symbol: owner.clone(),
            family: family.clone(),
        }),
        Some(MotiveShape::ProofOnly) => {
            let owner_type = delivered_declaration_type(semantic, owner)
                .map_err(|reason| malformed_body(owner, reason))?;
            if owner_type
                .as_deref()
                .map(|ty| delivered_sort_kind(semantic, SortScope::EMPTY, ty))
                .transpose()
                .map_err(|reason| malformed_body(owner, reason))?
                .flatten()
                == Some(SortKind::Omega)
            {
                Ok(true)
            } else {
                Err(CheckedCoreBodyViewError::UnsupportedProofOnlyMatch {
                    symbol: owner.clone(),
                    family: family.clone(),
                })
            }
        }
        None => Err(CheckedCoreBodyViewError::UnreadableMatchMotiveSort {
            symbol: owner.clone(),
            family: family.clone(),
        }),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MotiveShape {
    ConstantType,
    /// Any dependence on the scrutinee is confined to the domain of a
    /// trailing Π whose branch binder and call argument the plan erases.
    Convoyed,
    /// The convoy motive `Π(Eq ..). Π(w : F ..). R` of `index_convoy_telescope`.
    /// Its branch methods take that proof as an erased binder after the
    /// constructor telescope, like `Convoyed`.
    IndexConvoyed,
    /// The type names the matched value, but every value of it has the same form at run
    /// time, whatever was matched ([`same_form`]).
    OneForm,
    Dependent,
    ProofOnly,
}

/// A rigid family spine's symbol and head bytes (including level arguments).
/// A `const` head is not rigid: it can name a large elimination.
fn family_spine_head(
    cursor: &mut CanonicalCursor<'_>,
    args: &mut Vec<Vec<u8>>,
) -> Result<Option<(StableSymbol, Vec<u8>)>, String> {
    let start = cursor.pos;
    match cursor.read_tag()?.as_str() {
        "ind_former" => {
            let symbol = decode_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            Ok(Some((symbol, cursor.bytes[start..cursor.pos].to_vec())))
        }
        "app" => {
            let Some(head) = family_spine_head(cursor, args)? else {
                return Ok(None);
            };
            args.push(capture_canonical_term(cursor)?);
            Ok(Some(head))
        }
        _ => Ok(None),
    }
}

/// An indexed family's parameters must be independent of every motive binder.
fn index_only_dependent_motive_body(
    semantic: &CheckedCoreSemanticInputs,
    body: &[u8],
    binders: usize,
) -> Result<bool, String> {
    let mut cursor = CanonicalCursor::new(body);
    let mut args = Vec::new();
    let Some((family, _)) = family_spine_head(&mut cursor, &mut args)? else {
        return Ok(false);
    };
    if cursor.remaining() != 0 {
        return Ok(false);
    }
    let Some(data) = semantic.data_metadata.get(&family) else {
        return Ok(false);
    };
    if data.index_count == 0 || args.len() != data.parameter_count + data.index_count {
        return Ok(false);
    }
    for parameter in &args[..data.parameter_count] {
        if mentions_motive_binder(parameter, binders)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether every constructor field of `family` whose checked type mentions the parameter at
/// `position` is Ω-sorted. Those fields are erased, so what is stored does not depend on the
/// parameter. Unreadable data gives no.
fn parameter_reaches_only_proofs(
    semantic: &CheckedCoreSemanticInputs,
    family: &StableSymbol,
    position: usize,
) -> Result<bool, String> {
    // The declared constructor population, from the family's delivered
    // declaration bytes: `data.constructors` may be partial or empty.
    let Some((parameters, constructors)) =
        delivered_family_constructor_signatures(semantic, family)?
    else {
        return Ok(false);
    };
    let parameters = parameters.len();
    for (fields, mut ty) in constructors {
        for depth in 0..parameters + fields {
            let mut pi = CanonicalCursor::new(&ty);
            if pi.read_tag()? != "pi" {
                return Ok(false);
            }
            let domain = capture_canonical_term(&mut pi)?;
            let codomain = capture_canonical_term(&mut pi)?;
            if pi.remaining() != 0 {
                return Ok(false);
            }
            if depth >= parameters
                && canonical_term_contains_free_var(&domain, depth - 1 - position)?
                && delivered_sort_kind(semantic, SortScope::EMPTY, &domain)?
                    != Some(SortKind::Omega)
            {
                return Ok(false);
            }
            ty = codomain;
        }
    }
    Ok(true)
}

/// Every declared constructor of `family`, read from its delivered
/// declaration bytes, with the types of the declared parameters. Each entry is the
/// constructor's field count and its checked type (parameter Pis first).
/// `None` when the family declaration is not delivered.
fn delivered_family_constructor_signatures(
    semantic: &CheckedCoreSemanticInputs,
    family: &StableSymbol,
) -> Result<Option<(Vec<Vec<u8>>, Vec<(usize, Vec<u8>)>)>, String> {
    let Some(bytes) = semantic.declarations.get(family) else {
        return Ok(None);
    };
    let mut cursor = CanonicalCursor::new(bytes);
    cursor.expect_tag("inductive")?;
    if decode_stable_symbol(&mut cursor)? != *family {
        return Err(format!("family {family} has mismatched declaration bytes"));
    }
    decode_level_params(&mut cursor)?;
    let parameters = capture_canonical_terms(&mut cursor)?;
    skip_terms(&mut cursor)?; // indices
    skip_level(&mut cursor)?;
    skip_term(&mut cursor)?; // former type
    cursor.expect_tag("constructors")?;
    let mut constructors = Vec::new();
    for _ in 0..cursor.read_len()? {
        cursor.expect_tag("constructor")?;
        decode_stable_symbol(&mut cursor)?;
        let fields = capture_canonical_terms(&mut cursor)?.len();
        skip_terms(&mut cursor)?; // target indices
        constructors.push((fields, capture_canonical_term(&mut cursor)?));
        cursor.expect_tag("recursive_positions")?;
        for _ in 0..cursor.read_len()? {
            cursor.read_u64()?;
        }
    }
    if cursor.remaining() != 0 {
        return Err("inductive declaration has trailing bytes".into());
    }
    Ok(Some((parameters, constructors)))
}

fn mentions_motive_binder(body: &[u8], binders: usize) -> Result<bool, String> {
    for binder in 0..binders {
        if canonical_term_contains_free_var(body, binder)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `Eq A a b` is Ω-sorted for any `A` (Spec 16 §2.1). The binder is erased,
/// so nothing its type mentions is seen at runtime.
fn is_equality_type(ty: &[u8]) -> Result<bool, String> {
    Ok(CanonicalCursor::new(ty).read_tag()? == "eq")
}

/// The one function-valued motive the convoy lane lowers: `Π(Eq ..). Π(w : F
/// ..). R`. A leading erased equation, then exactly one sibling of an indexed
/// family whose parameters do not mention the motive binders, then a result
/// that is not a Π and mentions no binder. Any other Π-valued dependent motive,
/// including one with an ordinary argument, a second sibling or no equation,
/// is `Dependent`.
fn index_convoy_telescope(
    semantic: &CheckedCoreSemanticInputs,
    body: &[u8],
    binders: usize,
) -> Result<bool, String> {
    let mut cursor = CanonicalCursor::new(body);
    if cursor.read_tag()? != "pi" {
        return Ok(false);
    }
    let equation = capture_canonical_term(&mut cursor)?;
    let rest = capture_canonical_term(&mut cursor)?;
    if cursor.remaining() != 0 || !is_equality_type(&equation)? {
        return Ok(false);
    }
    let mut cursor = CanonicalCursor::new(&rest);
    if cursor.read_tag()? != "pi" {
        return Ok(false);
    }
    let sibling = capture_canonical_term(&mut cursor)?;
    let result = capture_canonical_term(&mut cursor)?;
    Ok(cursor.remaining() == 0
        && mentions_motive_binder(&sibling, binders + 1)?
        && index_only_dependent_motive_body(semantic, &sibling, binders + 1)?
        && CanonicalCursor::new(&result).read_tag()? != "pi"
        && !mentions_motive_binder(&result, binders + 2)?)
}

/// `type_context` has the types of the binders around the match, the innermost first.
fn inspect_non_dependent_motive(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    motive: &[u8],
    binders: usize,
) -> Result<Option<MotiveShape>, String> {
    let mut cursor = CanonicalCursor::new(motive);
    let ascribed = match cursor.read_tag()?.as_str() {
        "ascript" => {
            if cursor.read_tag()? != "lam" {
                return Ok(None);
            }
            true
        }
        "lam" => false,
        _ => return Ok(None),
    };
    skip_term(&mut cursor)?;
    for _ in 1..binders {
        if cursor.read_tag()? != "lam" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
    }
    let body = capture_canonical_term(&mut cursor)?;
    let dependent = mentions_motive_binder(&body, binders)?;
    let kind = if ascribed {
        let ascription = capture_canonical_term(&mut cursor)?;
        let mut pi = CanonicalCursor::new(&ascription);
        for _ in 0..binders {
            if pi.read_tag()? != "pi" {
                return Ok(None);
            }
            skip_term(&mut pi)?;
        }
        let codomain = capture_canonical_term(&mut pi)?;
        if pi.remaining() != 0 {
            return Ok(None);
        }
        delivered_sort_literal(semantic, &codomain)?
    } else {
        delivered_sort_kind(
            semantic,
            SortScope {
                outer: type_context,
                inner: binders,
            },
            &body,
        )?
    };
    if cursor.remaining() != 0 {
        return Err(format!(
            "motive bytes have {} trailing bytes",
            cursor.remaining()
        ));
    }
    let erased_only_dependency = if kind == Some(SortKind::Type) && dependent {
        let mut pi = CanonicalCursor::new(&body);
        if pi.read_tag()? == "pi" {
            // Syntactic candidate; the method's plan marker is authority. A domain that is
            // known to hold values makes no candidate.
            let domain = capture_canonical_term(&mut pi)?;
            let scope = SortScope {
                outer: type_context,
                inner: binders,
            };
            let codomain = capture_canonical_term(&mut pi)?;
            pi.remaining() == 0
                && !mentions_motive_binder(&codomain, binders + 1)?
                && delivered_sort_kind(semantic, scope, &domain)? != Some(SortKind::Type)
        } else {
            false
        }
    } else {
        false
    };
    Ok(match kind {
        Some(SortKind::Omega) => Some(MotiveShape::ProofOnly),
        Some(SortKind::Type) if dependent && erased_only_dependency => Some(MotiveShape::Convoyed),
        Some(SortKind::Type) if dependent => {
            Some(if index_convoy_telescope(semantic, &body, binders)? {
                MotiveShape::IndexConvoyed
            } else if same_form::has_one_form(semantic, type_context, &body, binders)? {
                MotiveShape::OneForm
            } else {
                MotiveShape::Dependent
            })
        }
        Some(SortKind::Type) => Some(MotiveShape::ConstantType),
        None => None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortKind {
    Type,
    Omega,
}

/// The checked type carried in a delivered declaration, not producer metadata.
fn delivered_declaration_type(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Option<Vec<u8>>, String> {
    Ok(delivered_declaration_signature(semantic, symbol)?.map(|(_, ty)| ty))
}

type CanonicalHeadSignature = (Vec<u64>, Vec<u8>);

fn delivered_declaration_signature(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Option<CanonicalHeadSignature>, String> {
    let Some(bytes) = semantic.declarations.get(symbol) else {
        return Ok(None);
    };
    let mut cursor = CanonicalCursor::new(bytes);
    let kind = cursor.read_tag()?;
    if !matches!(
        kind.as_str(),
        "transparent" | "opaque" | "primitive" | "inductive"
    ) {
        return Ok(None);
    }
    if decode_stable_symbol(&mut cursor)? != *symbol {
        return Ok(None);
    }
    if kind == "opaque" {
        cursor.read_str()?;
    }
    let levels = decode_level_params(&mut cursor)?;
    if kind == "inductive" {
        skip_terms(&mut cursor)?; // parameters
        skip_terms(&mut cursor)?; // indices
        skip_level(&mut cursor)?;
    }
    Ok(Some((levels, capture_canonical_term(&mut cursor)?)))
}

fn delivered_constructor_signature(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Option<CanonicalHeadSignature>, String> {
    let Some((family, _)) = semantic.data_metadata.iter().find(|(family, data)| {
        constructor_parent_matches_family(symbol, family)
            && data.constructors.iter().any(|ctor| &ctor.symbol == symbol)
    }) else {
        return Ok(None);
    };
    let Some(bytes) = semantic.declarations.get(family) else {
        return Ok(None);
    };
    let mut cursor = CanonicalCursor::new(bytes);
    cursor.expect_tag("inductive")?;
    if decode_stable_symbol(&mut cursor)? != *family {
        return Err(format!("constructor {symbol} has mismatched family bytes"));
    }
    let levels = decode_level_params(&mut cursor)?;
    skip_terms(&mut cursor)?; // parameters
    skip_terms(&mut cursor)?; // indices
    skip_level(&mut cursor)?;
    skip_term(&mut cursor)?; // former type
    cursor.expect_tag("constructors")?;
    let mut signature = None;
    for _ in 0..cursor.read_len()? {
        cursor.expect_tag("constructor")?;
        let constructor = decode_stable_symbol(&mut cursor)?;
        skip_terms(&mut cursor)?; // fields
        skip_terms(&mut cursor)?; // target indices
        if &constructor == symbol {
            if signature.is_some() {
                return Err(format!("duplicate constructor {symbol} in family bytes"));
            }
            // Kernel `recompute_types` includes the family parameters as the
            // leading Pis of ctor.type_, before the constructor's own fields.
            signature = Some(capture_canonical_term(&mut cursor)?);
        } else {
            skip_term(&mut cursor)?;
        }
        cursor.expect_tag("recursive_positions")?;
        for _ in 0..cursor.read_len()? {
            cursor.read_u64()?;
        }
    }
    if cursor.remaining() != 0 {
        return Err("inductive declaration has trailing bytes".into());
    }
    Ok(signature.map(|ty| (levels, ty)))
}

/// Whether the term at the cursor is a pair, or gives one behind `let`s and binders.
fn builds_a_pair(mut cursor: CanonicalCursor<'_>) -> Result<bool, String> {
    loop {
        match cursor.read_tag_ref()? {
            "pair" => return Ok(true),
            "let" => {
                skip_term(&mut cursor)?; // the type of the value
                skip_term(&mut cursor)?; // the value
            }
            "lam" => skip_term(&mut cursor)?, // the type of the binder
            _ => return Ok(false),
        }
    }
}

/// In `app(f, pair)`, consume every preceding argument of `f`, including
/// type arguments, before taking the domain of its next checked Pi.
fn pair_argument_expected_type(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    function: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let ty = checked_type(semantic, type_context, function)?;
    ty.map_or(Ok(None), |ty| function_parameter_type(semantic, &ty))
}

fn canonical_pi_domain(ty: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let mut cursor = CanonicalCursor::new(ty);
    if cursor.read_tag_ref()? != "pi" {
        return Ok(None);
    }
    Ok(Some(capture_canonical_term(&mut cursor)?))
}

/// A constant or a constructor with the arguments that it is applied to.
struct CheckedHeadSpine<'a> {
    head: &'a str,
    symbol: StableSymbol,
    levels: Vec<&'a [u8]>,
    arguments: Vec<&'a [u8]>,
}

impl<'a> CheckedHeadSpine<'a> {
    /// The levels at this head, by the level parameters of its declaration.
    fn level_arguments(&self, params: Vec<u64>) -> Result<BTreeMap<u64, &'a [u8]>, String> {
        if params.len() != self.levels.len() {
            return Err(format!(
                "checked head {} has mismatched level arity",
                self.symbol
            ));
        }
        Ok(params
            .into_iter()
            .zip(self.levels.iter().copied())
            .collect())
    }
}

/// `None` if the head of `term` is neither a constant nor a constructor.
fn checked_head_spine(term: &[u8]) -> Result<Option<CheckedHeadSpine<'_>>, String> {
    let mut cursor = CanonicalCursor::new(term);
    let mut arity = 0;
    let head = loop {
        match cursor.read_tag_ref()? {
            "app" => arity += 1,
            head => break head,
        }
    };
    if !matches!(head, "const" | "constructor_ref") {
        return Ok(None);
    }
    let symbol = decode_stable_symbol(&mut cursor)?;
    let levels = capture_level_arguments(&mut cursor)?;
    let mut arguments = Vec::with_capacity(arity);
    for _ in 0..arity {
        let start = cursor.pos;
        skip_term(&mut cursor)?;
        arguments.push(&term[start..cursor.pos]);
    }
    if cursor.remaining() != 0 {
        return Err("application spine has trailing bytes".into());
    }
    Ok(Some(CheckedHeadSpine {
        head,
        symbol,
        levels,
        arguments,
    }))
}

/// The checked type of a head with its arguments, or `None` if no declaration of the
/// package gives it.
fn applied_type(
    semantic: &CheckedCoreSemanticInputs,
    function: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let Some(spine) = checked_head_spine(function)? else {
        return Ok(None);
    };
    let signature = match (spine.head, &spine.symbol.namespace) {
        // An operation too: a library's function takes a pair like any other.
        ("const", SymbolNamespace::Declaration | SymbolNamespace::Primitive) => {
            delivered_declaration_signature(semantic, &spine.symbol)?
        }
        ("constructor_ref", SymbolNamespace::Constructor) => {
            delivered_constructor_signature(semantic, &spine.symbol)?
        }
        _ => None,
    };
    let Some((level_params, ty)) = signature else {
        return Ok(None);
    };
    let levels = spine.level_arguments(level_params)?;
    canonical_applied_type(semantic, &ty, &levels, &spine.arguments)
}

fn capture_level_arguments<'a>(cursor: &mut CanonicalCursor<'a>) -> Result<Vec<&'a [u8]>, String> {
    let mut levels = Vec::new();
    for _ in 0..cursor.read_len()? {
        let start = cursor.pos;
        skip_level(cursor)?;
        levels.push(&cursor.bytes[start..cursor.pos]);
    }
    Ok(levels)
}

/// `ty` without a parameter for each argument, or `None` if it has too few. A name for a
/// function type is put in where a parameter is needed.
fn canonical_applied_type(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
    levels: &BTreeMap<u64, &[u8]>,
    preceding_args: &[&[u8]],
) -> Result<Option<Vec<u8>>, String> {
    let mut ty = rewrite_canonical_term(ty, CanonicalTypeEdit::Levels(levels))?;
    for argument in preceding_args {
        let Some(answer) = function_answer_type(semantic, &ty)? else {
            return Ok(None);
        };
        ty = rewrite_canonical_term(&answer, CanonicalTypeEdit::Substitute(argument))?;
    }
    Ok(Some(ty))
}

#[derive(Clone, Copy)]
enum CanonicalTypeEdit<'a> {
    Levels(&'a BTreeMap<u64, &'a [u8]>),
    Substitute(&'a [u8]),
    Lift(u64),
}

/// Rewrite the decoder-local bytes without changing the canonical encoding.
/// `depth` is the number of inner binders. Substitution removes one outer
/// binder, lifting the inserted argument to keep its free variables free.
fn rewrite_canonical_term(bytes: &[u8], edit: CanonicalTypeEdit<'_>) -> Result<Vec<u8>, String> {
    fn level(
        cursor: &mut CanonicalCursor<'_>,
        out: &mut CanonicalSink,
        levels: &BTreeMap<u64, &[u8]>,
    ) -> Result<(), String> {
        let tag = cursor.read_tag_ref()?;
        match tag {
            "level_zero" => out.str(tag),
            "level_var" => {
                let id = cursor.read_u64()?;
                if let Some(value) = levels.get(&id) {
                    out.bytes.extend_from_slice(value);
                } else {
                    out.str(tag);
                    out.u64(id);
                }
            }
            "level_suc" | "level_max" => {
                out.str(tag);
                level(cursor, out, levels)?;
                if tag == "level_max" {
                    level(cursor, out, levels)?;
                }
            }
            _ => return Err(format!("unsupported level tag {tag:?}")),
        }
        Ok(())
    }

    fn term(
        cursor: &mut CanonicalCursor<'_>,
        out: &mut CanonicalSink,
        edit: CanonicalTypeEdit<'_>,
        depth: u64,
    ) -> Result<(), String> {
        let tag = cursor.read_tag_ref()?;
        if tag == "var" {
            let mut index = cursor.read_u64()?;
            match edit {
                CanonicalTypeEdit::Substitute(arg) if index == depth => {
                    let lifted = rewrite_canonical_term(arg, CanonicalTypeEdit::Lift(depth))?;
                    out.bytes.extend_from_slice(&lifted);
                    return Ok(());
                }
                CanonicalTypeEdit::Substitute(_) if index > depth => index -= 1,
                CanonicalTypeEdit::Lift(amount) if index >= depth => {
                    index = index.checked_add(amount).ok_or("lifted index overflow")?;
                }
                _ => {}
            }
            out.str(tag);
            out.u64(index);
            return Ok(());
        }
        out.str(tag);
        let read_level = |cursor: &mut CanonicalCursor<'_>, out: &mut CanonicalSink| {
            if let CanonicalTypeEdit::Levels(levels) = edit {
                level(cursor, out, levels)
            } else {
                let start = cursor.pos;
                skip_level(cursor)?;
                out.bytes.extend_from_slice(&cursor.bytes[start..cursor.pos]);
                Ok(())
            }
        };
        let terms = |cursor: &mut CanonicalCursor<'_>, out: &mut CanonicalSink| {
            let len = cursor.read_len()?;
            out.seq_len(len);
            for _ in 0..len {
                term(cursor, out, edit, depth)?;
            }
            Ok::<_, String>(())
        };
        match tag {
            "type" | "omega" => read_level(cursor, out)?,
            "int_lit" => {
                let len = cursor.read_len()?;
                out.bytes(cursor.read_exact(len)?);
            }
            "const" | "ind_former" | "constructor_ref" | "elim" => {
                let start = cursor.pos;
                skip_stable_symbol(cursor)?;
                out.bytes.extend_from_slice(&cursor.bytes[start..cursor.pos]);
                let len = cursor.read_len()?;
                out.seq_len(len);
                for _ in 0..len {
                    read_level(cursor, out)?;
                }
                if tag == "elim" {
                    terms(cursor, out)?; // params
                    term(cursor, out, edit, depth)?; // motive
                    terms(cursor, out)?; // methods
                    terms(cursor, out)?; // indices
                    term(cursor, out, edit, depth)?; // scrutinee
                }
            }
            "pi" | "lam" | "sigma" | "let" => {
                term(cursor, out, edit, depth)?;
                if tag == "let" {
                    term(cursor, out, edit, depth)?; // value is outside the binder
                }
                term(cursor, out, edit, depth + 1)?;
            }
            _ => {
                let children = match tag {
                    "proj1" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => 1,
                    "app" | "pair" | "ascript" | "absurd" => 2,
                    "eq" | "j" | "quot" => 3,
                    "cast" | "quot_elim" => 4,
                    _ => return Err(format!("unsupported term tag {tag:?}")),
                };
                for _ in 0..children {
                    term(cursor, out, edit, depth)?;
                }
            }
        }
        Ok(())
    }

    let mut cursor = CanonicalCursor::new(bytes);
    let mut out = CanonicalSink::new();
    term(&mut cursor, &mut out, edit, 0)?;
    if cursor.remaining() != 0 {
        return Err("canonical term has trailing bytes".into());
    }
    Ok(out.finish())
}

/// A term in sort position: a literal sort, or a transparent constant whose
/// delivered body is a sort. Levels cannot change Type versus Omega. Bounded
/// unfolding fails closed rather than consulting producer metadata or the kernel.
fn delivered_sort_literal(
    semantic: &CheckedCoreSemanticInputs,
    term: &[u8],
) -> Result<Option<SortKind>, String> {
    let mut term = term.to_vec();
    for _ in 0..8 {
        let mut cursor = CanonicalCursor::new(&term);
        let kind = match cursor.read_tag()?.as_str() {
            "type" => SortKind::Type,
            "omega" => SortKind::Omega,
            "const" => {
                let symbol = decode_stable_symbol(&mut cursor)?;
                skip_levels(&mut cursor)?;
                if cursor.remaining() != 0 {
                    return Ok(None);
                }
                let Some(body) = delivered_transparent_body(semantic, &symbol)? else {
                    return Ok(None);
                };
                term = body;
                continue;
            }
            _ => return Ok(None),
        };
        skip_level(&mut cursor)?;
        return Ok((cursor.remaining() == 0).then_some(kind));
    }
    Ok(None)
}

fn delivered_transparent_body(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Option<Vec<u8>>, String> {
    Ok(delivered_definition(semantic, symbol)?.map(|(_, body)| body))
}

/// The declared type of a transparent declaration.
pub(crate) fn delivered_transparent_type(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Option<Vec<u8>>, String> {
    let Some(bytes) = semantic.declarations.get(symbol) else {
        return Ok(None);
    };
    let mut cursor = CanonicalCursor::new(bytes);
    if cursor.read_tag()? != "transparent" || decode_stable_symbol(&mut cursor)? != *symbol {
        return Ok(None);
    }
    decode_level_params(&mut cursor)?;
    capture_canonical_term(&mut cursor).map(Some)
}

/// The level parameters and the body of a transparent declaration.
fn delivered_definition(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<Option<(Vec<u64>, Vec<u8>)>, String> {
    let Some(bytes) = semantic.declarations.get(symbol) else {
        return Ok(None);
    };
    let mut cursor = CanonicalCursor::new(bytes);
    if cursor.read_tag()? != "transparent" || decode_stable_symbol(&mut cursor)? != *symbol {
        return Ok(None);
    }
    let level_params = decode_level_params(&mut cursor)?;
    skip_term(&mut cursor)?; // declared type
    let body = capture_canonical_term(&mut cursor)?;
    Ok((cursor.remaining() == 0).then_some((level_params, body)))
}

/// Where a type is read: the types of the binders outside of it, the innermost first, and
/// how many binders stand between them and the type. Those have no readable sort.
#[derive(Clone, Copy)]
struct SortScope<'a> {
    outer: &'a [Vec<u8>],
    inner: usize,
}

impl<'a> SortScope<'a> {
    const EMPTY: Self = Self {
        outer: &[],
        inner: 0,
    };

    fn under_a_binder(self) -> Self {
        Self {
            inner: self.inner + 1,
            ..self
        }
    }

    fn binder_type(self, variable: u64) -> Option<&'a [u8]> {
        let index = usize::try_from(variable).ok()?.checked_sub(self.inner)?;
        self.outer.get(index).map(Vec::as_slice)
    }
}

/// Kind follows the kernel: Pi takes the codomain's kind; Sigma is Omega
/// only when both components are Omega. Neither arguments nor levels are
/// re-checked here. Unreadable terms and missing declarations fail closed.
fn delivered_sort_kind(
    semantic: &CheckedCoreSemanticInputs,
    scope: SortScope<'_>,
    ty: &[u8],
) -> Result<Option<SortKind>, String> {
    let mut cursor = CanonicalCursor::new(ty);
    let kind = match cursor.read_tag()?.as_str() {
        "type" | "omega" => {
            skip_level(&mut cursor)?;
            Some(SortKind::Type)
        }
        "eq" => {
            skip_term(&mut cursor)?;
            skip_term(&mut cursor)?;
            skip_term(&mut cursor)?;
            Some(SortKind::Omega)
        }
        "trunc" => {
            skip_term(&mut cursor)?;
            Some(SortKind::Omega)
        }
        "pi" => {
            skip_term(&mut cursor)?;
            let codomain = capture_canonical_term(&mut cursor)?;
            delivered_sort_kind(semantic, scope.under_a_binder(), &codomain)?
        }
        "sigma" => {
            let first = capture_canonical_term(&mut cursor)?;
            let first = delivered_sort_kind(semantic, scope, &first)?;
            let second = capture_canonical_term(&mut cursor)?;
            let second = delivered_sort_kind(semantic, scope.under_a_binder(), &second)?;
            match (first, second) {
                (Some(SortKind::Omega), Some(SortKind::Omega)) => Some(SortKind::Omega),
                (Some(_), Some(_)) => Some(SortKind::Type),
                _ => None,
            }
        }
        "app" | "ind_former" | "const" | "var" | "elim" => {
            return head_spine_sort_kind(semantic, scope, ty);
        }
        _ => return Ok(None),
    };
    Ok(if cursor.remaining() == 0 { kind } else { None })
}

/// Consume the next argument when it is a type: a sort, a type former, or a
/// spine whose head's checked type ends in a sort after its arguments and any
/// remaining binders. A bare variable remains an ordinary runtime reference;
/// only a variable-headed application can use the binder-type path. Otherwise
/// the cursor is left at the argument.
fn carried_type_argument(
    cursor: &mut CanonicalCursor<'_>,
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
) -> Result<Option<Vec<u8>>, String> {
    if matches!(cursor.body_type_arguments, BodyTypeArguments::Structural) {
        return Ok(None);
    }
    let start = cursor.pos;
    let term = capture_canonical_term(cursor)?;
    if checked_type_level_term(semantic, type_context, &term)? {
        return Ok(Some(term));
    }
    cursor.pos = start;
    Ok(None)
}

fn checked_type_level_term(
    semantic: &CheckedCoreSemanticInputs,
    type_context: &[Vec<u8>],
    term: &[u8],
) -> Result<bool, String> {
    let mut cursor = CanonicalCursor::new(term);
    let mut arity = 0usize;
    let head_type = loop {
        match cursor.read_tag()?.as_str() {
            "type" | "omega" | "pi" | "sigma" | "eq" | "trunc" => return Ok(true),
            "app" => arity += 1,
            "const" | "ind_former" => {
                let symbol = decode_stable_symbol(&mut cursor)?;
                break delivered_declaration_type(semantic, &symbol)?;
            }
            "var" if arity != 0 => {
                let index = usize::try_from(cursor.read_u64()?)
                    .map_err(|_| "variable index does not fit usize".to_string())?;
                break type_context.get(index).cloned();
            }
            _ => return Ok(false),
        }
    };
    let Some(mut head_type) = head_type else {
        return Ok(false);
    };
    let mut peeled = 0usize;
    loop {
        if delivered_sort_literal(semantic, &head_type)?.is_some() {
            return Ok(peeled >= arity);
        }
        let mut binder = CanonicalCursor::new(&head_type);
        if binder.read_tag()? != "pi" {
            return Ok(false);
        }
        skip_term(&mut binder)?;
        let codomain = capture_canonical_term(&mut binder)?;
        if binder.remaining() != 0 {
            return Ok(false);
        }
        head_type = codomain;
        peeled += 1;
    }
}

fn head_spine_sort_kind(
    semantic: &CheckedCoreSemanticInputs,
    scope: SortScope<'_>,
    ty: &[u8],
) -> Result<Option<SortKind>, String> {
    if let Some(arms) = same_form::type_choice(semantic, ty)? {
        // The sort of its arms, if that is one.
        let mut kind = None;
        for (binders, place) in arms {
            let inner = scope.inner + binders;
            let scope = SortScope { inner, ..scope };
            let of_arm = delivered_sort_kind(semantic, scope, &ty[place])?;
            if of_arm.is_none() || kind.is_some_and(|kind| Some(kind) != of_arm) {
                return Ok(None);
            }
            kind = of_arm;
        }
        return Ok(kind);
    }
    let mut cursor = CanonicalCursor::new(ty);
    if let Some((head, arity)) = head_and_arity(&mut cursor)? {
        if cursor.remaining() != 0 {
            return Ok(None);
        }
        return match delivered_declaration_type(semantic, &head)? {
            Some(head_type) => applied_sort_kind(semantic, &head_type, arity),
            None => Ok(None),
        };
    }
    let mut cursor = CanonicalCursor::new(ty);
    let mut arity = 0;
    let variable = loop {
        match cursor.read_tag_ref()? {
            "app" => arity += 1,
            "var" => break cursor.read_u64()?,
            _ => return Ok(None),
        }
    };
    let Some(binder_type) = scope.binder_type(variable) else {
        return Ok(None);
    };
    // No proposition can be passed where the binder's type ends in `Type`. A variable that
    // stands for a proposition stays unread.
    let kind = applied_sort_kind(semantic, binder_type, arity)?;
    Ok(kind.filter(|kind| *kind == SortKind::Type))
}

/// The sort that a head of type `head_type` has with `arity` arguments.
fn applied_sort_kind(
    semantic: &CheckedCoreSemanticInputs,
    head_type: &[u8],
    arity: usize,
) -> Result<Option<SortKind>, String> {
    let mut cursor = CanonicalCursor::new(head_type);
    for _ in 0..arity {
        if cursor.read_tag_ref()? != "pi" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
    }
    let sort = capture_canonical_term(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Ok(None);
    }
    delivered_sort_literal(semantic, &sort)
}

/// Return the exact checked result type of a constant Match
/// motive.  Native join planning consumes this checked fact before erasure;
/// erased Runtime syntax is never used to reconstruct it.
pub(crate) fn checked_constant_motive_result_type(
    motive: &[u8],
    binders: usize,
) -> Result<Option<Vec<u8>>, String> {
    let mut cursor = CanonicalCursor::new(motive);
    if cursor.read_tag()? != "ascript" {
        return Ok(None);
    }
    for _ in 0..binders {
        if cursor.read_tag()? != "lam" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
    }
    let body = capture_canonical_term(&mut cursor)?;
    if mentions_motive_binder(&body, binders)? {
        return Ok(None);
    }
    if inspect_motive_type_sort(&mut cursor, binders)? != MotiveShape::ConstantType
        || cursor.remaining() != 0
    {
        return Ok(None);
    }
    Ok(Some(body))
}

/// Exact stable head identity of one canonical checked type, when its head is
/// a constant/inductive former (possibly applied to arguments).
pub(crate) fn checked_type_head_symbol(
    checked_type: &[u8],
) -> Result<Option<StableSymbol>, String> {
    record_head_symbol_from_type(checked_type)
}

/// Unlike a definition (`const`), an inductive head cannot change by unfolding.
pub(crate) fn checked_type_rigid_family_head(
    checked_type: &[u8],
) -> Result<Option<StableSymbol>, String> {
    let mut cursor = CanonicalCursor::new(checked_type);
    loop {
        match cursor.read_tag()?.as_str() {
            "app" => continue,
            "ind_former" => return decode_stable_symbol(&mut cursor).map(Some),
            _ => return Ok(None),
        }
    }
}

/// Domains of the leading Pi binders in the checked declaration signature.
/// Each domain remains in the scope of the preceding binders.
pub(crate) fn checked_pi_domains(
    checked_type: &[u8],
    count: usize,
) -> Result<Vec<Vec<u8>>, String> {
    let mut cursor = CanonicalCursor::new(checked_type);
    let mut domains = Vec::with_capacity(count);
    for _ in 0..count {
        if cursor.read_tag()? != "pi" {
            break;
        }
        domains.push(capture_canonical_term(&mut cursor)?);
    }
    Ok(domains)
}

/// A bare transparent constant other than `keep` (an alias such as
/// `const Next : Type = A -> B -> HostIO a T`), unfolded once to its delivered
/// body, with the alias's symbol. Applied, opaque and missing constants are not
/// aliases here.
fn unfold_bare_type_alias(
    semantic: &CheckedCoreSemanticInputs,
    term: &[u8],
    keep: &StableSymbol,
) -> Result<Option<(StableSymbol, Vec<u8>)>, String> {
    let mut cursor = CanonicalCursor::new(term);
    if cursor.read_tag()? != "const" {
        return Ok(None);
    }
    let symbol = decode_stable_symbol(&mut cursor)?;
    skip_levels(&mut cursor)?;
    if symbol == *keep || cursor.remaining() != 0 {
        return Ok(None);
    }
    Ok(delivered_transparent_body(semantic, &symbol)?.map(|body| (symbol, body)))
}

/// Whether the checked package declares `symbol` as a primitive type. Read from
/// the declaration itself: `primitive_metadata` has no entry for a type.
fn delivered_primitive_type(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Result<bool, String> {
    let Some(bytes) = semantic.declarations.get(symbol) else {
        return Ok(false);
    };
    let mut cursor = CanonicalCursor::new(bytes);
    if cursor.read_tag()? != "primitive" || decode_stable_symbol(&mut cursor)? != *symbol {
        return Ok(false);
    }
    decode_level_params(&mut cursor)?;
    skip_term(&mut cursor)?; // declared type
    Ok(cursor.read_tag()? == "opaque_type")
}

/// A checked type whose head cannot change by unfolding.
pub(crate) enum RigidCheckedType {
    /// The former at the head, and its arguments.
    Former(StableSymbol, Vec<Vec<u8>>),
    /// A dependent pair or a refinement, such as `Char`.
    Sigma,
}

/// The rigid head of a checked type, with bare aliases unfolded first. None
/// unless that head is an inductive former, `keep`, a primitive type or a sigma:
/// any other head may still become a different type. `keep` is never unfolded.
pub(crate) fn checked_type_rigid_former(
    semantic: &CheckedCoreSemanticInputs,
    checked_type: &[u8],
    keep: &StableSymbol,
) -> Result<Option<RigidCheckedType>, String> {
    let mut current = checked_type.to_vec();
    let mut unfolded = BTreeSet::new();
    while let Some((symbol, body)) = unfold_bare_type_alias(semantic, &current, keep)? {
        if !unfolded.insert(symbol) {
            return Ok(None);
        }
        current = body;
    }
    let mut cursor = CanonicalCursor::new(&current);
    let mut applied = 0usize;
    let mut tag = cursor.read_tag()?;
    while tag == "app" {
        applied += 1;
        tag = cursor.read_tag()?;
    }
    if tag == "sigma" && applied == 0 {
        return Ok(Some(RigidCheckedType::Sigma));
    }
    if tag != "ind_former" && tag != "const" {
        return Ok(None);
    }
    let symbol = decode_stable_symbol(&mut cursor)?;
    if tag == "const" && symbol != *keep && !delivered_primitive_type(semantic, &symbol)? {
        return Ok(None);
    }
    skip_levels(&mut cursor)?;
    let mut arguments = Vec::with_capacity(applied);
    for _ in 0..applied {
        arguments.push(capture_canonical_term(&mut cursor)?);
    }
    Ok(Some(RigidCheckedType::Former(symbol, arguments)))
}

/// `checked_pi_codomain`, seeing through bare transparent type aliases where a
/// Pi binder or the result is expected. `keep` is never unfolded. A repeated
/// alias (a cycle) fails closed.
pub(crate) fn checked_pi_codomain_through_aliases(
    semantic: &CheckedCoreSemanticInputs,
    checked_type: &[u8],
    binders: usize,
    keep: &StableSymbol,
) -> Result<Option<Vec<u8>>, String> {
    let mut current = checked_type.to_vec();
    let mut peeled = 0usize;
    // An unfolded bare alias is closed, so a repeated symbol is a repeated state:
    // a genuine cycle. No checked package has one; fail closed if it does.
    let mut unfolded = std::collections::BTreeSet::new();
    loop {
        if let Some((symbol, body)) = unfold_bare_type_alias(semantic, &current, keep)? {
            if !unfolded.insert(symbol) {
                return Ok(None);
            }
            current = body;
            continue;
        }
        if peeled == binders {
            return Ok(Some(current));
        }
        let mut cursor = CanonicalCursor::new(&current);
        if cursor.read_tag()? != "pi" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
        let codomain = capture_canonical_term(&mut cursor)?;
        if cursor.remaining() != 0 {
            return Ok(None);
        }
        current = codomain;
        peeled += 1;
    }
}

/// What a function whose answer has the checked type `ty` leaves at run time.
pub(crate) enum StoredAnswer {
    /// A value of this type: `ty`, or the first part of a pair with a proof, as in `Char`.
    Of(Vec<u8>),
    /// A record of both parts, or of the second one behind a proof.
    Pair,
}

/// `None` if the declared sorts do not tell whether the second part of a pair is a proof.
pub(crate) fn checked_stored_answer(
    semantic: &CheckedCoreSemanticInputs,
    ty: Vec<u8>,
) -> Result<Option<StoredAnswer>, String> {
    let mut current = ty;
    while let Some(sigma) = structural_sigma_type(semantic, &current)? {
        let mut cursor = CanonicalCursor::new(&sigma);
        cursor.expect_tag("sigma")?;
        let first = capture_canonical_term(&mut cursor)?;
        match delivered_sort_kind(semantic, SortScope::EMPTY, &sigma[cursor.pos..])? {
            Some(SortKind::Omega) => current = first,
            Some(SortKind::Type) => return Ok(Some(StoredAnswer::Pair)),
            None => return Ok(None),
        }
    }
    Ok(Some(StoredAnswer::Of(current)))
}

/// A child in the pairs of a container's field: the parts to read to it, and those to
/// read from the field's evidence to its result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WayToChild {
    pub result: Vec<PairPart>,
    pub child: Vec<PairPart>,
}

/// The ways from a value of type `ty` to the children of the fold over `family` that stand
/// in it behind pairs alone. A part that holds its children in another way, as in a list,
/// has none. `None` if the type does not tell. The kernel builds the evidence for the value
/// by the same steps (`structured_lift_type`).
pub(crate) fn ways_to_children(
    semantic: &CheckedCoreSemanticInputs,
    ty: &[u8],
    family: &StableSymbol,
) -> Result<Option<Vec<WayToChild>>, String> {
    // No checked type has a cycle of names; a limit ends one all the same.
    const STEPS: usize = 1 << 10;
    let mut found = Vec::new();
    let mut pending = vec![(ty.to_vec(), WayToChild::default())];
    for _ in 0..STEPS {
        let Some((current, mut way)) = pending.pop() else {
            return Ok(Some(found));
        };
        if matches!(
            checked_type_whnf_head(semantic, &current, family)?,
            Some(CheckedTypeWhnfHead::Symbol(head)) if head == *family
        ) {
            found.push(way);
            continue;
        }
        let mut cursor = CanonicalCursor::new(&current);
        if cursor.read_tag_ref()? != "sigma" {
            match checked_head_spine(&current)? {
                Some(spine) if !stored_under_own_names(semantic, &spine.symbol) => {}
                _ => continue,
            }
            if let Some(unfolded) = unfold_type_name(semantic, &current)? {
                pending.push((unfolded, way));
            }
            continue;
        }
        let first = capture_canonical_term(&mut cursor)?;
        let second = &current[cursor.pos..];
        let in_first = mentions_family(semantic, &first, family)?;
        let in_second = mentions_family(semantic, second, family)?;
        // The evidence is a pair where both parts have some, else the evidence of one.
        let mut to_first = way.clone();
        if in_first && in_second {
            to_first.result.push(PairPart::First);
            way.result.push(PairPart::Second);
        }
        // The first part is found first: the last one pushed is read next.
        if in_second {
            way.child.push(PairPart::Second);
            // A type that depends on the value of the first part stays stuck.
            let any = canonical_smallest_type();
            let second = rewrite_canonical_term(second, CanonicalTypeEdit::Substitute(&any))?;
            pending.push((second, way));
        }
        if in_first {
            match delivered_sort_kind(semantic, SortScope::EMPTY, second)? {
                // A pair with a proof behind it is stored as its first part.
                Some(SortKind::Omega) if !in_second => {}
                Some(SortKind::Type) => to_first.child.push(PairPart::First),
                _ => return Ok(None),
            }
            pending.push((first, to_first));
        }
    }
    Ok(None)
}

/// Whether the package holds an entry for `name` as a class or a record. No compiled
/// program has one today: an instance is written as a pair. Where one has, its fields
/// have names of their own, and there is no path.
fn stored_under_own_names(semantic: &CheckedCoreSemanticInputs, name: &StableSymbol) -> bool {
    semantic.record_sigma_metadata.contains_key(name)
        || semantic
            .class_instance_metadata
            .iter()
            .any(|(instance, meta)| instance == name || meta.class_symbol.as_ref() == Some(name))
}

/// Whether `family` stands in `term` or in a definition that it names, as the kernel's
/// `occurs_delta` decides it.
fn mentions_family(
    semantic: &CheckedCoreSemanticInputs,
    term: &[u8],
    family: &StableSymbol,
) -> Result<bool, String> {
    let mut seen = BTreeSet::new();
    let mut pending = vec![term.to_vec()];
    while let Some(term) = pending.pop() {
        let mut nodes = Vec::new();
        collect_canonical_term_nodes(&mut CanonicalCursor::new(&term), &mut nodes)?;
        for (offset, _, _) in nodes {
            let mut cursor = CanonicalCursor::new(&term[offset..]);
            match cursor.read_tag_ref()? {
                "ind_former" if decode_stable_symbol(&mut cursor)? == *family => return Ok(true),
                "const" => {
                    let name = decode_stable_symbol(&mut cursor)?;
                    if seen.insert(name.clone()) {
                        pending.extend(delivered_transparent_body(semantic, &name)?);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(false)
}

/// What a checked type's weak head is after unfolding transparent constants
/// other than `keep`, bare or applied, and passing them their arguments.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CheckedTypeWhnfHead {
    /// An inductive former, `keep`, or a constant with no transparent body
    /// (opaque, primitive or missing).
    Symbol(StableSymbol),
    /// A variable bound outside the type: a binder of the callable itself.
    Variable,
    /// A head known not to be a scalar answer: a Pi, a sort, or a lambda
    /// with no argument pending. It may ride the root site.
    NonScalar,
    /// Any other head, which this reducer does not decide (a stuck `elim`,
    /// or a form it does not reduce). It must never ride the root site.
    Undecided,
}

/// Head-only call-by-name weak-head reduction. No term is rebuilt; arguments
/// travel as closures. A bare constant (no argument pending) unfolds to a closed
/// body, so the next state is a function of its symbol; a repeated bare symbol
/// in one frame is a cycle and fails closed (None); that is the only producer
/// of None. Applied constant unfoldings are bounded only by the step fuel. An
/// `elim` reduces its scrutinee in a new frame; a saturated constructor of the
/// eliminated family selects its method, applied to the fields and then to one
/// opaque placeholder per induction-hypothesis binder. Any other scrutinee
/// head, a forced placeholder, or exhausted step fuel is Undecided.
pub(crate) fn checked_type_whnf_head(
    semantic: &CheckedCoreSemanticInputs,
    checked_type: &[u8],
    keep: &StableSymbol,
) -> Result<Option<CheckedTypeWhnfHead>, String> {
    #[derive(Clone)]
    enum Closure {
        Term {
            term: Vec<u8>,
            env: std::rc::Rc<Env>,
        },
        /// An induction hypothesis of an iota step, deliberately not rebuilt.
        Hypothesis,
    }
    /// An argument environment, [0] innermost. Its teardown is iterative:
    /// each applied unfolding nests the previous environment inside the next
    /// one, and the step fuel allows that chain to grow far deeper than a
    /// recursive drop can walk on a default thread stack.
    struct Env(Vec<Closure>);
    impl std::ops::Deref for Env {
        type Target = [Closure];
        fn deref(&self) -> &[Closure] {
            &self.0
        }
    }
    impl Drop for Env {
        fn drop(&mut self) {
            let mut pending = std::mem::take(&mut self.0);
            while let Some(closure) = pending.pop() {
                if let Closure::Term { env, .. } = closure {
                    // Last owner: take its closures into the work list, and the
                    // emptied `Env` drops without recursing. Shared: dropping
                    // the `Err` only decrements the count.
                    if let Ok(mut owned) = std::rc::Rc::try_unwrap(env) {
                        pending.append(&mut owned.0);
                    }
                }
            }
        }
    }
    /// An `elim` whose scrutinee is being reduced.
    struct Frame {
        family: StableSymbol,
        methods: Vec<Vec<u8>>,
        env: std::rc::Rc<Env>,
        stack: Vec<Closure>,
        bare: BTreeSet<StableSymbol>,
    }
    const STEP_FUEL: usize = 1 << 16;
    let undecided = || Ok(Some(CheckedTypeWhnfHead::Undecided));
    let mut term = checked_type.to_vec();
    let mut env: std::rc::Rc<Env> = std::rc::Rc::new(Env(Vec::new())); // [0] innermost
    let mut stack: Vec<Closure> = Vec::new(); // last = next argument
    let mut bare = BTreeSet::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut steps = 0usize;
    // A terminal head inside a frame is a stuck scrutinee.
    let finish = |frames: &Vec<Frame>, head| {
        Ok(Some(if frames.is_empty() {
            head
        } else {
            CheckedTypeWhnfHead::Undecided
        }))
    };
    loop {
        steps += 1;
        if steps > STEP_FUEL {
            return undecided();
        }
        let mut cursor = CanonicalCursor::new(&term);
        match cursor.read_tag()?.as_str() {
            "app" => {
                let function = capture_canonical_term(&mut cursor)?;
                let argument = capture_canonical_term(&mut cursor)?;
                stack.push(Closure::Term {
                    term: argument,
                    env: env.clone(),
                });
                term = function;
            }
            // An ascription is its term. Inference leaves one around the motive
            // of a match, so the type of a match is an applied ascription.
            "ascript" => term = capture_canonical_term(&mut cursor)?,
            "lam" => {
                let Some(argument) = stack.pop() else {
                    return finish(&frames, CheckedTypeWhnfHead::NonScalar);
                };
                skip_term(&mut cursor)?; // domain
                let body = capture_canonical_term(&mut cursor)?;
                let mut extended = Vec::with_capacity(env.len() + 1);
                extended.push(argument);
                extended.extend(env.iter().cloned());
                env = std::rc::Rc::new(Env(extended));
                term = body;
            }
            "var" => {
                let raw = cursor.read_u64()?;
                let index = usize::try_from(raw)
                    .map_err(|_| format!("variable index {raw} does not fit usize"))?;
                match env.get(index).cloned() {
                    None => return finish(&frames, CheckedTypeWhnfHead::Variable),
                    Some(Closure::Hypothesis) => return undecided(),
                    Some(Closure::Term {
                        term: bound,
                        env: bound_env,
                    }) => {
                        term = bound;
                        env = bound_env;
                    }
                }
            }
            "const" => {
                let symbol = decode_stable_symbol(&mut cursor)?;
                skip_levels(&mut cursor)?;
                if symbol == *keep {
                    return finish(&frames, CheckedTypeWhnfHead::Symbol(symbol));
                }
                let Some(body) = delivered_transparent_body(semantic, &symbol)? else {
                    return finish(&frames, CheckedTypeWhnfHead::Symbol(symbol));
                };
                // Bare: the body is closed and no argument is pending, so the
                // state after this step is a function of `symbol` alone. A
                // repeat is a cycle. An applied unfolding carries its argument
                // closures, so it has no such key; the step fuel bounds it.
                if stack.is_empty() && !bare.insert(symbol.clone()) {
                    return Ok(None);
                }
                term = body;
                env = std::rc::Rc::new(Env(Vec::new())); // a declaration body is closed
            }
            "ind_former" => {
                let symbol = decode_stable_symbol(&mut cursor)?;
                return finish(&frames, CheckedTypeWhnfHead::Symbol(symbol));
            }
            // An allowed inventory: only these known non-scalar forms (and an
            // unapplied lambda, above) may ride the root site.
            "pi" | "type" | "omega" => {
                return finish(&frames, CheckedTypeWhnfHead::NonScalar);
            }
            "elim" => {
                let family = decode_stable_symbol(&mut cursor)?;
                skip_levels(&mut cursor)?;
                skip_terms(&mut cursor)?; // parameters
                skip_term(&mut cursor)?; // motive
                let methods = capture_canonical_terms(&mut cursor)?;
                skip_terms(&mut cursor)?; // indices
                let scrutinee = capture_canonical_term(&mut cursor)?;
                frames.push(Frame {
                    family,
                    methods,
                    env: env.clone(),
                    stack: std::mem::take(&mut stack),
                    bare: std::mem::take(&mut bare),
                });
                term = scrutinee; // same scope as the elim
            }
            "constructor_ref" => {
                // Encoded as tag, global, levels; the levels are not needed.
                let constructor = decode_stable_symbol(&mut cursor)?;
                let Some(frame) = frames.pop() else {
                    return undecided();
                };
                let Some(data) = semantic.data_metadata.get(&frame.family) else {
                    return undecided();
                };
                let Some(k) = data
                    .constructors
                    .iter()
                    .position(|c| c.symbol == constructor)
                else {
                    return undecided();
                };
                let shape = &data.constructors[k];
                // The IH binder count is only trusted where checked metadata
                // agrees with the kernel's recursive shapes, and support
                // evidence binders are not modelled here: fail closed.
                if !matches!(shape.lowerability, LowerabilityStatus::Supported)
                    || !shape.support_evidence.is_empty()
                    || frame.methods.len() != data.constructors.len()
                    || stack.len() != data.parameter_count + shape.argument_count
                {
                    return undecided();
                }
                let mut spine = std::mem::take(&mut stack);
                spine.reverse(); // argument order
                let fields = spine.split_off(data.parameter_count);
                let hypotheses = shape.recursive_positions.len() + shape.lifted_ih_positions.len();
                stack = frame.stack;
                stack.extend(std::iter::repeat(Closure::Hypothesis).take(hypotheses));
                stack.extend(fields.into_iter().rev()); // first field on top
                term = frame.methods[k].clone();
                env = frame.env;
                bare = frame.bare;
            }
            // Anything else is undecided and fails closed.
            _ => return undecided(),
        }
    }
}

/// The codomain of a canonical checked type after its first `binders` Pi
/// binders, or None when it has fewer.
pub(crate) fn checked_pi_codomain(
    checked_type: &[u8],
    binders: usize,
) -> Result<Option<Vec<u8>>, String> {
    let mut current = checked_type.to_vec();
    for _ in 0..binders {
        let mut cursor = CanonicalCursor::new(&current);
        if cursor.read_tag()? != "pi" {
            return Ok(None);
        }
        skip_term(&mut cursor)?;
        let codomain = capture_canonical_term(&mut cursor)?;
        if cursor.remaining() != 0 {
            return Ok(None);
        }
        current = codomain;
    }
    Ok(Some(current))
}

fn inspect_motive_type_sort(
    cursor: &mut CanonicalCursor<'_>,
    binders: usize,
) -> Result<MotiveShape, String> {
    for _ in 0..binders {
        if cursor.read_tag()? != "pi" {
            return Ok(MotiveShape::Dependent);
        }
        skip_term(cursor)?;
    }
    match cursor.read_tag()?.as_str() {
        "type" => {
            skip_level(cursor)?;
            Ok(MotiveShape::ConstantType)
        }
        "omega" => {
            skip_level(cursor)?;
            Ok(MotiveShape::ProofOnly)
        }
        _ => Ok(MotiveShape::Dependent),
    }
}

fn canonical_term_contains_free_var(bytes: &[u8], target: usize) -> Result<bool, String> {
    let mut cursor = CanonicalCursor::new(bytes);
    let contains = term_contains_free_var(&mut cursor, target)?;
    if cursor.remaining() != 0 {
        return Err(format!(
            "term bytes have {} trailing bytes",
            cursor.remaining()
        ));
    }
    Ok(contains)
}

/// Reads the whole term also after a hit: what stands behind it is read next.
fn term_contains_free_var(cursor: &mut CanonicalCursor<'_>, target: usize) -> Result<bool, String> {
    match cursor.read_tag()?.as_str() {
        "type" | "omega" => {
            skip_level(cursor)?;
            Ok(false)
        }
        "var" => {
            let raw = cursor.read_u64()?;
            let index = usize::try_from(raw)
                .map_err(|_| format!("variable index {raw} does not fit usize"))?;
            Ok(index == target)
        }
        "int_lit" => {
            let len = cursor.read_len()?;
            cursor.read_exact(len)?;
            Ok(false)
        }
        "const" | "ind_former" | "constructor_ref" => {
            decode_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            Ok(false)
        }
        "elim" => {
            decode_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            let parameters = terms_contain_free_var(cursor, target)?;
            let motive = term_contains_free_var(cursor, target)?;
            let methods = terms_contain_free_var(cursor, target)?;
            let indices = terms_contain_free_var(cursor, target)?;
            let scrutinee = term_contains_free_var(cursor, target)?;
            Ok(parameters || motive || methods || indices || scrutinee)
        }
        "pi" | "sigma" => {
            let left = term_contains_free_var(cursor, target)?;
            let right = term_contains_free_var(cursor, target + 1)?;
            Ok(left || right)
        }
        "lam" => {
            let parameter = term_contains_free_var(cursor, target)?;
            let body = term_contains_free_var(cursor, target + 1)?;
            Ok(parameter || body)
        }
        "app" | "pair" | "ascript" | "absurd" => {
            let left = term_contains_free_var(cursor, target)?;
            let right = term_contains_free_var(cursor, target)?;
            Ok(left || right)
        }
        "quot" => {
            let carrier = term_contains_free_var(cursor, target)?;
            let relation = term_contains_free_var(cursor, target)?;
            let equivalence = term_contains_free_var(cursor, target)?;
            Ok(carrier || relation || equivalence)
        }
        "proj1" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => {
            term_contains_free_var(cursor, target)
        }
        "let" => {
            let ty = term_contains_free_var(cursor, target)?;
            let value = term_contains_free_var(cursor, target)?;
            let body = term_contains_free_var(cursor, target + 1)?;
            Ok(ty || value || body)
        }
        "eq" | "j" => {
            let a = term_contains_free_var(cursor, target)?;
            let b = term_contains_free_var(cursor, target)?;
            let c = term_contains_free_var(cursor, target)?;
            Ok(a || b || c)
        }
        "cast" | "quot_elim" => {
            let a = term_contains_free_var(cursor, target)?;
            let b = term_contains_free_var(cursor, target)?;
            let c = term_contains_free_var(cursor, target)?;
            let d = term_contains_free_var(cursor, target)?;
            Ok(a || b || c || d)
        }
        other => Err(format!("unsupported term tag {other:?}")),
    }
}

fn terms_contain_free_var(cursor: &mut CanonicalCursor<'_>, target: usize) -> Result<bool, String> {
    let mut contains = false;
    for _ in 0..cursor.read_len()? {
        contains |= term_contains_free_var(cursor, target)?;
    }
    Ok(contains)
}

fn decode_levels(cursor: &mut CanonicalCursor<'_>) -> Result<Vec<CheckedCoreLevelView>, String> {
    let len = cursor.read_count()?;
    let mut levels = Vec::with_capacity(len);
    for _ in 0..len {
        levels.push(decode_level_view(cursor)?);
    }
    Ok(levels)
}

fn decode_level_view(cursor: &mut CanonicalCursor<'_>) -> Result<CheckedCoreLevelView, String> {
    match cursor.read_tag()?.as_str() {
        "level_zero" => Ok(CheckedCoreLevelView::Zero),
        "level_suc" => Ok(CheckedCoreLevelView::Suc(Box::new(decode_level_view(
            cursor,
        )?))),
        "level_max" => Ok(CheckedCoreLevelView::Max(
            Box::new(decode_level_view(cursor)?),
            Box::new(decode_level_view(cursor)?),
        )),
        "level_var" => Ok(CheckedCoreLevelView::Var(cursor.read_u64()?)),
        other => Err(format!("unsupported level tag {other:?}")),
    }
}

/// Only four node tags are inspected by plan validation; the other known
/// canonical terms still take a preorder slot without allocating a String.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BodyNodeTag {
    Lambda,
    Let,
    Pair,
    FirstProjection,
    Other,
}

fn skip_stable_symbol(cursor: &mut CanonicalCursor<'_>) -> Result<(), String> {
    if cursor.read_tag_ref()? != "symbol" {
        return Err("expected canonical stable symbol".into());
    }
    match cursor.read_str_ref()? {
        "decl" | "ctor" | "prim" | "module" | "meta" | "obl" | "assume" | "dep" | "unsupported" => {
        }
        other => return Err(format!("unknown stable symbol namespace {other:?}")),
    }
    let count = cursor.read_len()?;
    for _ in 0..count {
        cursor.read_str_ref()?;
    }
    Ok(())
}

/// Enumerate the preorder of a canonical body. The cursor's byte offset also
/// binds the native decoder to the plan without guessing which decoded nodes
/// represent an application, a primitive spine, or an erased type payload.
fn collect_canonical_term_nodes(
    cursor: &mut CanonicalCursor<'_>,
    nodes: &mut Vec<(usize, BodyNodeTag, usize)>,
) -> Result<(), String> {
    let offset = cursor.pos;
    let tag = cursor.read_tag_ref()?;
    let kind = match tag {
        "lam" => BodyNodeTag::Lambda,
        "let" => BodyNodeTag::Let,
        "pair" => BodyNodeTag::Pair,
        "proj1" => BodyNodeTag::FirstProjection,
        "type" | "omega" | "var" | "int_lit" | "const" | "ind_former" | "constructor_ref"
        | "elim" | "pi" | "app" | "sigma" | "ascript" | "absurd" | "quot" | "eq" | "j" | "cast"
        | "quot_elim" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => {
            BodyNodeTag::Other
        }
        other => return Err(format!("unsupported canonical term tag {other:?}")),
    };
    let index = nodes.len();
    nodes.push((offset, kind, offset));
    let result = match tag {
        "type" | "omega" => skip_level(cursor),
        "var" => {
            cursor.read_u64()?;
            Ok(())
        }
        "int_lit" => {
            let len = cursor.read_len()?;
            cursor.read_exact(len)?;
            Ok(())
        }
        "const" | "ind_former" | "constructor_ref" => {
            skip_stable_symbol(cursor)?;
            skip_levels(cursor)
        }
        "elim" => {
            skip_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            collect_canonical_terms(cursor, nodes)?;
            collect_canonical_term_nodes(cursor, nodes)?;
            collect_canonical_terms(cursor, nodes)?;
            collect_canonical_terms(cursor, nodes)?;
            collect_canonical_term_nodes(cursor, nodes)
        }
        "pi" | "lam" | "app" | "sigma" | "pair" | "ascript" | "absurd" => {
            collect_canonical_term_nodes(cursor, nodes)?;
            collect_canonical_term_nodes(cursor, nodes)
        }
        "quot" | "let" | "eq" | "j" => {
            for _ in 0..3 {
                collect_canonical_term_nodes(cursor, nodes)?;
            }
            Ok(())
        }
        "cast" | "quot_elim" => {
            for _ in 0..4 {
                collect_canonical_term_nodes(cursor, nodes)?;
            }
            Ok(())
        }
        "proj1" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => {
            collect_canonical_term_nodes(cursor, nodes)
        }
        other => Err(format!("unsupported canonical term tag {other:?}")),
    };
    result?;
    nodes[index].2 = cursor.pos;
    Ok(())
}

fn collect_canonical_terms(
    cursor: &mut CanonicalCursor<'_>,
    nodes: &mut Vec<(usize, BodyNodeTag, usize)>,
) -> Result<(), String> {
    let len = cursor.read_len()?;
    for _ in 0..len {
        collect_canonical_term_nodes(cursor, nodes)?;
    }
    Ok(())
}

pub(crate) fn canonical_body_node_count(declaration: &[u8]) -> Result<usize, String> {
    canonical_body_nodes(declaration).map(|nodes| nodes.len())
}

fn canonical_body_nodes(declaration: &[u8]) -> Result<Vec<(usize, BodyNodeTag, usize)>, String> {
    let mut cursor = CanonicalCursor::new(declaration);
    let kind = cursor.read_tag()?;
    if kind != "transparent" {
        return Err(format!(
            "an Ω plan requires a transparent declaration, got {kind:?}"
        ));
    }
    decode_stable_symbol(&mut cursor)?;
    decode_level_params(&mut cursor)?;
    skip_term(&mut cursor)?; // the checked type is outside the body preorder
    let mut nodes = Vec::with_capacity((declaration.len() / 24).min(4096));
    collect_canonical_term_nodes(&mut cursor, &mut nodes)?;
    if cursor.remaining() != 0 {
        return Err(format!("{} trailing declaration bytes", cursor.remaining()));
    }
    Ok(nodes)
}

fn validate_omega_erasure_plan(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
    plan: &crate::omega_erasure::OmegaErasurePlan,
) -> Result<(), CheckedCorePackageError> {
    let fail = |reason: String| CheckedCorePackageError::MalformedOmegaErasurePlan {
        symbol: symbol.clone(),
        reason,
    };
    let declaration = semantic
        .declarations
        .get(symbol)
        .ok_or_else(|| fail("plan has no checked declaration".into()))?;
    let nodes = canonical_body_nodes(declaration).map_err(&fail)?;
    for (name, ids) in [
        ("erased_subterms", &plan.erased_subterms),
        ("erased_binders", &plan.erased_binders),
        ("collapsed_sigmas", &plan.collapsed_sigmas),
    ] {
        for id in ids {
            let (_, tag, _) = nodes.get(*id as usize).ok_or_else(|| {
                fail(format!(
                    "{name} id {id} outside body preorder of {} nodes",
                    nodes.len()
                ))
            })?;
            if name == "erased_binders" && !matches!(tag, BodyNodeTag::Lambda | BodyNodeTag::Let) {
                return Err(fail(format!("erased binder id {id} has tag {tag:?}")));
            }
            if name == "collapsed_sigmas"
                && !matches!(tag, BodyNodeTag::Pair | BodyNodeTag::FirstProjection)
            {
                return Err(fail(format!("collapsed Σ id {id} has tag {tag:?}")));
            }
        }
    }
    for id in &plan.erased_subterms {
        let (_, _, byte_end) = &nodes[*id as usize];
        let after = nodes.partition_point(|(offset, _, _)| offset < byte_end);
        let start = id
            .checked_add(1)
            .ok_or_else(|| fail("body preorder overflow".into()))?;
        let end = u32::try_from(after).map_err(|_| fail("body preorder overflow".into()))?;
        for (name, ids) in [
            ("erased_subterms", &plan.erased_subterms),
            ("erased_binders", &plan.erased_binders),
            ("collapsed_sigmas", &plan.collapsed_sigmas),
        ] {
            if let Some(nested) = ids.range(start..end).next() {
                return Err(fail(format!(
                    "{name} id {nested} is inside maximal erased subtree {id}"
                )));
            }
        }
    }
    Ok(())
}

fn skip_term(cursor: &mut CanonicalCursor<'_>) -> Result<(), String> {
    match cursor.read_tag()?.as_str() {
        "type" | "omega" => skip_level(cursor),
        "var" => {
            cursor.read_u64()?;
            Ok(())
        }
        "int_lit" => {
            let len = cursor.read_len()?;
            cursor.read_exact(len)?;
            Ok(())
        }
        "const" | "ind_former" | "constructor_ref" => {
            decode_stable_symbol(cursor)?;
            skip_levels(cursor)
        }
        "elim" => {
            decode_stable_symbol(cursor)?;
            skip_levels(cursor)?;
            skip_terms(cursor)?;
            skip_term(cursor)?;
            skip_terms(cursor)?;
            skip_terms(cursor)?;
            skip_term(cursor)
        }
        "pi" | "lam" | "app" | "sigma" | "pair" | "ascript" | "absurd" => {
            skip_term(cursor)?;
            skip_term(cursor)
        }
        "quot" => {
            skip_term(cursor)?;
            skip_term(cursor)?;
            skip_term(cursor)
        }
        "proj1" | "proj2" | "refl" | "quot_class" | "trunc" | "trunc_proj" => skip_term(cursor),
        "let" | "eq" | "j" => {
            skip_term(cursor)?;
            skip_term(cursor)?;
            skip_term(cursor)
        }
        "cast" | "quot_elim" => {
            skip_term(cursor)?;
            skip_term(cursor)?;
            skip_term(cursor)?;
            skip_term(cursor)
        }
        other => Err(format!("unsupported term tag {other:?}")),
    }
}

fn skip_terms(cursor: &mut CanonicalCursor<'_>) -> Result<(), String> {
    let len = cursor.read_len()?;
    for _ in 0..len {
        skip_term(cursor)?;
    }
    Ok(())
}

fn capture_canonical_terms(cursor: &mut CanonicalCursor<'_>) -> Result<Vec<Vec<u8>>, String> {
    let len = cursor.read_count()?;
    let mut terms = Vec::with_capacity(len);
    for _ in 0..len {
        terms.push(capture_canonical_term(cursor)?);
    }
    Ok(terms)
}

fn skip_levels(cursor: &mut CanonicalCursor<'_>) -> Result<(), String> {
    let len = cursor.read_len()?;
    for _ in 0..len {
        skip_level(cursor)?;
    }
    Ok(())
}

fn skip_level(cursor: &mut CanonicalCursor<'_>) -> Result<(), String> {
    match cursor.read_tag_ref()? {
        "level_zero" => Ok(()),
        "level_suc" => skip_level(cursor),
        "level_max" => {
            skip_level(cursor)?;
            skip_level(cursor)
        }
        "level_var" => {
            cursor.read_u64()?;
            Ok(())
        }
        other => Err(format!("unsupported level tag {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use ken_kernel::env::{Decl, PrimReduction};
    use ken_kernel::{declare_def, GlobalId, Level, LevelVar, Term};
    use num_bigint::BigInt;

    use super::*;

    /// MEASURED: decode the normalized socket package on a 1 MiB thread and
    /// compare the complete selected body view with the preparing thread's view.
    /// CLAIMED: this decoder workload leaves half the default 2 MiB stack free.
    /// THE GAP: this is one workload and build, not a bound for all bodies or
    /// for prelude parsing, normalization, or package emission.
    #[test]
    fn normalized_socket_body_view_fits_one_mib() {
        const CHILD: &str = "KEN_TEST_NORMALIZED_SOCKET_BODY_VIEW_CHILD";
        const SELECTOR: &str = "checked_core::tests::normalized_socket_body_view_fits_one_mib";
        const COMPLETE: &str = "normalized socket body view matched";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
                .args(["--exact", SELECTOR, "--nocapture"])
                .env(CHILD, "1")
                .env_remove("RUST_MIN_STACK")
                .output()
                .expect("run isolated decoder stack test");
            assert!(
                output.status.success(),
                "decoder stack child exited {}:\n{}",
                output.status,
                String::from_utf8_lossy(&output.stderr),
            );
            assert!(
                String::from_utf8_lossy(&output.stdout).lines().any(|line| line == COMPLETE),
                "decoder stack child did not complete the bounded decode",
            );
            return;
        }

        use crate::compiler_driver::{CompilerSource, prepare_native_program_sources};
        let prepared = prepare_native_program_sources(
            "rt-bracket-region",
            vec![CompilerSource::new(
                "region.ken",
                include_str!("../tests/fixtures/rt_bracket_region_net.ken"),
            )
            .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../catalog/packages")])],
        )
        .expect("socket workload prepares");
        let (package, selection) = prepared.normalized_host_body_view_input_for_test();
        let expected = checked_core_body_view_for_selection(package, selection)
            .expect("normalized body view decodes on the preparing thread");
        // Half the default 2 MiB test-thread stack. The measured minimum
        // on the 4 KiB grid is 760 KiB after outlining, versus 1692 KiB
        // on da391981b with the same normalized socket input. The fixed
        // 1 MiB limit leaves 264 KiB for build/toolchain variation without
        // borrowing the ambient stack. Preparation is outside the bound.
        const PIN_STACK: usize = 1_048_576;
        let measured = std::thread::scope(|scope| {
            std::thread::Builder::new()
                .name("decoder-headroom-pin".into())
                .stack_size(PIN_STACK)
                .spawn_scoped(scope, || checked_core_body_view_for_selection(package, selection))
                .expect("spawn measured decoder thread")
                .join()
                .expect("measured decoder thread returned")
        })
        .expect("normalized body view decodes on the measured thread");
        assert_eq!(measured, expected);
        println!("{COMPLETE}");
    }

    /// The domain that the next argument has.
    fn canonical_next_pi_domain(
        ty: &[u8],
        levels: &BTreeMap<u64, &[u8]>,
        preceding: &[&[u8]],
    ) -> Result<Option<Vec<u8>>, String> {
        let semantic = CheckedCoreSemanticInputs::default();
        let ty = canonical_applied_type(&semantic, ty, levels, preceding)?;
        ty.map_or(Ok(None), |ty| canonical_pi_domain(&ty))
    }

    /// Durable invariant: substituting an open type in the next parameter
    /// domain does not capture it under a Sigma binder, and level arguments
    /// instantiate the head's universe parameters.
    /// Source: `spec/10-kernel/11-syntax.md` §§2, 5 (de Bruijn indices and
    /// capture-avoiding substitution), `spec/10-kernel/12-universes.md` §4
    /// (explicit level arguments); D1 ruling `evt_2x6t3994tvkka`.
    #[test]
    fn canonical_next_pi_domain_lifts_open_argument_under_sigma() {
        let table = StableSymbolTable::new();
        let bytes = |term: &Term| canonical_term_bytes(term, &table).unwrap();
        let level_param = LevelVar(7);
        let level_arg = LevelVar(11);
        let head_sort = Term::ty(Level::Var(level_param));
        // After applying the head to caller variable 1, its occurrence under
        // the Sigma must be index 2, not the unsubstituted or unlifted index 1.
        let domain = Term::sigma(head_sort.clone(), Term::var(1));
        let ty = bytes(&Term::pi(
            head_sort.clone(),
            Term::pi(domain, head_sort),
        ));
        let argument = bytes(&Term::var(1));
        let mut level = CanonicalSink::new();
        encode_level(&Level::Var(level_arg), &mut level);
        let level = level.finish();
        let levels = BTreeMap::from([(7, level.as_slice())]);
        let expected = bytes(&Term::sigma(Term::ty(Level::Var(level_arg)), Term::var(2)));
        assert_eq!(
            canonical_next_pi_domain(&ty, &levels, &[&argument]).unwrap(),
            Some(expected),
        );
    }

    /// Durable invariant: only a syntactic next Pi supplies an expected type.
    /// Source: D1 ruling `evt_2x6t3994tvkka`; substitution semantics are
    /// specified by `spec/10-kernel/11-syntax.md` §5.
    #[test]
    fn canonical_next_pi_domain_returns_none_without_next_pi() {
        let table = StableSymbolTable::new();
        let bytes = |term: &Term| canonical_term_bytes(term, &table).unwrap();
        let levels = BTreeMap::new();
        let sort = Term::ty(Level::zero());
        let argument = bytes(&Term::var(0));
        let non_pi = bytes(&sort);
        assert_eq!(canonical_next_pi_domain(&non_pi, &levels, &[]).unwrap(), None);
        let saturated = bytes(&Term::pi(sort, Term::var(0)));
        assert_eq!(
            canonical_next_pi_domain(&saturated, &levels, &[&argument]).unwrap(),
            None,
        );
    }

    /// Durable invariant: the answer of the function type that `Name a` stands for keeps
    /// the caller's variable `a` out of the function's own binder, and has the levels at
    /// `Name` in the place of its parameters. A name for a sort gives no answer.
    /// Source: `spec/10-kernel/11-syntax.md` §§2, 5 and `12-universes.md` §4.
    #[test]
    fn the_answer_of_a_named_function_type_has_the_names_arguments_and_levels() {
        let names = [decl_symbol("Name"), decl_symbol("Sort")];
        let table = table_many(&[
            (GlobalId(1), names[0].clone()),
            (GlobalId(2), names[1].clone()),
        ]);
        let bytes = |term: &Term| canonical_term_bytes(term, &table).unwrap();
        let at = |level: u32| Term::ty(Level::Var(LevelVar(level)));
        let answer = |own: Term, given: u32| Term::sigma(at(given), own);
        // Name := \a. (_ : Type p7) → (_ : Type p7) × a, where `a` is behind two binders.
        let function = Term::pi(at(7), answer(Term::var(2), 7));
        let mut semantic = CheckedCoreSemanticInputs::default();
        for (id, body, ty) in [
            (1, Term::lam(at(7), function), Term::pi(at(7), at(7))),
            (2, at(7), at(7)),
        ] {
            let decl = Decl::Transparent {
                id: GlobalId(id),
                level_params: vec![LevelVar(7)],
                ty,
                body,
            };
            let symbol = names[id as usize - 1].clone();
            semantic.symbols.insert(symbol.clone());
            semantic
                .declarations
                .insert(symbol, canonical_decl_bytes(&decl, &table).unwrap());
        }
        let named = |id: u32| Term::Const {
            id: GlobalId(id),
            level_args: vec![Level::Var(LevelVar(11))],
        };
        let applied = Term::App(Box::new(named(1)), Box::new(Term::var(1)));
        assert_eq!(
            function_answer_type(&semantic, &bytes(&applied)).unwrap(),
            Some(bytes(&answer(Term::var(3), 11))),
        );
        assert_eq!(
            function_answer_type(&semantic, &bytes(&named(2))).unwrap(),
            None
        );
    }

    /// A transparent `C1` whose body is `const C1` is a cycle no checked
    /// package contains. The type-head helpers must refuse it (None) rather
    /// than loop: the alias walk on its repeated bare symbol, the weak-head
    /// machine on its repeated bare symbol, the walk to a function's answer by
    /// its limit. `K := \a. K a`, applied, has no bare-symbol key: the step
    /// fuel bounds it, and it must end Undecided (a named refusal) rather than
    /// loop; the walk to a function's answer refuses it by the same limit.
    /// Each call runs on a worker with a deadline, so a hang fails the test.
    #[test]
    fn type_head_helpers_refuse_a_transparent_cycle() {
        let c1 = decl_symbol("C1");
        let k = decl_symbol("K");
        let keep = decl_symbol("keep");
        let table = table_many(&[(GlobalId(1), c1.clone()), (GlobalId(2), k.clone())]);
        let ty = Term::Type(Level::zero());
        let c1_ref = Term::Const {
            id: GlobalId(1),
            level_args: Vec::new(),
        };
        let k_ref = Term::Const {
            id: GlobalId(2),
            level_args: Vec::new(),
        };
        let mut semantic = CheckedCoreSemanticInputs::default();
        for (symbol, decl) in [
            (
                c1.clone(),
                Decl::Transparent {
                    id: GlobalId(1),
                    level_params: Vec::new(),
                    ty: ty.clone(),
                    body: c1_ref.clone(),
                },
            ),
            (
                k.clone(),
                Decl::Transparent {
                    id: GlobalId(2),
                    level_params: Vec::new(),
                    ty: Term::pi(ty.clone(), ty.clone()),
                    body: Term::lam(
                        ty.clone(),
                        Term::App(Box::new(k_ref.clone()), Box::new(Term::Var(0))),
                    ),
                },
            ),
        ] {
            semantic.symbols.insert(symbol.clone());
            semantic
                .declarations
                .insert(symbol, canonical_decl_bytes(&decl, &table).unwrap());
        }
        let bare = canonical_term_bytes(&c1_ref, &table).unwrap();
        let applied =
            canonical_term_bytes(&Term::App(Box::new(k_ref), Box::new(ty.clone())), &table)
                .unwrap();

        let within_deadline = |label: &'static str, call: Box<dyn FnOnce() -> bool + Send>| {
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = sender.send(call());
            });
            let refused = receiver
                .recv_timeout(std::time::Duration::from_secs(30))
                .unwrap_or_else(|_| panic!("{label}: did not return within 30s"));
            assert!(refused, "{label}: a transparent cycle must be refused (None)");
        };
        let (s, kp, term) = (semantic.clone(), keep.clone(), bare.clone());
        within_deadline(
            "alias walk over C1 := C1",
            Box::new(move || {
                checked_pi_codomain_through_aliases(&s, &term, 0, &kp)
                    .unwrap()
                    .is_none()
            }),
        );
        let bare_copy = bare.clone();
        let (s, kp, term) = (semantic.clone(), keep.clone(), bare);
        within_deadline(
            "weak head of C1 := C1",
            Box::new(move || checked_type_whnf_head(&s, &term, &kp).unwrap().is_none()),
        );
        for (label, term) in [
            ("function behind C1 := C1", bare_copy),
            ("function behind K Type with K := \\a. K a", applied.clone()),
        ] {
            let s = semantic.clone();
            within_deadline(
                label,
                Box::new(move || function_answer_type(&s, &term).unwrap().is_none()),
            );
        }
        let (s, kp, term) = (semantic, keep, applied);
        within_deadline(
            "weak head of K Type with K := \\a. K a",
            Box::new(move || {
                checked_type_whnf_head(&s, &term, &kp).unwrap()
                    == Some(CheckedTypeWhnfHead::Undecided)
            }),
        );
    }

    /// Promise class: durable invariant (`spec/10-kernel/14-inductive.md` §3.2).
    /// MEASURED: for each type of a field, the parts to read to each child of a fold over
    /// `T`, and those to read from the field's evidence to its result. CLAIMED: there is a
    /// way to each child behind pairs alone and to no other part; it takes no step into a
    /// pair that is stored as its first part, and the evidence is a pair only where both
    /// parts have some. A class is no pair if its instances have fields with names of their
    /// own; no compiled package holds such an instance, so its entry is put in by hand.
    /// THE GAP: a table of types.
    #[test]
    fn the_ways_to_the_children_lead_through_pairs() {
        use crate::compiler_driver::{
            compile_ken_package_sources, CompilerManifest, CompilerSource, CompilerTargetKind,
            TargetSelector,
        };

        // The way in the field and, behind the colon, the way in the evidence.
        let types: [(&str, &[&str]); 25] = [
            ("T", &[":"]),
            ("Same T", &[":"]),
            ("(n : Int) × T", &["2:"]),
            ("(x : T) × Int", &["1:"]),
            ("Pair Int T", &["2:"]),
            ("Labelled (Same T)", &["2:"]),
            ("(n : Int) × ((x : T) × Int)", &["21:"]),
            ("(xs : List Int) × T", &["2:"]),
            ("(c : Bool) × ((x : T) × Equal Bool c c)", &["2:"]),
            ("(c : Bool) × ((e : Equal Bool c c) × T)", &["22:"]),
            ("Named T", &["2:"]),
            ("(n : Int) × Named T", &["22:"]),
            ("Int", &[]),
            ("(n : Int) × List T", &[]),
            ("(x : T) × T", &["1:1", "2:2"]),
            ("Pair T (Same T)", &["1:1", "2:2"]),
            ("(xs : List T) × T", &["2:2"]),
            ("(x : T) × Trees", &["1:1"]),
            ("(xs : List T) × List T", &[]),
            ("(n : Int) × ((x : T) × T)", &["21:1", "22:2"]),
            ("(x : T) × ((n : Int) × T)", &["1:1", "22:2"]),
            ("(q : (x : T) × T) × T", &["11:11", "12:12", "2:2"]),
            ("(x : T) × ((e : Equal Bool True True) × T)", &["1:1", "22:2"]),
            ("(q : (x : T) × T) × Equal Bool True True", &["1:1", "2:2"]),
            ("(x : T) × Unused T", &["1:1"]),
        ];
        let mut source = String::from(
            "data T = Leaf Int | Node (List T)
class Named a { label : Int ; value : a }
const Same (a : Type) : Type = a
const Labelled (a : Type) : Type = (n : Int) × a
const Trees : Type = List T
data Unused a = MkUnused Int
fn target (n : Int) : Int = n
",
        );
        for (index, (ty, _)) in types.iter().enumerate() {
            source.push_str(&format!("const field{index} : Type = {ty}\n"));
        }
        let name = "way_to_a_child";
        let declared = |leaf: &str| StableSymbol::declaration(name, &[], leaf);
        let compiled = compile_ken_package_sources(
            &CompilerManifest::new(name, Vec::new()),
            vec![CompilerSource::new("src/main.ken", source)],
            TargetSelector::StableSymbol {
                package_identity: StableSymbol::new(SymbolNamespace::Module, vec![name.into()]),
                symbol: declared("target"),
                kind: CompilerTargetKind::Executable,
            },
        )
        .expect("a checked package");
        let mut semantic = compiled.package.artifact.semantic;
        // As in a package for a native build, the prelude's declarations are in it too.
        let env = crate::ElabEnv::new().expect("prelude");
        let (symbols, table) =
            crate::compiler_driver::stable_symbols_for_env(name, &env, false).unwrap();
        for (id, symbol) in symbols {
            if let Some(Ok(bytes)) = env.env.lookup(id).map(|decl| canonical_decl_bytes(decl, &table)) {
                semantic.declarations.entry(symbol).or_insert(bytes);
            }
        }
        let mut named = semantic.clone();
        named.class_instance_metadata.insert(
            declared("Named_instance_T"),
            ClassInstanceMetadata {
                kind: ClassInstanceKind::Dictionary,
                class_symbol: Some(declared("Named")),
                dictionary_symbol: None,
                head_symbol: None,
                field_order: Vec::new(),
                runtime_fields: BTreeSet::new(),
                law_fields: BTreeSet::new(),
                lowerability: LowerabilityStatus::Supported,
            },
        );
        let bytes = |index: usize| {
            delivered_transparent_body(&semantic, &declared(&format!("field{index}")))
                .unwrap()
                .expect("a named type")
        };
        let family = declared("T");
        let found = |semantic: &CheckedCoreSemanticInputs, index: usize| {
            let spell = |way: Vec<PairPart>| {
                way.into_iter()
                    .map(|part| if part == PairPart::First { '1' } else { '2' })
                    .collect::<String>()
            };
            ways_to_children(semantic, &bytes(index), &family)
                .unwrap()
                .expect("the type tells")
                .into_iter()
                .map(|way| format!("{}:{}", spell(way.child), spell(way.result)))
                .collect::<Vec<_>>()
        };
        for (index, (ty, ways)) in types.iter().enumerate() {
            assert_eq!(found(&semantic, index), *ways, "{ty}");
            let ways: &[&str] = if ty.contains("Named") { &[] } else { ways };
            assert_eq!(found(&named, index), ways, "{ty}, instances under names of their own");
        }
    }

    #[test]
    fn type_head_admits_only_known_non_scalar_forms_and_decides_a_closed_match() {
        let keep = decl_symbol("keep");
        let names = [
            "B", "True", "False", "N", "Z", "S", "Box", "MkBox", "X", "Unknown", "U", "UC", "V",
            "VC",
        ];
        let symbols: Vec<StableSymbol> = names.iter().map(|name| decl_symbol(name)).collect();
        let id = |name: &str| GlobalId(names.iter().position(|n| *n == name).unwrap() as u32 + 1);
        let sym = |name: &str| symbols[id(name).0 as usize - 1].clone();
        let entries: Vec<(GlobalId, StableSymbol)> =
            names.iter().map(|name| (id(name), sym(name))).collect();
        let table = table_many(&entries);
        let ctor = |name: &str, argument_count: usize, recursive: Vec<usize>| ConstructorMetadata {
            symbol: sym(name),
            argument_count,
            target_index_count: 0,
            recursive_positions: recursive,
            lifted_ih_positions: Vec::new(),
            binder_ih_positions: Vec::new(),
            support_evidence: Vec::new(),
            lowerability: LowerabilityStatus::Supported,
        };
        let data = |parameter_count: usize, constructors: Vec<ConstructorMetadata>| DataMetadata {
            parameter_count,
            index_count: 0,
            constructors,
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        };
        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic.data_metadata.insert(
            sym("B"),
            data(0, vec![ctor("True", 0, vec![]), ctor("False", 0, vec![])]),
        );
        semantic.data_metadata.insert(
            sym("N"),
            data(0, vec![ctor("Z", 0, vec![]), ctor("S", 1, vec![0])]),
        );
        semantic
            .data_metadata
            .insert(sym("Box"), data(1, vec![ctor("MkBox", 2, vec![])]));
        // Shaped like `B`'s True, but its checked metadata is not trusted: an
        // unsupported constructor, or one carrying support evidence.
        let unsupported = ConstructorMetadata {
            lowerability: LowerabilityStatus::Unsupported {
                reason: "kernel recursive shapes disagree".to_string(),
            },
            ..ctor("UC", 0, vec![])
        };
        semantic
            .data_metadata
            .insert(sym("U"), data(0, vec![unsupported]));
        let evidence = ConstructorMetadata {
            support_evidence: vec![SupportEvidence {
                source_position: 0,
                direct_leaf: true,
            }],
            ..ctor("VC", 0, vec![])
        };
        semantic
            .data_metadata
            .insert(sym("V"), data(0, vec![evidence]));
        let head = |term: &Term| {
            let bytes = canonical_term_bytes(term, &table).unwrap();
            checked_type_whnf_head(&semantic, &bytes, &keep).unwrap()
        };
        let ty = Term::Type(Level::zero());
        let former = |name: &str| Term::IndFormer {
            id: id(name),
            level_args: Vec::new(),
        };
        let constructor = |name: &str| Term::Constructor {
            id: id(name),
            level_args: Vec::new(),
        };
        let app = |f: Term, a: Term| Term::App(Box::new(f), Box::new(a));
        let lam = |body: Term| Term::lam(ty.clone(), body);
        let elim = |family: &str, params: Vec<Term>, methods: Vec<Term>, scrut: Term| Term::Elim {
            fam: id(family),
            level_args: Vec::new(),
            params,
            motive: Box::new(lam(ty.clone())),
            methods,
            indices: Vec::new(),
            scrut: Box::new(scrut),
        };
        let x = || Some(CheckedTypeWhnfHead::Symbol(sym("X")));
        let non_scalar = || Some(CheckedTypeWhnfHead::NonScalar);
        let undecided = || Some(CheckedTypeWhnfHead::Undecided);
        let pi = || Term::pi(ty.clone(), ty.clone());
        let by_bool = |scrut: Term| elim("B", vec![], vec![former("X"), pi()], scrut);
        let by_nat = |suc: Term, scrut: Term| elim("N", vec![], vec![pi(), suc], scrut);
        let boxed = |method: Term| {
            let scrut = app(
                app(app(constructor("MkBox"), ty.clone()), former("X")),
                pi(),
            );
            elim("Box", vec![ty.clone()], vec![method], scrut)
        };
        let cases: Vec<(&str, Term, Option<CheckedTypeWhnfHead>)> = vec![
            // The allowed inventory: a Pi, either sort, and an unapplied lambda.
            ("pi", pi(), non_scalar()),
            ("type", ty.clone(), non_scalar()),
            ("omega", Term::Omega(Level::zero()), non_scalar()),
            ("unapplied lam", lam(Term::Var(0)), non_scalar()),
            // A closed match selects the method of its constructor.
            ("match True", by_bool(constructor("True")), x()),
            ("match False", by_bool(constructor("False")), non_scalar()),
            // Pending arguments follow the fields and hypotheses.
            (
                "match True applied",
                app(
                    elim(
                        "B",
                        vec![],
                        vec![lam(Term::Var(0)), pi()],
                        constructor("True"),
                    ),
                    former("X"),
                ),
                x(),
            ),
            // Parameters are dropped; the first field binds first.
            ("first field", boxed(lam(lam(Term::Var(1)))), x()),
            ("second field", boxed(lam(lam(Term::Var(0)))), non_scalar()),
            // The hypothesis binder follows the field; forcing it is undecided.
            (
                "suc ignores ih",
                by_nat(
                    lam(lam(former("X"))),
                    app(constructor("S"), constructor("Z")),
                ),
                x(),
            ),
            (
                "suc forces ih",
                by_nat(
                    lam(lam(Term::Var(0))),
                    app(constructor("S"), constructor("Z")),
                ),
                undecided(),
            ),
            // Not reducible here: an open scrutinee, an under-applied
            // constructor, a family without checked metadata, a stuck former.
            ("open match", by_bool(Term::Var(0)), undecided()),
            (
                "unsaturated suc",
                by_nat(lam(lam(former("X"))), constructor("S")),
                undecided(),
            ),
            (
                "no metadata",
                elim("Unknown", vec![], vec![former("X")], constructor("True")),
                undecided(),
            ),
            ("former scrutinee", by_bool(former("X")), undecided()),
            // Each would select the method `X` if its guard were absent.
            (
                "unsupported constructor",
                elim("U", vec![], vec![former("X")], constructor("UC")),
                undecided(),
            ),
            (
                "support evidence",
                elim("V", vec![], vec![former("X")], constructor("VC")),
                undecided(),
            ),
            (
                "method count",
                elim("B", vec![], vec![former("X")], constructor("True")),
                undecided(),
            ),
        ];
        for (label, term, expected) in cases {
            assert_eq!(head(&term), expected, "{label}");
        }

        // `(\x. x x) (\x. x x)` has no weak head: only the step fuel stops it.
        let omega = lam(app(Term::Var(0), Term::Var(0)));
        let bytes = canonical_term_bytes(&app(omega.clone(), omega), &table).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let (s, kp) = (semantic.clone(), keep.clone());
        std::thread::spawn(move || {
            let _ = sender.send(checked_type_whnf_head(&s, &bytes, &kp).unwrap());
        });
        let looping = receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("a non-terminating head must exhaust the step fuel within 30s");
        assert_eq!(looping, undecided(), "exhausted fuel");
    }

    #[test]
    fn quotient_encoding_consumes_and_scans_its_equivalence_child() {
        let table = StableSymbolTable::new();
        let mut out = CanonicalSink::new();
        let quot = Term::Quot(
            Box::new(Term::Type(Level::zero())),
            Box::new(Term::Type(Level::zero())),
            Box::new(Term::var(0)),
        );
        encode_term(&quot, &table, &mut out).expect("encode quotient");
        let bytes = out.finish();
        let mut cursor = CanonicalCursor::new(&bytes);
        skip_term(&mut cursor).expect("skip complete ternary quotient");
        assert_eq!(cursor.remaining(), 0);
        assert!(canonical_term_contains_free_var(&bytes, 0).unwrap());

        let mut out = CanonicalSink::new();
        let with_dependent_proof = Term::Quot(
            Box::new(Term::Type(Level::zero())),
            Box::new(Term::Type(Level::zero())),
            Box::new(Term::sigma(Term::Type(Level::zero()), Term::var(0))),
        );
        encode_term(&with_dependent_proof, &table, &mut out).expect("encode dependent proof");
        let bytes = out.finish();
        let mut cursor = CanonicalCursor::new(&bytes);
        assert!(term_has_dependent_sigma(&mut cursor).unwrap());
        assert_eq!(cursor.remaining(), 0);
    }

    /// Decode an `int_lit`-tagged canonical value back to its `BigInt`
    /// (`encode_term`'s `Term::IntLit` arm's exact inverse — length-prefixed
    /// `to_signed_bytes_be`, decoded via `from_signed_bytes_be`). Test-only:
    /// nothing in the shipped semantic view decoders consumes an `IntLit`
    /// yet (deciding what it MEANS to a checked-core-view consumer is a
    /// separate, later design question) — this exists solely to prove the
    /// syntactic round-trip itself is lossless, per the Architect's gate.
    fn decode_int_lit(cursor: &mut CanonicalCursor<'_>) -> Result<BigInt, String> {
        cursor.expect_tag("int_lit")?;
        let len = cursor.read_len()?;
        let bytes = cursor.read_exact(len)?;
        Ok(BigInt::from_signed_bytes_be(bytes))
    }

    /// `encode_term ∘ decode_int_lit = id` on `Term::IntLit` — the property
    /// that makes the serialization arm trustworthy, not just present. A
    /// wrong round-trip here would silently corrupt a literal's value on
    /// checked-core import (`Equal Int 5 5` reimporting as `Equal Int 5
    /// <other>`), which no other test in this WP would catch (the kernel
    /// tests never touch `checked_core.rs`; this file's own tests are the
    /// only place this specific encode/decode pair is exercised).
    #[test]
    fn int_lit_encode_decode_round_trips() {
        let table = StableSymbolTable::new();
        let values: Vec<BigInt> = vec![
            BigInt::from(0),
            BigInt::from(-1),
            BigInt::from(1),
            BigInt::from(5),
            BigInt::from(-123456789i64),
            BigInt::from(i64::MAX),
            BigInt::from(i64::MIN),
            "9".repeat(300).parse().unwrap(),
            format!("-{}", "1".repeat(300)).parse().unwrap(),
        ];
        for n in values {
            let mut out = CanonicalSink::new();
            encode_term(&Term::IntLit(n.clone()), &table, &mut out)
                .expect("encode_term must not fail on IntLit");
            let bytes = out.finish();

            let mut cursor = CanonicalCursor::new(&bytes);
            let decoded = decode_int_lit(&mut cursor).expect("decode_int_lit must not fail");
            assert_eq!(
                decoded, n,
                "round-trip must preserve the exact BigInt value"
            );
            assert_eq!(
                cursor.remaining(),
                0,
                "decode must consume exactly the bytes encode_term wrote, no more no less"
            );
        }
    }

    /// `skip_term` (the shared low-level cursor-advance primitive every
    /// other decoder builds on) must also consume exactly the `int_lit`
    /// payload's bytes — not too few (misparses whatever follows) and not
    /// too many (silently swallows sibling content in a larger term).
    #[test]
    fn int_lit_skip_term_consumes_exactly_its_own_bytes() {
        let table = StableSymbolTable::new();
        // Two IntLits back to back — skip_term on the first must land the
        // cursor exactly at the second's tag, not before or after it.
        let mut out = CanonicalSink::new();
        encode_term(&Term::IntLit(BigInt::from(42)), &table, &mut out).unwrap();
        let first_len = out.finish().len();
        let mut out = CanonicalSink::new();
        encode_term(&Term::IntLit(BigInt::from(42)), &table, &mut out).unwrap();
        encode_term(&Term::IntLit(BigInt::from(-7)), &table, &mut out).unwrap();
        let bytes = out.finish();

        let mut cursor = CanonicalCursor::new(&bytes);
        skip_term(&mut cursor).expect("skip_term must succeed on int_lit");
        assert_eq!(
            cursor.pos, first_len,
            "skip_term must stop exactly at the boundary between the two literals"
        );
        let second = decode_int_lit(&mut cursor).expect("second literal must decode cleanly");
        assert_eq!(second, BigInt::from(-7));
        assert_eq!(cursor.remaining(), 0);
    }

    // Durable invariant: each walker consumes a whole literal, but not the
    // following term, and reports no variable or dependent sigma in the leaf.
    fn assert_int_lit_walk(walk: impl Fn(&mut CanonicalCursor<'_>) -> Result<bool, String>) {
        let table = StableSymbolTable::new();
        for n in [BigInt::from(0), BigInt::from(-1) << 130] {
            let mut out = CanonicalSink::new();
            encode_term(&Term::IntLit(n), &table, &mut out).unwrap();
            let mut bytes = out.finish();
            let literal_len = bytes.len();
            assert!(walk(&mut CanonicalCursor::new(&bytes[..literal_len - 1])).is_err());

            let mut tail = CanonicalSink::new();
            encode_term(&Term::var(0), &table, &mut tail).unwrap();
            bytes.extend(tail.finish());
            let mut cursor = CanonicalCursor::new(&bytes);
            assert_eq!(walk(&mut cursor), Ok(false));
            assert_eq!(cursor.pos, literal_len);
        }
    }

    #[test]
    fn free_var_walk_consumes_int_lit_as_closed_leaf() {
        assert_int_lit_walk(|cursor| term_contains_free_var(cursor, 0));
    }

    #[test]
    fn dependent_sigma_walk_consumes_int_lit_as_non_sigma_leaf() {
        assert_int_lit_walk(term_has_dependent_sigma);
    }

    /// Source: `spec/30-surface/33-declarations.md` section 5, a class is the nested pair of
    /// its fields. Promise class: durable invariant. MEASURED: the pair that a type is found
    /// to be. CLAIMED: each argument stands in the place of its own binder, under the binders
    /// of the pair too. GAP: two parameters, and one name around another.
    #[test]
    fn a_pair_is_found_behind_a_name_with_arguments() {
        let ty = || Term::Type(Level::zero());
        let constant = |id| Term::Const {
            id: GlobalId(id),
            level_args: Vec::new(),
        };
        let call = |f, args: &[Term]| args.iter().cloned().fold(f, Term::app);
        let names = ["two", "turned", "opaque", "x", "y"].map(decl_symbol);
        let ids: Vec<_> = (1..).map(GlobalId).zip(names.iter().cloned()).collect();
        let table = table_many(&ids);
        // two = λa b. (_ : a) × b, and turned = λa b. two b a.
        let two = Term::sigma(Term::var(1), Term::var(1));
        let turned = call(constant(1), &[Term::var(0), Term::var(1)]);
        let mut semantic = CheckedCoreSemanticInputs::default();
        for (id, body) in [(1, two), (2, turned)] {
            let decl = Decl::Transparent {
                id: GlobalId(id),
                level_params: Vec::new(),
                ty: Term::pi(ty(), Term::pi(ty(), ty())),
                body: Term::lam(ty(), Term::lam(ty(), body)),
            };
            let bytes = canonical_decl_bytes(&decl, &table).unwrap();
            semantic
                .declarations
                .insert(names[id as usize - 1].clone(), bytes);
        }
        let bytes = |t: &Term| canonical_term_bytes(t, &table).unwrap();
        let found = |semantic: &CheckedCoreSemanticInputs, t: &Term| {
            structural_sigma_type(semantic, &bytes(t)).unwrap()
        };
        let (x, y) = (constant(4), constant(5));
        for (name, args, pair) in [
            (1, [x.clone(), y.clone()], Term::sigma(x.clone(), y.clone())),
            (2, [x.clone(), y.clone()], Term::sigma(y.clone(), x.clone())),
            // A variable of the type's own scope is one higher under the pair's binder.
            (
                1,
                [x.clone(), Term::var(0)],
                Term::sigma(x.clone(), Term::var(1)),
            ),
        ] {
            assert_eq!(
                found(&semantic, &call(constant(name), &args)),
                Some(bytes(&pair))
            );
        }
        // Too few arguments, a name without a body, and a variable are no pair.
        for t in [
            call(constant(1), &[x.clone()]),
            call(constant(3), &[x.clone(), y.clone()]),
            call(Term::var(0), &[x.clone(), y.clone()]),
        ] {
            assert_eq!(found(&semantic, &t), None);
        }
        // A level of the declaration is the one that the type gives.
        let level = |i| Level::Var(LevelVar(i));
        let sorted = |i| Term::sigma(Term::Type(level(i)), Term::Type(level(i)));
        let decl = Decl::Transparent {
            id: GlobalId(3),
            level_params: vec![LevelVar(7)],
            ty: Term::pi(ty(), ty()),
            body: Term::lam(ty(), sorted(7)),
        };
        semantic.declarations.insert(
            names[2].clone(),
            canonical_decl_bytes(&decl, &table).unwrap(),
        );
        let head = Term::Const {
            id: GlobalId(3),
            level_args: vec![level(9)],
        };
        assert_eq!(
            found(&semantic, &call(head, &[x.clone()])),
            Some(bytes(&sorted(9)))
        );
        // The names of its fields are the package's to give.
        let metadata = record_sigma_metadata(&names[3]);
        semantic
            .record_sigma_metadata
            .insert(names[0].clone(), metadata);
        assert_eq!(found(&semantic, &call(constant(1), &[x, y])), None);
    }

    /// LANG-NATIVE-PAIR-BEHIND-A-LET. Source: `spec/10-kernel/11-syntax.md` sections 2 and 5
    /// (de Bruijn indices, and substitution without capture). Promise class: durable
    /// invariant. MEASURED: the type of the next parameter of a variable that is called, and
    /// of a projection. CLAIMED: the type of a binder is lifted to the place of the call, so
    /// that `a` keeps its meaning there. GAP: one free variable.
    #[test]
    fn the_type_of_a_variable_that_is_called_stands_at_the_call() {
        let names = ["two", "int", "handler", "step"].map(decl_symbol);
        let ids: Vec<_> = (1..).map(GlobalId).zip(names.iter().cloned()).collect();
        let table = table_many(&ids);
        let constant = |id| Term::Const {
            id: GlobalId(id),
            level_args: Vec::new(),
        };
        let bytes = |t: &Term| canonical_term_bytes(t, &table).unwrap();
        let ty = || Term::Type(Level::zero());
        let int = || constant(2);
        let two = |a| Term::app(Term::app(constant(1), a), int());
        let handler = |a| Term::app(constant(3), a);
        let step = |a| Term::app(constant(4), a);
        // handler = λa. two a int → int, and step = λa. int → handler a.
        let mut semantic = CheckedCoreSemanticInputs::default();
        for (id, body) in [
            (3, Term::pi(two(Term::var(0)), int())),
            (4, Term::pi(int(), handler(Term::var(1)))),
        ] {
            let decl = Decl::Transparent {
                id: GlobalId(id),
                level_params: Vec::new(),
                ty: Term::pi(ty(), ty()),
                body: Term::lam(ty(), body),
            };
            let bytes = canonical_decl_bytes(&decl, &table).unwrap();
            let name = names[id as usize - 1].clone();
            semantic.declarations.insert(name, bytes);
        }
        // a : Type, f, and one binder more: at the call `a` is 2 and `f` is 1.
        for (binder, function) in [
            (Term::pi(two(Term::var(0)), int()), Term::var(1)),
            (
                Term::pi(int(), Term::pi(two(Term::var(1)), int())),
                Term::app(Term::var(1), Term::var(0)),
            ),
            (handler(Term::var(0)), Term::var(1)),
            (
                Term::pi(int(), handler(Term::var(1))),
                Term::app(Term::var(1), Term::var(0)),
            ),
            (step(Term::var(0)), Term::app(Term::var(1), Term::var(0))),
            (
                Term::sigma(int(), handler(Term::var(1))),
                Term::proj2(Term::var(1)),
            ),
        ] {
            let context = [bytes(&int()), bytes(&binder), bytes(&ty())];
            assert_eq!(
                pair_argument_expected_type(&semantic, &context, &bytes(&function)).unwrap(),
                Some(bytes(&two(Term::var(2)))),
                "{function:?}"
            );
        }
        // Too many arguments, and a variable that nothing binds, have no such type.
        for function in [Term::app(Term::var(0), Term::var(0)), Term::var(3)] {
            let context = [bytes(&int()), bytes(&int()), bytes(&ty())];
            assert_eq!(
                pair_argument_expected_type(&semantic, &context, &bytes(&function)).unwrap(),
                None,
                "{function:?}"
            );
        }
    }

    /// Promise class: durable invariant. A type of which a variable is the head, such as
    /// `f Int`, has no name at its head, and that is an answer and no malformed term.
    #[test]
    fn a_type_with_a_variable_at_its_head_has_no_head_symbol() {
        let table = table_many(&[(GlobalId(1), decl_symbol("x"))]);
        let x = Term::Const {
            id: GlobalId(1),
            level_args: Vec::new(),
        };
        let semantic = CheckedCoreSemanticInputs::default();
        for t in [
            Term::app(Term::var(0), x.clone()),
            Term::app(Term::app(Term::var(3), x.clone()), x.clone()),
        ] {
            let bytes = canonical_term_bytes(&t, &table).unwrap();
            assert_eq!(record_head_symbol_from_type(&bytes), Ok(None));
            assert_eq!(
                delivered_sort_kind(&semantic, SortScope::EMPTY, &bytes).unwrap(),
                None
            );
        }
        let bytes = canonical_term_bytes(&Term::app(x, Term::var(0)), &table).unwrap();
        assert_eq!(
            record_head_symbol_from_type(&bytes),
            Ok(Some(decl_symbol("x")))
        );
    }

    fn decl_symbol(name: &str) -> StableSymbol {
        StableSymbol::declaration("pkg", &["M"], name)
    }

    fn table(id: GlobalId, symbol: StableSymbol) -> StableSymbolTable {
        let mut table = StableSymbolTable::new();
        table.insert_global(id, symbol);
        table
    }

    fn table_many(entries: &[(GlobalId, StableSymbol)]) -> StableSymbolTable {
        let mut table = StableSymbolTable::new();
        for (id, symbol) in entries {
            table.insert_global(*id, symbol.clone());
        }
        table
    }

    fn body_view_header() -> CheckedCorePackageHeader {
        CheckedCorePackageHeader::v0(
            "checked-core-body-view-test",
            "ken-kernel:test",
            "docs/program/wp/NC13-checked-core-body-view.md",
            "spec/10-kernel/18a-primitive-registry.md:test",
            StableSymbol::new(SymbolNamespace::Module, vec!["body_view_pkg".to_string()]),
        )
    }

    fn body_view_package() -> (CheckedCorePackage, StableSymbol, StableSymbol) {
        let target = decl_symbol("target");
        let helper = decl_symbol("helper");
        let target_id = GlobalId(1);
        let helper_id = GlobalId(2);
        let table = table_many(&[(target_id, target.clone()), (helper_id, helper.clone())]);
        let ty = Term::Type(Level::zero());
        let helper_decl = Decl::Transparent {
            id: helper_id,
            level_params: Vec::new(),
            ty: ty.clone(),
            body: Term::Lam(Box::new(ty.clone()), Box::new(Term::Var(0))),
        };
        let target_decl = Decl::Transparent {
            id: target_id,
            level_params: Vec::new(),
            ty: ty.clone(),
            body: Term::Lam(
                Box::new(ty.clone()),
                Box::new(Term::Let {
                    ty: Box::new(ty),
                    val: Box::new(Term::App(
                        Box::new(Term::Const {
                            id: helper_id,
                            level_args: Vec::new(),
                        }),
                        Box::new(Term::Var(0)),
                    )),
                    body: Box::new(Term::Var(0)),
                }),
            ),
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic.symbols.insert(target.clone());
        semantic.symbols.insert(helper.clone());
        semantic
            .lowerability
            .insert(target.clone(), LowerabilityStatus::Supported);
        semantic
            .lowerability
            .insert(helper.clone(), LowerabilityStatus::Supported);
        semantic.declarations.insert(
            target.clone(),
            canonical_decl_bytes(&target_decl, &table).unwrap(),
        );
        semantic.declarations.insert(
            helper.clone(),
            canonical_decl_bytes(&helper_decl, &table).unwrap(),
        );
        let package = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, helper)
    }

    fn refresh_package_hashes(package: &mut CheckedCorePackage) {
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );
    }

    fn bool_data_symbols() -> (StableSymbol, StableSymbol, StableSymbol) {
        let bool_ty = decl_symbol("Bool");
        let false_ctor = StableSymbol::constructor(&bool_ty, "False");
        let true_ctor = StableSymbol::constructor(&bool_ty, "True");
        (bool_ty, false_ctor, true_ctor)
    }

    /// The shape of a motive with no binder around its match.
    fn closed_motive_shape(
        semantic: &CheckedCoreSemanticInputs,
        motive: &[u8],
        binders: usize,
    ) -> Result<Option<MotiveShape>, String> {
        inspect_non_dependent_motive(semantic, &[], motive, binders)
    }

    fn validate_closed_motive(
        semantic: &CheckedCoreSemanticInputs,
        owner: &StableSymbol,
        family: &StableSymbol,
        data: &DataMetadata,
        motive: &[u8],
    ) -> Result<bool, CheckedCoreBodyViewError> {
        let shape = closed_motive_shape(semantic, motive, data.index_count + 1).unwrap();
        validate_supported_match_motive(semantic, owner, family, shape)
    }

    fn constant_type_motive(scrut_ty: Term, ret_ty: Term) -> Term {
        Term::Ascript(
            Box::new(Term::lam(scrut_ty.clone(), ret_ty)),
            Box::new(Term::pi(scrut_ty, Term::ty(Level::zero()))),
        )
    }

    fn proof_only_motive(scrut_ty: Term) -> Term {
        Term::Ascript(
            Box::new(Term::lam(scrut_ty.clone(), Term::Omega(Level::zero()))),
            Box::new(Term::pi(scrut_ty, Term::Omega(Level::zero()))),
        )
    }

    #[test]
    fn delivered_motive_sort_reads_declared_head_and_owner_type() {
        let owner = decl_symbol("owner");
        let head = decl_symbol("Head");
        let table = table_many(&[(GlobalId(1), owner.clone()), (GlobalId(2), head.clone())]);
        let ty = Term::Type(Level::zero());
        let proposition = Term::Eq(
            Box::new(ty.clone()),
            Box::new(ty.clone()),
            Box::new(ty.clone()),
        );
        let mut semantic = CheckedCoreSemanticInputs::default();
        let head_decl = Decl::Opaque {
            id: GlobalId(2),
            name: "Head".to_string(),
            level_params: Vec::new(),
            ty: Term::pi(ty.clone(), Term::Omega(Level::zero())),
        };
        semantic.declarations.insert(
            head.clone(),
            canonical_decl_bytes(&head_decl, &table).unwrap(),
        );
        let bare_head = Term::Const {
            id: GlobalId(2),
            level_args: Vec::new(),
        };
        assert_eq!(
            delivered_sort_kind(
                &semantic,
                SortScope::EMPTY,
                &canonical_term_bytes(&bare_head, &table).unwrap()
            )
            .unwrap(),
            None,
            "the unapplied head still has a Pi type, not an Omega result"
        );
        let result = Term::App(Box::new(bare_head), Box::new(ty.clone()));
        let motive = Term::lam(ty.clone(), result.clone());
        let bytes = canonical_term_bytes(&motive, &table).unwrap();
        assert_eq!(
            closed_motive_shape(&semantic, &bytes, 1).unwrap(),
            Some(MotiveShape::ProofOnly)
        );
        let owner_decl = Decl::Opaque {
            id: GlobalId(1),
            name: "owner".to_string(),
            level_params: Vec::new(),
            ty: proposition,
        };
        semantic.declarations.insert(
            owner.clone(),
            canonical_decl_bytes(&owner_decl, &table).unwrap(),
        );
        assert_eq!(
            validate_closed_motive(
                &semantic,
                &owner,
                &head,
                &DataMetadata {
                    parameter_count: 0,
                    index_count: 0,
                    constructors: Vec::new(),
                    eliminator: LowerabilityStatus::Supported,
                    lowerability: LowerabilityStatus::Supported,
                },
                &bytes,
            ),
            Ok(true)
        );
        semantic.declarations.remove(&head);
        assert_eq!(
            closed_motive_shape(&semantic, &bytes, 1).unwrap(),
            None,
            "a missing delivered head may not be supplied by producer metadata"
        );

        let dependent_type = Term::lam(
            ty.clone(),
            Term::pi(Term::Var(0), Term::Type(Level::zero())),
        );
        assert_eq!(
            closed_motive_shape(
                &semantic,
                &canonical_term_bytes(&dependent_type, &table).unwrap(),
                1,
            )
            .unwrap(),
            // A dependent Pi with a constant codomain is only a candidate:
            // the checked per-method plan must prove its binder is erased.
            Some(MotiveShape::Convoyed)
        );
        assert_eq!(
            given_arguments::of_motive(
                &semantic,
                &[],
                &canonical_term_bytes(&dependent_type, &table).unwrap(),
                1,
            )
            .unwrap(),
            None,
            "an argument whose sort can't be read is not taken for a proof"
        );
        let sigma = Term::Sigma(Box::new(ty), Box::new(result));
        assert_eq!(
            delivered_sort_kind(
                &semantic,
                SortScope::EMPTY,
                &canonical_term_bytes(&sigma, &table).unwrap()
            )
            .unwrap(),
            None,
            "a Sigma with an unreadable component must not default to Type"
        );
    }

    #[test]
    fn delivered_prop_alias_in_sort_position_admits_only_delivered_proofs() {
        let owner = decl_symbol("alias_proof_owner");
        let prop = decl_symbol("P");
        let non_sort = decl_symbol("Q");
        let nat = decl_symbol("Nat");
        let head = decl_symbol("H");
        let table = table_many(&[
            (GlobalId(1), owner.clone()),
            (GlobalId(2), prop.clone()),
            (GlobalId(3), non_sort.clone()),
            (GlobalId(4), nat.clone()),
            (GlobalId(5), head.clone()),
        ]);
        let d = Term::Type(Level::zero());
        let constant = |id| Term::Const {
            id,
            level_args: Vec::new(),
        };
        let alias_decl = |id, body| Decl::Transparent {
            id,
            level_params: Vec::new(),
            ty: Term::Type(Level::suc(Level::zero())),
            body,
        };
        let head_decl = |sort| Decl::Opaque {
            id: GlobalId(5),
            name: "H".to_string(),
            level_params: Vec::new(),
            ty: Term::pi(d.clone(), sort),
        };
        let motive = |sort| {
            Term::Ascript(
                Box::new(Term::lam(
                    d.clone(),
                    Term::App(Box::new(constant(GlobalId(5))), Box::new(Term::Var(0))),
                )),
                Box::new(Term::pi(d.clone(), sort)),
            )
        };
        let encode = |term: &Term| canonical_term_bytes(term, &table).unwrap();
        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic.declarations.insert(
            prop.clone(),
            canonical_decl_bytes(&alias_decl(GlobalId(2), Term::Omega(Level::zero())), &table)
                .unwrap(),
        );
        semantic.declarations.insert(
            head.clone(),
            canonical_decl_bytes(&head_decl(constant(GlobalId(2))), &table).unwrap(),
        );
        semantic.declarations.insert(
            owner.clone(),
            canonical_decl_bytes(
                &Decl::Opaque {
                    id: GlobalId(1),
                    name: "alias_proof_owner".to_string(),
                    level_params: Vec::new(),
                    ty: Term::pi(
                        d.clone(),
                        Term::App(Box::new(constant(GlobalId(5))), Box::new(Term::Var(0))),
                    ),
                },
                &table,
            )
            .unwrap(),
        );
        let prop_motive = encode(&motive(constant(GlobalId(2))));
        assert_eq!(
            closed_motive_shape(&semantic, &prop_motive, 1).unwrap(),
            Some(MotiveShape::ProofOnly)
        );
        let data = DataMetadata {
            parameter_count: 0,
            index_count: 0,
            constructors: Vec::new(),
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        };
        assert_eq!(
            validate_closed_motive(&semantic, &owner, &head, &data, &prop_motive),
            Ok(true),
            "the proof owner's own declared type must also resolve the alias"
        );

        semantic.declarations.insert(
            nat.clone(),
            canonical_decl_bytes(
                &Decl::Opaque {
                    id: GlobalId(4),
                    name: "Nat".to_string(),
                    level_params: Vec::new(),
                    ty: d.clone(),
                },
                &table,
            )
            .unwrap(),
        );
        semantic.declarations.insert(
            non_sort,
            canonical_decl_bytes(&alias_decl(GlobalId(3), constant(GlobalId(4))), &table).unwrap(),
        );
        semantic.declarations.insert(
            head.clone(),
            canonical_decl_bytes(&head_decl(constant(GlobalId(3))), &table).unwrap(),
        );
        assert_eq!(
            closed_motive_shape(&semantic, &encode(&motive(constant(GlobalId(3)))), 1).unwrap(),
            None,
            "a transparent alias to a non-sort must fail closed"
        );
        semantic.declarations.insert(
            head.clone(),
            canonical_decl_bytes(&head_decl(constant(GlobalId(2))), &table).unwrap(),
        );
        semantic.declarations.remove(&prop);
        assert_eq!(
            closed_motive_shape(&semantic, &prop_motive, 1).unwrap(),
            None,
            "a missing delivered Prop declaration cannot be supplied by metadata"
        );
        // The reader's None must reach the actual admission boundary as a
        // named refusal, not become Ok(true). This is the missing-delivery
        // neighbour of the same motive and proof owner admitted above.
        assert_eq!(
            validate_closed_motive(&semantic, &owner, &head, &data, &prop_motive),
            Err(CheckedCoreBodyViewError::UnreadableMatchMotiveSort {
                symbol: owner.clone(),
                family: head.clone(),
            }),
        );
    }

    /// Durable source-derived proof pin (`14-inductive.md` §3 Ω-motive and
    /// `46-checked-core-package.md` §1.2 checked body views): the prelude
    /// theorem's result type depends on `TransferCount` through `Prop`.
    /// Unlike the synthetic alias reader pin, this reaches the full delivered
    /// native package of an elaborated host program and the admission fan-in.
    #[test]
    fn elaborated_transfer_count_proof_motive_is_admitted_as_proof_only() {
        // This is baseline provisioning, not a regression repair: analogous
        // native preparation measured 3,936 KiB resident on a fixed 256 MiB
        // Builder stack, leaving 258,208 KiB numeric headroom.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(|| {
                let source = "program capabilities FS ReadOnly\n\
                    import Capability.Process.Exit (host_pure)\n\
                    proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)\n\
                      : HostIO ReadOnly ExitCode visits [FS] = host_pure ReadOnly ExitCode ExitCode.Success";
                let package_name = "rt_motive_prelude_proof";
                let preparation = crate::compiler_driver::prepare_native_program_sources(
                    package_name,
                    vec![crate::compiler_driver::CompilerSource::new("src/main.ken", source)
                        .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                            .join("../../catalog/packages")])],
                )
                .expect("a host program delivers its checked prelude declarations");
                let semantic = &preparation.checked_package_for_test().artifact.semantic;
                let owner = StableSymbol::declaration(package_name, &[], "transfer_count_positive");
                let mut declaration = CanonicalCursor::new(
                    semantic
                        .declarations
                        .get(&owner)
                        .expect("prelude theorem is delivered"),
                );
                declaration.expect_tag("transparent").unwrap();
                assert_eq!(decode_stable_symbol(&mut declaration).unwrap(), owner);
                decode_level_params(&mut declaration).unwrap();
                let owner_type = capture_canonical_term(&mut declaration).unwrap();
                assert_eq!(
                    delivered_sort_kind(semantic, SortScope::EMPTY, &owner_type).unwrap(),
                    Some(SortKind::Omega),
                    "the prelude theorem's delivered declared type is proof-sorted"
                );
                let body = capture_canonical_term(&mut declaration).unwrap();
                assert_eq!(declaration.remaining(), 0);
                let mut lambda = CanonicalCursor::new(&body);
                lambda.expect_tag("lam").unwrap();
                skip_term(&mut lambda).unwrap();
                let match_term = capture_canonical_term(&mut lambda).unwrap();
                assert_eq!(lambda.remaining(), 0);
                let mut eliminator = CanonicalCursor::new(&match_term);
                eliminator.expect_tag("elim").unwrap();
                let family = decode_stable_symbol(&mut eliminator).unwrap();
                assert!(family
                    .components
                    .last()
                    .is_some_and(|name| name == "TransferCount"));
                skip_levels(&mut eliminator).unwrap();
                skip_terms(&mut eliminator).unwrap();
                let motive = capture_canonical_term(&mut eliminator).unwrap();
                assert_eq!(
                    closed_motive_shape(semantic, &motive, 1).unwrap(),
                    Some(MotiveShape::ProofOnly),
                    "the prelude's elaborated dependent proof motive takes ProofOnly"
                );
                let mut ascription = CanonicalCursor::new(&motive);
                ascription.expect_tag("ascript").unwrap();
                ascription.expect_tag("lam").unwrap();
                skip_term(&mut ascription).unwrap();
                let motive_body = capture_canonical_term(&mut ascription).unwrap();
                assert!(canonical_term_contains_free_var(&motive_body, 0).unwrap());
                assert_eq!(
                    validate_closed_motive(
                        semantic,
                        &owner,
                        &family,
                        semantic
                            .data_metadata
                            .get(&family)
                            .expect("family is delivered"),
                        &motive,
                    ),
                    Ok(true),
                    "proof-sorted dependent motive is admitted in its proof owner"
                );
            })
            .expect("spawn stated-stack checked-prelude worker")
            .join()
            .expect("checked-prelude worker must complete");
    }

    fn data_match_package() -> (CheckedCorePackage, StableSymbol, StableSymbol, StableSymbol) {
        let target = decl_symbol("target_data_match");
        let target_id = GlobalId(1);
        let bool_id = GlobalId(10);
        let false_id = GlobalId(11);
        let true_id = GlobalId(12);
        let (bool_ty, false_ctor, true_ctor) = bool_data_symbols();
        let table = table_many(&[
            (target_id, target.clone()),
            (bool_id, bool_ty.clone()),
            (false_id, false_ctor.clone()),
            (true_id, true_ctor.clone()),
        ]);
        let scrut_ty = Term::IndFormer {
            id: bool_id,
            level_args: Vec::new(),
        };
        let match_body = Term::Elim {
            fam: bool_id,
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(constant_type_motive(
                scrut_ty.clone(),
                Term::Type(Level::zero()),
            )),
            methods: vec![
                Term::Constructor {
                    id: false_id,
                    level_args: Vec::new(),
                },
                Term::Constructor {
                    id: true_id,
                    level_args: Vec::new(),
                },
            ],
            indices: Vec::new(),
            scrut: Box::new(Term::Constructor {
                id: true_id,
                level_args: Vec::new(),
            }),
        };
        let decl = Decl::Transparent {
            id: target_id,
            level_params: Vec::new(),
            ty: scrut_ty,
            body: match_body,
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [&target, &bool_ty, &false_ctor, &true_ctor] {
            semantic.symbols.insert(symbol.clone());
            semantic
                .lowerability
                .insert(symbol.clone(), LowerabilityStatus::Supported);
        }
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic.data_metadata.insert(
            bool_ty.clone(),
            DataMetadata {
                parameter_count: 0,
                index_count: 0,
                constructors: vec![
                    ConstructorMetadata {
                        symbol: false_ctor.clone(),
                        argument_count: 0,
                        target_index_count: 0,
                        recursive_positions: Vec::new(),
                        lifted_ih_positions: Vec::new(),
                        binder_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        lowerability: LowerabilityStatus::Supported,
                    },
                    ConstructorMetadata {
                        symbol: true_ctor.clone(),
                        argument_count: 0,
                        target_index_count: 0,
                        recursive_positions: Vec::new(),
                        lifted_ih_positions: Vec::new(),
                        binder_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        lowerability: LowerabilityStatus::Supported,
                    },
                ],
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        let package = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, false_ctor, true_ctor)
    }

    fn record_sigma_symbols() -> (StableSymbol, StableSymbol, StableSymbol) {
        (
            decl_symbol("RecordPayload"),
            decl_symbol("RuntimePayload"),
            decl_symbol("record_value"),
        )
    }

    fn record_sigma_metadata(payload: &StableSymbol) -> RecordSigmaMetadata {
        RecordSigmaMetadata {
            kind: RecordSigmaKind::Record,
            fields: vec![
                FieldMetadata {
                    name: "runtime_payload".to_string(),
                    ty: payload.clone(),
                    runtime: RuntimeFieldStatus::Runtime,
                },
                FieldMetadata {
                    name: "law_payload".to_string(),
                    ty: payload.clone(),
                    runtime: RuntimeFieldStatus::ErasedLaw,
                },
                FieldMetadata {
                    name: "proof_payload".to_string(),
                    ty: payload.clone(),
                    runtime: RuntimeFieldStatus::ErasedProof,
                },
            ],
            lowerability: LowerabilityStatus::Supported,
        }
    }

    fn record_sigma_table(
        record: StableSymbol,
        payload: StableSymbol,
        target: StableSymbol,
    ) -> StableSymbolTable {
        table_many(&[
            (GlobalId(1), target),
            (GlobalId(10), record),
            (GlobalId(11), payload),
        ])
    }

    fn record_type() -> Term {
        Term::Const {
            id: GlobalId(10),
            level_args: Vec::new(),
        }
    }

    fn payload_type() -> Term {
        Term::Const {
            id: GlobalId(11),
            level_args: Vec::new(),
        }
    }

    fn record_pair_body() -> Term {
        Term::Pair(
            Box::new(Term::Var(0)),
            Box::new(Term::Pair(
                Box::new(Term::Type(Level::zero())),
                Box::new(Term::Pair(
                    Box::new(Term::Omega(Level::zero())),
                    Box::new(Term::Type(Level::zero())),
                )),
            )),
        )
    }

    fn record_sigma_package() -> (CheckedCorePackage, StableSymbol, StableSymbol) {
        let (record, payload, target) = record_sigma_symbols();
        let table = record_sigma_table(record.clone(), payload.clone(), target.clone());
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::pi(payload_type(), record_type()),
            body: Term::Lam(Box::new(payload_type()), Box::new(record_pair_body())),
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [&target, &record, &payload] {
            semantic.symbols.insert(symbol.clone());
            semantic
                .lowerability
                .insert(symbol.clone(), LowerabilityStatus::Supported);
        }
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic
            .record_sigma_metadata
            .insert(record.clone(), record_sigma_metadata(&payload));
        let package = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, record)
    }

    fn primitive_symbols() -> (StableSymbol, StableSymbol, StableSymbol) {
        (
            decl_symbol("primitive_target"),
            StableSymbol::primitive("lit_int_2"),
            StableSymbol::primitive("add_int"),
        )
    }

    fn primitive_table(
        target: StableSymbol,
        literal: StableSymbol,
        add: StableSymbol,
    ) -> StableSymbolTable {
        table_many(&[
            (GlobalId(1), target),
            (GlobalId(40), literal),
            (GlobalId(41), add),
        ])
    }

    fn primitive_application_body() -> Term {
        Term::App(
            Box::new(Term::App(
                Box::new(Term::Const {
                    id: GlobalId(41),
                    level_args: Vec::new(),
                }),
                Box::new(Term::Const {
                    id: GlobalId(40),
                    level_args: Vec::new(),
                }),
            )),
            Box::new(Term::Const {
                id: GlobalId(40),
                level_args: Vec::new(),
            }),
        )
    }

    fn primitive_body_view_package(
    ) -> (CheckedCorePackage, StableSymbol, StableSymbol, StableSymbol) {
        let (target, literal, add) = primitive_symbols();
        let table = primitive_table(target.clone(), literal.clone(), add.clone());
        let ty = Term::Type(Level::zero());
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: ty.clone(),
            body: primitive_application_body(),
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [&target, &literal, &add] {
            semantic.symbols.insert(symbol.clone());
            semantic
                .lowerability
                .insert(symbol.clone(), LowerabilityStatus::Supported);
        }
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic
            .primitive_refs
            .insert(literal.clone(), "primitive-registry:lit_int_2".to_string());
        semantic.primitive_metadata.insert(
            literal.clone(),
            PrimitiveMetadata {
                registry_symbol: "lit_int_2".to_string(),
                reduction: PrimitiveReductionMetadata::Literal,
                partiality: PartialityMetadata::Total,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        semantic
            .primitive_refs
            .insert(add.clone(), "primitive-registry:add_int".to_string());
        semantic.primitive_metadata.insert(
            add.clone(),
            PrimitiveMetadata {
                registry_symbol: "add_int".to_string(),
                reduction: PrimitiveReductionMetadata::Op,
                partiality: PartialityMetadata::Total,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        let package = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, literal, add)
    }

    fn recursive_body_view_package() -> (CheckedCorePackage, StableSymbol, StableSymbol) {
        let target = decl_symbol("recursive_target");
        let group = decl_symbol("recursive_target.group");
        let table = table(GlobalId(1), target.clone());
        let ty = Term::Type(Level::zero());
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: ty.clone(),
            body: Term::Const {
                id: GlobalId(1),
                level_args: Vec::new(),
            },
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [&target, &group] {
            semantic.symbols.insert(symbol.clone());
            semantic
                .lowerability
                .insert(symbol.clone(), LowerabilityStatus::Supported);
        }
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic.recursion_metadata.insert(
            group.clone(),
            RecursionMetadata {
                group_members: vec![target.clone()],
                admission: RecursionAdmission::AcceptedStructural,
                scc_index: 0,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        let package = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, group)
    }

    fn imported_body_view_package() -> (CheckedCorePackage, StableSymbol, StableSymbol, StableSymbol)
    {
        let target = decl_symbol("importing_target");
        let imported = StableSymbol::declaration("dependency-fixture", &["Dep"], "dep_value");
        let dependency = StableSymbol::new(
            SymbolNamespace::Dependency,
            vec!["dependency-fixture".to_string(), "checked-core".to_string()],
        );
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(90), imported.clone()),
        ]);
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::Type(Level::zero()),
            body: Term::Const {
                id: GlobalId(90),
                level_args: Vec::new(),
            },
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [&target, &imported, &dependency] {
            semantic.symbols.insert(symbol.clone());
        }
        for symbol in [&target, &imported] {
            semantic
                .lowerability
                .insert(symbol.clone(), LowerabilityStatus::Supported);
        }
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic
            .dependency_semantic_hashes
            .insert(dependency.clone(), "sha256:dependency-body".to_string());
        semantic
            .dependency_declaration_refs
            .insert(imported.clone(), dependency.clone());
        let mut header = body_view_header();
        header.dependency_semantic_hashes = semantic.dependency_semantic_hashes.clone();
        let package = emit_checked_core_package(
            header,
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, imported, dependency)
    }

    fn dictionary_body_view_package(
    ) -> (CheckedCorePackage, StableSymbol, StableSymbol, StableSymbol) {
        let target = decl_symbol("dictionary_target");
        let helper = decl_symbol("dictionary_eq_field");
        let dictionary = decl_symbol("EqBoolDict");
        let class = decl_symbol("Eq");
        let head = decl_symbol("Bool");
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(2), helper.clone()),
            (GlobalId(10), dictionary.clone()),
        ]);
        let ty = Term::Type(Level::zero());
        let helper_decl = Decl::Transparent {
            id: GlobalId(2),
            level_params: Vec::new(),
            ty: ty.clone(),
            body: Term::Lam(Box::new(ty.clone()), Box::new(Term::Var(0))),
        };
        let target_decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::Const {
                id: GlobalId(10),
                level_args: Vec::new(),
            },
            body: Term::Pair(
                Box::new(Term::Const {
                    id: GlobalId(2),
                    level_args: Vec::new(),
                }),
                Box::new(Term::Pair(
                    Box::new(Term::Omega(Level::zero())),
                    Box::new(Term::Type(Level::zero())),
                )),
            ),
        };

        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [&target, &helper, &dictionary, &class, &head] {
            semantic.symbols.insert(symbol.clone());
        }
        for symbol in [&target, &helper, &dictionary] {
            semantic
                .lowerability
                .insert(symbol.clone(), LowerabilityStatus::Supported);
        }
        semantic.declarations.insert(
            target.clone(),
            canonical_decl_bytes(&target_decl, &table).unwrap(),
        );
        semantic.declarations.insert(
            helper.clone(),
            canonical_decl_bytes(&helper_decl, &table).unwrap(),
        );
        semantic.class_instance_metadata.insert(
            dictionary.clone(),
            ClassInstanceMetadata {
                kind: ClassInstanceKind::Dictionary,
                class_symbol: Some(class),
                dictionary_symbol: Some(dictionary.clone()),
                head_symbol: Some(head),
                field_order: vec!["eq".to_string(), "law".to_string()],
                runtime_fields: BTreeSet::from(["eq".to_string()]),
                law_fields: BTreeSet::from(["law".to_string()]),
                lowerability: LowerabilityStatus::Supported,
            },
        );
        let package = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();
        (package, target, helper, dictionary)
    }

    fn replace_body(
        package: &mut CheckedCorePackage,
        target: &StableSymbol,
        body: Term,
        table: &StableSymbolTable,
    ) {
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::Type(Level::zero()),
            body,
        };
        package
            .artifact
            .semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, table).unwrap());
        refresh_package_hashes(package);
    }

    fn body_view_selection(
        package: &CheckedCorePackage,
        target: StableSymbol,
        reachable_declarations: BTreeSet<StableSymbol>,
    ) -> CheckedCoreBodyViewSelection {
        CheckedCoreBodyViewSelection {
            package_identity: package.header.package_identity.clone(),
            package_core_semantic_hash: package.core_semantic_hash,
            package_artifact_hash: package.artifact_hash,
            target_symbol: target,
            reachable_declarations,
            external_symbols: BTreeSet::new(),
            dependency_semantic_hashes: package
                .artifact
                .semantic
                .dependency_semantic_hashes
                .clone(),
        }
    }

    #[test]
    fn global_id_drift_does_not_enter_canonical_term_identity() {
        let symbol = decl_symbol("f");
        let bytes_a = canonical_term_bytes(
            &Term::Const {
                id: GlobalId(7),
                level_args: Vec::new(),
            },
            &table(GlobalId(7), symbol.clone()),
        )
        .unwrap();
        let bytes_b = canonical_term_bytes(
            &Term::Const {
                id: GlobalId(99),
                level_args: Vec::new(),
            },
            &table(GlobalId(99), symbol),
        )
        .unwrap();

        assert_eq!(
            bytes_a, bytes_b,
            "canonical term references must use stable symbols, not GlobalId allocation order"
        );
    }

    #[test]
    fn missing_stable_symbol_rejects_instead_of_serializing_local_id() {
        let err = canonical_term_bytes(
            &Term::Const {
                id: GlobalId(42),
                level_args: Vec::new(),
            },
            &StableSymbolTable::new(),
        )
        .unwrap_err();

        assert_eq!(
            err,
            CanonicalEncodingError::MissingStableSymbol(GlobalId(42)),
            "a producer-local GlobalId without a stable binding is not a package identity"
        );
    }

    #[test]
    fn level_encoding_uses_semilattice_normal_form() {
        let u0 = Level::Var(LevelVar(0));
        let u1 = Level::Var(LevelVar(1));
        let left = u0.clone().max(u1.clone()).max(u0.clone());
        let right = u1.max(u0);

        assert_eq!(
            canonical_level_bytes(&left),
            canonical_level_bytes(&right),
            "level max order and duplication must not perturb semantic hashes"
        );
    }

    #[test]
    fn primitive_identity_is_registry_symbol_not_primitive_global_id() {
        let ty = Term::Type(Level::zero());
        let decl_a = Decl::Primitive {
            id: GlobalId(11),
            level_params: Vec::new(),
            ty: ty.clone(),
            reduction: PrimReduction::Op { symbol: "add_int" },
        };
        let decl_b = Decl::Primitive {
            id: GlobalId(77),
            level_params: Vec::new(),
            ty,
            reduction: PrimReduction::Op { symbol: "add_int" },
        };
        let stable = StableSymbol::primitive("add_int");

        assert_eq!(
            canonical_decl_bytes(&decl_a, &table(GlobalId(11), stable.clone())).unwrap(),
            canonical_decl_bytes(&decl_b, &table(GlobalId(77), stable)).unwrap(),
            "primitive GlobalId drift must not change canonical primitive identity"
        );
    }

    #[test]
    fn body_view_recovers_target_and_reachable_declaration_bodies() {
        let (package, target, helper) = body_view_package();
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper.clone()]),
        );

        let view = checked_core_body_view_for_selection(&package, &selection).unwrap();

        assert_eq!(view.package_identity, package.header.package_identity);
        assert_eq!(view.package_core_semantic_hash, package.core_semantic_hash);
        assert_eq!(view.package_artifact_hash, package.artifact_hash);
        assert_eq!(view.target_symbol, target);
        assert!(
            view.declarations.contains_key(&helper),
            "reachable declaration body must be recovered from package bytes"
        );
        let target_body = &view.declarations[&view.target_symbol].body;
        match target_body {
            CheckedCoreBodyTerm::Lambda { body, .. } => match body.as_ref() {
                CheckedCoreBodyTerm::Let { value, body, .. } => {
                    match value.as_ref() {
                        CheckedCoreBodyTerm::Application { function, argument } => {
                            assert_eq!(
                                function.as_ref(),
                                &CheckedCoreBodyTerm::DirectDeclarationCall {
                                    symbol: helper,
                                    level_args: Vec::new(),
                                }
                            );
                            assert_eq!(
                                argument.as_ref(),
                                &CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }
                            );
                        }
                        other => panic!("expected helper application, got {other:?}"),
                    }
                    assert_eq!(
                        body.as_ref(),
                        &CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }
                    );
                }
                other => panic!("expected let body, got {other:?}"),
            },
            other => panic!("expected lambda body, got {other:?}"),
        }
    }

    /// Durable invariant: the semantic body view preserves every Ken `Int`
    /// value accepted by the canonical checked-core encoding, including values
    /// outside the native `i64` range.
    #[test]
    fn body_view_preserves_arbitrary_precision_integer_literals() {
        let (mut package, target, _helper) = body_view_package();
        let value = BigInt::from(u64::MAX);
        replace_body(
            &mut package,
            &target,
            Term::IntLit(value.clone()),
            &table(GlobalId(1), target.clone()),
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let view = checked_core_declaration_body_view(&package, &selection, &target)
            .expect("an arbitrary-precision Int literal has a checked runtime body view");

        assert_eq!(
            view.body,
            CheckedCoreBodyTerm::IntegerLiteral { value },
            "the semantic view must not narrow the canonical BigInt payload"
        );
    }

    #[test]
    fn body_view_recovers_package_bound_primitive_literal_and_application() {
        let (package, target, literal, add) = primitive_body_view_package();
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::PrimitiveApplication(application) = view.body else {
            panic!("expected package-derived primitive application view");
        };
        assert_eq!(application.primitive.symbol, add);
        assert_eq!(application.primitive.registry_symbol, "add_int");
        assert_eq!(
            application.primitive.reduction,
            PrimitiveReductionMetadata::Op
        );
        assert_eq!(application.primitive.partiality, PartialityMetadata::Total);
        assert_eq!(
            application.primitive.lowerability,
            LowerabilityStatus::Supported
        );
        assert_eq!(application.arguments.len(), 2);
        for argument in application.arguments {
            let CheckedCoreBodyTerm::PrimitiveLiteral(literal_view) = argument else {
                panic!("expected primitive literal argument");
            };
            assert_eq!(literal_view.symbol, literal);
            assert_eq!(literal_view.registry_symbol, "lit_int_2");
            assert_eq!(literal_view.reduction, PrimitiveReductionMetadata::Literal);
            assert_eq!(literal_view.partiality, PartialityMetadata::Total);
            assert_eq!(literal_view.lowerability, LowerabilityStatus::Supported);
        }
    }

    #[test]
    fn body_view_recovers_recursive_imported_and_dictionary_package_seams() {
        let (package, target, group) = recursive_body_view_package();
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::RecursiveDeclarationCall(recursive) = view.body else {
            panic!("expected package-derived recursive declaration call view");
        };
        assert_eq!(recursive.symbol, target);
        assert_eq!(recursive.group_symbol, group);
        assert_eq!(recursive.group_members, vec![recursive.symbol.clone()]);
        assert_eq!(recursive.admission, RecursionAdmission::AcceptedStructural);
        assert_eq!(recursive.lowerability, LowerabilityStatus::Supported);

        let (package, target, imported, dependency) = imported_body_view_package();
        let mut selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));
        selection.external_symbols.insert(imported.clone());
        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::ImportedDeclarationCall(import_view) = view.body else {
            panic!("expected package-derived imported declaration call view");
        };
        assert_eq!(import_view.symbol, imported);
        assert_eq!(import_view.dependency, dependency);
        assert_eq!(
            import_view.dependency_semantic_hash,
            "sha256:dependency-body"
        );

        let (package, target, helper, dictionary) = dictionary_body_view_package();
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper.clone()]),
        );
        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::DictionaryConstruction(dictionary_view) = view.body else {
            panic!("expected package-derived dictionary construction view");
        };
        assert_eq!(dictionary_view.dictionary.symbol, dictionary);
        assert_eq!(dictionary_view.dictionary.fields.len(), 2);
        assert_eq!(
            dictionary_view.dictionary.fields[0].runtime,
            DictionaryFieldRuntimeStatus::Runtime
        );
        assert_eq!(
            dictionary_view.dictionary.fields[1].runtime,
            DictionaryFieldRuntimeStatus::ErasedLawProof
        );
        match &dictionary_view.fields[0] {
            CheckedCoreDictionaryFieldValue::Runtime { field, value } => {
                assert_eq!(field.name, "eq");
                assert_eq!(
                    value.as_ref(),
                    &CheckedCoreBodyTerm::DirectDeclarationCall {
                        symbol: helper,
                        level_args: Vec::new(),
                    }
                );
            }
            other => panic!("expected runtime dictionary field, got {other:?}"),
        }
        match &dictionary_view.fields[1] {
            CheckedCoreDictionaryFieldValue::Erased { field, term } => {
                assert_eq!(field.name, "law");
                assert!(
                    !term.is_empty(),
                    "erased law/proof dictionary field must remain report-visible bytes"
                );
            }
            other => panic!("expected erased dictionary law field, got {other:?}"),
        }
    }

    #[test]
    fn body_view_rejects_unsupported_recursive_shape() {
        let (mut package, target, group) = recursive_body_view_package();
        package
            .artifact
            .semantic
            .recursion_metadata
            .get_mut(&group)
            .unwrap()
            .admission = RecursionAdmission::Rejected;
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnsupportedRecursiveShape { .. }
        ));
        assert_eq!(err.lane(), "unsupported_recursive_shape");
    }

    #[test]
    fn body_view_rejects_stale_or_missing_dependency_identity() {
        let (package, target, imported, dependency) = imported_body_view_package();
        let mut selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));
        selection.external_symbols.insert(imported.clone());
        selection
            .dependency_semantic_hashes
            .insert(dependency.clone(), "sha256:stale".to_string());

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::StaleDependencyIdentity { .. }
        ));
        assert_eq!(err.lane(), "stale_dependency_identity");

        let (mut package, target, imported, _dependency) = imported_body_view_package();
        package
            .artifact
            .semantic
            .dependency_declaration_refs
            .clear();
        refresh_package_hashes(&mut package);
        let mut selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));
        selection.external_symbols.insert(imported);

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::MissingDependencyIdentity { .. }
        ));
        assert_eq!(err.lane(), "missing_dependency_identity");
    }

    #[test]
    fn body_view_rejects_non_executable_dictionary_field_use() {
        let (mut package, target, helper, dictionary) = dictionary_body_view_package();
        package
            .artifact
            .semantic
            .class_instance_metadata
            .get_mut(&dictionary)
            .unwrap()
            .runtime_fields
            .insert("law".to_string());
        refresh_package_hashes(&mut package);
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper]),
        );

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::NonExecutableDictionaryFieldUse { .. }
        ));
        assert_eq!(err.lane(), "non_executable_dictionary_field_use");
    }

    #[test]
    fn body_view_rejects_stale_primitive_metadata() {
        let (mut package, target, _literal, add) = primitive_body_view_package();
        package
            .artifact
            .semantic
            .primitive_refs
            .insert(add.clone(), "primitive-registry:stale_add".to_string());
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::StalePrimitiveMetadata { .. }
        ));
        assert_eq!(err.lane(), "stale_primitive_metadata");
        assert!(err.to_string().contains(&add.to_string()));
    }

    #[test]
    fn body_view_rejects_unsupported_primitive_name() {
        let (mut package, target, _literal, _add) = primitive_body_view_package();
        let missing = StableSymbol::primitive("missing_primitive");
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(99), missing.clone()),
        ]);
        replace_body(
            &mut package,
            &target,
            Term::Const {
                id: GlobalId(99),
                level_args: Vec::new(),
            },
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::UnsupportedPrimitiveName {
                symbol: target,
                primitive: missing,
            }
        );
        assert_eq!(err.lane(), "unsupported_primitive_name");
    }

    #[test]
    fn body_view_rejects_host_dependent_primitive_attempt() {
        let (mut package, target, _literal, add) = primitive_body_view_package();
        let meta = package
            .artifact
            .semantic
            .primitive_metadata
            .get_mut(&add)
            .unwrap();
        meta.lowerability = LowerabilityStatus::RequiresFeature {
            feature: "host-dependent-primitive".to_string(),
            reason: "depends on host locale".to_string(),
        };
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::HostDependentPrimitiveAttempt { .. }
        ));
        assert_eq!(err.lane(), "host_dependent_primitive_attempt");
        assert!(err.to_string().contains("host locale"));
    }

    #[test]
    fn body_view_rejects_unjustified_partial_primitive_contract() {
        let (mut package, target, _literal, add) = primitive_body_view_package();
        let obligation = StableSymbol::obligation("missing-add-int-overflow");
        package.artifact.semantic.symbols.insert(obligation.clone());
        let meta = package
            .artifact
            .semantic
            .primitive_metadata
            .get_mut(&add)
            .unwrap();
        meta.partiality = PartialityMetadata::CheckedPartial { obligation };
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnjustifiedPrimitivePartiality { .. }
        ));
        assert_eq!(err.lane(), "unjustified_primitive_partiality");
    }

    #[test]
    fn body_view_rejects_malformed_declaration_bytes() {
        let (mut package, target, helper) = body_view_package();
        package
            .artifact
            .semantic
            .declarations
            .insert(target.clone(), b"not canonical".to_vec());
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper]),
        );

        let err = checked_core_body_view_for_selection(&package, &selection).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::MalformedCanonicalBytes { .. }
        ));
        assert_eq!(err.lane(), "malformed_checked_declaration_body");
    }

    #[test]
    fn body_view_rejects_stale_package_identity_and_hash_facts() {
        let (package, target, helper) = body_view_package();
        let mut selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper.clone()]),
        );

        selection.package_identity =
            StableSymbol::new(SymbolNamespace::Module, vec!["other_pkg".to_string()]);
        let err = checked_core_body_view_for_selection(&package, &selection).unwrap_err();
        assert!(matches!(
            err,
            CheckedCoreBodyViewError::MismatchedPackageIdentity { .. }
        ));

        selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper.clone()]),
        );
        selection.package_core_semantic_hash ^= 1;
        let err = checked_core_body_view_for_selection(&package, &selection).unwrap_err();
        assert!(matches!(
            err,
            CheckedCoreBodyViewError::MismatchedCoreSemanticHash { .. }
        ));

        selection = body_view_selection(&package, target, BTreeSet::from([helper]));
        selection.package_artifact_hash ^= 1;
        let err = checked_core_body_view_for_selection(&package, &selection).unwrap_err();
        assert!(matches!(
            err,
            CheckedCoreBodyViewError::MismatchedArtifactHash { .. }
        ));
    }

    #[test]
    fn body_view_rejects_missing_reachable_body() {
        let (mut package, target, helper) = body_view_package();
        package.artifact.semantic.declarations.remove(&helper);
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target, helper.clone()]),
        );

        let err = checked_core_body_view_for_selection(&package, &selection).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::MissingDeclarationBody { symbol: helper }
        );
    }

    #[test]
    fn body_view_rejects_unsupported_declaration_kind() {
        let (mut package, target, helper) = body_view_package();
        let opaque_id = GlobalId(3);
        let opaque_decl = Decl::Opaque {
            id: opaque_id,
            name: "opaque_test".to_string(),
            level_params: Vec::new(),
            ty: Term::Type(Level::zero()),
        };
        let opaque_table = table(opaque_id, helper.clone());
        package.artifact.semantic.declarations.insert(
            helper.clone(),
            canonical_decl_bytes(&opaque_decl, &opaque_table).unwrap(),
        );
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target, helper.clone()]),
        );

        let err = checked_core_declaration_body_view(&package, &selection, &helper).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::UnsupportedDeclarationKind {
                symbol: helper,
                kind: "opaque".to_string(),
            }
        );
        assert_eq!(err.lane(), "unsupported_checked_declaration_kind");
    }

    #[test]
    fn body_view_rejects_unsupported_transparent_body_shape() {
        let (mut package, target, helper) = body_view_package();
        let target_id = GlobalId(1);
        let ty = Term::Type(Level::zero());
        let unsupported_decl = Decl::Transparent {
            id: target_id,
            level_params: Vec::new(),
            ty: ty.clone(),
            body: Term::Ascript(Box::new(Term::Var(0)), Box::new(ty)),
        };
        package.artifact.semantic.declarations.insert(
            target.clone(),
            canonical_decl_bytes(&unsupported_decl, &table(target_id, target.clone())).unwrap(),
        );
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );
        let selection = body_view_selection(
            &package,
            target.clone(),
            BTreeSet::from([target.clone(), helper]),
        );

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::UnsupportedTermShape {
                symbol: target,
                tag: "ascript".to_string(),
            }
        );
        assert_eq!(err.lane(), "unsupported_checked_body_shape");
    }

    #[test]
    fn body_view_rejects_body_outside_selected_closure() {
        let (package, target, helper) = body_view_package();
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &helper).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::RequestedBodyOutsideSelectedClosure {
                target,
                symbol: helper,
            }
        );
    }

    #[test]
    fn body_view_rejects_target_outside_selected_closure() {
        let (package, target, helper) = body_view_package();
        let selection = body_view_selection(&package, target.clone(), BTreeSet::from([helper]));

        let err = checked_core_body_view_for_selection(&package, &selection).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::TargetOutsideSelectedClosure { target }
        );
    }

    #[test]
    fn body_view_rejects_references_outside_selected_closure() {
        let (package, target, helper) = body_view_package();
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::BodyReferenceOutsideSelectedClosure {
                owner: target,
                referenced: helper,
            }
        );
    }

    #[test]
    fn body_view_recovers_package_bound_constructor_and_match_view() {
        let (package, target, false_ctor, true_ctor) = data_match_package();
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::Match(match_view) = view.body else {
            panic!("expected package-derived match view");
        };
        assert_eq!(match_view.branches.len(), 2);
        assert_eq!(match_view.branches[0].constructor.symbol, false_ctor);
        assert_eq!(match_view.branches[0].constructor.argument_count, 0);
        assert_eq!(match_view.branches[0].constructor.target_index_count, 0);
        assert_eq!(
            match_view.branches[0].constructor.constructor_lowerability,
            LowerabilityStatus::Supported
        );
        assert_eq!(match_view.branches[1].constructor.symbol, true_ctor.clone());
        assert!(match_view.parameters.is_empty());
        assert!(match_view.indices.is_empty());
        assert!(match_view.motive.len() > 8);
        assert_eq!(
            match_view.scrutinee.as_ref(),
            &CheckedCoreBodyTerm::ConstructorReference(CheckedCoreConstructorView {
                checked_node_id: None,
                symbol: true_ctor.clone(),
                family_symbol: match_view.family_symbol.clone(),
                level_args: Vec::new(),
                family_parameter_count: 0,
                family_index_count: 0,
                argument_count: 0,
                target_index_count: 0,
                recursive_positions: Vec::new(),
                lifted_ih_positions: Vec::new(),
                support_evidence: Vec::new(),
                constructor_lowerability: LowerabilityStatus::Supported,
                family_lowerability: LowerabilityStatus::Supported,
            })
        );
        assert!(matches!(
            &match_view.branches[1].method,
            CheckedCoreBodyTerm::ConstructorReference(ctor) if ctor.symbol == true_ctor
        ));
    }

    #[test]
    fn body_view_rejects_stale_constructor_identity() {
        let (mut package, target, _, _) = data_match_package();
        let ghost = StableSymbol::constructor(&decl_symbol("Ghost"), "MadeUp");
        let table = table_many(&[(GlobalId(1), target.clone()), (GlobalId(99), ghost.clone())]);
        replace_body(
            &mut package,
            &target,
            Term::Constructor {
                id: GlobalId(99),
                level_args: Vec::new(),
            },
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::StaleConstructorIdentity {
                owner: target,
                constructor: ghost,
            }
        );
        assert_eq!(err.lane(), "stale_constructor_identity");
    }

    #[test]
    fn body_view_rejects_missing_match_branch_data() {
        let (mut package, target, _, _) = data_match_package();
        let (bool_ty, false_ctor, true_ctor) = bool_data_symbols();
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(10), bool_ty),
            (GlobalId(11), false_ctor),
            (GlobalId(12), true_ctor),
        ]);
        replace_body(
            &mut package,
            &target,
            Term::Elim {
                fam: GlobalId(10),
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(constant_type_motive(
                    Term::IndFormer {
                        id: GlobalId(10),
                        level_args: Vec::new(),
                    },
                    Term::Type(Level::zero()),
                )),
                methods: vec![Term::Constructor {
                    id: GlobalId(11),
                    level_args: Vec::new(),
                }],
                indices: Vec::new(),
                scrut: Box::new(Term::Constructor {
                    id: GlobalId(12),
                    level_args: Vec::new(),
                }),
            },
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::MissingMatchBranchData {
                expected: 2,
                found: 1,
                ..
            }
        ));
        assert_eq!(err.lane(), "missing_match_branch_data");
    }

    pub(super) fn indexed_type_fixture() -> (CheckedCoreSemanticInputs, StableSymbolTable) {
        let nat = decl_symbol("Nat");
        let succ = StableSymbol::constructor(&nat, "Suc");
        let vec = decl_symbol("Vec");
        let other = decl_symbol("OtherIndexed");
        let mut semantic = CheckedCoreSemanticInputs::default();
        for symbol in [vec.clone(), other.clone()] {
            semantic.data_metadata.insert(
                symbol,
                DataMetadata {
                    parameter_count: 1,
                    index_count: 1,
                    constructors: Vec::new(),
                    eliminator: LowerabilityStatus::Supported,
                    lowerability: LowerabilityStatus::Supported,
                },
            );
        }
        let table = table_many(&[
            (GlobalId(1), nat),
            (GlobalId(2), vec),
            (GlobalId(3), decl_symbol("F")),
            (GlobalId(4), succ),
            (GlobalId(5), other),
            (GlobalId(6), decl_symbol("Int")),
            (GlobalId(7), StableSymbol::constructor(&decl_symbol("Vec"), "Make")),
            (
                GlobalId(8),
                StableSymbol::constructor(&decl_symbol("OtherIndexed"), "Make"),
            ),
        ]);
        // A package delivers the declaration of each former that a motive names. A value of
        // the two families holds one of their parameter.
        let ty = Term::ty(Level::zero());
        let nat = Term::indformer(GlobalId(1), vec![]);
        let opaque = |id, ty: Term| Decl::Opaque {
            id: GlobalId(id),
            name: String::new(),
            level_params: Vec::new(),
            ty,
        };
        let indexed = |id, make| {
            let made = indexed_type(id, Term::var(1), Term::IntLit(0.into()));
            Decl::Inductive(ken_kernel::InductiveDecl {
                id: GlobalId(id),
                level_params: Vec::new(),
                params: vec![ty.clone()],
                parameter_polarities: Vec::new(),
                indices: vec![nat.clone()],
                level: Level::zero(),
                constructors: vec![ken_kernel::ConstructorDecl {
                    id: GlobalId(make),
                    args: vec![Term::var(0)],
                    target_indices: vec![Term::IntLit(0.into())],
                    type_: Term::pi(ty.clone(), Term::pi(Term::var(0), made)),
                    recursive_positions: Vec::new(),
                }],
                former_type: Term::pi(ty.clone(), Term::pi(nat.clone(), ty.clone())),
            })
        };
        for (id, declaration) in [
            (1, opaque(1, ty.clone())),
            (2, indexed(2, 7)),
            (3, opaque(3, Term::pi(nat.clone(), ty.clone()))),
            (5, indexed(5, 8)),
            (6, opaque(6, ty.clone())),
        ] {
            let symbol = table.resolve_global(GlobalId(id)).expect("a symbol").clone();
            let bytes = canonical_decl_bytes(&declaration, &table).expect("a declaration");
            semantic.declarations.insert(symbol, bytes);
        }
        (semantic, table)
    }

    pub(super) fn indexed_type(family: u32, parameter: Term, index: Term) -> Term {
        Term::app(
            Term::app(Term::indformer(GlobalId(family), vec![]), parameter),
            index,
        )
    }

    /// Durable invariant (`14-inductive.md` §3: a match may answer data or a proof).
    /// MEASURED: the shape of a motive whose answer names the binders around the match, which
    /// stand in turn for data and for propositions, so that a wrong index finds the other
    /// sort. CLAIMED: only a variable that stands for a type of data is read. THE GAP: these
    /// motives are written by hand; whole programs are in
    /// `rt_native_answers_a_type_parameter.rs`.
    #[test]
    fn a_variable_is_read_where_the_binder_around_the_match_is_a_type() {
        let (mut semantic, table) = indexed_type_fixture();
        let bytes = |term: &Term| canonical_term_bytes(term, &table).unwrap();
        let (ty, prop) = (Term::ty(Level::zero()), Term::Omega(Level::zero()));
        let nat = Term::indformer(GlobalId(1), vec![]);
        let outer = [
            prop.clone(),
            ty.clone(),
            Term::pi(ty.clone(), prop),
            Term::pi(ty.clone(), ty.clone()),
            nat.clone(),
        ]
        .map(|binder| bytes(&binder));
        // Each under one binder, that of the motive. `up` puts one more around a variable.
        let [p, b, g, f, x] = [1, 2, 3, 4, 5].map(Term::var);
        let up = |variable: &Term| match variable {
            Term::Var(index) => Term::var(index + 1),
            _ => unreachable!(),
        };
        let proof = Term::Eq(
            Box::new(nat.clone()),
            Box::new(Term::var(0)),
            Box::new(Term::var(0)),
        );
        let over = |domain: &Term, answer: Term| bytes(&Term::lam(domain.clone(), answer));
        for (label, answer, shape) in [
            ("a type", b.clone(), Some(MotiveShape::ConstantType)),
            ("a proposition", p.clone(), None),
            (
                "a function to a type",
                Term::pi(nat.clone(), up(&b)),
                Some(MotiveShape::ConstantType),
            ),
            (
                "a function to a proposition",
                Term::pi(nat.clone(), up(&p)),
                None,
            ),
            (
                "a pair of types",
                Term::sigma(b.clone(), up(&b)),
                Some(MotiveShape::ConstantType),
            ),
            (
                "a pair with a proposition",
                Term::sigma(b.clone(), up(&p)),
                None,
            ),
            ("a proposition with a type", Term::sigma(p, up(&b)), None),
            (
                "a family of types",
                Term::app(f.clone(), b.clone()),
                Some(MotiveShape::ConstantType),
            ),
            ("a family of propositions", Term::app(g, b.clone()), None),
            ("a family without its argument", f.clone(), None),
            ("no type at all", x, None),
            (
                "a binder of the answer",
                Term::pi(ty.clone(), Term::var(0)),
                None,
            ),
            (
                "a family of the matched value",
                Term::app(f, Term::var(0)),
                Some(MotiveShape::Dependent),
            ),
            (
                "a type behind a proof",
                Term::pi(proof.clone(), up(&b)),
                Some(MotiveShape::Convoyed),
            ),
        ] {
            assert_eq!(
                inspect_non_dependent_motive(&semantic, &outer, &over(&nat, answer), 1).unwrap(),
                shape,
                "{label}"
            );
        }
        assert_eq!(
            inspect_non_dependent_motive(&semantic, &outer, &over(&ty, Term::var(0)), 1).unwrap(),
            None,
            "the motive's own binder"
        );

        // The header of a match counts the binders of its arms by the same reading.
        semantic.data_metadata.insert(
            decl_symbol("Nat"),
            DataMetadata {
                parameter_count: 0,
                index_count: 0,
                constructors: Vec::new(),
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        for (answer, takes_a_proof) in [(b.clone(), false), (Term::pi(proof, up(&b)), true)] {
            let matching = bytes(&Term::Elim {
                fam: GlobalId(1),
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(Term::lam(nat.clone(), answer)),
                methods: Vec::new(),
                indices: Vec::new(),
                scrut: Box::new(Term::var(4)),
            });
            let mut cursor = CanonicalCursor::new(&matching);
            cursor.expect_tag("elim").unwrap();
            let header =
                decode_match_header(&mut cursor, &semantic, &decl_symbol("owner"), &outer).unwrap();
            assert_eq!(header.convoy_erased_proof_binder, takes_a_proof);
        }
    }

    #[test]
    fn motive_dependence_in_rigid_family_index_is_admitted() {
        let (semantic, table) = indexed_type_fixture();
        let nat = Term::indformer(GlobalId(1), vec![]);
        let motive = constant_type_motive(
            nat.clone(),
            indexed_type(
                2,
                Term::var(2),
                Term::app(Term::constructor(GlobalId(4), vec![]), Term::var(0)),
            ),
        );
        let bytes = canonical_term_bytes(&motive, &table).unwrap();
        assert_eq!(
            closed_motive_shape(&semantic, &bytes, 1).unwrap(),
            Some(MotiveShape::OneForm)
        );
        let family = decl_symbol("Nat");
        let data = DataMetadata {
            parameter_count: 0,
            index_count: 0,
            constructors: Vec::new(),
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        };
        assert!(
            validate_closed_motive(&semantic, &decl_symbol("owner"), &family, &data, &bytes)
                .unwrap()
        );
    }

    #[test]
    fn motive_dependence_in_parameter_or_const_head_is_refused() {
        let (semantic, table) = indexed_type_fixture();
        let owner = decl_symbol("owner");
        let family = decl_symbol("Nat");
        let data = DataMetadata {
            parameter_count: 0,
            index_count: 0,
            constructors: Vec::new(),
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        };
        let dependent_application = Term::app(Term::const_(GlobalId(3), vec![]), Term::var(0));
        for (label, body) in [
            (
                "dependent Vec parameter",
                indexed_type(2, dependent_application.clone(), Term::var(2)),
            ),
            ("const head", dependent_application),
        ] {
            let motive = constant_type_motive(Term::indformer(GlobalId(1), vec![]), body);
            let bytes = canonical_term_bytes(&motive, &table).unwrap();
            assert_eq!(
                validate_closed_motive(&semantic, &owner, &family, &data, &bytes),
                Err(CheckedCoreBodyViewError::UnsupportedDependentMotive {
                    symbol: owner.clone(),
                    family: family.clone(),
                }),
                "{label}",
            );
        }
    }

    fn decoded_vec_motive(leading_equation: bool) -> (CheckedCoreSemanticInputs, Vec<u8>) {
        let (semantic, table) = indexed_type_fixture();
        let nat = Term::indformer(GlobalId(1), vec![]);
        let int = Term::const_(GlobalId(6), vec![]);
        // λk. λv. Π(w : Vec Int k). Vec Int n, with n free and an optional
        // leading Eq Nat k n binder. Before either Π, k = @1 and n = @4.
        let extra = usize::from(leading_equation);
        let runtime_pi = Term::pi(
            indexed_type(2, int.clone(), Term::var(1 + extra)),
            indexed_type(2, int.clone(), Term::var(5 + extra)),
        );
        let body = if leading_equation {
            Term::pi(
                Term::Eq(
                    Box::new(nat.clone()),
                    Box::new(Term::var(1)),
                    Box::new(Term::var(4)),
                ),
                runtime_pi,
            )
        } else {
            runtime_pi
        };
        let vec_k = indexed_type(2, int, Term::var(0));
        let motive = Term::Ascript(
            Box::new(Term::lam(nat.clone(), Term::lam(vec_k.clone(), body))),
            Box::new(Term::pi(nat, Term::pi(vec_k, Term::ty(Level::zero())))),
        );
        (semantic, canonical_term_bytes(&motive, &table).unwrap())
    }

    #[test]
    fn decoded_function_valued_vec_convoy_motive_is_admitted() {
        let (semantic, bytes) = decoded_vec_motive(true);
        let family = decl_symbol("Vec");
        let data = &semantic.data_metadata[&family];
        assert_eq!(
            closed_motive_shape(&semantic, &bytes, data.index_count + 1).unwrap(),
            Some(MotiveShape::IndexConvoyed)
        );
        assert_eq!(
            validate_closed_motive(
                &semantic,
                &decl_symbol("zipPrimitive"),
                &family,
                data,
                &bytes
            ),
            Ok(true)
        );
    }

    /// Promise class: durable invariant. MEASURED: a function type whose one argument is a
    /// vector, with an answer that names nothing. CLAIMED: an argument that is known to hold
    /// a value is not taken for the one proof of the `Convoyed` shape, which the method's
    /// plan marker could only refuse. THE GAP: one type. A proof in that place is the row "a
    /// type behind a proof" of `a_variable_is_read_where_the_binder_around_the_match_is_a_type`.
    #[test]
    fn a_vec_argument_before_an_index_free_answer_is_a_value() {
        let (semantic, bytes) = decoded_vec_motive(false);
        let data = &semantic.data_metadata[&decl_symbol("Vec")];
        let binders = data.index_count + 1;
        assert_eq!(
            closed_motive_shape(&semantic, &bytes, binders).unwrap(),
            Some(MotiveShape::OneForm)
        );
        let taken = given_arguments::of_motive(&semantic, &[], &bytes, binders).unwrap();
        assert_eq!(taken, Some(vec![MatchArgument::Value]));
    }

    /// Promise class: durable invariant. MEASURED: function types whose arguments and answer
    /// name the matched vector's length. CLAIMED: each is read, and the match is told which
    /// of its arguments are proofs. Whether the arms can take them is asked of the whole
    /// match: `rt_convoy_motive_gate` has programs of these forms (addAll, zipAdd, zip3)
    /// whose arms use a recursive result, and they are refused. THE GAP: four forms.
    #[test]
    fn function_valued_vec_motives_outside_the_convoy_say_what_they_take() {
        use MatchArgument::{Proof, Value};
        let (semantic, table) = indexed_type_fixture();
        let nat = Term::indformer(GlobalId(1), vec![]);
        let int = Term::const_(GlobalId(6), vec![]);
        let vec_at = |index: usize| indexed_type(2, int.clone(), Term::var(index));
        // Before any Π of the body, k = @1 and n = @4.
        let equation = Term::Eq(
            Box::new(nat.clone()),
            Box::new(Term::var(1)),
            Box::new(Term::var(4)),
        );
        let shapes = [
            ("no equation", Term::pi(vec_at(1), vec_at(2)), vec![Value]),
            ("addAll", Term::pi(int.clone(), vec_at(2)), vec![Value]),
            (
                "zipAdd",
                Term::pi(
                    equation.clone(),
                    Term::pi(vec_at(2), Term::pi(int.clone(), vec_at(7))),
                ),
                vec![Proof, Value, Value],
            ),
            (
                "zip3",
                Term::pi(equation, Term::pi(vec_at(2), Term::pi(vec_at(3), vec_at(7)))),
                vec![Proof, Value, Value],
            ),
        ];
        let binders = semantic.data_metadata[&decl_symbol("Vec")].index_count + 1;
        let vec_k = indexed_type(2, int.clone(), Term::var(0));
        for (label, body, arguments) in shapes {
            let motive = Term::Ascript(
                Box::new(Term::lam(nat.clone(), Term::lam(vec_k.clone(), body))),
                Box::new(Term::pi(nat.clone(), Term::pi(vec_k.clone(), Term::ty(Level::zero())))),
            );
            let bytes = canonical_term_bytes(&motive, &table).unwrap();
            assert_eq!(
                closed_motive_shape(&semantic, &bytes, binders).unwrap(),
                Some(MotiveShape::OneForm),
                "{label}"
            );
            let taken = given_arguments::of_motive(&semantic, &[], &bytes, binders).unwrap();
            assert_eq!(taken, Some(arguments), "{label}");
        }
    }

    /// Durable invariant. MEASURED: a function type whose domain is a match, with a variable
    /// in each part of the match in turn. CLAIMED: the answer is read where it stands, after
    /// the whole match, whether or not that has the variable. THE GAP: one form of match.
    #[test]
    fn a_match_is_read_to_its_end_also_after_the_variable_is_found() {
        let (_, table) = indexed_type_fixture();
        let nat = Term::indformer(GlobalId(1), vec![]);
        let wanted = 3;
        for place in 0..6 {
            let at = |here: usize| Term::var(if here == place { wanted } else { 0 });
            let domain = Term::Elim {
                fam: GlobalId(1),
                level_args: Vec::new(),
                params: vec![at(0), at(0)],
                motive: Box::new(at(1)),
                methods: vec![at(2), at(2)],
                indices: vec![at(3), at(3)],
                scrut: Box::new(at(4)),
            };
            for answer in [nat.clone(), Term::var(wanted + 1), Term::var(wanted)] {
                let expected = place < 5 || answer == Term::var(wanted + 1);
                let bytes = canonical_term_bytes(&Term::pi(domain.clone(), answer), &table);
                let found = canonical_term_contains_free_var(&bytes.unwrap(), wanted);
                assert_eq!(found, Ok(expected), "part {place}");
            }
        }
    }

    #[test]
    fn cast_identity_compares_family_heads_levels_and_parameters_except_indices() {
        let (semantic, table) = indexed_type_fixture();
        let vec_an = indexed_type(2, Term::var(4), Term::var(3));
        let vec_am = indexed_type(2, Term::var(4), Term::var(2));
        let wrap = |term: &Term| Term::pi(term.clone(), ken_kernel::subst::shift(term, 1, 0));
        for (label, left, right, expected) in [
            ("index only", vec_an.clone(), vec_am.clone(), true),
            ("index only under pi", wrap(&vec_an), wrap(&vec_am), true),
            (
                "different parameter",
                vec_an.clone(),
                indexed_type(2, Term::var(5), Term::var(3)),
                false,
            ),
            (
                "different family",
                vec_an.clone(),
                indexed_type(5, Term::var(4), Term::var(3)),
                false,
            ),
            (
                "different levels",
                vec_an,
                Term::app(
                    Term::app(
                        Term::indformer(GlobalId(2), vec![Level::zero()]),
                        Term::var(4),
                    ),
                    Term::var(3),
                ),
                false,
            ),
            (
                "const head",
                Term::app(Term::const_(GlobalId(3), vec![]), Term::var(3)),
                Term::app(Term::const_(GlobalId(3), vec![]), Term::var(2)),
                false,
            ),
        ] {
            let l = canonical_term_bytes(&left, &table).unwrap();
            let r = canonical_term_bytes(&right, &table).unwrap();
            assert_eq!(
                same_form::have_the_same_form(&semantic, &[], &l, &r).unwrap(),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn body_view_rejects_unsupported_dependent_motive() {
        let (mut package, target, _, _) = data_match_package();
        let (bool_ty, false_ctor, true_ctor) = bool_data_symbols();
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(10), bool_ty),
            (GlobalId(11), false_ctor),
            (GlobalId(12), true_ctor),
        ]);
        let scrut_ty = Term::IndFormer {
            id: GlobalId(10),
            level_args: Vec::new(),
        };
        let motive = Term::Ascript(
            Box::new(Term::lam(scrut_ty.clone(), Term::Var(0))),
            Box::new(Term::pi(scrut_ty, Term::ty(Level::zero()))),
        );
        replace_body(
            &mut package,
            &target,
            Term::Elim {
                fam: GlobalId(10),
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(motive),
                methods: vec![
                    Term::Constructor {
                        id: GlobalId(11),
                        level_args: Vec::new(),
                    },
                    Term::Constructor {
                        id: GlobalId(12),
                        level_args: Vec::new(),
                    },
                ],
                indices: Vec::new(),
                scrut: Box::new(Term::Constructor {
                    id: GlobalId(12),
                    level_args: Vec::new(),
                }),
            },
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnsupportedDependentMotive { .. }
        ));
        assert_eq!(err.lane(), "unsupported_dependent_motive");
    }

    #[test]
    fn body_view_rejects_unsupported_proof_only_match() {
        let (mut package, target, _, _) = data_match_package();
        let (bool_ty, false_ctor, true_ctor) = bool_data_symbols();
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(10), bool_ty),
            (GlobalId(11), false_ctor),
            (GlobalId(12), true_ctor),
        ]);
        replace_body(
            &mut package,
            &target,
            Term::Elim {
                fam: GlobalId(10),
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(proof_only_motive(Term::IndFormer {
                    id: GlobalId(10),
                    level_args: Vec::new(),
                })),
                methods: vec![
                    Term::Constructor {
                        id: GlobalId(11),
                        level_args: Vec::new(),
                    },
                    Term::Constructor {
                        id: GlobalId(12),
                        level_args: Vec::new(),
                    },
                ],
                indices: Vec::new(),
                scrut: Box::new(Term::Constructor {
                    id: GlobalId(12),
                    level_args: Vec::new(),
                }),
            },
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnsupportedProofOnlyMatch { .. }
        ));
        assert_eq!(err.lane(), "unsupported_proof_only_match");
    }

    #[test]
    fn body_view_rejects_unsupported_eliminator_shape() {
        let (mut package, target, _, _) = data_match_package();
        let (bool_ty, _, _) = bool_data_symbols();
        package
            .artifact
            .semantic
            .data_metadata
            .get_mut(&bool_ty)
            .unwrap()
            .eliminator = LowerabilityStatus::Unsupported {
            reason: "dependent match lowering not selected".to_string(),
        };
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnsupportedEliminatorShape { .. }
        ));
        assert_eq!(err.lane(), "unsupported_eliminator_shape");
    }

    #[test]
    fn body_view_rejects_unjustified_impossible_branch() {
        let (mut package, target, _, _) = data_match_package();
        let (bool_ty, false_ctor, true_ctor) = bool_data_symbols();
        let table = table_many(&[
            (GlobalId(1), target.clone()),
            (GlobalId(10), bool_ty),
            (GlobalId(11), false_ctor),
            (GlobalId(12), true_ctor),
        ]);
        replace_body(
            &mut package,
            &target,
            Term::Elim {
                fam: GlobalId(10),
                level_args: Vec::new(),
                params: Vec::new(),
                motive: Box::new(constant_type_motive(
                    Term::IndFormer {
                        id: GlobalId(10),
                        level_args: Vec::new(),
                    },
                    Term::Type(Level::zero()),
                )),
                methods: vec![
                    Term::Absurd(Box::new(Term::Type(Level::zero())), Box::new(Term::Var(0))),
                    Term::Constructor {
                        id: GlobalId(12),
                        level_args: Vec::new(),
                    },
                ],
                indices: Vec::new(),
                scrut: Box::new(Term::Constructor {
                    id: GlobalId(12),
                    level_args: Vec::new(),
                }),
            },
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::UnjustifiedImpossibleBranch { symbol: target }
        );
        assert_eq!(err.lane(), "unjustified_impossible_branch");
    }

    #[test]
    fn body_view_recovers_package_bound_record_sigma_construction() {
        let (package, target, record) = record_sigma_package();
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::Lambda { body, .. } = view.body else {
            panic!("expected lambda returning record/Sigma construction");
        };
        let CheckedCoreBodyTerm::RecordSigmaConstruction(construction) = body.as_ref() else {
            panic!("expected package-derived record/Sigma construction view");
        };
        assert_eq!(construction.record.symbol, record);
        assert_eq!(construction.record.kind, RecordSigmaKind::Record);
        assert_eq!(
            construction
                .record
                .fields
                .iter()
                .map(|field| (field.position, field.name.as_str(), field.runtime.clone()))
                .collect::<Vec<_>>(),
            vec![
                (0, "runtime_payload", RuntimeFieldStatus::Runtime),
                (1, "law_payload", RuntimeFieldStatus::ErasedLaw),
                (2, "proof_payload", RuntimeFieldStatus::ErasedProof),
            ]
        );
        assert_eq!(construction.fields.len(), 3);
        assert!(matches!(
            &construction.fields[0],
            CheckedCoreRecordSigmaFieldValue::Runtime {
                field,
                value,
            } if field.name == "runtime_payload"
                && matches!(value.as_ref(), CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, .. })
        ));
        assert!(matches!(
            &construction.fields[1],
            CheckedCoreRecordSigmaFieldValue::Erased { field, term }
                if field.name == "law_payload" && !term.is_empty()
        ));
        assert!(matches!(
            &construction.fields[2],
            CheckedCoreRecordSigmaFieldValue::Erased { field, term }
                if field.name == "proof_payload" && !term.is_empty()
        ));
        assert!(!construction.terminator.is_empty());
    }

    #[test]
    fn body_view_recovers_runtime_record_sigma_projection() {
        let (mut package, target, record) = record_sigma_package();
        let (record_ty, payload, _) = record_sigma_symbols();
        let table = record_sigma_table(record_ty, payload, target.clone());
        replace_body(
            &mut package,
            &target,
            Term::Lam(
                Box::new(record_type()),
                Box::new(Term::Proj1(Box::new(Term::Var(0)))),
            ),
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let view = checked_core_declaration_body_view(&package, &selection, &target).unwrap();

        let CheckedCoreBodyTerm::Lambda { body, .. } = view.body else {
            panic!("expected projection lambda");
        };
        let CheckedCoreBodyTerm::RecordSigmaProjection(projection) = body.as_ref() else {
            panic!("expected package-derived record/Sigma projection view");
        };
        assert_eq!(projection.record.symbol, record);
        assert_eq!(projection.field.position, 0);
        assert_eq!(projection.field.name, "runtime_payload");
        assert_eq!(projection.field.runtime, RuntimeFieldStatus::Runtime);
        assert!(projection.skipped_fields.is_empty());
        assert!(matches!(
            projection.base.as_ref(),
            CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, .. }
        ));
    }

    #[test]
    fn body_view_rejects_non_executable_erased_field_projection() {
        let (mut package, target, record) = record_sigma_package();
        let (record_ty, payload, _) = record_sigma_symbols();
        let table = record_sigma_table(record_ty, payload, target.clone());
        replace_body(
            &mut package,
            &target,
            Term::Lam(
                Box::new(record_type()),
                Box::new(Term::Proj1(Box::new(Term::Proj2(Box::new(Term::Var(0)))))),
            ),
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert_eq!(
            err,
            CheckedCoreBodyViewError::NonExecutableErasedFieldProjection {
                symbol: target,
                record,
                field: "law_payload".to_string(),
            }
        );
        assert_eq!(err.lane(), "non_executable_erased_field_projection");
    }

    #[test]
    fn body_view_rejects_stale_field_identity_order_mismatch() {
        let (mut package, target, record) = record_sigma_package();
        let (record_ty, payload, _) = record_sigma_symbols();
        let table = record_sigma_table(record_ty, payload, target.clone());
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::pi(payload_type(), record_type()),
            body: Term::Lam(
                Box::new(payload_type()),
                Box::new(Term::Pair(
                    Box::new(Term::Var(0)),
                    Box::new(Term::Type(Level::zero())),
                )),
            ),
        };
        package
            .artifact
            .semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::StaleFieldIdentityOrder { .. }
        ));
        assert_eq!(err.lane(), "stale_field_identity_order");
        assert!(err.to_string().contains(&record.to_string()));
    }

    #[test]
    fn body_view_rejects_unsupported_dependent_record_sigma_field_shape() {
        let (mut package, target, _) = record_sigma_package();
        let (record_ty, payload, _) = record_sigma_symbols();
        let table = record_sigma_table(record_ty, payload, target.clone());
        replace_body(
            &mut package,
            &target,
            Term::Lam(
                Box::new(payload_type()),
                Box::new(Term::Pair(
                    Box::new(Term::Var(0)),
                    Box::new(Term::Type(Level::zero())),
                )),
            ),
            &table,
        );
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::pi(
                payload_type(),
                Term::sigma(Term::Type(Level::zero()), Term::Var(0)),
            ),
            body: Term::Lam(
                Box::new(payload_type()),
                Box::new(Term::Pair(
                    Box::new(Term::Var(0)),
                    Box::new(Term::Type(Level::zero())),
                )),
            ),
        };
        package
            .artifact
            .semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        refresh_package_hashes(&mut package);
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnsupportedDependentFieldShape { .. }
        ));
        assert_eq!(err.lane(), "unsupported_dependent_field_shape");
    }

    #[test]
    fn body_view_rejects_unsupported_record_projection_shape() {
        let (mut package, target, _) = record_sigma_package();
        let (record_ty, payload, _) = record_sigma_symbols();
        let table = record_sigma_table(record_ty, payload, target.clone());
        replace_body(
            &mut package,
            &target,
            Term::Proj1(Box::new(Term::Var(0))),
            &table,
        );
        let selection =
            body_view_selection(&package, target.clone(), BTreeSet::from([target.clone()]));

        let err = checked_core_declaration_body_view(&package, &selection, &target).unwrap_err();

        assert!(matches!(
            err,
            CheckedCoreBodyViewError::UnsupportedRecordProjectionShape { .. }
        ));
        assert_eq!(err.lane(), "unsupported_record_projection_shape");
    }

    #[test]
    fn semantic_sections_are_order_independent() {
        let f = decl_symbol("f");
        let g = decl_symbol("g");
        let mut a = CheckedCoreSemanticInputs::default();
        a.symbols.insert(g.clone());
        a.symbols.insert(f.clone());
        a.declarations.insert(g.clone(), b"g-body".to_vec());
        a.declarations.insert(f.clone(), b"f-body".to_vec());
        a.metadata.insert(g.clone(), b"g-meta".to_vec());
        a.metadata.insert(f.clone(), b"f-meta".to_vec());

        let mut b = CheckedCoreSemanticInputs::default();
        b.metadata.insert(f.clone(), b"f-meta".to_vec());
        b.metadata.insert(g.clone(), b"g-meta".to_vec());
        b.declarations.insert(f.clone(), b"f-body".to_vec());
        b.declarations.insert(g.clone(), b"g-body".to_vec());
        b.symbols.insert(f);
        b.symbols.insert(g);

        assert_eq!(
            canonical_semantic_bytes(&a),
            canonical_semantic_bytes(&b),
            "set/map-like package sections must sort by stable key"
        );
    }

    #[test]
    fn semantic_and_trust_changes_flip_semantic_fingerprint() {
        let f = decl_symbol("f");
        let trust = StableSymbol::assumption(&f, "open-hole");
        let mut base = CheckedCoreSemanticInputs::default();
        base.symbols.insert(f.clone());
        base.declarations.insert(f.clone(), b"body:v1".to_vec());

        let mut body_changed = base.clone();
        body_changed
            .declarations
            .insert(f.clone(), b"body:v2".to_vec());

        let mut trust_changed = base.clone();
        trust_changed
            .trusted_base_delta
            .insert(trust, b"hole still open".to_vec());

        assert_ne!(
            semantic_fingerprint(&base),
            semantic_fingerprint(&body_changed)
        );
        assert_ne!(
            semantic_fingerprint(&base),
            semantic_fingerprint(&trust_changed)
        );
    }

    #[test]
    fn annotations_do_not_change_semantic_fingerprint_but_do_change_artifact() {
        let f = decl_symbol("f");
        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic.symbols.insert(f.clone());
        semantic.declarations.insert(f, b"body:v1".to_vec());

        let mut with_a = CheckedCoreArtifactInputs {
            semantic: semantic.clone(),
            ..CheckedCoreArtifactInputs::default()
        };
        with_a.annotations.insert("display".into(), b"one".to_vec());

        let mut with_b = CheckedCoreArtifactInputs {
            semantic,
            ..CheckedCoreArtifactInputs::default()
        };
        with_b.annotations.insert("display".into(), b"two".to_vec());

        assert_eq!(
            semantic_fingerprint(&with_a.semantic),
            semantic_fingerprint(&with_b.semantic)
        );
        assert_ne!(artifact_fingerprint(&with_a), artifact_fingerprint(&with_b));
    }

    #[test]
    fn obligation_and_dependency_keys_are_stable_symbols() {
        let f = decl_symbol("f");
        let obl = StableSymbol::obligation("f.ensures.0");
        let dep = StableSymbol::new(
            SymbolNamespace::Dependency,
            vec!["dep-pkg".to_string(), "exported".to_string()],
        );
        let mut inputs = CheckedCoreSemanticInputs::default();
        inputs.symbols.insert(f.clone());
        inputs.obligations.insert(obl, b"goal-core".to_vec());
        inputs
            .dependency_semantic_hashes
            .insert(dep, "sha256:abc".to_string());

        let bytes = canonical_semantic_bytes(&inputs);
        assert!(
            !bytes.is_empty(),
            "obligation and dependency sections must have canonical key spaces"
        );
    }

    #[test]
    fn runtime_meaning_metadata_changes_semantic_fingerprint() {
        let add = StableSymbol::primitive("int_add");
        let obligation = StableSymbol::obligation("int_add.totality");
        let assumption = StableSymbol::assumption(&add, "primitive-totality");
        let mut base = CheckedCoreSemanticInputs::default();
        base.symbols.insert(add.clone());
        base.primitive_refs
            .insert(add.clone(), "primitive-registry:int_add".to_string());
        base.primitive_metadata.insert(
            add.clone(),
            PrimitiveMetadata {
                registry_symbol: "int_add".to_string(),
                reduction: PrimitiveReductionMetadata::Op,
                partiality: PartialityMetadata::CheckedPartial { obligation },
                lowerability: LowerabilityStatus::Supported,
            },
        );

        let mut changed = base.clone();
        changed.primitive_metadata.insert(
            add.clone(),
            PrimitiveMetadata {
                registry_symbol: "int_add".to_string(),
                reduction: PrimitiveReductionMetadata::Op,
                partiality: PartialityMetadata::TrustedPartial { assumption },
                lowerability: LowerabilityStatus::Supported,
            },
        );

        assert_ne!(
            semantic_fingerprint(&base),
            semantic_fingerprint(&changed),
            "partiality/trust metadata affects runtime meaning and must enter core_semantic_hash"
        );
    }

    #[test]
    fn lowering_rejects_reachable_unsupported_symbol() {
        let f = decl_symbol("uses_big_int_div");
        let g = decl_symbol("needs_closure_erasure");
        let h = decl_symbol("needs_codegen_feature");
        let i = decl_symbol("blocked_explicit_state");
        let ok = decl_symbol("plain_supported");
        let mut lowerability = BTreeMap::new();
        lowerability.insert(
            f.clone(),
            LowerabilityStatus::Unsupported {
                reason: "native lowering has no checked division trap metadata".to_string(),
            },
        );
        lowerability.insert(
            g.clone(),
            LowerabilityStatus::Deferred {
                later_stage: "NC5-erasure-runtime-ir".to_string(),
                reason: "closure representation is not selected in NC3".to_string(),
            },
        );
        lowerability.insert(
            h.clone(),
            LowerabilityStatus::RequiresFeature {
                feature: "native-ffi-v1".to_string(),
                reason: "FFI lowering must be explicitly enabled".to_string(),
            },
        );
        lowerability.insert(
            i.clone(),
            LowerabilityStatus::Explicit {
                state: "blocked-by-policy".to_string(),
                reason: "policy state has no continue semantics for this consumer".to_string(),
            },
        );
        lowerability.insert(ok.clone(), LowerabilityStatus::Supported);

        ensure_lowerable_for_target([&ok], &lowerability)
            .expect("supported entries must be accepted by the package-side gate");

        let err = ensure_lowerable_for_target([&f], &lowerability).unwrap_err();

        assert_eq!(
            err,
            LoweringReadinessError::Blocked {
                symbol: f,
                status: LowerabilityStatus::Unsupported {
                    reason: "native lowering has no checked division trap metadata".to_string(),
                },
            },
            "reachable unsupported entries must fail loudly before erasure/runtime IR"
        );

        let err = ensure_lowerable_for_target([&g], &lowerability).unwrap_err();

        assert_eq!(
            err,
            LoweringReadinessError::Blocked {
                symbol: g,
                status: LowerabilityStatus::Deferred {
                    later_stage: "NC5-erasure-runtime-ir".to_string(),
                    reason: "closure representation is not selected in NC3".to_string(),
                },
            },
            "deferred entries must fail closed for a target lowerer that is not the named stage"
        );

        let err = ensure_lowerable_for_target([&h], &lowerability).unwrap_err();

        assert_eq!(
            err,
            LoweringReadinessError::Blocked {
                symbol: h,
                status: LowerabilityStatus::RequiresFeature {
                    feature: "native-ffi-v1".to_string(),
                    reason: "FFI lowering must be explicitly enabled".to_string(),
                },
            },
            "requires-feature entries must fail closed unless a versioned feature consumer handles them"
        );

        let err = ensure_lowerable_for_target([&i], &lowerability).unwrap_err();

        assert_eq!(
            err,
            LoweringReadinessError::Blocked {
                symbol: i,
                status: LowerabilityStatus::Explicit {
                    state: "blocked-by-policy".to_string(),
                    reason: "policy state has no continue semantics for this consumer".to_string(),
                },
            },
            "unknown explicit states must not default to supported"
        );

        let missing = decl_symbol("missing_lowerability");
        let err = ensure_lowerable_for_target([&missing], &lowerability).unwrap_err();

        assert_eq!(
            err,
            LoweringReadinessError::MissingLowerability { symbol: missing },
            "missing lowerability metadata must not default to supported"
        );
    }

    #[test]
    fn lowerability_metadata_is_semantic_and_stably_ordered() {
        let f = decl_symbol("f");
        let g = decl_symbol("g");
        let mut a = CheckedCoreSemanticInputs::default();
        a.lowerability
            .insert(g.clone(), LowerabilityStatus::Supported);
        a.lowerability.insert(
            f.clone(),
            LowerabilityStatus::Deferred {
                later_stage: "NC5-erasure-runtime-ir".to_string(),
                reason: "needs erased closure representation".to_string(),
            },
        );

        let mut b = CheckedCoreSemanticInputs::default();
        b.lowerability.insert(
            f.clone(),
            LowerabilityStatus::Deferred {
                later_stage: "NC5-erasure-runtime-ir".to_string(),
                reason: "needs erased closure representation".to_string(),
            },
        );
        b.lowerability
            .insert(g.clone(), LowerabilityStatus::Supported);

        let mut changed = a.clone();
        changed.lowerability.insert(
            f,
            LowerabilityStatus::Unsupported {
                reason: "not lowerable by this compiler stage".to_string(),
            },
        );

        assert_eq!(canonical_semantic_bytes(&a), canonical_semantic_bytes(&b));
        assert_ne!(semantic_fingerprint(&a), semantic_fingerprint(&changed));
    }

    #[test]
    fn acceptance_examples_fit_metadata_without_runtime_layout() {
        let bool_ty = decl_symbol("Bool");
        let false_ctor = StableSymbol::constructor(&bool_ty, "False");
        let true_ctor = StableSymbol::constructor(&bool_ty, "True");
        let nat_ty = decl_symbol("Nat");
        let zero_ctor = StableSymbol::constructor(&nat_ty, "Zero");
        let succ_ctor = StableSymbol::constructor(&nat_ty, "Succ");
        let option_ty = decl_symbol("Option");
        let list_ty = decl_symbol("List");
        let eq_class = decl_symbol("Eq");
        let eq_bool_dict = decl_symbol("EqBoolDict");
        let add_nat = StableSymbol::primitive("nat_add");
        let append_group = decl_symbol("List.append.group");
        let effectful = decl_symbol("print_line");
        let cap = StableSymbol::new(
            SymbolNamespace::Metadata,
            vec!["pkg".to_string(), "ConsoleCap".to_string()],
        );

        let mut inputs = CheckedCoreSemanticInputs::default();
        inputs.data_metadata.insert(
            bool_ty.clone(),
            DataMetadata {
                parameter_count: 0,
                index_count: 0,
                constructors: vec![
                    ConstructorMetadata {
                        symbol: false_ctor,
                        argument_count: 0,
                        target_index_count: 0,
                        recursive_positions: Vec::new(),
                        lifted_ih_positions: Vec::new(),
                        binder_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        lowerability: LowerabilityStatus::Supported,
                    },
                    ConstructorMetadata {
                        symbol: true_ctor,
                        argument_count: 0,
                        target_index_count: 0,
                        recursive_positions: Vec::new(),
                        lifted_ih_positions: Vec::new(),
                        binder_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        lowerability: LowerabilityStatus::Supported,
                    },
                ],
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.data_metadata.insert(
            nat_ty.clone(),
            DataMetadata {
                parameter_count: 0,
                index_count: 0,
                constructors: vec![
                    ConstructorMetadata {
                        symbol: zero_ctor,
                        argument_count: 0,
                        target_index_count: 0,
                        recursive_positions: Vec::new(),
                        lifted_ih_positions: Vec::new(),
                        binder_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        lowerability: LowerabilityStatus::Supported,
                    },
                    ConstructorMetadata {
                        symbol: succ_ctor,
                        argument_count: 1,
                        target_index_count: 0,
                        recursive_positions: vec![0],
                        lifted_ih_positions: Vec::new(),
                        binder_ih_positions: Vec::new(),
                        support_evidence: Vec::new(),
                        lowerability: LowerabilityStatus::Supported,
                    },
                ],
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.data_metadata.insert(
            option_ty,
            DataMetadata {
                parameter_count: 1,
                index_count: 0,
                constructors: Vec::new(),
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.data_metadata.insert(
            list_ty,
            DataMetadata {
                parameter_count: 1,
                index_count: 0,
                constructors: Vec::new(),
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.class_instance_metadata.insert(
            eq_class.clone(),
            ClassInstanceMetadata {
                kind: ClassInstanceKind::Dictionary,
                class_symbol: Some(eq_class.clone()),
                dictionary_symbol: Some(eq_bool_dict),
                head_symbol: Some(bool_ty),
                field_order: vec!["eq".to_string(), "refl".to_string()],
                runtime_fields: BTreeSet::from(["eq".to_string()]),
                law_fields: BTreeSet::from(["refl".to_string()]),
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.primitive_metadata.insert(
            add_nat,
            PrimitiveMetadata {
                registry_symbol: "nat_add".to_string(),
                reduction: PrimitiveReductionMetadata::Op,
                partiality: PartialityMetadata::Total,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.recursion_metadata.insert(
            append_group.clone(),
            RecursionMetadata {
                group_members: vec![append_group],
                admission: RecursionAdmission::AcceptedStructural,
                scc_index: 0,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        inputs.effects_foreign_metadata.insert(
            effectful,
            EffectsForeignMetadata {
                declared_effects: BTreeSet::from(["Console".to_string()]),
                capabilities: BTreeSet::from([cap]),
                foreign_symbol: None,
                boundary: EffectBoundary::Effectful,
                runtime_checks: BTreeSet::new(),
                lowerability: LowerabilityStatus::Supported,
            },
        );

        assert!(!canonical_semantic_bytes(&inputs).is_empty());
    }

    #[test]
    fn emitter_adds_v0_schema_hashes_and_validates_representative_fixtures() {
        // Rework (Q-RESIDUE, 2026-07-21): `representative_checked_core_
        // fixtures` is a growable representative corpus (today one entry);
        // pinning its length froze that growth for no semantic reason. This
        // only asserts the corpus is non-vacuous, so the loop below actually
        // validates something, and validates every entry it contains.
        let fixtures = representative_checked_core_fixtures().unwrap();

        assert!(
            !fixtures.is_empty(),
            "the representative corpus must not be vacuously empty"
        );
        for fixture in fixtures {
            assert_eq!(
                fixture.package.header.version,
                Some(CHECKED_CORE_SCHEMA_VERSION)
            );
            assert_eq!(
                fixture.package.header.package_kind,
                CHECKED_CORE_PACKAGE_KIND
            );
            validate_checked_core_package(&fixture.package).unwrap();
            assert!(!fixture.package.canonical_bytes().is_empty());
        }
    }

    #[test]
    fn validator_rejects_missing_or_unsupported_artifact_versions() {
        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;

        package.header.version = Some(CHECKED_CORE_SCHEMA_VERSION + 1);
        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::UnsupportedVersion {
                found: CHECKED_CORE_SCHEMA_VERSION + 1,
            }
        );

        package.header.version = None;
        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::MissingVersion
        );
    }

    #[test]
    fn validator_rejects_bad_kind_empty_header_and_incomplete_lowerability() {
        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;

        package.header.package_kind = "UncheckedCorePackage".to_string();
        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::UnsupportedPackageKind {
                found: "UncheckedCorePackage".to_string(),
            }
        );

        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        package.header.kernel_ref.clear();
        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::EmptyHeaderField {
                field: "kernel_ref",
            }
        );

        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        let bool_ty = StableSymbol::declaration("fixture", &["Core"], "Bool");
        package.artifact.semantic.lowerability.remove(&bool_ty);
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );

        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::MissingLowerability { symbol: bool_ty },
        );
    }

    #[test]
    fn validator_rejects_unsupported_entries_without_blocking_lowerability() {
        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        let bool_ty = StableSymbol::declaration("fixture", &["Core"], "Bool");
        package
            .artifact
            .semantic
            .unsupported
            .insert(bool_ty.clone(), b"must block if unsupported".to_vec());
        package
            .artifact
            .semantic
            .lowerability
            .insert(bool_ty.clone(), LowerabilityStatus::Supported);
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );

        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::UnsupportedEntryNotBlocking { symbol: bool_ty },
        );
    }

    #[test]
    fn validator_rejects_dependency_hash_lane_mismatch_after_hash_recompute() {
        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        let dependency = StableSymbol::new(
            SymbolNamespace::Dependency,
            vec!["dep-pkg".to_string(), "checked-core".to_string()],
        );
        package.artifact.semantic.symbols.insert(dependency.clone());
        package
            .artifact
            .semantic
            .dependency_semantic_hashes
            .insert(dependency.clone(), "sha256:semantic-lane".to_string());
        package
            .header
            .dependency_semantic_hashes
            .insert(dependency, "sha256:header-lane".to_string());
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );

        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::DependencySemanticHashesMismatch,
            "hash recomputation must not hide disagreement between header and semantic dependency closures"
        );
    }

    #[test]
    fn emitter_materializes_missing_compiler_metadata_as_unsupported() {
        let f = decl_symbol("stage_gap");
        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic.symbols.insert(f.clone());
        semantic
            .declarations
            .insert(f.clone(), b"checked-core".to_vec());

        let package = emit_checked_core_package(
            fixture_header("stage_gap"),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .unwrap();

        assert!(
            package.artifact.semantic.unsupported.contains_key(&f),
            "the emitter must materialize a loud unsupported entry, not omit compiler metadata"
        );
        assert!(matches!(
            package.artifact.semantic.lowerability.get(&f),
            Some(LowerabilityStatus::Unsupported { .. })
        ));

        let err = consume_checked_core_package_for_target(&package, [&f]).unwrap_err();
        assert!(
            matches!(err, CheckedCorePackageError::LoweringReadiness(_)),
            "target consumption must fail before erasure/runtime IR when closure reaches the unsupported entry"
        );
    }

    #[test]
    fn package_consumer_uses_artifact_without_surface_source() {
        let mut fixture = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        fixture.artifact.source_identity.clear();
        fixture.artifact.annotations.clear();
        fixture.core_semantic_hash = semantic_fingerprint(&fixture.artifact.semantic);
        fixture.artifact_hash = package_artifact_fingerprint(
            &fixture.header,
            &fixture.artifact,
            fixture.core_semantic_hash,
        );

        let target = StableSymbol::declaration("fixture", &["Core"], "Bool");
        let consumed = consume_checked_core_package_for_target(&fixture, [&target]).unwrap();

        assert_eq!(consumed.core_semantic_hash, fixture.core_semantic_hash);
        assert!(
            consumed.symbols.contains(&target),
            "consume path should read the checked-core artifact symbol table, not surface source"
        );
    }

    /// Promise class: normative compatibility vector (46 §§3.1, 4).
    /// MEASURED: the pre-W3 v0 fixture keeps both stored fingerprints from
    /// the earlier emitter and admits inspection with no plan section.
    /// CLAIMED: an older v0 artifact need not be rehashed to validate.
    /// THE GAP: a selected transparent body still needs its plan to lower.
    #[test]
    fn earlier_v0_package_keeps_its_stored_hashes_and_inspection() {
        let package = representative_checked_core_fixtures()
            .expect("earlier v0 fixture")
            .pop()
            .unwrap()
            .package;
        assert!(package.artifact.semantic.omega_erasure_plans.is_empty());
        assert!(package.artifact.semantic.all_support_origins.is_empty());
        // Captured from the pre-W3 v0 emitter on origin/main 337faba62.
        assert_eq!(package.core_semantic_hash, 0x3c35_abb3_d8de_b8ea);
        assert_eq!(package.artifact_hash, 0x23d4_d551_775c_12cd);
        validate_checked_core_package(&package).expect("stored v0 hashes validate");
        let target = StableSymbol::declaration("fixture", &["Core"], "Bool");
        consume_checked_core_package_for_target(&package, [&target])
            .expect("earlier v0 remains inspectable without raw source");
    }

    /// The Direct bit grants authority to erase a support field as a lifted
    /// host result. Changing that bit alone must change the checked identity.
    #[test]
    fn checked_support_direct_leaf_bit_changes_the_semantic_hash() {
        let support = StableSymbol::declaration("fixture", &[], "Bag#1");
        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic.all_support_origins.insert(
            support.clone(),
            StableSymbol::declaration("fixture", &[], "Bag"),
        );
        semantic.data_metadata.insert(support.clone(), DataMetadata {
            parameter_count: 2,
            index_count: 1,
            constructors: vec![ConstructorMetadata {
                symbol: StableSymbol::new(SymbolNamespace::Constructor,
                    vec!["fixture".into(), "Bag#1".into(), "ctor_0".into()]),
                argument_count: 2,
                target_index_count: 1,
                recursive_positions: vec![],
                lifted_ih_positions: vec![],
                binder_ih_positions: vec![],
                support_evidence: vec![SupportEvidence {
                    source_position: 0,
                    direct_leaf: true,
                }],
                lowerability: LowerabilityStatus::Supported,
            }],
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        });
        let direct = semantic_fingerprint(&semantic);
        semantic.data_metadata.get_mut(&support).unwrap().constructors[0]
            .support_evidence[0].direct_leaf = false;
        assert_ne!(semantic_fingerprint(&semantic), direct);
    }

    /// Promise class: durable invariant (46 §§3.1, 4; W3 hash case).
    /// MEASURED: removing one valid Ω binder id, with every other semantic
    /// input held fixed, changes the core hash. Keeping its old claimed hash
    /// while recomputing the envelope hash fails at the semantic-hash gate.
    /// CLAIMED: plans are part of checked-core meaning, not mere annotations.
    /// THE GAP: structural validation cannot certify that either plan is the
    /// correct erasure; it establishes hash participation and tag admission.
    #[test]
    fn changing_only_a_valid_omega_binder_changes_core_hash() {
        let mut env = crate::ElabEnv::new().expect("prelude");
        let int_id = env.globals["Int"];
        let int_ty = Term::const_(int_id, Vec::new());
        let seven = Term::IntLit(BigInt::from(7));
        let proposition = Term::Eq(
            Box::new(int_ty.clone()),
            Box::new(seven.clone()),
            Box::new(seven.clone()),
        );
        let alias_id = declare_def(
            &mut env.env,
            Vec::new(),
            Term::Omega(Level::zero()),
            proposition,
        )
        .expect("checked proof alias");
        let alias_ty = Term::const_(alias_id, Vec::new());
        let body = Term::lam(alias_ty.clone(), seven);
        let function_ty = Term::pi(alias_ty, int_ty.clone());
        let function_id = declare_def(&mut env.env, Vec::new(), function_ty.clone(), body.clone())
            .expect("checked Ω-binder function");
        let int_symbol = StableSymbol::primitive("int");
        let alias_symbol = decl_symbol("alias_proof");
        let function_symbol = decl_symbol("erases_binder");
        let table = table_many(&[
            (int_id, int_symbol.clone()),
            (alias_id, alias_symbol.clone()),
            (function_id, function_symbol.clone()),
        ]);
        let mut semantic = CheckedCoreSemanticInputs::default();
        semantic
            .symbols
            .extend([int_symbol, alias_symbol.clone(), function_symbol.clone()]);
        for (id, symbol) in [
            (alias_id, alias_symbol),
            (function_id, function_symbol.clone()),
        ] {
            let decl = env.env.lookup(id).expect("admitted declaration");
            let Decl::Transparent { ty, body, .. } = decl else {
                panic!("both declarations must be checked bodies")
            };
            semantic.declarations.insert(
                symbol.clone(),
                canonical_decl_bytes(decl, &table).expect("canonical declaration"),
            );
            semantic.omega_erasure_plans.insert(
                symbol.clone(),
                crate::omega_erasure::omega_erasure_plan(&env.env, body, ty)
                    .expect("kernel-classified plan"),
            );
            semantic
                .lowerability
                .insert(symbol, LowerabilityStatus::Supported);
        }
        let original = emit_checked_core_package(
            body_view_header(),
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: BTreeMap::new(),
                annotations: BTreeMap::new(),
            },
        )
        .expect("complete W3 package");
        let mut altered = original.artifact.clone();
        assert!(altered.semantic.omega_erasure_plans[&function_symbol]
            .erased_binders
            .contains(&0));
        altered
            .semantic
            .omega_erasure_plans
            .get_mut(&function_symbol)
            .unwrap()
            .erased_binders
            .remove(&0);
        let mut changed = emit_checked_core_package(original.header.clone(), altered)
            .expect("omitting a binder id remains structurally well formed");
        assert_ne!(original.core_semantic_hash, changed.core_semantic_hash);
        changed.core_semantic_hash = original.core_semantic_hash;
        changed.artifact_hash = package_artifact_fingerprint(
            &changed.header,
            &changed.artifact,
            changed.core_semantic_hash,
        );
        assert!(matches!(
            validate_checked_core_package(&changed),
            Err(CheckedCorePackageError::SemanticHashMismatch { .. })
        ));
    }

    #[test]
    fn validator_rejects_semantic_and_artifact_hash_mismatches() {
        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        let bool_ty = StableSymbol::declaration("fixture", &["Core"], "Bool");
        package
            .artifact
            .semantic
            .declarations
            .insert(bool_ty, b"tampered".to_vec());

        assert!(matches!(
            validate_checked_core_package(&package),
            Err(CheckedCorePackageError::SemanticHashMismatch { .. })
        ));

        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        package.artifact.annotations.insert(
            "diagnostic.display".to_string(),
            b"changed envelope only".to_vec(),
        );
        assert!(matches!(
            validate_checked_core_package(&package),
            Err(CheckedCorePackageError::ArtifactHashMismatch { .. })
        ));
    }

    #[test]
    fn validator_rejects_orphan_metadata_after_emission() {
        let mut package = representative_checked_core_fixtures()
            .unwrap()
            .pop()
            .unwrap()
            .package;
        let add = StableSymbol::primitive("nat_add");
        package.artifact.semantic.symbols.remove(&add);
        package.core_semantic_hash = semantic_fingerprint(&package.artifact.semantic);
        package.artifact_hash = package_artifact_fingerprint(
            &package.header,
            &package.artifact,
            package.core_semantic_hash,
        );

        assert_eq!(
            validate_checked_core_package(&package).unwrap_err(),
            CheckedCorePackageError::MissingSymbol {
                section: "primitive_refs",
                symbol: add,
            }
        );
    }
}
