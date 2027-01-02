//! NC10 compiler driver boundary.
//!
//! This module is deliberately still on the Language side of the compiler
//! boundary: Ken source is elaborated and admitted into the kernel, then emitted
//! as `CheckedCorePackage v0`. Target selection is package metadata and report
//! shaping only; it does not claim runtime lowering, native artifacts, or
//! validation facts.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use ken_kernel::{Context, Decl, GlobalEnv, GlobalId, Term};

use crate::checked_core::{
    canonical_decl_bytes, canonical_symbol_bytes, canonical_temporal_bytes, canonical_term_bytes,
    checked_core_declaration_body_view, emit_checked_core_package, semantic_fingerprint,
    validate_checked_core_package, validated_checked_core_package, validated_declaration_body_view,
    validated_declaration_body_view_as_written,
    validated_declaration_body_view_with_type_arguments, AssumptionTrustKind,
    AssumptionTrustMetadata, BodyTypeArguments, CanonicalEncodingError, CheckedCoreArtifactInputs,
    CheckedCoreBodyTerm, CheckedCoreBodyViewError, CheckedCoreBodyViewSelection,
    CheckedCorePackage, CheckedCorePackageError, CheckedCorePackageHeader,
    CheckedCoreSemanticInputs, ConstructorMetadata, DataMetadata, LowerabilityStatus, SupportEvidence,
    ObligationMetadata, ObligationStatus, PartialityMetadata, PrimitiveMetadata,
    PrimitiveReductionMetadata, RecursionAdmission, RecursionMetadata, StableSymbol,
    StableSymbolTable, SymbolNamespace, ValidatedCheckedCorePackage,
};
use crate::extract::{v2_extract_with_suffixes, ObligationTriple, ProvKind};
use crate::program_admission::{admit_checked_main, CheckedMainDescriptor, ProgramAdmissionError};
use crate::saved_export::literal_payload;
use crate::{ElabEnv, ElabError, ElabResult};

mod bracket_regions;
#[cfg(test)]
mod closure_index_tests;
mod constructor_digests;
#[cfg(test)]
mod delegated_tests;
mod library_classes;
mod library_effects;
mod library_import;
mod library_instances;
mod library_modules;
mod library_types;
#[cfg(test)]
mod literal_value_tests;
#[cfg(test)]
mod field_name_tests;
#[cfg(test)]
mod fold_slot_tests;
mod native_library;
#[cfg(test)]
mod px10_plan_census_tests;
mod stored_functions;
mod way_back;
use bracket_regions::collect_normalized_bracket_regions;
use library_import::{import_libraries, ImportingProgram};
use stored_functions::StoringProgram;
use way_back::{with_way_back, Choices, FormTry, Forms};
use constructor_digests::constructor_digests;
pub use bracket_regions::NormalizedBracketRegion;
pub use library_classes::{DeclaredClass, DeclaredField, DeclaredInstance, InstanceHead};
pub use library_effects::{DeclaredEffects, DeclaredFact, Premises};
pub use library_import::{
    Companions, ImportedLibraries, LibraryImport, LibraryImportCheck,
};
pub use library_instances::MissingInstance;
pub use native_library::{
    build_native_library, CheckedLibraryExport, MissingIntroduction, NativeLibraryBuildOutput,
    NativeLibraryCompanion, NativeLibraryExport, UnnamedReason, UnnamedType,
};

const PRODUCER: &str = "ken-elaborator:compiler-driver:nc10";
const KERNEL_REF: &str = "ken-kernel:current";
const SPEC_REF: &str = "docs/program/wp/NC10-compiler-driver-target-selection.md";
const PRIMITIVE_REGISTRY_REF: &str = "spec/10-kernel/18a-primitive-registry.md:current";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompilerSource {
    pub name: String,
    pub text: String,
    /// Explicit catalog roots for a pathless native source, or roots derived
    /// from its actual source path by the CLI caller.
    pub roots: Vec<std::path::PathBuf>,
}

impl CompilerSource {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            text: text.into(),
            roots: Vec::new(),
        }
    }

    pub fn with_roots(mut self, roots: Vec<std::path::PathBuf>) -> Self {
        self.roots = roots;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompilerManifest {
    pub package_name: String,
    pub targets: Vec<ManifestTarget>,
}

impl CompilerManifest {
    pub fn new(package_name: impl Into<String>, targets: Vec<ManifestTarget>) -> Self {
        Self {
            package_name: package_name.into(),
            targets,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestTarget {
    pub symbol: StableSymbol,
    pub kind: CompilerTargetKind,
    pub package_identity: Option<StableSymbol>,
    pub lowerability: Option<LowerabilityStatus>,
}

impl ManifestTarget {
    pub fn executable(symbol: StableSymbol) -> Self {
        Self {
            symbol,
            kind: CompilerTargetKind::Executable,
            package_identity: None,
            lowerability: None,
        }
    }

    pub fn library(symbol: StableSymbol) -> Self {
        Self {
            symbol,
            kind: CompilerTargetKind::Library,
            package_identity: None,
            lowerability: None,
        }
    }

    pub fn non_runtime(symbol: StableSymbol) -> Self {
        Self {
            symbol,
            kind: CompilerTargetKind::NonRuntime,
            package_identity: None,
            lowerability: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompilerTargetKind {
    Executable,
    Library,
    NonRuntime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetSelector {
    StableSymbol {
        package_identity: StableSymbol,
        symbol: StableSymbol,
        kind: CompilerTargetKind,
    },
    Manifest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompilerDriverOutput {
    pub package: CheckedCorePackage,
    pub report: TargetSelectionReport,
    pub closures: Vec<TargetClosure>,
    pub executable_entrypoints: Vec<ExecutableEntrypointPackage>,
}

/// Closed, backend-neutral denotation selected for one B1 export transaction.
///
/// Construction is deliberately confined to [`compile_checked_target_denotation`]:
/// callers can inspect the selected identity but cannot manufacture a graph,
/// declared row, or closure binding independently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedTargetDenotationV1 {
    pub(crate) target_name: String,
    pub(crate) target_symbol: StableSymbol,
    pub(crate) package_identity: StableSymbol,
    pub(crate) core_semantic_hash: u64,
    pub(crate) artifact_hash: u64,
    pub(crate) closure_identity: u64,
    pub(crate) declared_effects: crate::effects::EffectRow,
    pub(crate) package: CheckedCorePackage,
    pub(crate) perform_nodes: BTreeSet<CheckedPerformNodeV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CheckedPerformNodeV1 {
    Host {
        family_symbol: StableSymbol,
        operation: ken_host::HostOpV1,
    },
    L5 {
        family_symbol: StableSymbol,
        operation_symbol: StableSymbol,
    },
}

impl CheckedTargetDenotationV1 {
    pub fn target_name(&self) -> &str {
        &self.target_name
    }

    pub fn target_symbol(&self) -> &StableSymbol {
        &self.target_symbol
    }
}

#[derive(Debug)]
pub enum CheckedTargetDenotationError {
    Driver(CompilerDriverError),
    Erasure(crate::erasure::ErasureError),
    MissingSourceTarget { name: String },
    NonTransparentTarget { symbol: StableSymbol },
    NonClosedPerformGraph { reason: String },
}

impl fmt::Display for CheckedTargetDenotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Driver(error) => error.fmt(f),
            Self::Erasure(error) => error.fmt(f),
            Self::MissingSourceTarget { name } => {
                write!(f, "checked export target {name} is not admitted")
            }
            Self::NonTransparentTarget { symbol } => {
                write!(f, "checked export target {symbol} is not transparent")
            }
            Self::NonClosedPerformGraph { reason } => {
                write!(
                    f,
                    "checked export target has no closed perform graph: {reason}"
                )
            }
        }
    }
}

impl std::error::Error for CheckedTargetDenotationError {}

impl From<CompilerDriverError> for CheckedTargetDenotationError {
    fn from(value: CompilerDriverError) -> Self {
        Self::Driver(value)
    }
}

impl From<crate::erasure::ErasureError> for CheckedTargetDenotationError {
    fn from(value: crate::erasure::ErasureError) -> Self {
        Self::Erasure(value)
    }
}

impl From<ElabError> for CheckedTargetDenotationError {
    fn from(value: ElabError) -> Self {
        Self::Driver(CompilerDriverError::Elaboration(value))
    }
}

impl From<CheckedCorePackageError> for CheckedTargetDenotationError {
    fn from(value: CheckedCorePackageError) -> Self {
        Self::Driver(CompilerDriverError::Package(value))
    }
}

/// Hash-free semantic entrypoint plan. Construction is confined to the
/// checked native-production transaction below.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeEntrypointPlanV1 {
    pub(crate) main: StableSymbol,
    pub(crate) process_input: StableSymbol,
    pub(crate) process_input_constructor: StableSymbol,
    pub(crate) program_caps: StableSymbol,
    pub(crate) program_caps_constructor: StableSymbol,
    pub(crate) cap: StableSymbol,
    pub(crate) authority_constructor: StableSymbol,
    pub(crate) host_io: StableSymbol,
    pub(crate) host_exit: StableSymbol,
    pub(crate) exit_code: StableSymbol,
    pub(crate) success_constructor: StableSymbol,
    pub(crate) failure_constructor: StableSymbol,
    pub(crate) ret_constructor: StableSymbol,
    pub(crate) list_nil_constructor: StableSymbol,
    pub(crate) list_cons_constructor: StableSymbol,
    pub(crate) prod_constructor: StableSymbol,
    pub(crate) authority_name: String,
    pub(crate) fs_root_spec: ken_host::FsRootSpec,
    pub(crate) symlink: ken_host::SymlinkPolicy,
    pub(crate) resolve_table: Option<ken_host::FsRootSpec>,
    pub(crate) process_declared: bool,
    pub(crate) net_scope: u8,
    pub(crate) allow_root_execution: bool,
}

impl NativeEntrypointPlanV1 {
    pub fn main(&self) -> &StableSymbol {
        &self.main
    }

    pub fn authority_name(&self) -> &str {
        &self.authority_name
    }

    pub fn allows_root_execution(&self) -> bool {
        self.allow_root_execution
    }

    pub fn fs_root_spec(&self) -> &ken_host::FsRootSpec {
        &self.fs_root_spec
    }

    pub fn matches_transport_hash(&self, transport_hash: u64) -> bool {
        fingerprint(&canonical_native_entrypoint_plan_bytes(self)) == transport_hash
    }
}

/// No `PartialEq`/`Eq`: see `RT-VALUE-TOTALITY-P2` `D2`.
#[derive(Clone, Debug)]
pub struct NativeProgramBuildOutput {
    pub package: CheckedCorePackage,
    pub open_obligation_reports: Vec<String>,
    pub plan: NativeEntrypointPlanV1,
    pub plan_transport_hash: u64,
    pub closure: TargetClosure,
    pub executable_closure: BTreeSet<StableSymbol>,
    pub runtime_program: Box<ken_runtime::RuntimeProgram>,
    pub executable_entrypoint: ExecutableEntrypointPackage,
    pub artifact: ken_runtime::BoundProcessExecutableArtifact,
    pub report: TargetSelectionReport,
}

#[derive(Debug)]
pub enum NativeProgramBuildError {
    Driver(CompilerDriverError),
    Admission(ProgramAdmissionError),
    Erasure(crate::erasure::ErasureError),
    Packaging(ken_runtime::ObjectLinkerPackagingError),
    Unavailable(UnavailableLane),
    /// A library export that the profile of `49-library-artifact-contract.md`
    /// does not admit.
    LibraryExport { name: String, reason: String },
    /// A library that `49-library-artifact-contract.md` section 6 refuses.
    LibraryImport {
        library: String,
        check: LibraryImportCheck,
        reason: String,
    },
    /// The kernel's refusal of two types that hold different declarations of one name,
    /// with a line for each two of them.
    Namesakes {
        error: CompilerDriverError,
        pairs: Vec<String>,
    },
}

impl fmt::Display for NativeProgramBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Driver(error) => error.fmt(f),
            Self::Admission(error) => write!(f, "program admission failed: {error:?}"),
            Self::Erasure(error) => error.fmt(f),
            Self::Packaging(error) => error.fmt(f),
            Self::Unavailable(lane) => write!(f, "{}: {}", lane.lane, lane.reason),
            Self::LibraryExport { name, reason } => write!(f, "library export {name}: {reason}"),
            Self::LibraryImport {
                library,
                check,
                reason,
            } => write!(f, "library {library}: {check}: {reason}"),
            Self::Namesakes { error, pairs } => {
                error.fmt(f)?;
                pairs.iter().try_for_each(|pair| write!(f, "\n{pair}"))
            }
        }
    }
}

impl std::error::Error for NativeProgramBuildError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetSelectionReport {
    pub package_identity: StableSymbol,
    pub core_semantic_hash: u64,
    pub artifact_hash: u64,
    pub report_identity: u64,
    pub checked_core_emission: ReportFact,
    pub selected_targets: Vec<SelectedTargetReport>,
    pub runtime_lowering: ReportFact,
    pub native_artifact: ReportFact,
    pub validation_facts: ReportFact,
    pub dependency_semantic_hashes: BTreeMap<StableSymbol, String>,
    pub obligations: BTreeSet<StableSymbol>,
    pub assumptions: BTreeSet<StableSymbol>,
    pub unsupported_lanes: BTreeMap<StableSymbol, Vec<UnavailableLane>>,
    pub trusted_base_delta: BTreeSet<StableSymbol>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedTargetReport {
    pub package_identity: StableSymbol,
    pub symbol: StableSymbol,
    pub kind: CompilerTargetKind,
    pub lowerability: Option<LowerabilityStatus>,
    pub lanes: Vec<UnavailableLane>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetClosure {
    pub package_identity: StableSymbol,
    pub target: SelectedTargetReport,
    pub closure_identity: u64,
    pub reachable_declarations: BTreeSet<StableSymbol>,
    pub external_symbols: BTreeSet<StableSymbol>,
    pub semantic: CheckedCoreSemanticInputs,
    pub report: TargetClosureReport,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetClosureReport {
    pub package_identity: StableSymbol,
    pub target_symbol: StableSymbol,
    pub target_kind: CompilerTargetKind,
    pub package_core_semantic_hash: u64,
    pub package_artifact_hash: u64,
    pub closure_semantic_hash: u64,
    pub closure_identity: u64,
    pub reachable_declarations: BTreeSet<StableSymbol>,
    pub external_symbols: BTreeSet<StableSymbol>,
    pub dependency_semantic_hashes: BTreeMap<StableSymbol, String>,
    pub imported_declaration_refs: BTreeMap<StableSymbol, StableSymbol>,
    pub dictionary_runtime_fields: BTreeMap<StableSymbol, BTreeSet<String>>,
    pub dictionary_erased_fields: BTreeMap<StableSymbol, BTreeSet<String>>,
    pub obligations: BTreeSet<StableSymbol>,
    pub assumptions: BTreeSet<StableSymbol>,
    pub lowerability: BTreeMap<StableSymbol, LowerabilityStatus>,
    pub unsupported_lanes: BTreeMap<StableSymbol, Vec<UnavailableLane>>,
    pub trusted_base_delta: BTreeSet<StableSymbol>,
    pub runtime_lowering: ReportFact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableEntrypointPackage {
    pub package_identity: StableSymbol,
    pub package_core_semantic_hash: u64,
    pub package_artifact_hash: u64,
    pub target_symbol: StableSymbol,
    pub target_kind: CompilerTargetKind,
    pub closure_identity: u64,
    pub closure_semantic_hash: u64,
    pub metadata_identity: u64,
    pub closed_entry: ExecutableEntrypointVerdict,
    pub dependency_closure: ExecutableDependencyClosure,
    pub required_runtime_support: BTreeSet<ExecutableRuntimeSupport>,
    pub argument_packaging: ExecutableArgumentPackaging,
    pub result_observation: ExecutableResultObservation,
    pub trap_contract: ExecutableTrapContract,
    pub report_contract: ExecutableReportContract,
    pub unsupported_lanes: BTreeMap<StableSymbol, Vec<UnavailableLane>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutableEntrypointVerdict {
    ClosedKenOnly,
    Unavailable { lanes: Vec<UnavailableLane> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutableDependencyClosure {
    ClosedKenOnly,
    ImportsUnavailable {
        external_symbols: BTreeSet<StableSymbol>,
        imported_declaration_refs: BTreeMap<StableSymbol, StableSymbol>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExecutableRuntimeSupport {
    RuntimeValues,
    FunctionCalls,
    PrimitiveValues,
    PrimitiveOperations,
    AlgebraicData,
    PatternMatching,
    RecordsSigma,
    Dictionaries,
    Recursion,
    TrapReporting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableArgumentPackaging {
    pub shape: ExecutableArgumentShape,
    pub evidence_source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutableArgumentShape {
    ClosedNullary,
    CheckedProgramAbi,
    UnsupportedRuntimeArguments { parameter_count: usize },
    Unavailable { lane: UnavailableLane },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableResultObservation {
    pub shape: ExecutableResultShape,
    pub evidence_source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutableResultShape {
    RuntimeValue,
    Unavailable { lane: UnavailableLane },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableTrapContract {
    pub shape: ExecutableTrapShape,
    pub blocking_lanes: BTreeMap<StableSymbol, Vec<UnavailableLane>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutableTrapShape {
    RuntimeTrapReport,
    Unavailable { lane: UnavailableLane },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableReportContract {
    pub target_closure_identity: u64,
    pub target_closure_report_hash: u64,
    pub evidence_source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportFact {
    Emitted,
    Unavailable(UnavailableLane),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnavailableLane {
    pub lane: String,
    pub reason: String,
}

impl UnavailableLane {
    fn new(lane: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            lane: lane.into(),
            reason: reason.into(),
        }
    }
}

#[derive(Debug)]
pub enum CompilerDriverError {
    EmptyPackageName,
    EmptySourceSet,
    Io(String),
    Elaboration(ElabError),
    Package(CheckedCorePackageError),
    OmegaErasurePlan {
        symbol: StableSymbol,
        reason: String,
    },
    MissingTarget {
        symbol: StableSymbol,
    },
    AmbiguousManifestTarget {
        package_identity: StableSymbol,
        count: usize,
    },
    MismatchedPackageIdentity {
        expected: StableSymbol,
        found: StableSymbol,
    },
    TargetFromDifferentPackage {
        expected_package: String,
        symbol: StableSymbol,
    },
    MissingStableSymbol {
        id: GlobalId,
    },
    MissingLiteralValue {
        symbol: StableSymbol,
    },
    DuplicateStableSymbol {
        symbol: StableSymbol,
        first: GlobalId,
        second: GlobalId,
    },
    DuplicateObligationId {
        obligation: StableSymbol,
        first_owner: StableSymbol,
        second_owner: StableSymbol,
    },
    PackageReferenceOutsidePackage {
        declaration: StableSymbol,
        referenced: StableSymbol,
    },
    MissingClosureMetadata {
        section: &'static str,
        symbol: StableSymbol,
    },
    InvalidBracketRegion {
        symbol: StableSymbol,
        path: Vec<usize>,
        reason: &'static str,
    },
    InvalidBracketReleaseHostOperation {
        found: Option<ken_host::HostOpV1>,
    },
    CheckedCoreBodyView {
        section: &'static str,
        symbol: StableSymbol,
        error: CheckedCoreBodyViewError,
    },
    EntrypointClosurePackageMismatch {
        field: &'static str,
        expected: String,
        found: String,
    },
    DuplicateBoundaryHeader {
        first_source: String,
        second_source: String,
    },
}

impl fmt::Display for CompilerDriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompilerDriverError::DuplicateBoundaryHeader {
                first_source,
                second_source,
            } => write!(
                f,
                "package source {second_source} declares a second admission boundary; \
                 {first_source} already declares this package's boundary"
            ),
            CompilerDriverError::EmptyPackageName => write!(f, "compiler package name is empty"),
            CompilerDriverError::EmptySourceSet => write!(f, "compiler source set is empty"),
            CompilerDriverError::Io(err) => write!(f, "compiler input I/O failed: {err}"),
            CompilerDriverError::Elaboration(err) => write!(f, "elaboration failed: {err:?}"),
            CompilerDriverError::InvalidBracketRegion { symbol, path, reason } => {
                write!(f, "normalized bracket region in {symbol} at {path:?}: {reason}")
            }
            CompilerDriverError::InvalidBracketReleaseHostOperation { found } => {
                write!(f, "PrivateBracketRelease must map to ResourceRelease, found {found:?}")
            }
            CompilerDriverError::Package(err) => err.fmt(f),
            CompilerDriverError::OmegaErasurePlan { symbol, reason } => {
                write!(f, "checked Ω erasure plan for {symbol} failed: {reason}")
            }
            CompilerDriverError::MissingTarget { symbol } => {
                write!(
                    f,
                    "target {symbol} is not present in the checked-core package"
                )
            }
            CompilerDriverError::AmbiguousManifestTarget {
                package_identity,
                count,
            } => write!(
                f,
                "manifest for {package_identity} declares {count} targets; selector is ambiguous"
            ),
            CompilerDriverError::MismatchedPackageIdentity { expected, found } => write!(
                f,
                "target selector expected package identity {expected}, found {found}"
            ),
            CompilerDriverError::TargetFromDifferentPackage {
                expected_package,
                symbol,
            } => write!(
                f,
                "target {symbol} does not belong to package {expected_package}"
            ),
            CompilerDriverError::MissingStableSymbol { id } => {
                write!(f, "missing stable symbol for admitted global {id}")
            }
            CompilerDriverError::MissingLiteralValue { symbol } => {
                CanonicalEncodingError::MissingLiteralValue(symbol.clone()).fmt(f)
            }
            CompilerDriverError::DuplicateStableSymbol {
                symbol,
                first,
                second,
            } => write!(
                f,
                "stable symbol {symbol} names both admitted globals {first} and {second}"
            ),
            CompilerDriverError::DuplicateObligationId {
                obligation,
                first_owner,
                second_owner,
            } => write!(
                f,
                "obligation {obligation} already belongs to {first_owner}; cannot bind {second_owner}"
            ),
            CompilerDriverError::PackageReferenceOutsidePackage {
                declaration,
                referenced,
            } => write!(
                f,
                "declaration {declaration} references {referenced} outside its checked-core package"
            ),
            CompilerDriverError::MissingClosureMetadata { section, symbol } => write!(
                f,
                "target closure is missing required {section} metadata for {symbol}"
            ),
            CompilerDriverError::CheckedCoreBodyView {
                section,
                symbol,
                error,
            } => write!(
                f,
                "checked-core body view for {section} at {symbol} failed in lane {}: {error}",
                error.lane()
            ),
            CompilerDriverError::EntrypointClosurePackageMismatch {
                field,
                expected,
                found,
            } => write!(
                f,
                "entrypoint closure {field} mismatch: expected {expected}, found {found}"
            ),
        }
    }
}

impl std::error::Error for CompilerDriverError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CompilerDriverError::CheckedCoreBodyView { error, .. } => Some(error),
            _ => None,
        }
    }
}

impl From<ElabError> for CompilerDriverError {
    fn from(value: ElabError) -> Self {
        CompilerDriverError::Elaboration(value)
    }
}

impl From<CanonicalEncodingError> for CompilerDriverError {
    fn from(value: CanonicalEncodingError) -> Self {
        match value {
            CanonicalEncodingError::MissingStableSymbol(id) => Self::MissingStableSymbol { id },
            CanonicalEncodingError::MissingLiteralValue(symbol) => {
                Self::MissingLiteralValue { symbol }
            }
        }
    }
}

impl From<CheckedCorePackageError> for CompilerDriverError {
    fn from(value: CheckedCorePackageError) -> Self {
        CompilerDriverError::Package(value)
    }
}

pub fn compile_ken_source(
    package_name: &str,
    source: CompilerSource,
    selector: TargetSelector,
) -> Result<CompilerDriverOutput, CompilerDriverError> {
    let manifest = CompilerManifest::new(package_name, Vec::new());
    compile_ken_package_sources(&manifest, vec![source], selector)
}

/// Produce the exact closed denotation consumed by the B1 export transaction.
///
/// This walks the checked interaction-tree declaration graph before runtime
/// lowering; no Cranelift or linker artifact participates. The selected target
/// is resolved from the live admitted environment, and operation subterms are
/// decoded with the same identity-checked HostIO vocabulary used by production.
/// Rooted and rootless sources use the same source-resolution rule.
/// Without selected roots, an import refuses at its module path.
pub fn compile_checked_target_denotation(
    package_name: &str,
    source: CompilerSource,
    target_name: &str,
) -> Result<CheckedTargetDenotationV1, CheckedTargetDenotationError> {
    if package_name.is_empty() {
        return Err(CompilerDriverError::EmptyPackageName.into());
    }

    let manifest = CompilerManifest::new(package_name, Vec::new());
    let mut env = ElabEnv::new()?;
    if !source.roots.is_empty() {
        env.prepare_isolated_source_strict_v1(
            &source.roots,
            &source.text,
            source.name.ends_with(".ken.md"),
        )?;
    }
    let (declarations, examples, example_ids) = if source.name.ends_with(".ken.md") {
        env.elaborate_ken_md_file_parts(&source.text)?
    } else {
        (env.elaborate_file_v1(&source.text)?, Vec::new(), Vec::new())
    };
    let example_ids = example_ids.into_iter().collect::<BTreeSet<_>>();
    let declaration_ids = declarations
        .iter()
        .map(|result| result.def_id)
        .collect::<Vec<_>>();
    let mut admitted = declarations
        .iter()
        .flat_map(ElabResult::admitted_ids)
        .collect::<Vec<_>>();
    let obligations = PackageObligations::of(&declarations, &examples);
    let source_declarations = declaration_ids.iter().copied().collect::<BTreeSet<_>>();
    let target_id = env.globals.get(target_name).copied().ok_or_else(|| {
        CheckedTargetDenotationError::MissingSourceTarget {
            name: target_name.to_string(),
        }
    })?;
    let declared_effects = env
        .effect_rows
        .get(target_name)
        .map(|row| row.concrete_effects())
        .unwrap_or_else(crate::effects::EffectRow::empty);

    // The exact host-operation decoder is part of this producer artifact.  Its
    // stable primitive identities must match the checked package it consumes.
    let (symbols, _) = stable_symbols_for_env(package_name, &env, true)?;
    let target_symbol = symbols
        .get(&target_id)
        .cloned()
        .ok_or(CompilerDriverError::MissingStableSymbol { id: target_id })?;
    let host_spine = checked_host_spine_v1(&env.prelude_env, &symbols)?;

    admitted.extend(
        env.env
            .decls()
            .map(Decl::id)
            .filter(|id| !example_ids.contains(id)),
    );
    admitted.sort();
    admitted.dedup();
    let package = emit_package_from_env(
        &manifest,
        std::slice::from_ref(&source),
        &env,
        &admitted,
        &obligations,
        &example_ids,
        Some(b"B1CheckedTargetDenotationV1".to_vec()),
    )?;

    let declaration = env
        .env
        .lookup(target_id)
        .ok_or(CompilerDriverError::MissingStableSymbol { id: target_id })?;
    let Decl::Transparent { body, .. } = declaration else {
        return Err(CheckedTargetDenotationError::NonTransparentTarget {
            symbol: target_symbol,
        });
    };
    validate_export_root_inputs(body, &env, &symbols)?;
    // Keep the checked declaration graph in its admitted recursive form.  A
    // whole-target normal form would erase callee boundaries and cannot be
    // computed for a structurally recursive target without a scrutinee.  The
    // package already carries canonical checked terms; operation nodes alone
    // are normalized locally during inventory decoding.
    let selected = select_targets(
        &manifest,
        &package,
        TargetSelector::StableSymbol {
            package_identity: package.header.package_identity.clone(),
            symbol: target_symbol.clone(),
            kind: CompilerTargetKind::Executable,
        },
    )?;
    // Native placeholders do not establish source traversal coverage. Keep
    // the structural scan and its conservative fallback for this comparison.
    let closure = build_target_closures_with_type_arguments(
        &package,
        &selected,
        BodyTypeArguments::Structural,
    )?
    .into_iter()
    .next()
    .expect("one stable target selector produces one closure");
    if !closure.external_symbols.is_empty() {
        return Err(CheckedTargetDenotationError::NonClosedPerformGraph {
            reason: format!(
                "selected closure contains unresolved/imported symbols: {:?}",
                closure.external_symbols
            ),
        });
    }
    let closure_source_declarations = source_declarations
        .iter()
        .copied()
        .filter(|id| {
            symbols
                .get(id)
                .is_some_and(|symbol| closure.reachable_declarations.contains(symbol))
        })
        .collect::<BTreeSet<_>>();
    let (perform_nodes, visited_declarations) = collect_checked_perform_nodes(
        &env,
        &symbols,
        &host_spine,
        target_id,
        &closure_source_declarations,
    )?;
    let visited_symbols = visited_declarations
        .into_iter()
        .map(|id| {
            symbols
                .get(&id)
                .cloned()
                .ok_or(CompilerDriverError::MissingStableSymbol { id })
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    let source_symbols = closure_source_declarations
        .iter()
        .filter_map(|id| symbols.get(id).cloned())
        .collect::<BTreeSet<_>>();
    let expected_source_closure = closure
        .reachable_declarations
        .intersection(&source_symbols)
        .cloned()
        .collect::<BTreeSet<_>>();
    // The conservative closure scan can see type formers in binder types
    // that the traversal does not walk. Exclude these declarations from the
    // comparison only; the traversal and the closure artifact are unchanged.
    let type_formers = closure_source_declarations
        .iter()
        .filter(|id| declares_type_former(&env, **id))
        .filter_map(|id| symbols.get(id).cloned())
        .collect::<BTreeSet<_>>();
    let visited_symbols = visited_symbols
        .difference(&type_formers)
        .cloned()
        .collect::<BTreeSet<_>>();
    let expected_source_closure = expected_source_closure
        .difference(&type_formers)
        .cloned()
        .collect::<BTreeSet<_>>();
    if visited_symbols != expected_source_closure {
        return Err(CheckedTargetDenotationError::NonClosedPerformGraph {
            reason: format!(
                "denotation traversal disagrees with the selected source closure: visited={visited_symbols:?}, closure={expected_source_closure:?}",
            ),
        });
    }

    Ok(CheckedTargetDenotationV1 {
        target_name: target_name.to_string(),
        target_symbol,
        package_identity: package.header.package_identity.clone(),
        core_semantic_hash: package.core_semantic_hash,
        artifact_hash: package.artifact_hash,
        closure_identity: closure.closure_identity,
        declared_effects,
        package,
        perform_nodes,
    })
}

fn declares_type_former(env: &ElabEnv, id: GlobalId) -> bool {
    let mut ty = match env.env.lookup(id) {
        Some(Decl::Inductive(_)) => return true,
        Some(Decl::Transparent { ty, .. }) => ty,
        _ => return false,
    };
    while let Term::Pi(_, codomain) = ty {
        ty = codomain;
    }
    matches!(ty, Term::Type(_) | Term::Omega(_))
}

fn collect_checked_perform_nodes(
    env: &ElabEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    spine: &crate::erasure::CheckedHostSpineV1,
    target: GlobalId,
    source_declarations: &BTreeSet<GlobalId>,
) -> Result<(BTreeSet<CheckedPerformNodeV1>, BTreeSet<GlobalId>), CheckedTargetDenotationError> {
    struct Collector<'a> {
        env: &'a ElabEnv,
        symbols: &'a BTreeMap<GlobalId, StableSymbol>,
        operations: BTreeMap<GlobalId, ken_host::HostOpV1>,
        vis: GlobalId,
        in_l: GlobalId,
        in_r: GlobalId,
        fs_family: StableSymbol,
        console_family: StableSymbol,
        clock_family: StableSymbol,
        entropy_family: StableSymbol,
        followable_declarations: BTreeSet<GlobalId>,
        source_declarations: BTreeSet<GlobalId>,
        nodes: BTreeSet<CheckedPerformNodeV1>,
        expanded: BTreeSet<GlobalId>,
        visited: BTreeSet<GlobalId>,
        active_declarations: Vec<GlobalId>,
    }

    impl Collector<'_> {
        fn fail(reason: impl Into<String>) -> CheckedTargetDenotationError {
            CheckedTargetDenotationError::NonClosedPerformGraph {
                reason: reason.into(),
            }
        }

        fn dynamic_operation(&self) -> Result<Option<GlobalId>, CheckedTargetDenotationError> {
            if self
                .active_declarations
                .last()
                .is_some_and(|id| self.source_declarations.contains(id))
            {
                Err(Self::fail(format!(
                    "source Vis operation remains dynamic in {:?}",
                    self.active_declarations
                        .iter()
                        .filter_map(|id| self.symbols.get(id))
                        .collect::<Vec<_>>()
                )))
            } else {
                // Prelude bind/injection combinators only forward the operation
                // inventoried at their closed source caller.
                Ok(None)
            }
        }

        fn visit_decl(&mut self, id: GlobalId) -> Result<(), CheckedTargetDenotationError> {
            if !self.expanded.insert(id) {
                return Ok(());
            }
            if self.source_declarations.contains(&id) {
                self.visited.insert(id);
            }
            match self.env.env.lookup(id) {
                Some(Decl::Transparent { body, .. }) => {
                    self.active_declarations.push(id);
                    // Walk the admitted graph itself.  Whole-body normalization
                    // would unfold a structurally recursive declaration without
                    // a concrete scrutinee forever; operation subterms are
                    // normalized locally by `decode_operation` instead.
                    let result = self.visit(body);
                    self.active_declarations.pop();
                    result
                }
                Some(Decl::Primitive { .. })
                | Some(Decl::Inductive(_))
                | Some(Decl::Opaque { .. }) => Ok(()),
                None => Err(Self::fail(format!(
                    "reachable declaration {id} is absent from the admitted environment"
                ))),
            }
        }

        fn visit(&mut self, term: &Term) -> Result<(), CheckedTargetDenotationError> {
            if let Some((Term::Constructor { id, .. }, args)) = term_application_spine(term) {
                let vis_arity = self
                    .env
                    .env
                    .constructor(self.vis)
                    .map(|(family, index)| {
                        family.params.len() + family.constructors[index].args.len()
                    })
                    .ok_or_else(|| Self::fail("checked Vis constructor identity is absent"))?;
                if *id == self.vis && args.len() == vis_arity {
                    let operation = args[args.len() - 2];
                    let Some(constructor) = self.decode_operation(operation)? else {
                        // A closed generic combinator such as `bind` forwards the
                        // same operation variable it received from a structurally
                        // visited subtree. It contributes no new signature and is
                        // never widened to a family. Root operation/tree/callback
                        // inputs were rejected before traversal, so no external
                        // dynamic population can enter through this case.
                        return self.visit_children(term);
                    };
                    let operation_symbol = self
                        .symbols
                        .get(&constructor)
                        .cloned()
                        .ok_or(CompilerDriverError::MissingStableSymbol { id: constructor })?;
                    if let Some(operation) = self.operations.get(&constructor).copied() {
                        let family_symbol = match crate::export::host_operation_family_v1(operation)
                        {
                            crate::export::HostOpFamilyV1::Clock => self.clock_family.clone(),
                            crate::export::HostOpFamilyV1::Console => self.console_family.clone(),
                            crate::export::HostOpFamilyV1::Fs | crate::export::HostOpFamilyV1::Process
                            | crate::export::HostOpFamilyV1::Net
                            | crate::export::HostOpFamilyV1::Resolve
                            | crate::export::HostOpFamilyV1::System => self.fs_family.clone(),
                            crate::export::HostOpFamilyV1::Entropy => self.entropy_family.clone(),
                        };
                        self.nodes.insert(CheckedPerformNodeV1::Host {
                            family_symbol,
                            operation,
                        });
                    } else {
                        let (family, _) =
                            self.env.env.constructor(constructor).ok_or_else(|| {
                                Self::fail(format!(
                                    "operation {operation_symbol} has no admitted inductive family"
                                ))
                            })?;
                        let family_symbol =
                            self.symbols.get(&family.id).cloned().ok_or(
                                CompilerDriverError::MissingStableSymbol { id: family.id },
                            )?;
                        self.nodes.insert(CheckedPerformNodeV1::L5 {
                            family_symbol,
                            operation_symbol,
                        });
                    }
                }
            }

            match term {
                Term::Type(_)
                | Term::Omega(_)
                | Term::Var(_)
                | Term::IntLit(_)
                | Term::IndFormer { .. }
                | Term::Constructor { .. } => Ok(()),
                Term::Const { id, .. } if self.followable_declarations.contains(id) => {
                    self.visit_decl(*id)
                }
                Term::Const { .. } => Ok(()),
                Term::Elim { methods, scrut, .. } => {
                    self.visit(scrut)?;
                    for method in methods {
                        self.visit(method)?;
                    }
                    Ok(())
                }
                Term::Pi(_, _) | Term::Sigma(_, _) => Ok(()),
                Term::Lam(_, body) => self.visit(body),
                Term::App(function, argument) => {
                    self.visit(function)?;
                    self.visit(argument)
                }
                Term::Pair(left, right) => {
                    self.visit(left)?;
                    self.visit(right)
                }
                Term::Proj1(pair)
                | Term::Proj2(pair)
                | Term::Refl(pair)
                | Term::TruncProj(pair) => self.visit(pair),
                Term::Let { val, body, .. } => {
                    self.visit(val)?;
                    self.visit(body)
                }
                Term::Ascript(value, _) => self.visit(value),
                Term::Eq(_, left, right) => {
                    self.visit(left)?;
                    self.visit(right)
                }
                Term::Quot(carrier, relation, equivalence) => {
                    self.visit(carrier)?;
                    self.visit(relation)?;
                    self.visit(equivalence)
                }
                Term::Cast(_, _, equality, value) => {
                    self.visit(equality)?;
                    self.visit(value)
                }
                Term::J(motive, method, equality) => {
                    self.visit(motive)?;
                    self.visit(method)?;
                    self.visit(equality)
                }
                Term::QuotClass(value) => self.visit(value),
                Term::QuotElim {
                    method,
                    respect,
                    scrut,
                    ..
                } => {
                    self.visit(method)?;
                    self.visit(respect)?;
                    self.visit(scrut)
                }
                Term::Trunc(value) => self.visit(value),
                Term::Absurd(_, proof) => self.visit(proof),
            }
        }

        fn decode_operation(
            &self,
            term: &Term,
        ) -> Result<Option<GlobalId>, CheckedTargetDenotationError> {
            let head_normal =
                |term: &Term| ken_kernel::whnf(&self.env.env, &ken_kernel::Context::new(), term);
            let normalized = head_normal(term);
            if matches!(normalized, Term::Var(_)) {
                return self.dynamic_operation();
            }
            if let Term::Constructor { id, .. } = &normalized {
                return Ok(Some(*id));
            }
            let (outer, outer_args) = term_application_spine(&normalized).ok_or_else(|| {
                Self::fail(format!(
                    "Vis operation is not a constructor application in {:?}: {normalized:?}",
                    self.active_declarations
                        .iter()
                        .filter_map(|id| self.symbols.get(id))
                        .collect::<Vec<_>>()
                ))
            })?;
            let Term::Constructor { id: outer_id, .. } = outer else {
                return Err(Self::fail(format!(
                        "dynamic Vis operation has no finite structural inventory in {:?}: {normalized:?}",
                        self.active_declarations
                )));
            };
            let leaf = if *outer_id == self.in_l {
                outer_args.last().map(|leaf| head_normal(leaf))
            } else if *outer_id == self.in_r {
                let ambient = outer_args
                    .last()
                    .copied()
                    .ok_or_else(|| Self::fail("ambient coproduct arm is empty"))?;
                let ambient = head_normal(ambient);
                if matches!(ambient, Term::Var(_)) {
                    return self.dynamic_operation();
                }
                let (inner, inner_args) = term_application_spine(&ambient)
                    .ok_or_else(|| Self::fail("ambient op is not a constructor application"))?;
                let Term::Constructor { id: inner_id, .. } = inner else {
                    return Err(Self::fail("ambient op has dynamic coproduct identity"));
                };
                if *inner_id != self.in_l && *inner_id != self.in_r {
                    return Err(Self::fail("ambient coproduct identity is not admitted"));
                }
                inner_args.last().map(|leaf| head_normal(leaf))
            } else {
                // A closed target can expose the operation at either the final
                // HostIO injection or the source effect's own `Vis`.  Both are
                // nodes in the target-rooted checked graph and must resolve to
                // the same constructor identity; the set inventory deduplicates
                // that representation-preserving path.
                return Ok(Some(*outer_id));
            }
            .ok_or_else(|| Self::fail("coproduct operation arm is empty"))?;
            if matches!(leaf, Term::Var(_)) {
                // Generic injection/forwarding combinators retain the operation
                // as a bound variable.  They introduce no operation identity of
                // their own; the closed caller graph supplies the constructor
                // that is inventoried at its source `Vis`.
                return self.dynamic_operation();
            }
            match &leaf {
                Term::Constructor { id, .. } => Ok(Some(*id)),
                _ => {
                    let (head, args) = term_application_spine(&leaf).ok_or_else(|| {
                        Self::fail(format!(
                            "perform operation is not a constructor application: {leaf:?}"
                        ))
                    })?;
                    let Term::Constructor { id, .. } = head else {
                        return Err(Self::fail(
                            "dynamic perform operation has no finite structural inventory",
                        ));
                    };
                    let _ = args;
                    Ok(Some(*id))
                }
            }
        }

        fn visit_children(&mut self, term: &Term) -> Result<(), CheckedTargetDenotationError> {
            match term {
                Term::App(function, argument) => {
                    self.visit(function)?;
                    self.visit(argument)
                }
                _ => Ok(()),
            }
        }
    }

    let reverse = symbols
        .iter()
        .map(|(id, symbol)| (symbol.clone(), *id))
        .collect::<BTreeMap<_, _>>();
    let resolve = |symbol: &StableSymbol| {
        reverse
            .get(symbol)
            .copied()
            .ok_or(CompilerDriverError::MissingStableSymbol {
                id: GlobalId(u32::MAX),
            })
    };
    let operations = spine
        .operations
        .iter()
        .map(|(symbol, operation)| Ok((resolve(symbol)?, *operation)))
        .collect::<Result<BTreeMap<_, _>, CompilerDriverError>>()?;
    let mut collector = Collector {
        env,
        symbols,
        operations,
        vis: resolve(&spine.vis)?,
        in_l: resolve(&spine.in_l)?,
        in_r: resolve(&spine.in_r)?,
        fs_family: spine.fs_family.clone(),
        console_family: spine.console_family.clone(),
        clock_family: spine.clock_family.clone(),
        entropy_family: spine.entropy_family.clone(),
        followable_declarations: env
            .env
            .decls()
            .filter_map(|decl| matches!(decl, Decl::Transparent { .. }).then_some(decl.id()))
            .collect(),
        source_declarations: source_declarations.clone(),
        nodes: BTreeSet::new(),
        expanded: BTreeSet::new(),
        visited: BTreeSet::new(),
        active_declarations: Vec::new(),
    };
    collector.visit_decl(target)?;
    Ok((collector.nodes, collector.visited))
}

fn term_application_spine(term: &Term) -> Option<(&Term, Vec<&Term>)> {
    let mut head = term;
    let mut args = Vec::new();
    while let Term::App(function, argument) = head {
        args.push(argument.as_ref());
        head = function.as_ref();
    }
    args.reverse();
    (!args.is_empty()).then_some((head, args))
}

fn validate_export_root_inputs(
    body: &Term,
    env: &ElabEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
) -> Result<(), CheckedTargetDenotationError> {
    let dynamic_families = symbols
        .iter()
        .filter_map(|(id, symbol)| {
            let tail = symbol.components.last()?;
            (tail == "ITree" || tail == "Coproduct" || tail.ends_with("Op")).then_some(*id)
        })
        .collect::<BTreeSet<_>>();
    let contains_dynamic_family = |term: &Term| {
        fn go(
            term: &Term,
            env: &ElabEnv,
            families: &BTreeSet<GlobalId>,
            visiting_inductives: &mut BTreeSet<GlobalId>,
        ) -> bool {
            let here = match term {
                Term::Const { id, .. }
                | Term::IndFormer { id, .. }
                | Term::Constructor { id, .. } => families.contains(id),
                Term::Pi(_, _) => true,
                _ => false,
            };
            if here {
                return true;
            }

            if let Term::IndFormer { id, .. } = term {
                if visiting_inductives.insert(*id) {
                    let carries_dynamic = env.env.inductive(*id).is_some_and(|inductive| {
                        inductive.constructors.iter().any(|constructor| {
                            constructor
                                .args
                                .iter()
                                .any(|argument| go(argument, env, families, visiting_inductives))
                        })
                    });
                    visiting_inductives.remove(id);
                    if carries_dynamic {
                        return true;
                    }
                }
            }

            term.children()
                .into_iter()
                .any(|child| go(child, env, families, visiting_inductives))
        }
        go(term, env, &dynamic_families, &mut BTreeSet::new())
    };

    let mut cursor = body;
    while let Term::Lam(parameter_type, next) = cursor {
        let normalized_type =
            ken_kernel::normalize(&env.env, &ken_kernel::Context::new(), parameter_type);
        if contains_dynamic_family(&normalized_type) {
            return Err(CheckedTargetDenotationError::NonClosedPerformGraph {
                reason: format!(
                    "target input type {normalized_type:?} can inject a dynamic perform tree, operation, or callback"
                ),
            });
        }
        cursor = next;
    }
    Ok(())
}

pub fn compile_ken_file(
    package_name: &str,
    path: impl AsRef<Path>,
    selector: TargetSelector,
) -> Result<CompilerDriverOutput, CompilerDriverError> {
    let path = path.as_ref();
    let text =
        std::fs::read_to_string(path).map_err(|err| CompilerDriverError::Io(err.to_string()))?;
    let source = CompilerSource::new(path.display().to_string(), text);
    compile_ken_source(package_name, source, selector)
}

/// Elaborate one source of a package, which has one admission boundary
/// (`33 §3.2.1`: the header's file is the boundary's single identity). A
/// second headed source is refused in either order instead of replacing the
/// first. A checked-fence header never reaches this point: the fence
/// executor restores the source's own header after its fences run.
fn elaborate_package_source(
    env: &mut ElabEnv,
    source: &CompilerSource,
    headed_source: &mut Option<String>,
) -> Result<(Vec<ElabResult>, Vec<ElabResult>, Vec<GlobalId>), CompilerDriverError> {
    let earlier = env.module_state.boundary_header().cloned();
    env.module_state.restore_boundary_header(None);
    let parts = if source.name.ends_with(".ken.md") {
        env.elaborate_ken_md_file_parts(&source.text)?
    } else {
        (env.elaborate_file_v1(&source.text)?, Vec::new(), Vec::new())
    };
    let own = env.module_state.boundary_header().cloned();
    if own.is_some() {
        if let Some(first_source) = headed_source.as_ref() {
            return Err(CompilerDriverError::DuplicateBoundaryHeader {
                first_source: first_source.clone(),
                second_source: source.name.clone(),
            });
        }
        *headed_source = Some(source.name.clone());
    }
    env.module_state.restore_boundary_header(own.or(earlier));
    Ok(parts)
}

/// Rooted and rootless sources use the same source-resolution rule.
/// Without selected roots, an import refuses at its module path.
pub fn compile_ken_package_sources(
    manifest: &CompilerManifest,
    sources: Vec<CompilerSource>,
    selector: TargetSelector,
) -> Result<CompilerDriverOutput, CompilerDriverError> {
    compile_ken_package_sources_with_env(manifest, sources, selector).map(|(output, _env)| output)
}

fn compile_ken_package_sources_with_env(
    manifest: &CompilerManifest,
    sources: Vec<CompilerSource>,
    selector: TargetSelector,
) -> Result<(CompilerDriverOutput, ElabEnv), CompilerDriverError> {
    if manifest.package_name.is_empty() {
        return Err(CompilerDriverError::EmptyPackageName);
    }
    if sources.is_empty() {
        return Err(CompilerDriverError::EmptySourceSet);
    }

    let mut env = ElabEnv::new()?;
    let mut admitted = Vec::new();
    let mut example_ids = BTreeSet::new();
    let mut obligations = PackageObligations::default();
    let mut headed_source = None;
    let rooted = sources.iter().any(|source| !source.roots.is_empty());
    for source in &sources {
        if rooted {
            env.prepare_isolated_source_strict_v1(
                &source.roots,
                &source.text,
                source.name.ends_with(".ken.md"),
            )?;
        }
        let (declarations, examples, source_example_ids) =
            elaborate_package_source(&mut env, source, &mut headed_source)?;
        admitted.extend(declarations.iter().flat_map(ElabResult::admitted_ids));
        example_ids.extend(source_example_ids);
        obligations.add(&declarations, &examples);
    }

    let package = emit_package_from_env(
        manifest,
        &sources,
        &env,
        &admitted,
        &obligations,
        &example_ids,
        None,
    )?;
    let selected = select_targets(manifest, &package, selector)?;
    let closures = build_target_closures(&package, &selected)?;
    let executable_entrypoints = package_executable_entrypoints(&package, &closures)?;
    let report = build_target_selection_report(&package, selected);
    Ok((
        CompilerDriverOutput {
            package,
            report,
            closures,
            executable_entrypoints,
        },
        env,
    ))
}

fn checked_answer_interface_from_term(
    label: &[u8],
    term: &Term,
    symbols: &StableSymbolTable,
) -> Result<ken_runtime::CheckedAnswerInterfaceV1, CompilerDriverError> {
    let bytes = canonical_term_bytes(term, symbols)?;
    let mut canonical = ken_runtime::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec();
    canonical.extend_from_slice(&(label.len() as u64).to_be_bytes());
    canonical.extend_from_slice(label);
    canonical.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    canonical.extend_from_slice(&bytes);
    Ok(ken_runtime::CheckedAnswerInterfaceV1::new(canonical)
        .expect("checked answer schema carries its canonical header"))
}

fn term_application_spine_exact(term: &Term) -> (&Term, Vec<&Term>) {
    let mut arguments = Vec::new();
    let mut cursor = term;
    while let Term::App(function, argument) = cursor {
        arguments.push(argument.as_ref());
        cursor = function.as_ref();
    }
    arguments.reverse();
    (cursor, arguments)
}

struct RecursiveInvocationTemplateCollector<'a> {
    env: &'a GlobalEnv,
    /// Where the bodies were admitted. `env` may hold recursive functions
    /// opaque, so an admitted type need not type there.
    checked: &'a GlobalEnv,
    symbols: &'a BTreeMap<GlobalId, StableSymbol>,
    symbol_table: &'a StableSymbolTable,
    recursion: &'a BTreeMap<StableSymbol, RecursionMetadata>,
    next_template_id: u64,
    /// The visited body's nodes, by address, in the checked preorder that the
    /// canonical decoder stamps on each recursive `const` reference.
    node_ids: std::collections::HashMap<*const Term, u32>,
    /// The visited body's leading parameter binders: the owner's telescope
    /// that every recursive call's result endpoint is expressed relative to.
    owner_parameter_depth: usize,
    templates: Vec<crate::erasure::CheckedRecursiveInvocationSeed>,
}

impl RecursiveInvocationTemplateCollector<'_> {
    /// Records `term` if it is a recursive call. It stands apart from [`Self::visit`] so that
    /// its many locals take no stack for each level of a deep term.
    #[inline(never)]
    fn record_call(
        &mut self,
        owner: &StableSymbol,
        term: &Term,
        context: &mut Context,
    ) -> Result<(), CompilerDriverError> {
        let (head, arguments) = term_application_spine_exact(term);
        if let Term::Const { id, level_args } = head {
            if let Some(callee) = self.symbols.get(id) {
                if let Some((group, metadata)) = self.recursion.iter().find(|(_, metadata)| {
                    metadata.group_members.contains(owner)
                        && metadata.group_members.contains(callee)
                }) {
                    let head_type =
                        ken_kernel::infer(self.env, context, head).map_err(|_| {
                            CompilerDriverError::MissingClosureMetadata {
                                section: "checked recursive invocation head type",
                                symbol: owner.clone(),
                            }
                        })?;
                    let normalized_head_type =
                        ken_kernel::normalize(self.env, context, &head_type);
                    let mut arity = 0usize;
                    let mut cursor = normalized_head_type.clone();
                    while let Term::Pi(_, codomain) = cursor {
                        arity += 1;
                        cursor = *codomain;
                    }
                    if arguments.len() > arity {
                        return Err(CompilerDriverError::MissingClosureMetadata {
                            section: "complete checked recursive invocation arity",
                            symbol: owner.clone(),
                        });
                    }
                    let arguments = arguments
                        .iter()
                        .map(|argument| (*argument).clone())
                        .collect::<Vec<_>>();
                    let result = ken_kernel::subst::instantiate_codomain(
                        &normalized_head_type,
                        &arguments,
                    )
                    .ok_or_else(|| {
                        CompilerDriverError::MissingClosureMetadata {
                            section: "checked recursive invocation result type",
                            symbol: owner.clone(),
                        }
                    })?;
                    // After substituting the supplied prefix, the remaining Pi
                    // domains already live under the preceding missing binders.
                    // Peel those domains into the eta body's context: the final
                    // codomain is then the saturated result, with no index shift.
                    let mut result = result;
                    let mut eta_erased_parameters = Vec::new();
                    let mut eta_context = None;
                    if arguments.len() < arity {
                        let extended = eta_context.insert(context.clone());
                        for _ in arguments.len()..arity {
                            let Term::Pi(domain, codomain) = result else {
                                return Err(CompilerDriverError::MissingClosureMetadata {
                                    section: "checked recursive invocation result type",
                                    symbol: owner.clone(),
                                });
                            };
                            let erased = crate::omega_erasure::is_omega_classified(
                                self.checked,
                                extended,
                                &domain,
                            )
                            .map_err(|_| CompilerDriverError::MissingClosureMetadata {
                                section: "checked recursive invocation eta parameter type",
                                symbol: owner.clone(),
                            })?;
                            eta_erased_parameters.push(erased);
                            extended.push(*domain);
                            result = *codomain;
                        }
                    }
                    let call_context = eta_context.as_ref().unwrap_or(context);
                    let result = ken_kernel::normalize(self.env, call_context, &result);
                    if matches!(result, Term::Pi(_, _)) {
                        return Err(CompilerDriverError::MissingClosureMetadata {
                            section: "partial checked recursive invocation result",
                            symbol: owner.clone(),
                        });
                    }
                    let local_telescope = call_context
                        .types()
                        .map(|entry| {
                            checked_answer_interface_from_term(
                                b"recursive-local-telescope",
                                entry,
                                self.symbol_table,
                            )
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    // The callee endpoint is shared static code, so its
                    // bytes must not depend on how many binders separate
                    // this occurrence from the owner's parameters. Express
                    // the result relative to the owner's telescope. A
                    // result that mentions a call-local binder has no such
                    // encoding; erasure refuses it only if the call reaches
                    // a plan row, since this census also covers calls whose
                    // callee owns no oriented frame.
                    let call_local_binders = call_context
                        .len()
                        .saturating_sub(self.owner_parameter_depth);
                    let result_endpoint =
                        if mentions_context_binder_below(&result, call_local_binders) {
                            crate::erasure::RecursiveResultEndpoint::CallLocal
                        } else {
                            let result = ken_kernel::subst::shift(
                                &result,
                                -(call_local_binders as i64),
                                0,
                            );
                            crate::erasure::RecursiveResultEndpoint::OwnerRelative(
                                checked_answer_interface_from_term(
                                    b"recursive-normalized-result",
                                    &result,
                                    self.symbol_table,
                                )?,
                            )
                        };
                    let checked_node_id = *self
                        .node_ids
                        .get(&(head as *const Term))
                        .ok_or_else(|| CompilerDriverError::MissingClosureMetadata {
                            section: "checked recursive invocation preorder node",
                            symbol: owner.clone(),
                        })?;
                    let seed = crate::erasure::CheckedRecursiveInvocationSeed {
                        call_template_id: self.next_template_id,
                        owner: owner.clone(),
                        checked_node_id,
                        callee: callee.clone(),
                        level_instantiation: level_args
                            .iter()
                            .map(|level| format!("{level:?}").into_bytes())
                            .collect(),
                        recursion_group: group.clone(),
                        scc_index: metadata.scc_index as u64,
                        admission: match metadata.admission {
                            RecursionAdmission::AcceptedStructural => 1,
                            RecursionAdmission::AcceptedSizeChange => 2,
                            RecursionAdmission::NonRecursive | RecursionAdmission::Rejected => {
                                return Err(CompilerDriverError::MissingClosureMetadata {
                                    section: "admitted checked recursive invocation",
                                    symbol: owner.clone(),
                                });
                            }
                        },
                        arity,
                        eta_erased_parameters,
                        local_telescope,
                        result_endpoint,
                    };
                    self.next_template_id = self
                        .next_template_id
                        .checked_add(1)
                        .expect("compiler-private recursive call template identity exhausted");
                    self.templates.push(seed);
                }
            }
        }
        Ok(())
    }

    fn visit(
        &mut self,
        owner: &StableSymbol,
        term: &Term,
        context: &mut Context,
        is_application_function: bool,
    ) -> Result<(), CompilerDriverError> {
        if !is_application_function {
            self.record_call(owner, term, context)?;
        }

        match term {
            Term::Elim {
                params,
                motive,
                methods,
                indices,
                scrut,
                ..
            } => {
                for child in params {
                    self.visit(owner, child, context, false)?;
                }
                self.visit(owner, motive, context, false)?;
                for child in indices {
                    self.visit(owner, child, context, false)?;
                }
                self.visit(owner, scrut, context, false)?;
                for child in methods {
                    self.visit(owner, child, context, false)?;
                }
            }
            Term::Pi(domain, codomain) | Term::Sigma(domain, codomain) => {
                self.visit(owner, domain, context, false)?;
                context.push((**domain).clone());
                self.visit(owner, codomain, context, false)?;
                context.pop();
            }
            Term::Lam(domain, body) => {
                self.visit(owner, domain, context, false)?;
                context.push((**domain).clone());
                self.visit(owner, body, context, false)?;
                context.pop();
            }
            Term::App(function, argument) => {
                self.visit(owner, function, context, true)?;
                self.visit(owner, argument, context, false)?;
            }
            Term::Pair(left, right) | Term::Ascript(left, right) | Term::Absurd(left, right) => {
                self.visit(owner, left, context, false)?;
                self.visit(owner, right, context, false)?;
            }
            Term::Quot(carrier, relation, equivalence) => {
                self.visit(owner, carrier, context, false)?;
                self.visit(owner, relation, context, false)?;
                self.visit(owner, equivalence, context, false)?;
            }
            Term::Proj1(value)
            | Term::Proj2(value)
            | Term::Refl(value)
            | Term::QuotClass(value)
            | Term::Trunc(value)
            | Term::TruncProj(value) => self.visit(owner, value, context, false)?,
            Term::Let { ty, val, body } => {
                self.visit(owner, ty, context, false)?;
                self.visit(owner, val, context, false)?;
                context.push((**ty).clone());
                self.visit(owner, body, context, false)?;
                context.pop();
            }
            Term::Eq(ty, left, right) | Term::J(ty, left, right) => {
                self.visit(owner, ty, context, false)?;
                self.visit(owner, left, context, false)?;
                self.visit(owner, right, context, false)?;
            }
            Term::Cast(a, b, proof, value) => {
                self.visit(owner, a, context, false)?;
                self.visit(owner, b, context, false)?;
                self.visit(owner, proof, context, false)?;
                self.visit(owner, value, context, false)?;
            }
            Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            } => {
                self.visit(owner, motive, context, false)?;
                self.visit(owner, method, context, false)?;
                self.visit(owner, respect, context, false)?;
                self.visit(owner, scrut, context, false)?;
            }
            Term::Type(_)
            | Term::Omega(_)
            | Term::Var(_)
            | Term::Const { .. }
            | Term::IntLit(_)
            | Term::IndFormer { .. }
            | Term::Constructor { .. } => {}
        }
        Ok(())
    }
}

/// The number of parameter binders a checked body opens before its first
/// non-lambda node.
fn leading_lambda_binders(body: &Term) -> usize {
    let mut depth = 0;
    let mut cursor = body;
    while let Term::Lam(_, inner) = cursor {
        depth += 1;
        cursor = inner;
    }
    depth
}

/// Whether `term` mentions one of the `binders` innermost context variables.
/// Variables bound inside `term` itself are skipped by tracking each binder's
/// own de Bruijn depth. This is the absence proof `subst::shift` requires
/// of its caller before a negative shift.
///
/// The match is exhaustive over `Term`, with no wildcard, and gives each
/// field the binder depth `subst::shift` gives it: a new variant fails to
/// compile here until its binder structure is stated (COORDINATION §7b).
fn mentions_context_binder_below(term: &Term, binders: usize) -> bool {
    if binders == 0 {
        return false;
    }
    let mut pending = vec![(term, 0usize)];
    while let Some((term, local)) = pending.pop() {
        match term {
            Term::Var(index) => {
                if *index >= local && *index - local < binders {
                    return true;
                }
            }
            // Binders: the body is one binder deeper.
            Term::Pi(domain, body) | Term::Lam(domain, body) | Term::Sigma(domain, body) => {
                pending.push((domain, local));
                pending.push((body, local + 1));
            }
            Term::Let { ty, val, body } => {
                pending.push((ty, local));
                pending.push((val, local));
                pending.push((body, local + 1));
            }
            // Non-binders: every child at the same depth.
            Term::App(a, b) | Term::Pair(a, b) | Term::Ascript(a, b) | Term::Absurd(a, b) => {
                pending.push((a, local));
                pending.push((b, local));
            }
            Term::Proj1(a)
            | Term::Proj2(a)
            | Term::Refl(a)
            | Term::QuotClass(a)
            | Term::Trunc(a)
            | Term::TruncProj(a) => pending.push((a, local)),
            Term::Eq(a, b, c) | Term::J(a, b, c) | Term::Quot(a, b, c) => {
                pending.extend([(&**a, local), (&**b, local), (&**c, local)]);
            }
            Term::Cast(a, b, c, d) => {
                pending.extend([(&**a, local), (&**b, local), (&**c, local), (&**d, local)]);
            }
            Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            } => {
                pending.extend([
                    (&**motive, local),
                    (&**method, local),
                    (&**respect, local),
                    (&**scrut, local),
                ]);
            }
            Term::Elim {
                fam: _,
                level_args: _,
                params,
                motive,
                methods,
                indices,
                scrut,
            } => {
                pending.extend(params.iter().map(|child| (child, local)));
                pending.push((motive, local));
                pending.extend(methods.iter().map(|child| (child, local)));
                pending.extend(indices.iter().map(|child| (child, local)));
                pending.push((scrut, local));
            }
            // No de Bruijn variables.
            Term::Type(_)
            | Term::Omega(_)
            | Term::Const { .. }
            | Term::IndFormer { .. }
            | Term::Constructor { .. }
            | Term::IntLit(_) => {}
        }
    }
    false
}

/// Number every node of a checked body in the preorder the Ω erasure plan and
/// the canonical body decoder share (`Term::children` order), keyed by address.
fn checked_body_preorder_node_ids(body: &Term) -> Option<std::collections::HashMap<*const Term, u32>> {
    let mut ids = std::collections::HashMap::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        let id = u32::try_from(ids.len()).ok()?;
        ids.insert(node as *const Term, id);
        pending.extend(node.children().into_iter().rev());
    }
    Some(ids)
}

fn checked_recursive_invocation_templates(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    symbol_table: &StableSymbolTable,
    recursion: &BTreeMap<StableSymbol, RecursionMetadata>,
    bodies: &BTreeMap<StableSymbol, Term>,
) -> Result<Vec<crate::erasure::CheckedRecursiveInvocationSeed>, CompilerDriverError> {
    let mut collector = RecursiveInvocationTemplateCollector {
        env,
        checked,
        symbols,
        symbol_table,
        recursion,
        next_template_id: 0,
        node_ids: std::collections::HashMap::new(),
        owner_parameter_depth: 0,
        templates: Vec::new(),
    };
    for (owner, body) in bodies {
        collector.owner_parameter_depth = leading_lambda_binders(body);
        collector.node_ids = checked_body_preorder_node_ids(body).ok_or_else(|| {
            CompilerDriverError::MissingClosureMetadata {
                section: "checked recursive invocation body preorder",
                symbol: owner.clone(),
            }
        })?;
        collector.visit(owner, body, &mut Context::new(), false)?;
    }
    Ok(audit_checked_template_seeds(collector.templates, |seed| {
        CheckedTemplateNodeV1 {
            family: CheckedTemplateFamilyV1::RecursiveInvocation,
            owner: seed.owner.to_string(),
            checked_node_id: seed.checked_node_id,
            call_template_id: seed.call_template_id,
            callee: Some(seed.callee.to_string()),
        }
    }))
}

/// The checked call-template family a [`CheckedTemplateNodeV1`] belongs to.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckedTemplateFamilyV1 {
    RecursiveInvocation,
    ComputationalIHCall,
}

/// One call template as the collector stamped it on a checked node: the
/// owning declaration, the node's id in that body's checked preorder, and
/// the template id erasure must bind to the occurrence at that node.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedTemplateNodeV1 {
    pub family: CheckedTemplateFamilyV1,
    pub owner: String,
    pub checked_node_id: u32,
    pub call_template_id: u64,
    /// The callee of a recursive invocation; `None` for an IH call.
    pub callee: Option<String>,
}

type CheckedTemplateWithhold = Box<dyn Fn(&CheckedTemplateNodeV1) -> bool>;

thread_local! {
    static CHECKED_TEMPLATE_AUDIT: std::cell::RefCell<
        Option<(CheckedTemplateWithhold, Vec<CheckedTemplateNodeV1>)>,
    > = const { std::cell::RefCell::new(None) };
}

/// Run `body` on this thread while recording every checked call template
/// the collectors stamp, and withholding from erasure each one `withhold`
/// selects. It can only remove seeds, so a withheld seed reaches erasure's
/// fail-closed miss arm; it cannot add or alter a template.
#[doc(hidden)]
pub fn audit_checked_template_nodes_v1<R>(
    withhold: impl Fn(&CheckedTemplateNodeV1) -> bool + 'static,
    body: impl FnOnce() -> R,
) -> (R, Vec<CheckedTemplateNodeV1>) {
    CHECKED_TEMPLATE_AUDIT.with(|cell| *cell.borrow_mut() = Some((Box::new(withhold), Vec::new())));
    let result = body();
    let (_, seen) = CHECKED_TEMPLATE_AUDIT
        .with(|cell| cell.borrow_mut().take())
        .expect("the template audit stays installed for its body");
    (result, seen)
}

fn audit_checked_template_seeds<S>(
    seeds: Vec<S>,
    node: impl Fn(&S) -> CheckedTemplateNodeV1,
) -> Vec<S> {
    CHECKED_TEMPLATE_AUDIT.with(|cell| {
        let mut audit = cell.borrow_mut();
        let Some((withhold, seen)) = audit.as_mut() else {
            return seeds;
        };
        seeds
            .into_iter()
            .filter(|seed| {
                let node = node(seed);
                let keep = !withhold(&node);
                seen.push(node);
                keep
            })
            .collect()
    })
}

#[derive(Clone, Copy)]
struct ComputationalIHBinding {
    /// The slot of the first child. Those of the other children follow it.
    slot_template_id: u64,
}

struct PreparedComputationalIHMethod<'a> {
    term: &'a Term,
    runtime_term: &'a CheckedCoreBodyTerm,
    context: Context,
    bindings: Vec<Option<ComputationalIHBinding>>,
}

struct ComputationalIHTemplateCollector<'a> {
    env: &'a GlobalEnv,
    symbols: &'a BTreeMap<GlobalId, StableSymbol>,
    symbol_table: &'a StableSymbolTable,
    next_slot_template_id: u64,
    next_call_template_id: u64,
    runtime_match_census:
        BTreeMap<StableSymbol, Vec<crate::checked_core::CheckedRuntimeMatchOccurrence>>,
    next_runtime_match_index: BTreeMap<StableSymbol, usize>,
    slots: Vec<crate::erasure::CheckedComputationalIHSlotSeed>,
    calls: Vec<crate::erasure::CheckedComputationalIHCallSeed>,
    /// The visited body's nodes, by address, in the checked preorder the
    /// Ω erasure plan and the canonical body decoder share.
    node_ids: std::collections::HashMap<*const Term, u32>,
    /// The owner's plan `collapsed_sigmas`: exactly the nodes the body-view
    /// decoder peels ("pair"/"proj1" if collapsed_sigma).
    collapsed_sigmas: std::collections::BTreeSet<u32>,
}

#[cfg(test)]
thread_local! {
    /// How many binders of computational methods this thread has prepared, and
    /// how often it normalized a method's type for them.
    static METHOD_BINDERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static METHOD_TYPES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The normal form of a computational method's whole type. It unfolds the
/// family's arguments, which for a host computation is every host operation.
fn normal_method_type(env: &GlobalEnv, context: &Context, method_type: &Term) -> Term {
    #[cfg(test)]
    METHOD_TYPES.with(|types| types.set(types.get() + 1));
    ken_kernel::normalize(env, context, method_type)
}

fn raw_pair_fields(term: &Term, field_count: usize) -> Option<(Vec<&Term>, &Term)> {
    let mut fields = Vec::with_capacity(field_count);
    let mut cursor = term;
    for _ in 0..field_count {
        let Term::Pair(field, tail) = cursor else {
            return None;
        };
        fields.push(field.as_ref());
        cursor = tail.as_ref();
    }
    Some((fields, cursor))
}

fn raw_projection_base(term: &Term, skipped_fields: usize) -> Option<&Term> {
    let Term::Proj1(value) = term else {
        return None;
    };
    let mut cursor = value.as_ref();
    for _ in 0..skipped_fields {
        let Term::Proj2(value) = cursor else {
            return None;
        };
        cursor = value.as_ref();
    }
    Some(cursor)
}

/// The type of the part that `path` reads from a pair of results of the normal type `ty`.
/// The kernel builds that type so that no part depends on the value of another one.
fn pair_part_type(ty: &Term, path: &[crate::checked_core::PairPart]) -> Option<Term> {
    let mut part = ty.clone();
    for step in path {
        let Term::Sigma(first, second) = part else { return None };
        part = match step {
            crate::checked_core::PairPart::First => *first,
            crate::checked_core::PairPart::Second => {
                ken_kernel::subst::subst0(&second, &Term::proj1(Term::var(0)))
            }
        };
    }
    Some(part)
}

fn projected_base(mut term: &Term) -> &Term {
    while let Term::Proj1(base) | Term::Proj2(base) = term {
        term = base;
    }
    term
}

impl ComputationalIHTemplateCollector<'_> {
    /// Peel exactly what the checked body decoder drops before it builds a
    /// view node: index-refinement casts, and the plan's collapsed Σ nodes
    /// (a collapsed pair decodes as its first component, a collapsed `proj1`
    /// as its base). Also reports whether a collapsed node was crossed.
    fn peel_decoder_transparent<'t>(
        &self,
        owner: &StableSymbol,
        term: &'t Term,
    ) -> Result<(&'t Term, bool), CompilerDriverError> {
        let mut cursor = term;
        let mut crossed_collapse = false;
        loop {
            if let Term::Cast(_, _, _, value) = cursor {
                cursor = value.as_ref();
                continue;
            }
            let id = self.checked_node_id(owner, cursor)?;
            if !self.collapsed_sigmas.contains(&id) {
                return Ok((cursor, crossed_collapse));
            }
            crossed_collapse = true;
            cursor = match cursor {
                Term::Pair(first, _) => first.as_ref(),
                Term::Proj1(base) => base.as_ref(),
                _ => {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH collapsed sigma node shape",
                    ))
                }
            };
        }
    }

    fn checked_node_id(
        &self,
        owner: &StableSymbol,
        term: &Term,
    ) -> Result<u32, CompilerDriverError> {
        self.node_ids.get(&(term as *const Term)).copied().ok_or_else(|| {
            Self::runtime_shape_mismatch(owner, "checked computational IH node preorder identity")
        })
    }

    fn runtime_shape_mismatch(owner: &StableSymbol, section: &'static str) -> CompilerDriverError {
        CompilerDriverError::MissingClosureMetadata {
            section,
            symbol: owner.clone(),
        }
    }

    fn checked_telescope(
        &self,
        context: &Context,
        label: &[u8],
    ) -> Result<Vec<ken_runtime::CheckedAnswerInterfaceV1>, CompilerDriverError> {
        context
            .types()
            .map(|entry| checked_answer_interface_from_term(label, entry, self.symbol_table))
            .collect()
    }

    fn consume_runtime_match_occurrence(
        &mut self,
        owner: &StableSymbol,
    ) -> Result<Option<u64>, CompilerDriverError> {
        let index = self
            .next_runtime_match_index
            .entry(owner.clone())
            .or_default();
        let occurrence = self
            .runtime_match_census
            .get(owner)
            .and_then(|occurrences| occurrences.get(*index))
            .ok_or_else(|| {
                Self::runtime_shape_mismatch(
                    owner,
                    "checked computational IH runtime match census exhausted",
                )
            })?;
        *index = index
            .checked_add(1)
            .expect("compiler-private Runtime match census exhausted");
        Ok(occurrence.computational_ordinal)
    }

    fn prepare_method<'a>(
        &mut self,
        owner: &StableSymbol,
        match_ordinal: u64,
        checked_node_id: u32,
        branch_ordinal: usize,
        constructor: &ken_kernel::ConstructorDecl,
        view: &crate::checked_core::CheckedCoreMatchView,
        method: &'a Term,
        checked_method: &'a CheckedCoreBodyTerm,
        method_type: &Term,
        context: &Context,
        bindings: &[Option<ComputationalIHBinding>],
    ) -> Result<PreparedComputationalIHMethod<'a>, CompilerDriverError> {
        let source_constructor = &view.branches[branch_ordinal].constructor;
        let runtime_constructor = view.runtime_constructor(branch_ordinal);
        let argument_count = constructor.args.len();
        let total_binders = argument_count + source_constructor.ih_binder_count();
        let suffix_start = if view.lifted_host_positions(branch_ordinal).is_empty() {
            argument_count
        } else {
            runtime_constructor.argument_count
        };
        let slots = view.computational_slots(branch_ordinal, owner);
        let mut method = method;
        let mut checked_method = checked_method;
        // One normal form serves the whole telescope: its domains and codomains
        // are normal too, so nothing below normalizes them again.
        let mut method_type = if total_binders == 0 {
            method_type.clone()
        } else {
            normal_method_type(self.env, context, method_type)
        };
        #[cfg(test)]
        METHOD_BINDERS.with(|binders| binders.set(binders.get() + total_binders));
        let mut context = context.clone();
        let mut bindings = bindings.to_vec();
        for binder_ordinal in 0..total_binders {
            let Term::Lam(_domain, body) = method else {
                return Err(CompilerDriverError::MissingClosureMetadata {
                    section: "checked computational IH method telescope",
                    symbol: owner.clone(),
                });
            };
            let CheckedCoreBodyTerm::Lambda {
                body: checked_body, ..
            } = checked_method
            else {
                return Err(Self::runtime_shape_mismatch(
                    owner,
                    "checked computational IH runtime method telescope",
                ));
            };
            let Term::Pi(expected_domain, codomain) = method_type else {
                return Err(CompilerDriverError::MissingClosureMetadata {
                    section: "checked computational IH method type telescope",
                    symbol: owner.clone(),
                });
            };
            let mut binding = None;
            for (method_binder_ordinal, child, recursive_position, target) in
                slots.iter().filter(|(ordinal, ..)| suffix_start + ordinal == binder_ordinal)
            {
                let result_path = view.lifted_host_positions(branch_ordinal).iter()
                    .find(|leaf| (leaf.evidence_binder, leaf.child) == (binder_ordinal, *child))
                    .map_or(&[][..], |leaf| leaf.result_path.as_slice());
                let result_type = pair_part_type(&expected_domain, result_path).ok_or_else(|| {
                    Self::runtime_shape_mismatch(owner, "checked computational IH result part")
                })?;
                let slot_template_id = self.next_slot_template_id;
                self.next_slot_template_id = self
                    .next_slot_template_id
                    .checked_add(1)
                    .expect("compiler-private computational IH slot identity exhausted");
                self.slots
                    .push(crate::erasure::CheckedComputationalIHSlotSeed {
                        slot_template_id,
                        owner: owner.clone(),
                        match_ordinal,
                        checked_node_id,
                        branch_ordinal,
                        constructor: runtime_constructor.symbol.clone(),
                        recursive_position: *recursive_position,
                        method_binder_ordinal: *method_binder_ordinal,
                        child: *child,
                        target: target.clone(),
                        local_telescope: self
                            .checked_telescope(&context, b"computational-ih-local-telescope")?,
                        ih_interface: checked_answer_interface_from_term(
                            b"computational-ih-type",
                            &result_type,
                            self.symbol_table,
                        )?,
                    });
                binding.get_or_insert(ComputationalIHBinding { slot_template_id });
            }
            context.push((*expected_domain).clone());
            bindings.push(binding);
            method = body;
            checked_method = checked_body;
            method_type = *codomain;
        }
        Ok(PreparedComputationalIHMethod {
            term: method,
            runtime_term: checked_method,
            context,
            bindings,
        })
    }

    fn visit(
        &mut self,
        owner: &StableSymbol,
        term: &Term,
        runtime_term: &CheckedCoreBodyTerm,
        context: &mut Context,
        bindings: &mut Vec<Option<ComputationalIHBinding>>,
        is_application_function: bool,
    ) -> Result<(), CompilerDriverError> {
        // Peel exactly what the checked body decoder drops (casts and the
        // plan's collapsed Σ nodes) so raw and view name the same node.
        let (term, _) = self.peel_decoder_transparent(owner, term)?;
        if !is_application_function
            && matches!(
                runtime_term,
                CheckedCoreBodyTerm::Variable { .. }
                    | CheckedCoreBodyTerm::ChildResult { .. }
                    | CheckedCoreBodyTerm::Application { .. }
            )
        {
            // The decoded application spine's head carries this
            // variable's checked preorder id; erasure binds by it.
            let mut runtime_head = runtime_term;
            while let CheckedCoreBodyTerm::Application { function, .. } = runtime_head {
                runtime_head = function;
            }
            let (head, arguments) = term_application_spine_exact(term);
            let (peeled_head, head_crossed_collapse) =
                self.peel_decoder_transparent(owner, head)?;
            if let Term::Var(index) = peeled_head {
                let is_ih = bindings
                    .len()
                    .checked_sub(index + 1)
                    .and_then(|position| bindings.get(position))
                    .is_some_and(|binding| binding.is_some());
                // The seed below states this call's own type. A collapsed projection or pair
                // around the call does nothing at run time. One in the head of an application
                // is another matter: there the answer holds a function, which native code
                // cannot keep.
                if is_ih && head_crossed_collapse {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH call under a collapsed sigma",
                    ));
                }
                if is_ih && !std::ptr::eq(peeled_head, head) {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH call under a dropped cast",
                    ));
                }
            }
            let (result, child) = match runtime_head {
                CheckedCoreBodyTerm::ChildResult { child, .. } => {
                    let evidence = projected_base(head);
                    if !matches!(evidence, Term::Var(_)) {
                        return Err(Self::runtime_shape_mismatch(
                            owner,
                            "checked computational IH child of a pair of results",
                        ));
                    }
                    (evidence, *child)
                }
                _ => (head, 0),
            };
            if let Term::Var(index) = result {
                let binding = bindings
                    .len()
                    .checked_sub(index + 1)
                    .and_then(|position| bindings.get(position))
                    .and_then(|binding| *binding);
                if let Some(binding) = binding {
                    let head_type = ken_kernel::infer(self.env, context, head).map_err(|_| {
                        CompilerDriverError::MissingClosureMetadata {
                            section: "checked computational IH head type",
                            symbol: owner.clone(),
                        }
                    })?;
                    let mut arity = 0usize;
                    // `prepare_method` entered this binder with a normal type.
                    let mut cursor = head_type;
                    while let Term::Pi(_, codomain) = cursor {
                        arity += 1;
                        cursor = *codomain;
                    }
                    let nullary_force = arguments.is_empty();
                    if !nullary_force && arguments.len() != arity {
                        return Err(CompilerDriverError::MissingClosureMetadata {
                            section: "complete checked computational IH application arity",
                            symbol: owner.clone(),
                        });
                    }
                    let result = ken_kernel::infer(self.env, context, term).map_err(|_| {
                        CompilerDriverError::MissingClosureMetadata {
                            section: "checked computational IH application result",
                            symbol: owner.clone(),
                        }
                    })?;
                    let result = ken_kernel::normalize(self.env, context, &result);
                    if !nullary_force && matches!(result, Term::Pi(_, _)) {
                        return Err(CompilerDriverError::MissingClosureMetadata {
                            section: "partial checked computational IH application result",
                            symbol: owner.clone(),
                        });
                    }
                    let (CheckedCoreBodyTerm::Variable {
                        checked_node_id: Some(checked_node_id),
                        ..
                    }
                    | CheckedCoreBodyTerm::ChildResult {
                        checked_node_id: Some(checked_node_id),
                        ..
                    }) = runtime_head
                    else {
                        return Err(CompilerDriverError::MissingClosureMetadata {
                            section: "checked computational IH call node identity",
                            symbol: owner.clone(),
                        });
                    };
                    self.calls
                        .push(crate::erasure::CheckedComputationalIHCallSeed {
                            call_template_id: self.next_call_template_id,
                            owner: owner.clone(),
                            slot_template_id: binding.slot_template_id + child as u64,
                            checked_node_id: *checked_node_id,
                            arity: arguments.len(),
                            local_telescope: self
                                .checked_telescope(context, b"computational-ih-call-telescope")?,
                            result_interface: checked_answer_interface_from_term(
                                b"computational-ih-type",
                                &result,
                                self.symbol_table,
                            )?,
                        });
                    self.next_call_template_id = self
                        .next_call_template_id
                        .checked_add(1)
                        .expect("compiler-private computational IH call identity exhausted");
                }
            }
        }

        match (term, runtime_term) {
            (
                Term::Elim {
                    fam,
                    level_args,
                    params,
                    motive,
                    methods,
                    indices: _,
                    scrut,
                },
                CheckedCoreBodyTerm::Match(view),
            ) => {
                let Some(ken_kernel::Decl::Inductive(inductive)) = self.env.lookup(*fam) else {
                    return Err(CompilerDriverError::MissingClosureMetadata {
                        section: "checked computational IH inductive declaration",
                        symbol: owner.clone(),
                    });
                };
                if methods.len() != inductive.constructors.len() {
                    return Err(CompilerDriverError::MissingClosureMetadata {
                        section: "checked computational IH method count",
                        symbol: owner.clone(),
                    });
                }
                if methods.len() != view.branches.len() {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH runtime branch count",
                    ));
                }
                let runtime_match_ordinal = self.consume_runtime_match_occurrence(owner)?;
                let Some(match_ordinal) = runtime_match_ordinal else {
                    self.visit(owner, scrut, &view.scrutinee, context, bindings, false)?;
                    for (method, branch) in methods.iter().zip(&view.branches) {
                        self.visit(owner, method, &branch.method, context, bindings, false)?;
                    }
                    return Ok(());
                };
                let checked_node_id = self.checked_node_id(owner, term)?;
                let mut prepared_methods = Vec::with_capacity(methods.len());
                for (branch_ordinal, ((method, branch), constructor)) in
                    methods
                        .iter()
                        .zip(&view.branches)
                        .zip(&inductive.constructors)
                        .enumerate()
                {
                    let method_type = crate::omega_erasure::method_type_node(
                        self.env,
                        context,
                        inductive,
                        branch_ordinal,
                        motive,
                        params,
                        level_args,
                    )
                    .map_err(|_| {
                        Self::runtime_shape_mismatch(owner, "kernel method type generation failed")
                    })?;
                    prepared_methods.push(self.prepare_method(
                        owner,
                        match_ordinal,
                        checked_node_id,
                        branch_ordinal,
                        constructor,
                        view,
                        method,
                        &branch.method,
                        &method_type,
                        context,
                        bindings,
                    )?);
                }
                self.visit(owner, scrut, &view.scrutinee, context, bindings, false)?;
                for mut prepared in prepared_methods {
                    self.visit(
                        owner,
                        prepared.term,
                        prepared.runtime_term,
                        &mut prepared.context,
                        &mut prepared.bindings,
                        false,
                    )?;
                }
            }
            (
                Term::Lam(domain, body),
                CheckedCoreBodyTerm::Lambda {
                    body: checked_body, ..
                },
            ) => {
                context.push((**domain).clone());
                bindings.push(None);
                self.visit(owner, body, checked_body, context, bindings, false)?;
                bindings.pop();
                context.pop();
            }
            (
                Term::App(function, argument),
                CheckedCoreBodyTerm::Application {
                    function: checked_function,
                    argument: checked_argument,
                },
            ) => {
                self.visit(owner, function, checked_function, context, bindings, true)?;
                self.visit(owner, argument, checked_argument, context, bindings, false)?;
            }
            (_, CheckedCoreBodyTerm::PrimitiveApplication(view)) => {
                let (_, arguments) = term_application_spine_exact(term);
                if arguments.len() != view.arguments.len() {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH primitive application spine",
                    ));
                }
                for (argument, checked_argument) in arguments.iter().zip(&view.arguments) {
                    self.visit(owner, argument, checked_argument, context, bindings, false)?;
                }
            }
            (
                Term::Let { ty, val, body },
                CheckedCoreBodyTerm::Let {
                    value,
                    body: checked_body,
                    ..
                },
            ) => {
                self.visit(owner, val, value, context, bindings, false)?;
                context.push((**ty).clone());
                bindings.push(None);
                self.visit(owner, body, checked_body, context, bindings, false)?;
                bindings.pop();
                context.pop();
            }
            (Term::Pair(_, _), CheckedCoreBodyTerm::RecordSigmaConstruction(view)) => {
                let Some((fields, _terminator)) = raw_pair_fields(term, view.fields.len()) else {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH record field spine",
                    ));
                };
                for (field, checked_field) in fields.iter().zip(&view.fields) {
                    if let crate::checked_core::CheckedCoreRecordSigmaFieldValue::Runtime {
                        value,
                        ..
                    } = checked_field
                    {
                        self.visit(owner, field, value, context, bindings, false)?;
                    }
                }
            }
            (Term::Pair(_, _), CheckedCoreBodyTerm::DictionaryConstruction(view)) => {
                let Some((fields, _terminator)) = raw_pair_fields(term, view.fields.len()) else {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH dictionary field spine",
                    ));
                };
                for (field, checked_field) in fields.iter().zip(&view.fields) {
                    if let crate::checked_core::CheckedCoreDictionaryFieldValue::Runtime {
                        value,
                        ..
                    } = checked_field
                    {
                        self.visit(owner, field, value, context, bindings, false)?;
                    }
                }
            }
            (
                Term::Pair(raw_first, raw_second),
                CheckedCoreBodyTerm::StructuralPair { first, second },
            ) => {
                self.visit(owner, raw_first, first, context, bindings, false)?;
                self.visit(owner, raw_second, second, context, bindings, false)?;
            }
            (Term::Proj1(_), CheckedCoreBodyTerm::RecordSigmaProjection(view)) => {
                let Some(base) = raw_projection_base(term, view.skipped_fields.len()) else {
                    return Err(Self::runtime_shape_mismatch(
                        owner,
                        "checked computational IH record projection spine",
                    ));
                };
                self.visit(owner, base, &view.base, context, bindings, false)?;
            }
            (Term::Proj1(raw_base), CheckedCoreBodyTerm::StructuralFirstProjection(checked_base))
            | (Term::Proj2(raw_base), CheckedCoreBodyTerm::StructuralSecondProjection(checked_base)) => {
                self.visit(owner, raw_base, checked_base, context, bindings, false)?;
            }
            (
                _,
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
                | CheckedCoreBodyTerm::ErasedOmegaSubterm,
            ) => {}
            (Term::Absurd(..), CheckedCoreBodyTerm::Unreachable) => {}
            _ => {
                return Err(Self::runtime_shape_mismatch(
                    owner,
                    "checked computational IH runtime occurrence traversal",
                ));
            }
        }
        Ok(())
    }
}

fn checked_computational_ih_templates(
    env: &GlobalEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    symbol_table: &StableSymbolTable,
    checked_package: &CheckedCorePackage,
    body_view_selection: &CheckedCoreBodyViewSelection,
    bodies: &BTreeMap<StableSymbol, Term>,
) -> Result<
    (
        Vec<crate::erasure::CheckedComputationalIHSlotSeed>,
        Vec<crate::erasure::CheckedComputationalIHCallSeed>,
    ),
    CompilerDriverError,
> {
    let mut collector = ComputationalIHTemplateCollector {
        env,
        symbols,
        symbol_table,
        next_slot_template_id: 0,
        next_call_template_id: 0,
        runtime_match_census: BTreeMap::new(),
        next_runtime_match_index: BTreeMap::new(),
        slots: Vec::new(),
        calls: Vec::new(),
        node_ids: std::collections::HashMap::new(),
        collapsed_sigmas: std::collections::BTreeSet::new(),
    };
    let body_view_error = |owner: &StableSymbol, error| CompilerDriverError::CheckedCoreBodyView {
        section: "checked computational IH authoritative runtime body",
        symbol: owner.clone(),
        error,
    };
    let Some(first_owner) = bodies.keys().next() else {
        return Ok((Vec::new(), Vec::new()));
    };
    #[cfg(test)]
    let _checks = crate::checked_core::TraversalChecks::start("collector");
    // The package does not change during the walk, so one check covers every
    // body read below.
    let validated = validated_checked_core_package(checked_package)
        .map_err(|error| body_view_error(first_owner, CheckedCoreBodyViewError::InvalidPackage(error)))?;
    for (owner, body) in bodies {
        collector.node_ids = checked_body_preorder_node_ids(body).ok_or_else(|| {
            ComputationalIHTemplateCollector::runtime_shape_mismatch(
                owner,
                "checked computational IH body preorder",
            )
        })?;
        collector.collapsed_sigmas = checked_package
            .artifact
            .semantic
            .omega_erasure_plans
            .get(owner)
            .map(|plan| plan.collapsed_sigmas.clone())
            .unwrap_or_default();
        let mut runtime_body =
            validated_declaration_body_view_as_written(validated, body_view_selection, owner)
                .map_err(|error| body_view_error(owner, error))?;
        crate::checked_core::project_lifted_ih_uses(&mut runtime_body.body, &checked_package.artifact.semantic)
            .map_err(|_| ComputationalIHTemplateCollector::runtime_shape_mismatch(owner, "nested_lifted_ih_use"))?;
        let census = crate::checked_core::checked_runtime_match_census(&runtime_body.body)
            .map_err(|error| CompilerDriverError::MissingClosureMetadata {
                section: match error {
                    crate::checked_core::CheckedComputationalIHClassificationError::NestedLiftedIHUse { .. } => "nested_lifted_ih_use",
                    crate::checked_core::CheckedComputationalIHClassificationError::MissingBinder { .. } => "checked computational IH authoritative runtime match census",
                    crate::checked_core::CheckedComputationalIHClassificationError::NestedPatternIHUse { .. } => "nested_pattern_ih_use",
                },
                symbol: owner.clone(),
            })?;
        collector.runtime_match_census.insert(owner.clone(), census);
        collector.visit(
            owner,
            body,
            &runtime_body.body,
            &mut Context::new(),
            &mut Vec::new(),
            false,
        )?;
        let consumed = collector
            .next_runtime_match_index
            .get(owner)
            .copied()
            .unwrap_or(0);
        let expected = collector
            .runtime_match_census
            .get(owner)
            .map(Vec::len)
            .unwrap_or(0);
        if consumed != expected {
            return Err(CompilerDriverError::MissingClosureMetadata {
                section: "checked computational IH runtime match census incomplete",
                symbol: owner.clone(),
            });
        }
    }
    let calls = audit_checked_template_seeds(collector.calls, |seed| CheckedTemplateNodeV1 {
        family: CheckedTemplateFamilyV1::ComputationalIHCall,
        owner: seed.owner.to_string(),
        checked_node_id: seed.checked_node_id,
        call_template_id: seed.call_template_id,
        callee: None,
    });
    Ok((collector.slots, calls))
}

/// Immutable plan-bearing Runtime program for one selected checked Ken target.
///
/// This is the target-shaped sibling of [`NativeProgramPreparationV1`]. The
/// compiler derives every oriented frame, checked-IH slot, and checked-IH call
/// from the live checked environment before erasure; callers may inspect the
/// resulting program but cannot author or replace any plan input.
#[derive(Clone, Debug)]
pub struct NativeTargetPreparationV1 {
    runtime_program: Box<ken_runtime::RuntimeProgram>,
}

impl NativeTargetPreparationV1 {
    pub fn runtime_program(&self) -> &ken_runtime::RuntimeProgram {
        &self.runtime_program
    }
}

/// Elaborate, select, and plan one ordinary executable target without imposing
/// the `Program I` host-entry ABI.
///
/// The emitted Runtime program is the same checked target closure returned by
/// ordinary compilation, but its computational-IH applications carry the
/// compiler-derived markers and its checked metadata carries their validated
/// oriented plan. This is the only way an ordinary target obtains that
/// realization authority; no plan is accepted from the caller.
pub fn prepare_native_target_sources(
    manifest: &CompilerManifest,
    sources: Vec<CompilerSource>,
    selector: TargetSelector,
) -> Result<NativeTargetPreparationV1, NativeProgramBuildError> {
    let (output, env) = compile_ken_package_sources_with_env(manifest, sources, selector)
        .map_err(NativeProgramBuildError::Driver)?;
    let [closure] = output.closures.as_slice() else {
        return Err(NativeProgramBuildError::Driver(
            CompilerDriverError::AmbiguousManifestTarget {
                package_identity: output.package.header.package_identity.clone(),
                count: output.closures.len(),
            },
        ));
    };
    if closure.target.kind != CompilerTargetKind::Executable {
        return Err(NativeProgramBuildError::Driver(
            CompilerDriverError::MissingClosureMetadata {
                section: "executable native target",
                symbol: closure.target.symbol.clone(),
            },
        ));
    }
    let root = closure.target.symbol.clone();
    let (symbols, symbol_table) = stable_symbols_for_env(&manifest.package_name, &env, false)
        .map_err(NativeProgramBuildError::Driver)?;
    let mut bodies = BTreeMap::new();
    for symbol in &closure.reachable_declarations {
        if !output
            .package
            .artifact
            .semantic
            .declarations
            .contains_key(symbol)
        {
            continue;
        }
        let id = symbols
            .iter()
            .find_map(|(id, candidate)| (candidate == symbol).then_some(*id))
            .ok_or_else(|| {
                NativeProgramBuildError::Driver(CompilerDriverError::MissingClosureMetadata {
                    section: "planned target declaration identity",
                    symbol: symbol.clone(),
                })
            })?;
        if let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) {
            bodies.insert(symbol.clone(), body.clone());
        }
    }
    let recursive_invocations = checked_recursive_invocation_templates(
        &env.env,
        &env.env,
        &symbols,
        &symbol_table,
        &output.package.artifact.semantic.recursion_metadata,
        &bodies,
    )
    .map_err(NativeProgramBuildError::Driver)?;
    let body_view_selection = body_view_selection_for_closure(&output.package, closure);
    let (computational_ih_slots, computational_ih_calls) = checked_computational_ih_templates(
        &env.env,
        &symbols,
        &symbol_table,
        &output.package,
        &body_view_selection,
        &bodies,
    )
    .map_err(NativeProgramBuildError::Driver)?;
    let (mut runtime_program, oriented_plan) =
        crate::erasure::erase_checked_package_for_target_with_oriented_plan(
            &output.package,
            closure.reachable_declarations.iter(),
            &root,
            recursive_invocations,
            computational_ih_slots,
            computational_ih_calls,
        )
        .map_err(NativeProgramBuildError::Erasure)?;

    embed_oriented_plan(manifest, output.package, &oriented_plan, &mut runtime_program)?;
    Ok(NativeTargetPreparationV1 {
        runtime_program: Box::new(runtime_program),
    })
}

/// Give a runtime program the plan of its own erasure, in the metadata where
/// native lowering looks for it.
fn embed_oriented_plan(
    manifest: &CompilerManifest,
    mut planned_package: CheckedCorePackage,
    oriented_plan: &ken_runtime::OrientedSubcontinuationPlanV1,
    runtime_program: &mut ken_runtime::RuntimeProgram,
) -> Result<(), NativeProgramBuildError> {
    let oriented_plan_symbol = StableSymbol::new(
        SymbolNamespace::Metadata,
        vec![
            manifest.package_name.clone(),
            "OrientedSubcontinuationPlanV1".to_string(),
        ],
    );
    planned_package
        .artifact
        .semantic
        .symbols
        .insert(oriented_plan_symbol.clone());
    planned_package
        .artifact
        .semantic
        .metadata
        .insert(oriented_plan_symbol, oriented_plan.canonical_bytes());
    planned_package = emit_checked_core_package(
        planned_package.header.clone(),
        planned_package.artifact.clone(),
    )
    .map_err(CompilerDriverError::from)
    .map_err(NativeProgramBuildError::Driver)?;

    runtime_program.core_semantic_hash = planned_package.core_semantic_hash;
    runtime_program.artifact_hash = planned_package.artifact_hash;
    runtime_program.erased_core.metadata.checked_core.metadata = planned_package
        .artifact
        .semantic
        .metadata
        .iter()
        .map(|(symbol, bytes)| (symbol.to_string(), bytes.clone()))
        .collect();
    Ok(())
}

/// Compile one exact checked Program I `main` through lowering and linked
/// process-artifact production as a single identity-consistent transaction.
/// `RT-LEXICAL-R3` gate 4a — **the production pre-object PREPARATION
/// transaction**, and the one producer of everything the native build knows
/// before object emission.
///
/// This is an EXTRACTION, not a new surface. It is the exact former prefix of
/// [`compile_native_program_sources`] — selected-main admission, closure
/// normalization, compiler-derived IH seeds, plan-bearing erasure, total-seed
/// validation, exact marker binding, and the planned Runtime program — stopping
/// immediately before [`ken_runtime::emit_bound_process_object`].
/// `compile_native_program_sources` now **consumes this same transaction**, so
/// there is one producer rather than a test path running beside production.
///
/// **The caller cannot author any of it.** The returned
/// [`NativeProgramPreparationV1`] is immutable and has no public constructor, no
/// compiler-private seed enters through this signature, and no plan, marker or
/// seed collector becomes reachable from outside. A control built on it reads
/// what production produced and nothing else — which is the whole point, since a
/// control able to author the fact it tests measures nothing.
#[inline(always)]
pub fn prepare_native_program_sources(
    package_name: &str,
    sources: Vec<CompilerSource>,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare_native_program_sources_inner(package_name, sources, false)
}

/// The same production preparation, with an opt-in observation of its own
/// checked environment before the preparation consumes it for emission.
pub fn prepare_native_program_sources_with_resolution_report(
    package_name: &str,
    sources: Vec<CompilerSource>,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare_native_program_sources_inner(package_name, sources, true)
}

fn require_native_package_name(package_name: &str) -> Result<(), NativeProgramBuildError> {
    if package_name.is_empty() {
        return Err(NativeProgramBuildError::Driver(
            CompilerDriverError::EmptyPackageName,
        ));
    }
    Ok(())
}

/// Checked elaboration output consumed by native preparation. Production
/// constructs it from source text; a fixture caller supplies kernel-checked
/// declarations with compiler-internal identities.
/// It carries no plan, marker, seed, or independently authored admission.
///
/// `E` is how it has the environment that it was elaborated in: owned, borrowed, or
/// not at all.
#[doc(hidden)]
pub struct ElaboratedNativeProgramV1<E = ElabEnv> {
    env: E,
    sources: Vec<CompilerSource>,
    declarations: Vec<ElabResult>,
    examples: Vec<ElabResult>,
    example_ids: BTreeSet<GlobalId>,
    selection: NativeMainSelection,
    libraries: ImportedLibraries,
}

/// The carrier owns the entry spelling; admission borrows it only while
/// preparing the checked environment.
#[derive(Clone)]
enum NativeMainSelection {
    Isolated,
    LoadedUnit(String),
}

impl ElaboratedNativeProgramV1 {
    /// The returned declarations must be the unfiltered results of the call
    /// that mutated `env`; all admission and production remain downstream.
    #[doc(hidden)]
    pub fn from_elaborated_env(
        env: ElabEnv,
        source: CompilerSource,
        declarations: Vec<ElabResult>,
    ) -> Self {
        Self {
            env,
            sources: vec![source],
            declarations,
            examples: Vec::new(),
            example_ids: BTreeSet::new(),
            selection: NativeMainSelection::Isolated,
            libraries: ImportedLibraries::default(),
        }
    }
}

impl ElaboratedNativeProgramV1<()> {
    /// `env` is the environment that this was elaborated in.
    fn within<E>(self, env: E) -> ElaboratedNativeProgramV1<E> {
        let Self {
            env: (),
            sources,
            declarations,
            examples,
            example_ids,
            selection,
            libraries,
        } = self;
        ElaboratedNativeProgramV1 {
            env,
            sources,
            declarations,
            examples,
            example_ids,
            selection,
            libraries,
        }
    }
}

/// The source of a program or a library, as a file on the disk gives it.
#[derive(Clone, Debug)]
pub enum NativeSourceV1 {
    /// A file that is no module of a catalog.
    Isolated(CompilerSource),
    /// The module `entry` of the catalog `root`. The text of `source` is its own.
    Unit {
        source: CompilerSource,
        root: std::path::PathBuf,
        entry: String,
    },
}

impl NativeSourceV1 {
    /// Elaborate it in `env`, which holds the prelude, after the libraries that it calls.
    fn elaborate_in(
        &self,
        env: &mut ElabEnv,
        companions: &Companions,
    ) -> Result<ElaboratedNativeProgramV1<()>, NativeProgramBuildError> {
        let (source, root, entry) = match self {
            Self::Isolated(source) => {
                return elaborate_sources_in(env, vec![source.clone()], companions)
            }
            Self::Unit {
                source,
                root,
                entry,
            } => (source, root, entry),
        };
        let roots = [root.clone()];
        let program = ImportingProgram {
            roots: &roots,
            program: crate::modules::Program::Unit(entry),
        };
        let libraries = import_libraries(env, companions, &[program])?;
        let elaborated = env.elaborate_module_from_roots_v1(&roots, entry);
        elaborated.map_err(|error| libraries.explain(env, error))?;
        // The entry's own results, without those of its dependencies and fences.
        let declarations = env.module_state.root_results_for_report(entry);
        let declarations = declarations.ok_or(NativeProgramBuildError::Admission(
            ProgramAdmissionError::MissingMain,
        ))?;
        Ok(ElaboratedNativeProgramV1 {
            env: (),
            sources: vec![source.clone()],
            declarations: declarations.to_vec(),
            examples: Vec::new(),
            example_ids: BTreeSet::new(),
            selection: NativeMainSelection::LoadedUnit(entry.clone()),
            libraries,
        })
    }

    /// Elaborate it in an environment of its own, everything from source.
    pub fn elaborate(
        &self,
        companions: &Companions,
    ) -> Result<ElaboratedNativeProgramV1, NativeProgramBuildError> {
        let mut env = ElabEnv::new()
            .map_err(CompilerDriverError::Elaboration)
            .map_err(NativeProgramBuildError::Driver)?;
        let elaborated = self.elaborate_in(&mut env, companions)?;
        Ok(elaborated.within(env))
    }

    /// Elaborate the program in `env` and build it as far as the environment is asked.
    pub fn build_in(
        &self,
        package_name: &str,
        env: &mut ElabEnv,
        companions: &Companions,
        report: bool,
    ) -> Result<BuiltNativeProgramV1, NativeProgramBuildError> {
        let elaborated = self.elaborate_in(env, companions)?;
        build_native_program(package_name, elaborated.within(&*env), report)
    }
}

fn elaborate_native_program_sources(
    sources: Vec<CompilerSource>,
) -> Result<ElaboratedNativeProgramV1, NativeProgramBuildError> {
    if sources.is_empty() {
        return Err(NativeProgramBuildError::Driver(
            CompilerDriverError::EmptySourceSet,
        ));
    }
    let mut env = ElabEnv::new()
        .map_err(CompilerDriverError::Elaboration)
        .map_err(NativeProgramBuildError::Driver)?;
    let elaborated = elaborate_sources_in(&mut env, sources, &Companions::default())?;
    Ok(elaborated.within(env))
}

/// Elaborate the sources of a program in `env` after the libraries that it calls.
fn elaborate_sources_in(
    env: &mut ElabEnv,
    sources: Vec<CompilerSource>,
    companions: &Companions,
) -> Result<ElaboratedNativeProgramV1<()>, NativeProgramBuildError> {
    let programs = sources.iter().map(|source| ImportingProgram {
        roots: &source.roots,
        program: crate::modules::Program::Isolated {
            text: &source.text,
            literate: source.name.ends_with(".ken.md"),
        },
    });
    let libraries = import_libraries(env, companions, &programs.collect::<Vec<_>>())?;
    let mut declarations = Vec::new();
    let mut examples = Vec::new();
    let mut example_ids = BTreeSet::new();
    let mut headed_source = None;
    for source in &sources {
        env.prepare_isolated_source_strict_v1(
            &source.roots,
            &source.text,
            source.name.ends_with(".ken.md"),
        )
        .map_err(|error| libraries.explain(env, error))?;
        let (source_declarations, source_examples, source_example_ids) =
            elaborate_package_source(env, source, &mut headed_source).map_err(
                |error| match error {
                    CompilerDriverError::Elaboration(error) => libraries.explain(env, error),
                    error => NativeProgramBuildError::Driver(error),
                },
            )?;
        declarations.extend(source_declarations);
        examples.extend(source_examples);
        example_ids.extend(source_example_ids);
    }
    Ok(ElaboratedNativeProgramV1 {
        env: (),
        sources,
        declarations,
        examples,
        example_ids,
        selection: NativeMainSelection::Isolated,
        libraries,
    })
}

#[inline(always)]
fn prepare_native_program_sources_inner(
    package_name: &str,
    sources: Vec<CompilerSource>,
    report: bool,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    require_native_package_name(package_name)?;
    prepare_native_program_from_elaborated(
        package_name,
        elaborate_native_program_sources(sources)?,
        report,
    )
}

/// Continue the ordinary native preparation with an already elaborated
/// environment. Only the held compiler-internal relay fixture calls this
/// separately from production's source-text path.
#[doc(hidden)]
pub fn prepare_native_program_from_elaborated_v1(
    package_name: &str,
    elaborated: ElaboratedNativeProgramV1,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare_native_program_from_elaborated(package_name, elaborated, false)
}

/// Select the transparent, acyclic sort-valued declarations whose stuck
/// applications may stay folded during native executable-body normalization.
fn native_body_type_level_folds(env: &GlobalEnv) -> BTreeSet<GlobalId> {
    env.decls()
        .filter_map(|decl| {
            let Decl::Transparent { id, ty, .. } = decl else {
                return None;
            };
            if env.is_recursive_transparent(*id) {
                return None;
            }
            let mut result = ty;
            while let Term::Pi(_, codomain) = result {
                result = codomain;
            }
            matches!(result, Term::Type(_) | Term::Omega(_)).then_some(*id)
        })
        .collect()
}

fn prepare_native_program_from_elaborated<E: std::borrow::Borrow<ElabEnv>>(
    package_name: &str,
    elaborated: ElaboratedNativeProgramV1<E>,
    report: bool,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    let admitted = admit_native_program(package_name, elaborated, report, None)?;
    prepare_admitted_program(&admitted, &FormTry::first())
}

/// A checked program with everything of its native build that does not depend on the form
/// of its definitions, so that more than one can be tried.
struct AdmittedNativeProgram<E> {
    env: E,
    /// Compiled instead of the checked body of `main`, and checked at its type.
    main_body: Option<Term>,
    package_name: String,
    manifest: CompilerManifest,
    checked: Box<CheckedMainDescriptor>,
    package: Box<CheckedCorePackage>,
    symbols: BTreeMap<GlobalId, StableSymbol>,
    symbol_table: StableSymbolTable,
    constructor_digests: ken_runtime::ConstructorDigests,
    plan: Box<NativeEntrypointPlanV1>,
    plan_bytes: Vec<u8>,
    host_spine: Box<crate::erasure::CheckedHostSpineV1>,
    open_obligation_reports: Vec<String>,
    resolution_report: Option<String>,
    libraries: std::sync::Arc<ImportedLibraries>,
}

fn admit_native_program<E: std::borrow::Borrow<ElabEnv>>(
    package_name: &str,
    elaborated: ElaboratedNativeProgramV1<E>,
    report: bool,
    main_body: Option<Term>,
) -> Result<AdmittedNativeProgram<E>, NativeProgramBuildError> {
    let ElaboratedNativeProgramV1 {
        env: holder,
        sources,
        declarations,
        examples,
        example_ids,
        selection,
        libraries,
    } = elaborated;
    let env: &ElabEnv = holder.borrow();
    let manifest = CompilerManifest::new(package_name, Vec::new());
    require_native_package_name(package_name)?;
    let mut admitted_ids = declarations
        .iter()
        .flat_map(ElabResult::admitted_ids)
        .collect::<Vec<_>>();
    let root_results = if report {
        declarations.clone()
    } else {
        Vec::new()
    };
    let obligations = PackageObligations::of(&declarations, &examples);
    let mut results = declarations;
    results.extend(examples);
    let open_obligation_reports = crate::render_open_obligations_of_run(env, &results);
    let selected = match &selection {
        NativeMainSelection::Isolated => crate::program_admission::MainSelection::Isolated,
        NativeMainSelection::LoadedUnit(entry) => {
            crate::program_admission::MainSelection::LoadedUnit(entry)
        }
    };
    let checked = crate::program_admission::admit_selected_main(env, selected)
        .map_err(NativeProgramBuildError::Admission)?;
    let resolution_report = if report {
        Some(
            crate::resolution_report::resolution_report(env, &root_results, "native-build", None)
                .map_err(CompilerDriverError::Elaboration)
                .map_err(NativeProgramBuildError::Driver)?,
        )
    } else {
        None
    };
    // Checked-main admission has already proved the exact HostIO ABI. An
    // empty effect row is still a HostIO computation (`Ret`), so it must use
    // the same finite checked-host producer boundary as effectful programs.
    let main_has_host_effect = true;
    let (mut symbols, mut symbol_table) = stable_symbols_for_env(package_name, env, true)
        .map_err(NativeProgramBuildError::Driver)?;
    let constructor_digests =
        constructor_digests(&package_identity(package_name), env, &symbols, &libraries)
            .map_err(NativeProgramBuildError::Driver)?;
    libraries.name(&mut symbols, &mut symbol_table);
    let plan =
        native_entrypoint_plan(&checked, &symbols).map_err(NativeProgramBuildError::Driver)?;
    let plan_bytes = canonical_native_entrypoint_plan_bytes(&plan);
    // Gate 4a: retained on the preparation so a control can compare the EMBEDDED
    // plan bytes against a full native build's, rather than recomputing them.
    let plan_bytes_retained = plan_bytes.clone();
    let host_spine = checked_host_spine_v1(&env.prelude_env, &symbols)
        .map_err(NativeProgramBuildError::Driver)?;
    let host_spine_bytes = canonical_checked_host_spine_v1_bytes(&host_spine);
    // The production package owns the exact live-environment closure, including
    // prelude definitions referenced by `main`; source-only generic packages
    // deliberately retain their narrower historical emission surface.
    admitted_ids.extend(
        env.env
            .decls()
            .map(Decl::id)
            .filter(|id| !example_ids.contains(id)),
    );
    admitted_ids.sort();
    admitted_ids.dedup();
    let mut package = emit_package_with_libraries(
        &manifest,
        &sources,
        env,
        &admitted_ids,
        &obligations,
        &example_ids,
        Some(plan_bytes),
        &libraries,
        main_body.as_ref().map(|body| (checked.main, body)),
    )
    .map_err(NativeProgramBuildError::Driver)?;
    if main_has_host_effect {
        let symbol = StableSymbol::new(
            SymbolNamespace::Metadata,
            vec![package_name.to_string(), "HostEffectSpineV1".to_string()],
        );
        package.artifact.semantic.symbols.insert(symbol.clone());
        package
            .artifact
            .semantic
            .metadata
            .insert(symbol, host_spine_bytes);
        package = emit_checked_core_package(package.header.clone(), package.artifact.clone())
            .map_err(CompilerDriverError::from)
            .map_err(NativeProgramBuildError::Driver)?;
    }
    Ok(AdmittedNativeProgram {
        env: holder,
        main_body,
        package_name: package_name.to_string(),
        manifest,
        checked: Box::new(checked),
        package: Box::new(package),
        symbols,
        symbol_table,
        constructor_digests,
        plan: Box::new(plan),
        plan_bytes: plan_bytes_retained,
        host_spine: Box::new(host_spine),
        open_obligation_reports,
        resolution_report,
        libraries: std::sync::Arc::new(libraries),
    })
}

/// The native build of `admitted` up to its object, with the forms of `one`.
#[inline(always)]
fn prepare_admitted_program<E: std::borrow::Borrow<ElabEnv>>(
    admitted: &AdmittedNativeProgram<E>,
    one: &FormTry,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    let AdmittedNativeProgram {
        env,
        main_body,
        package_name,
        manifest,
        checked,
        package,
        symbols,
        symbol_table,
        constructor_digests,
        plan,
        plan_bytes,
        host_spine,
        open_obligation_reports,
        resolution_report,
        libraries,
    } = admitted;
    let env: &ElabEnv = env.borrow();
    let main_has_host_effect = true;
    let NormalizedNativeClosure {
        package: normalized_host_package,
        closure,
        selected,
        bracket_regions,
        recursive_invocation_templates,
        computational_ih_slot_templates,
        computational_ih_call_templates,
        #[cfg(test)]
        body_views: normalized_body_view_selection,
    } = normalize_native_closure(
        manifest,
        env,
        package,
        symbols,
        symbol_table,
        &NativeRoot {
            id: checked.main,
            symbol: plan.main.clone(),
            kind: CompilerTargetKind::Executable,
            body: main_body.clone(),
        },
        libraries,
        one,
    )?;
    let join_answer_symbols = crate::erasure::CheckedJoinAnswerSymbols {
        int: symbols
            .get(&env.numeric_env.int_id)
            .cloned()
            .ok_or_else(|| {
                NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol {
                    id: env.numeric_env.int_id,
                })
            })?,
        bool_: symbols
            .get(&env.numeric_env.bool_id)
            .cloned()
            .ok_or_else(|| {
                NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol {
                    id: env.numeric_env.bool_id,
                })
            })?,
        structural_nat: symbols
            .get(&env.prelude_env.nat_id)
            .cloned()
            .ok_or_else(|| {
                NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol {
                    id: env.prelude_env.nat_id,
                })
            })?,
        exit_code: plan.exit_code.clone(),
    };
    #[cfg(test)]
    let fold_slot_seeds = computational_ih_slot_templates.clone();
    let (planned_runtime_program, join_plan, oriented_subcontinuation_plan) =
        crate::erasure::erase_checked_host_package_for_target_with_join_plan(
            &normalized_host_package,
            closure.reachable_declarations.iter(),
            &plan.main,
            host_spine,
            join_answer_symbols,
            recursive_invocation_templates,
            computational_ih_slot_templates,
            computational_ih_call_templates,
            bracket_regions.clone(),
        )
        .map_err(NativeProgramBuildError::Erasure)?;
    let join_plan_bytes = join_plan.canonical_bytes();
    let oriented_subcontinuation_plan_bytes = oriented_subcontinuation_plan.canonical_bytes();
    let mut planned = normalized_host_package.clone();
    let join_plan_symbol = StableSymbol::new(
        SymbolNamespace::Metadata,
        vec![package_name.to_string(), "NativeJoinPlanV1".to_string()],
    );
    let mut artifact = package.artifact.clone();
    artifact.semantic.symbols.insert(join_plan_symbol.clone());
    artifact
        .semantic
        .metadata
        .insert(join_plan_symbol.clone(), join_plan_bytes.clone());
    let oriented_subcontinuation_plan_symbol = StableSymbol::new(
        SymbolNamespace::Metadata,
        vec![
            package_name.to_string(),
            "OrientedSubcontinuationPlanV1".to_string(),
        ],
    );
    artifact
        .semantic
        .symbols
        .insert(oriented_subcontinuation_plan_symbol.clone());
    artifact.semantic.metadata.insert(
        oriented_subcontinuation_plan_symbol.clone(),
        oriented_subcontinuation_plan_bytes.clone(),
    );
    let package = emit_checked_core_package(package.header.clone(), artifact)
        .map_err(CompilerDriverError::from)
        .map_err(NativeProgramBuildError::Driver)?;
    planned
        .artifact
        .semantic
        .symbols
        .insert(join_plan_symbol.clone());
    planned
        .artifact
        .semantic
        .metadata
        .insert(join_plan_symbol, join_plan_bytes);
    planned
        .artifact
        .semantic
        .symbols
        .insert(oriented_subcontinuation_plan_symbol.clone());
    planned.artifact.semantic.metadata.insert(
        oriented_subcontinuation_plan_symbol,
        oriented_subcontinuation_plan_bytes,
    );
    let executable_view =
        emit_checked_core_package(planned.header.clone(), planned.artifact.clone())
            .map_err(CompilerDriverError::from)
            .map_err(NativeProgramBuildError::Driver)?;
    let mut executable_closure_view = closure.clone();
    executable_closure_view.report.package_core_semantic_hash = executable_view.core_semantic_hash;
    executable_closure_view.report.package_artifact_hash = executable_view.artifact_hash;
    let mut executable_entrypoint =
        package_executable_entrypoint_mode(&executable_view, &executable_closure_view, true)
            .map_err(NativeProgramBuildError::Driver)?;
    if main_has_host_effect {
        for lanes in executable_entrypoint.unsupported_lanes.values_mut() {
            lanes.retain(|lane| lane.lane != "host_effect_lowering_unavailable");
        }
        executable_entrypoint
            .unsupported_lanes
            .retain(|_, lanes| !lanes.is_empty());
    }
    if let Some(lane) = executable_entrypoint
        .unsupported_lanes
        .values()
        .flatten()
        .find(|lane| {
            lane.lane == "host_effect_lowering_unavailable"
                || lane.lane == "foreign_entrypoint_unavailable"
        })
        .cloned()
    {
        return Err(NativeProgramBuildError::Unavailable(lane));
    }
    // One closure owns the entire transaction: the declarations reported as
    // reachable are exactly the declarations erased into the runtime program
    // and linked artifact. Source admission is deliberately not a reachability
    // signal; an unused sibling must not enter native production.
    let executable_closure = closure.reachable_declarations.clone();
    let mut runtime_program = if main_has_host_effect {
        let mut program = planned_runtime_program;
        program.core_semantic_hash = package.core_semantic_hash;
        program.artifact_hash = package.artifact_hash;
        program.erased_core.metadata.checked_core.metadata = executable_view
            .artifact
            .semantic
            .metadata
            .iter()
            .map(|(symbol, bytes)| (symbol.to_string(), bytes.clone()))
            .collect();
        program
    } else {
        crate::erasure::erase_checked_core_package_for_target(&package, executable_closure.iter())
            .map_err(NativeProgramBuildError::Erasure)?
    };
    retain_trust_of_declarations(&mut runtime_program);
    runtime_program.erased_core.metadata.library_functions = libraries.runtime_functions();
    runtime_program.erased_core.metadata.constructor_digests = Some(constructor_digests.clone());
    #[cfg(test)]
    let normalized_host_view = (Box::new(normalized_host_package), normalized_body_view_selection);
    Ok(NativeProgramPreparationV1 {
        #[cfg(test)]
        normalized_host_view,
        #[cfg(test)]
        fold_slot_seeds,
        package: Box::new(package),
        plan: plan.clone(),
        plan_bytes: plan_bytes.clone(),
        plan_transport_hash: fingerprint(plan_bytes),
        host_spine: host_spine.clone(),
        closure: Box::new(closure),
        executable_closure,
        executable_entrypoint: Box::new(executable_entrypoint),
        runtime_program: Box::new(runtime_program),
        selected,
        open_obligation_reports: open_obligation_reports.clone(),
        bracket_regions,
        resolution_report: resolution_report.clone(),
        libraries: libraries.clone(),
    })
}

/// A runtime program answers only for what its own declarations assume.
fn retain_trust_of_declarations(runtime_program: &mut ken_runtime::RuntimeProgram) {
    let runtime_targets = runtime_program
        .declarations
        .iter()
        .map(|declaration| declaration.symbol.clone())
        .collect::<BTreeSet<_>>();
    runtime_program
        .erased_core
        .metadata
        .assumptions
        .retain(|symbol, _| runtime_targets.contains(symbol));
    runtime_program
        .erased_core
        .metadata
        .assumption_trust_metadata
        .retain(|_, metadata| runtime_targets.contains(&metadata.target));
    runtime_program
        .erased_core
        .metadata
        .trusted_base_delta
        .retain(|symbol, _| runtime_targets.contains(symbol));
}

/// The declaration that a native build starts from.
struct NativeRoot {
    id: GlobalId,
    symbol: StableSymbol,
    kind: CompilerTargetKind,
    /// Compiled instead of the checked body: a library export in its eta-long form.
    body: Option<Term>,
}

impl NativeRoot {
    fn body_of<'a>(&'a self, id: GlobalId, checked: &'a Term) -> &'a Term {
        match &self.body {
            Some(body) if id == self.id => body,
            _ => checked,
        }
    }
}

/// What a native root calls, with normalized bodies and their templates. One
/// closure owns all of it.
struct NormalizedNativeClosure {
    package: CheckedCorePackage,
    closure: TargetClosure,
    selected: Vec<SelectedTargetReport>,
    bracket_regions: Vec<NormalizedBracketRegion>,
    recursive_invocation_templates: Vec<crate::erasure::CheckedRecursiveInvocationSeed>,
    computational_ih_slot_templates: Vec<crate::erasure::CheckedComputationalIHSlotSeed>,
    computational_ih_call_templates: Vec<crate::erasure::CheckedComputationalIHCallSeed>,
    #[cfg(test)]
    body_views: CheckedCoreBodyViewSelection,
}

/// The step between the checked package and erasure that a program's `main` and
/// a library's export share.
fn normalize_native_closure(
    manifest: &CompilerManifest,
    env: &ElabEnv,
    package: &CheckedCorePackage,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    symbol_table: &StableSymbolTable,
    root: &NativeRoot,
    libraries: &ImportedLibraries,
    one: &FormTry,
) -> Result<NormalizedNativeClosure, NativeProgramBuildError> {
    let selector = TargetSelector::StableSymbol {
        package_identity: package.header.package_identity.clone(),
        symbol: root.symbol.clone(),
        kind: root.kind.clone(),
    };
    let mut selected =
        select_targets(manifest, package, selector).map_err(NativeProgramBuildError::Driver)?;
    for target in &mut selected {
        target
            .lanes
            .retain(|lane| lane.lane != "runtime_lowering_unavailable");
    }
    let closures =
        build_target_closures(package, &selected).map_err(NativeProgramBuildError::Driver)?;
    let mut closure = closures
        .into_iter()
        .next()
        .expect("one exact root selector produces one closure");
    let recursive_members = package
        .artifact
        .semantic
        .recursion_metadata
        .values()
        .flat_map(|metadata| metadata.group_members.iter())
        .cloned()
        .collect::<BTreeSet<_>>();
    let reachable_recursive = closure
        .reachable_declarations
        .iter()
        .filter(|symbol| recursive_members.contains(*symbol))
        .cloned()
        .collect::<BTreeSet<_>>();
    // A recursive type former (a declaration whose type ends in a sort, such
    // as `list_elem : (a : Type) → a → List a → Omega`) computes a type, never
    // a runtime value. It stays a normalization barrier below but is not an
    // executable declaration: its body has no runtime lowering, and the
    // closure is restricted to the executable set.
    let type_formers = reachable_recursive
        .iter()
        .filter(|symbol| {
            symbols
                .iter()
                .find_map(|(id, candidate)| (candidate == *symbol).then_some(*id))
                .and_then(|id| env.env.lookup(id))
                .is_some_and(|decl| match decl {
                    Decl::Transparent { ty, .. } => codomain_is_sort(&env.env, ty),
                    _ => false,
                })
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut executable_declarations = reachable_recursive
        .difference(&type_formers)
        .cloned()
        .collect::<BTreeSet<_>>();
    executable_declarations.insert(root.symbol.clone());
    let reachable_ids = symbols
        .iter()
        .filter(|(_, symbol)| closure.reachable_declarations.contains(*symbol))
        .map(|(id, _)| *id)
        .collect::<BTreeSet<_>>();

    // Normalize only after replacing every selected SCT-admitted recursive
    // member, and every kept function, with an opaque barrier in a private
    // compiler environment. The other acyclic helpers still deforest, while
    // recursive edges remain exact declaration references and therefore cannot
    // unfold without bound.
    let mut barrier_ids = Vec::with_capacity(reachable_recursive.len());
    for symbol in &reachable_recursive {
        let id = symbols
            .iter()
            .find_map(|(id, candidate)| (candidate == symbol).then_some(*id))
            .ok_or_else(|| {
                NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol {
                    id: root.id,
                })
            })?;
        if !matches!(env.env.lookup(id), Some(Decl::Transparent { .. }))
            || !env.env.is_recursive_transparent(id)
        {
            return Err(NativeProgramBuildError::Driver(
                CompilerDriverError::MissingClosureMetadata {
                    section: "transparent recursive declaration",
                    symbol: symbol.clone(),
                },
            ));
        }
        barrier_ids.push(id);
    }
    // The normalizer unfolds from the whole checked environment, including
    // declarations reached only through erased positions (a match motive, a
    // type argument) that runtime reachability does not walk. Every recursive
    // transparent declaration is therefore a barrier, not only the reachable
    // ones; executable selection above stays reachability-keyed.
    for decl in env.env.decls() {
        if let Decl::Transparent { id, .. } = decl {
            if env.env.is_recursive_transparent(*id) && !barrier_ids.contains(id) {
                barrier_ids.push(*id);
            }
        }
    }
    // Another object holds the bodies of these.
    barrier_ids.extend(libraries.ids().filter(|id| !env.env.is_recursive_transparent(*id)));
    // Read membership from the checked environment, not the barrier view.
    let type_level = native_body_type_level_folds(&env.env);
    let mut barriers = barrier_ids.clone();
    let families = crate::omega_erasure::ChoiceFamilies::of(&env.prelude_env);
    let (kept_functions, normalization_env) = crate::omega_erasure::kept_functions(
        &env.env,
        barrier_ids,
        &reachable_ids,
        (root.id, root.body.as_ref()),
        &[env.numeric_env.int_id, env.numeric_env.uint8_id, env.bytes_env.bytes_id],
        &[env.numeric_env.float_id, env.numeric_env.float32_id],
        &type_level,
        env.prelude_env.itree_id,
        families,
        one.keeps_procedures,
    )
    .map_err(|_| {
        NativeProgramBuildError::Driver(CompilerDriverError::MissingClosureMetadata {
            section: "transparent recursive declaration",
            symbol: reachable_recursive
                .iter()
                .next()
                .cloned()
                .unwrap_or_else(|| root.symbol.clone()),
        })
    })?;
    let mut normalized = package.clone();
    barriers.extend(kept_functions.ids());
    let kept = kept_functions.ids().map(|id| symbols[id].clone()).collect::<Vec<_>>();
    let has_procedures = kept_functions.has_procedures();
    let semantic = &mut normalized.artifact.semantic;
    executable_declarations.extend(kept.iter().cloned());
    // Each has one emission, as a recursive member has, and no call inside its own group.
    add_function_metadata(
        &manifest.package_name,
        "KeptFunction",
        kept.into_iter().map(|symbol| vec![symbol]),
        RecursionAdmission::NonRecursive,
        semantic,
    );
    closure.reachable_declarations = executable_declarations.clone();
    closure.report.reachable_declarations = executable_declarations.clone();
    // A body version owns only the plan written with it. Drop the original
    // version's plans for rewritten declarations: a skipped write must refuse
    // as missing, never consume a stale plan keyed to old preorder positions.
    // This is the only body-positional semantic field, and no declaration is
    // rewritten between the writer below and native erasure.
    for symbol in &executable_declarations {
        normalized
            .artifact
            .semantic
            .omega_erasure_plans
            .remove(symbol);
    }
    let mut normalized_bodies = BTreeMap::new();
    let mut bracket_regions = Vec::new();
    let ok_method = normalization_env
        .inductive(env.prelude_env.result_id)
        .and_then(|result| {
            result
                .constructors
                .iter()
                .position(|ctor| ctor.id == env.prelude_env.ok_id)
        })
        .ok_or_else(|| {
            NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol {
                id: env.prelude_env.ok_id,
            })
        })?;
    let [completed, would_block] = env.prelude_env.px12_nonblocking_ids;
    let nonblocking_id = normalization_env.constructor(completed).and_then(|(family, method)| {
        (method == 0 && family.constructors.len() == 2 && family.constructors[1].id == would_block)
            .then_some(family.id)
    });
    let directory_grant_id = normalization_env
        .constructor(env.prelude_env.private_directory_grant_id)
        .and_then(|(family, _)| (family.constructors.len() == 1).then_some(family.id));
    let mut bodies: Vec<_> = env
        .env
        .decls()
        .filter_map(|decl| match decl {
            Decl::Transparent { id, body, .. } => symbols
                .get(id)
                .is_some_and(|symbol| executable_declarations.contains(symbol))
                .then_some((*id, root.body_of(*id, body))),
            _ => None,
        })
        .collect();
    bodies.extend(libraries.checked_bodies(&env.env, &bodies));
    let mut work = crate::omega_erasure::KeptWork::of(
        &env.env,
        &normalization_env,
        root.id,
        &bodies,
        &type_level,
        env.prelude_env.itree_id,
        kept_functions,
        families,
    );
    let mut checked = std::borrow::Cow::Borrowed(&env.env);
    // Each definition by its symbol, with the one that it is a form of, its signature and
    // the body to normalize.
    let mut forms = Vec::new();
    let mut taken_apart = BTreeMap::new();
    let mut with_parts = Vec::new();
    // Another object calls the root under its own signature.
    let recursive = bodies
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| *id != root.id && env.env.is_recursive_transparent(*id));
    let all_arguments = crate::omega_erasure::all_arguments(&env.env, &work, recursive);
    for symbol in &executable_declarations {
        let id = symbols
            .iter()
            .find_map(|(id, candidate)| (candidate == symbol).then_some(*id))
            .ok_or_else(|| {
                NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol {
                    id: root.id,
                })
            })?;
        let declaration = env.env.lookup(id).ok_or_else(|| {
            NativeProgramBuildError::Driver(CompilerDriverError::MissingStableSymbol { id })
        })?;
        let Decl::Transparent {
            id,
            level_params,
            ty,
            body,
        } = declaration
        else {
            return Err(NativeProgramBuildError::Driver(
                CompilerDriverError::MissingClosureMetadata {
                    section: "transparent executable declaration",
                    symbol: symbol.clone(),
                },
            ));
        };
        let body = root.body_of(*id, body);
        let checked_as = (*id, level_params.clone(), ty.clone());
        let body = match all_arguments.get(id) {
            Some(count) => std::borrow::Cow::Owned(crate::omega_erasure::with_all_arguments(
                &env.env, ty, body, *count,
            )),
            None => std::borrow::Cow::Borrowed(body),
        };
        forms.push((symbol.clone(), *id, checked_as, body.clone()));
        if *id == root.id || !level_params.is_empty() || !env.env.is_recursive_transparent(*id) {
            continue;
        }
        let second = crate::omega_erasure::take_apart(&mut checked, *id, ty, &body);
        debug_assert!(
            second.is_ok(),
            "{symbol} has no second form: {:?}",
            second.as_ref().err()
        );
        // Without one its calls stay as they are.
        if let Ok(Some((second, body))) = second {
            // No name in a source holds a space.
            let mut components = symbol.components.clone();
            components.push("with parts".to_string());
            let made = StableSymbol::new(SymbolNamespace::Declaration, components);
            let checked_as = (second.id, Vec::new(), second.ty.clone());
            forms.push((made.clone(), *id, checked_as, std::borrow::Cow::Owned(body)));
            with_parts.push((symbol.clone(), made));
            taken_apart.insert(*id, second);
        }
    }
    work.set_opens_what_computes(one.forms != Forms::First);
    work.set_most_steps(one.most_steps);
    let mut passed_functions = crate::omega_erasure::PassedFunctions::of(root.id, all_arguments);
    // The first round takes the functions that are passed for a parameter to wait for all of
    // their arguments, and most programs need no other. In `work` only the steps are counted
    // over all rounds. In `checked` stay the definitions of a round before, which nothing
    // names.
    let (finished, made_groups) = loop {
        let mut choices = Choices {
            procedures: has_procedures,
            ..Choices::default()
        };
        work.take_left_closed();
        // Recursive barriers give this normalization its own immutable environment.
        let mut normalized_omega_memo = crate::omega_erasure::ClassifyMemo::new();
        // Every body is normalized before the first definition is made of one: the memo
        // takes the environment to stay as it is.
        let mut finished = Vec::new();
        // The functions made of folds, which call each other.
        let mut made_groups = Vec::new();
        for (symbol, form_of, checked_as, body) in &forms {
            work.enter_definition(*form_of);
            let of_its_own = checked_as.0 == *form_of;
            work.enter_parameters(of_its_own.then_some((*form_of, body.as_ref())));
            let mut normalize = |work: &crate::omega_erasure::KeptWork| {
                let mut normalize = |body: &Term| {
                    crate::omega_erasure::normalize_runtime_body(
                        &normalization_env,
                        &env.env,
                        &mut ken_kernel::Context::new(),
                        body,
                        &type_level,
                        work,
                        &mut normalized_omega_memo,
                    )
                };
                let normalized_body = normalize(body);
                // Only now are the helpers unfolded that may complete a call or split one.
                let named = crate::omega_erasure::write_out_names(
                    &env.env,
                    env.prelude_env.itree_id,
                    &|id| libraries.parameters_of(id),
                    &passed_functions,
                    checked_as.0,
                    &normalized_body,
                );
                let term = named.as_ref().unwrap_or(&normalized_body);
                let Some(written_out) = libraries.write_out_calls(term).or(named) else {
                    return Ok(normalized_body);
                };
                let normalized_body = normalize(&written_out);
                if libraries.lacks_arguments(&normalized_body) {
                    return Err(NativeProgramBuildError::Driver(
                        CompilerDriverError::Elaboration(ElabError::Internal(format!(
                            "{symbol} still calls a library function with too few arguments"
                        ))),
                    ));
                }
                Ok(normalized_body)
            };
            // The ways to finish a body, best first: a fold that reads a child's result inside
            // another match with results of its own as a function that calls itself, or that
            // result bound in front of the match; and functions that are used more than once as
            // definitions, or written at each use.
            let mut has_folds = true;
            let ways = [(false, true), (true, true), (true, false)];
            // Another try begins with a later way, if that one moves no fault.
            let mut may_move = one.forms == Forms::First;
            let mut way = ways.iter().skip(match one.forms {
                Forms::First => 0,
                Forms::InPlace => 1,
                Forms::WrittenOut => 2,
            });
            let done = loop {
                let &(binds_in_front, defines) = way.next().expect("the last way makes nothing");
                if binds_in_front && defines && !has_folds {
                    continue;
                }
                work.set_binds_in_front(binds_in_front);
                work.set_defines(defines);
                work.take_moved_fault();
                let bound = normalize(&work);
                // Before anything asks what is unfinished for its form.
                if work.is_out_of_steps() {
                    one.normalized(choices, work.steps());
                    return Err(NativeProgramBuildError::Driver(
                        CompilerDriverError::Elaboration(ElabError::Internal(format!(
                            "another form of {symbol} takes too many steps"
                        ))),
                    ));
                }
                let bound = bound?;
                if !may_move && work.take_moved_fault() {
                    may_move = true;
                    way = ways.iter().skip(0);
                    continue;
                }
                if !defines {
                    break crate::omega_erasure::Finished::as_it_is(bound);
                }
                let (done, found_folds) = crate::omega_erasure::with_definitions(
                    &mut checked,
                    (&normalization_env, &work),
                    env.prelude_env.itree_id,
                    bound,
                    !binds_in_front,
                );
                has_folds = found_folds;
                match done {
                    Ok(done) => break done,
                    Err(error) => debug_assert!(
                        has_folds
                            || !matches!(error, crate::omega_erasure::NoDefinitions::Refused(_)),
                        "a function of {symbol} is no definition: {error:?}"
                    ),
                }
            };
            // Where another form would move a fault, the definition has only this one.
            if one.forms == Forms::First || !may_move {
                choices.folds |= !done.groups.is_empty();
                choices.functions |= !done.functions.is_empty();
            }
            // No name in a source holds a space.
            let made = |what: &str, at: usize| {
                let mut components = symbol.components.clone();
                components.push(format!("{what} {at}"));
                StableSymbol::new(SymbolNamespace::Declaration, components)
            };
            finished.push((symbol.clone(), checked_as.clone(), done.body));
            for (at, definition) in done.functions.into_iter().enumerate() {
                let checked_as = (definition.id, Vec::new(), definition.ty);
                finished.push((made("function", at), checked_as, definition.body));
            }
            let mut at = 0..;
            for group in done.groups {
                let members: Vec<_> = at
                    .by_ref()
                    .take(group.len())
                    .map(|at| made("fold", at))
                    .collect();
                for (symbol, definition) in members.iter().zip(group) {
                    let checked_as = (definition.id, Vec::new(), definition.ty);
                    finished.push((symbol.clone(), checked_as, definition.body));
                }
                made_groups.push(members);
            }
        }
        choices.closed = work.take_left_closed();
        one.normalized(choices, work.steps());
        // Every body is a normal form now, so an argument shows whether it is a pair.
        if !taken_apart.is_empty() {
            for (_, _, body) in &mut finished {
                *body = crate::omega_erasure::pass_parts(body, &taken_apart);
            }
        }
        let bodies: Vec<_> = finished
            .iter()
            .map(|(_, (id, ..), body)| (*id, body))
            .collect();
        let tree = env.prelude_env.itree_id;
        if !passed_functions.fall(&checked, tree, &|id| libraries.parameters_of(id), &bodies) {
            break (finished, made_groups);
        }
    };
    let mut names = (symbols.clone(), symbol_table.clone());
    let made: Vec<_> = finished
        .iter()
        .filter(|(symbol, ..)| !executable_declarations.contains(symbol))
        .map(|(symbol, (id, ..), _)| (*id, symbol.clone()))
        .collect();
    for (id, symbol) in &made {
        names.0.insert(*id, symbol.clone());
        names.1.insert_global(*id, symbol.clone());
        normalized.artifact.semantic.symbols.insert(symbol.clone());
        let lowerability = &mut normalized.artifact.semantic.lowerability;
        lowerability.insert(symbol.clone(), LowerabilityStatus::Supported);
    }
    let (symbols, symbol_table) = (&names.0, &names.1);
    barriers.extend(made.iter().map(|(id, _)| *id));
    let semantic = &mut normalized.artifact.semantic;
    // The second form of a function recurs with it, and the functions made of a fold recur
    // together. No other made one recurs.
    for (symbol, second) in &with_parts {
        for group in semantic.recursion_metadata.values_mut() {
            if group.group_members.contains(symbol) {
                group.group_members.push(second.clone());
            }
        }
    }
    let made: Vec<_> = made.into_iter().map(|(_, symbol)| symbol).collect();
    let alone: Vec<_> = made
        .iter()
        .filter(|symbol| !with_parts.iter().any(|(_, second)| second == *symbol))
        .filter(|symbol| !made_groups.iter().flatten().any(|member| member == *symbol))
        .cloned()
        .collect();
    add_function_metadata(
        &manifest.package_name,
        "MadeFunction",
        alone.into_iter().map(|symbol| vec![symbol]),
        RecursionAdmission::NonRecursive,
        semantic,
    );
    add_function_metadata(
        &manifest.package_name,
        "MadeFold",
        made_groups,
        RecursionAdmission::AcceptedSizeChange,
        semantic,
    );
    executable_declarations.extend(made.iter().cloned());
    closure.reachable_declarations = executable_declarations.clone();
    closure.report.reachable_declarations = executable_declarations.clone();
    let normalization_env = if made.is_empty() {
        normalization_env
    } else {
        checked.with_recursion_barriers(&barriers).map_err(|error| {
            NativeProgramBuildError::Driver(CompilerDriverError::Elaboration(ElabError::Internal(
                format!("the definitions of the native build: {error}"),
            )))
        })?
    };
    // The view decides what unfolds; the checked environment decides what is
    // well typed. A normalized body is therefore planned in the latter.
    let mut plan_omega_memo = crate::omega_erasure::ClassifyMemo::new();
    for (symbol, (id, level_params, ty), normalized_body) in finished {
        let symbol = &symbol;
        // Extract only from the actual normalized body, before rewriting its
        // checked declaration or erasing it. A group is keyed by the Ok
        // resource binder. The current linear bind has one static finalizer
        // per binder even when its body has several dynamic Ret leaves.
        bracket_regions.extend(
            collect_normalized_bracket_regions(
                symbol,
                &normalized_body,
                &env.prelude_env,
                symbols,
                env.prelude_env.resource_id,
                ok_method,
                nonblocking_id,
                directory_grant_id,
            )
            .map_err(NativeProgramBuildError::Driver)?,
        );
        normalized_bodies.insert(symbol.clone(), normalized_body.clone());
        let normalized_declaration = Decl::Transparent {
            id,
            level_params,
            ty,
            body: normalized_body,
        };
        let Decl::Transparent { ty, body, .. } = &normalized_declaration else {
            unreachable!("normalized executable declaration remains transparent")
        };
        write_checked_transparent_declaration(
            &mut normalized.artifact.semantic,
            symbol,
            &normalized_declaration,
            body,
            ty,
            &checked,
            symbol_table,
            &mut plan_omega_memo,
            |_| CompilerDriverError::MissingStableSymbol { id },
        )
        .map_err(NativeProgramBuildError::Driver)?;
    }
    // Every body and its plan stand now, so it is known which fields no run reads.
    work.enter_parameters(None);
    let plans = &mut normalized.artifact.semantic.omega_erasure_plans;
    let bodies: BTreeMap<_, _> = symbols
        .iter()
        .filter_map(|(id, symbol)| {
            Some((*id, (normalized_bodies.get(symbol)?, plans.get(symbol)?)))
        })
        .collect();
    let without = crate::omega_erasure::without_unread_fields(&checked, &work, root.id, &bodies);
    let leaves_out = !without.plans.is_empty();
    // What is left out is not lowered, so a bracket in it has no region.
    bracket_regions.retain(|region| {
        let mut of_owner = without
            .plans
            .iter()
            .filter(|(id, _)| symbols[id] == region.owner);
        !of_owner.any(|(_, left_out)| left_out.holds(region.acquire_constructor_node_id))
    });
    plans.extend(
        without
            .plans
            .into_iter()
            .map(|(id, left_out)| (symbols[&id].clone(), left_out.plan)),
    );
    let asked: BTreeSet<_> = without
        .asked
        .iter()
        .filter_map(|id| symbols.get(id))
        .collect();
    let normalized_host_package =
        emit_checked_core_package(normalized.header.clone(), normalized.artifact.clone())
            .map_err(CompilerDriverError::from)
            .map_err(NativeProgramBuildError::Driver)?;
    // One closure owns everything below: templates, bracket regions and
    // lowering. It must be the closure of the normalized bodies, or a body
    // that is never lowered leaves its templates and regions unbound.
    let called = called_after_normalization(
        &normalized_host_package,
        &body_view_selection_for_closure(&normalized_host_package, &closure),
        &root.symbol,
    )
    .map_err(NativeProgramBuildError::Driver)?;
    if let Some(symbol) = called
        .iter()
        .find(|symbol| leaves_out && !asked.contains(symbol))
    {
        return Err(NativeProgramBuildError::Driver(
            CompilerDriverError::Elaboration(ElabError::Internal(format!(
                "{symbol} is compiled, but was not asked which fields it reads"
            ))),
        ));
    }
    normalized_bodies.retain(|symbol, _| called.contains(symbol));
    bracket_regions.retain(|region| called.contains(&region.owner));
    closure.report.reachable_declarations = called.clone();
    closure.reachable_declarations = called;
    let recursive_invocation_templates = checked_recursive_invocation_templates(
        &normalization_env,
        &checked,
        symbols,
        symbol_table,
        &normalized_host_package.artifact.semantic.recursion_metadata,
        &normalized_bodies,
    )
    .map_err(NativeProgramBuildError::Driver)?;
    let normalized_body_view_selection =
        body_view_selection_for_closure(&normalized_host_package, &closure);
    let (computational_ih_slot_templates, computational_ih_call_templates) =
        checked_computational_ih_templates(
            &normalization_env,
            symbols,
            symbol_table,
            &normalized_host_package,
            &normalized_body_view_selection,
            &normalized_bodies,
        )
        .map_err(NativeProgramBuildError::Driver)?;
    Ok(NormalizedNativeClosure {
        package: normalized_host_package,
        closure,
        selected,
        bracket_regions,
        recursive_invocation_templates,
        computational_ih_slot_templates,
        computational_ih_call_templates,
        #[cfg(test)]
        body_views: normalized_body_view_selection,
    })
}

/// The immutable result of [`prepare_native_program_sources`].
///
/// Fields are private with read-only accessors: nothing here can be constructed,
/// mutated, or partially supplied by a caller. Cross-crate integration needs the
/// type to be public; it does not need it to be a builder, and it is not one.
///
/// The large members are boxed so the preparation stays pointer-sized while it
/// crosses the extracted seam. The producer is always inlined because the
/// pre-object transaction already approaches the debug-build stack limit; a
/// second live call frame over that transaction overflows a native-executor
/// control. Production borrows the boxed members in place and moves them into
/// the final output only after emission succeeds.
#[derive(Clone, Debug)]
pub struct NativeProgramPreparationV1 {
    #[cfg(test)]
    normalized_host_view: (Box<CheckedCorePackage>, CheckedCoreBodyViewSelection),
    #[cfg(test)]
    fold_slot_seeds: Vec<crate::erasure::CheckedComputationalIHSlotSeed>,
    package: Box<CheckedCorePackage>,
    plan: Box<NativeEntrypointPlanV1>,
    plan_bytes: Vec<u8>,
    plan_transport_hash: u64,
    host_spine: Box<crate::erasure::CheckedHostSpineV1>,
    closure: Box<TargetClosure>,
    executable_closure: BTreeSet<StableSymbol>,
    executable_entrypoint: Box<ExecutableEntrypointPackage>,
    runtime_program: Box<ken_runtime::RuntimeProgram>,
    selected: Vec<SelectedTargetReport>,
    open_obligation_reports: Vec<String>,
    bracket_regions: Vec<NormalizedBracketRegion>,
    resolution_report: Option<String>,
    libraries: std::sync::Arc<ImportedLibraries>,
}

impl NativeProgramPreparationV1 {
    /// The route-local checked-identity observation, when requested at entry.
    pub fn resolution_report(&self) -> Option<&str> {
        self.resolution_report.as_deref()
    }

    /// Checked normalized-term regions retained for the next compiler phase.
    /// No host operation or Runtime expression participates in their selection.
    pub fn bracket_regions(&self) -> &[NormalizedBracketRegion] {
        &self.bracket_regions
    }

    #[cfg(test)]
    pub(crate) fn bracket_host_spine_for_test(&self) -> &crate::erasure::CheckedHostSpineV1 {
        &self.host_spine
    }

    #[cfg(test)]
    pub(crate) fn checked_package_for_test(&self) -> &CheckedCorePackage {
        &self.package
    }

    #[cfg(test)]
    pub(crate) fn normalized_host_body_view_input_for_test(
        &self,
    ) -> (&CheckedCorePackage, &CheckedCoreBodyViewSelection) {
        (&self.normalized_host_view.0, &self.normalized_host_view.1)
    }

    #[cfg(test)]
    pub(crate) fn fold_slot_seeds_for_test(
        &self,
    ) -> &[crate::erasure::CheckedComputationalIHSlotSeed] {
        &self.fold_slot_seeds
    }

    #[cfg(test)]
    pub(crate) fn selected_targets_for_test(&self) -> &[SelectedTargetReport] {
        &self.selected
    }

    /// The planned Runtime program exactly as production carries it into object
    /// emission.
    pub fn runtime_program(&self) -> &ken_runtime::RuntimeProgram {
        &self.runtime_program
    }

    /// The checked host-spine `Vis` identity the backend receives as
    /// `process_symbols.itree_vis`.
    pub fn host_spine_vis(&self) -> String {
        self.host_spine.vis.to_string()
    }

    /// The canonical entrypoint plan bytes embedded by this transaction.
    pub fn plan_bytes(&self) -> &[u8] {
        &self.plan_bytes
    }

    pub fn plan_transport_hash(&self) -> u64 {
        self.plan_transport_hash
    }

    pub fn plan(&self) -> &NativeEntrypointPlanV1 {
        &self.plan
    }

    /// The declarations this transaction owns, which are exactly the ones erased
    /// into the runtime program.
    pub fn executable_closure(&self) -> &BTreeSet<StableSymbol> {
        &self.executable_closure
    }

    /// Human-readable open obligations observed during source elaboration.
    pub fn open_obligation_reports(&self) -> &[String] {
        &self.open_obligation_reports
    }
}

/// Elaborate, plan, and lower one Ken program to a linked native artifact.
///
/// Gate 4a: this now **consumes** [`prepare_native_program_sources`] rather than
/// re-deriving its prefix, so the preparation a control observes and the
/// preparation production emits from are the same object.
pub fn compile_native_program_sources(
    package_name: &str,
    sources: Vec<CompilerSource>,
    output_dir: impl AsRef<Path>,
    profile: impl Into<ken_runtime::ProgramResourcesV1>,
) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
    require_native_package_name(package_name)?;
    let elaborated = elaborate_native_program_sources(sources)?;
    build_native_program(package_name, elaborated, false)?.complete(output_dir, profile)
}

/// A program whose native build asks the environment nothing more.
#[derive(Debug)]
pub struct BuiltNativeProgramV1 {
    resolution_report: Option<String>,
    outcome: BuildOutcome,
}

#[derive(Debug)]
enum BuildOutcome {
    /// No definition had a choice, so the object can be made when the environment is gone.
    Prepared(NativeProgramPreparationV1),
    Object(NativeProgramPreparationV1, Box<ken_runtime::BoundProcessObject>),
    /// Lowering has no code for it in any form, or failed.
    Refused(ken_runtime::ObjectLinkerPackagingError),
}

impl BuiltNativeProgramV1 {
    /// The route-local checked-identity observation, when requested at entry.
    pub fn resolution_report(&self) -> Option<&str> {
        self.resolution_report.as_deref()
    }

    /// Write the program to the folder `output_dir`. Nothing is written for one that is
    /// refused.
    pub fn complete(
        self,
        output_dir: impl AsRef<Path>,
        profile: impl Into<ken_runtime::ProgramResourcesV1>,
    ) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
        match self.outcome {
            BuildOutcome::Prepared(preparation) => {
                emit_native_program_preparation(preparation, output_dir, profile)
            }
            BuildOutcome::Object(preparation, object) => {
                link_native_program(preparation, *object, output_dir, profile)
            }
            BuildOutcome::Refused(error) => Err(NativeProgramBuildError::Packaging(error)),
        }
    }
}

/// Prepare the native build of `elaborated`, with the best forms of its definitions that
/// native code has code for ([`way_back`]). Where there is a choice, only the object shows
/// that, so it is made here.
///
/// What lowering says is part of the answer and no error: an error makes
/// [`check_with_saved_modules`](crate::modules::check_with_saved_modules) elaborate again.
fn build_native_program<E: std::borrow::Borrow<ElabEnv>>(
    package_name: &str,
    elaborated: ElaboratedNativeProgramV1<E>,
    report: bool,
) -> Result<BuiltNativeProgramV1, NativeProgramBuildError> {
    let storing = StoringProgram::of(&elaborated);
    let mut admitted = admit_native_program(package_name, elaborated, report, None)?;
    let resolution_report = admitted.resolution_report.take();
    let env: &ElabEnv = admitted.env.borrow();
    let outcome = with_way_back(|one| {
        let preparation = prepare_admitted_program(&admitted, one)?;
        // A run that asked for what was left out is repeated whatever it answers.
        let is_the_only_one = one.is_the_only_one() && storing.is_none();
        if is_the_only_one || env.env.asked_for_left_out() {
            return Ok(BuildOutcome::Prepared(preparation));
        }
        let object = emit_native_program_object(&preparation)?;
        Ok(BuildOutcome::Object(preparation, Box::new(object)))
    });
    let outcome = match (outcome, storing) {
        (Err(error), Some(storing))
            if way_back::refuses_the_program(&error) && !env.env.asked_for_left_out() =>
        {
            storing.build(&admitted).ok_or(error)
        }
        (outcome, _) => outcome,
    };
    let outcome = match outcome {
        Err(NativeProgramBuildError::Packaging(error)) => BuildOutcome::Refused(error),
        outcome => outcome?,
    };
    Ok(BuiltNativeProgramV1 {
        resolution_report,
        outcome,
    })
}

/// Consume the compiler-owned preparation by value and finish object emission.
/// Keeping this operation private prevents callers from supplying a plan while
/// preserving object identity for the closure-bearing Runtime program.
#[inline(always)]
pub fn complete_native_program_preparation(
    preparation: NativeProgramPreparationV1,
    output_dir: impl AsRef<Path>,
    profile: impl Into<ken_runtime::ProgramResourcesV1>,
) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
    emit_native_program_preparation(preparation, output_dir, profile)
}

/// Object emission for a checked native preparation. Separate from public
/// completion so the PX10 plan census can inspect planner invariants while
/// production uses the same admitted object-emission route.
#[inline(always)]
fn emit_native_program_preparation(
    preparation: NativeProgramPreparationV1,
    output_dir: impl AsRef<Path>,
    profile: impl Into<ken_runtime::ProgramResourcesV1>,
) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
    let object = emit_native_program_object(&preparation)?;
    link_native_program(preparation, object, output_dir, profile)
}

/// The object of a prepared program, in memory.
fn emit_native_program_object(
    preparation: &NativeProgramPreparationV1,
) -> Result<ken_runtime::BoundProcessObject, NativeProgramBuildError> {
    let entrypoint = bound_process_entrypoint(preparation);
    ken_runtime::emit_bound_process_object(&preparation.runtime_program, &entrypoint)
        .map_err(NativeProgramBuildError::Packaging)
}

fn bound_process_entrypoint(
    preparation: &NativeProgramPreparationV1,
) -> Box<ken_runtime::BoundProcessEntrypoint> {
    let plan = preparation.plan.as_ref();
    let host_spine = preparation.host_spine.as_ref();
    let plan_transport_hash = &preparation.plan_transport_hash;
    Box::new(
        ken_runtime::BoundProcessEntrypoint {
            target_symbol: plan.main.to_string(),
            program_caps_constructor: plan.program_caps_constructor.to_string(),
            authority: match plan.authority_name.as_str() {
                "NoAccess" => 0,
                "ReadOnly" => 1,
                "FullAccess" => 2,
                _ => unreachable!("checked main authority is a known Auth constructor"),
            },
            fs_root_spec: plan.fs_root_spec.clone(),
            symlink: plan.symlink,
            resolve_table: plan.resolve_table.clone(),
            resolve_table_binding: ken_runtime::resolve_table_plan_binding_v1(
                *plan_transport_hash,
                plan.resolve_table.as_ref(),
            ),
            process_declared: plan.process_declared,
            net_scope: plan.net_scope,
            fs_root_binding: ken_runtime::fs_root_plan_binding_v1(
                *plan_transport_hash,
                &plan.fs_root_spec,
                plan.symlink,
            ),
            plan_hash: *plan_transport_hash,
            allow_root_execution: plan.allow_root_execution,
            root_execution_binding: ken_runtime::root_execution_plan_binding_v1(
                *plan_transport_hash,
                plan.allow_root_execution,
            ),
            ret_constructor: plan.ret_constructor.to_string(),
            process_symbols: ken_runtime::NativeProcessSymbols {
                constructor_digests: preparation
                    .runtime_program
                    .erased_core
                    .metadata
                    .constructor_digests
                    .clone(),
                process_input: plan.process_input_constructor.to_string(),
                list_nil: plan.list_nil_constructor.to_string(),
                list_cons: plan.list_cons_constructor.to_string(),
                prod: plan.prod_constructor.to_string(),
                exit_success: plan.success_constructor.to_string(),
                exit_failure: plan.failure_constructor.to_string(),
                result_err: host_spine.result_err.to_string(),
                result_ok: host_spine.result_ok.to_string(),
                itree_ret: host_spine.ret.to_string(),
                itree_vis: host_spine.vis.to_string(),
                coproduct_in_l: host_spine.in_l.to_string(),
                option_some: host_spine.option_some.to_string(),
                option_none: host_spine.option_none.to_string(),
                file_error: host_spine.file_error.to_string(),
                file_operation_read: host_spine.file_operation_read.to_string(),
                file_operation_write: host_spine.file_operation_write.to_string(),
                file_operation_change_mode: host_spine.file_operation_change_mode.to_string(),
                file_operation_append: host_spine.file_operation_append.to_string(),
                file_operation_metadata: host_spine.file_operation_metadata.to_string(),
                file_metadata: host_spine.file_metadata.to_string(),
                file_kind_file: host_spine.file_kind_file.to_string(),
                file_kind_directory: host_spine.file_kind_directory.to_string(),
                file_kind_symlink: host_spine.file_kind_symlink.to_string(),
                file_kind_other: host_spine.file_kind_other.to_string(),
                file_kind_fifo: host_spine.file_kind_fifo.to_string(),
                file_kind_socket: host_spine.file_kind_socket.to_string(),
                file_kind_block_device: host_spine.file_kind_block_device.to_string(),
                file_kind_char_device: host_spine.file_kind_char_device.to_string(),
                file_operation_rename: host_spine.file_operation_rename.to_string(),
                file_operation_read_directory: host_spine.file_operation_read_directory.to_string(),
                file_operation_create_directory: host_spine
                    .file_operation_create_directory
                    .to_string(),
                file_operation_remove_file: host_spine.file_operation_remove_file.to_string(),
                file_operation_remove_directory: host_spine
                    .file_operation_remove_directory
                    .to_string(),
                dir_entry: host_spine.dir_entry.to_string(),
                directory_entries: host_spine.directory_entries.to_string(),
                directory_end: host_spine.directory_end.to_string(),
                resource_mapping_limit: host_spine.resource_mapping_limit.to_string(),
                px10_exit_symbols: host_spine.px10_exit_symbols.clone().map(|symbol| symbol.to_string()),
                px11_address_symbols: host_spine.px11_address_symbols.clone().map(|symbol| symbol.to_string()),
                px11_datagram_symbols: host_spine.px11_datagram_symbols.clone().map(|symbol| symbol.to_string()),
                px12_readiness_symbols: host_spine.px12_readiness_symbols.clone().map(|symbol| symbol.to_string()),
                px12_nonblocking_symbols: host_spine.px12_nonblocking_symbols.clone().map(|symbol| symbol.to_string()),
                px12_signal_symbols: host_spine.px12_signal_symbols.clone().map(|symbol| symbol.to_string()),
                utf8_invalid: host_spine.utf8_invalid.to_string(),
                file_operation_read_link: host_spine.file_operation_read_link.to_string(),
                system_names: host_spine.system_names.to_string(),
                system_processors: host_spine.system_processors.to_string(),
                process_identity: host_spine.process_identity.to_string(),
                file_operation_create_symbolic_link: host_spine
                    .file_operation_create_symbolic_link
                    .to_string(),
                file_operation_create_hard_link: host_spine
                    .file_operation_create_hard_link
                    .to_string(),
                file_operation_set_times: host_spine.file_operation_set_times.to_string(),
                file_operation_change_owner: host_spine.file_operation_change_owner.to_string(),
                user_account: host_spine.user_account.to_string(),
                group_account: host_spine.group_account.to_string(),
                private_directory_grant: host_spine.private_directory_grant.to_string(),
                resource_kind_symbols: host_spine.resource_kind_symbols.clone().map(|symbol| symbol.to_string()),
                io_errors: host_spine
                    .io_errors
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
                resource_host_io: host_spine.resource_host_io.to_string(),
                resource_closed: host_spine.resource_closed.to_string(),
                resource_malformed: host_spine.resource_malformed.to_string(),
                resource_right_not_held: host_spine.resource_right_not_held.to_string(),
                resource_release_failed: host_spine.resource_release_failed.to_string(),
                resource_kind_mismatch: host_spine.resource_kind_mismatch.to_string(),
                resource_buffer_limit: host_spine.resource_buffer_limit.to_string(),
                resource_allocation_failed: host_spine.resource_allocation_failed.to_string(),
                resource_invalid_offset: host_spine.resource_invalid_offset.to_string(),
                resource_invalid_bounds: host_spine.resource_invalid_bounds.to_string(),
                resource_no_progress: host_spine.resource_no_progress.to_string(),
                resource_trace_identity: host_spine.resource_trace_identity.to_string(),
                nat_zero: host_spine.nat_zero.to_string(),
                nat_suc: host_spine.nat_suc.to_string(),
                private_buffer_span: host_spine.private_buffer_span.to_string(),
                private_transfer_count: host_spine.private_transfer_count.to_string(),
                read_some: host_spine.read_some.to_string(),
                read_eof: host_spine.read_eof.to_string(),
                wrote: host_spine.wrote.to_string(),
                mk_instant: host_spine.mk_instant.to_string(),
                mk_monotonic_instant: host_spine.mk_monotonic_instant.to_string(),
                mk_deadline: host_spine.mk_deadline.to_string(),
                read_chunk: host_spine.read_chunk.to_string(),
                read_result_eof: host_spine.read_result_eof.to_string(),
                unit: host_spine.unit.to_string(),
                bool_false: host_spine.bool_false.to_string(),
                bool_true: host_spine.bool_true.to_string(),
            },
        },
    )
}

/// Write the object of `preparation`, and link the program that it is.
fn link_native_program(
    preparation: NativeProgramPreparationV1,
    object: ken_runtime::BoundProcessObject,
    output_dir: impl AsRef<Path>,
    profile: impl Into<ken_runtime::ProgramResourcesV1>,
) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
    let output_dir = output_dir.as_ref();
    let artifact = ken_runtime::link_bound_process_starter_executable_artifact(
        object,
        &bound_process_entrypoint(&preparation),
        preparation.libraries.archives(),
        output_dir,
        // Deployment policy enters as a required argument above; this emitter
        // carries the exact profile and never invents a smoke fallback.
        profile,
    )
    .map_err(NativeProgramBuildError::Packaging)?;
    let NativeProgramPreparationV1 {
        package,
        plan,
        plan_bytes: _,
        plan_transport_hash,
        host_spine: _,
        closure,
        executable_closure,
        executable_entrypoint,
        runtime_program,
        selected,
        open_obligation_reports,
        bracket_regions: _,
        resolution_report: _,
        libraries,
        #[cfg(test)]
        normalized_host_view: _,
        #[cfg(test)]
        fold_slot_seeds: _,
    } = preparation;
    if !libraries.is_empty() {
        let path = output_dir.join("library-trust.txt");
        std::fs::write(&path, libraries.trust_report()).map_err(|error| {
            NativeProgramBuildError::Driver(CompilerDriverError::Io(format!(
                "cannot write {}: {error}",
                path.display()
            )))
        })?;
    }
    let package = *package;
    let plan = *plan;
    let closure = *closure;
    let executable_entrypoint = *executable_entrypoint;
    let mut report = build_target_selection_report(&package, selected);
    report.runtime_lowering = ReportFact::Emitted;
    report.native_artifact = ReportFact::Emitted;
    report.report_identity = target_report_fingerprint(&report);
    Ok(NativeProgramBuildOutput {
        package,
        open_obligation_reports,
        plan,
        plan_transport_hash,
        closure,
        executable_closure,
        runtime_program,
        executable_entrypoint,
        artifact,
        report,
    })
}

pub fn compute_target_closures(
    manifest: &CompilerManifest,
    package: &CheckedCorePackage,
    selector: TargetSelector,
) -> Result<Vec<TargetClosure>, CompilerDriverError> {
    let selected = select_targets(manifest, package, selector)?;
    build_target_closures(package, &selected)
}

pub fn package_executable_entrypoints(
    package: &CheckedCorePackage,
    closures: &[TargetClosure],
) -> Result<Vec<ExecutableEntrypointPackage>, CompilerDriverError> {
    closures
        .iter()
        .map(|closure| package_executable_entrypoint(package, closure))
        .collect()
}

pub fn package_executable_entrypoint(
    package: &CheckedCorePackage,
    closure: &TargetClosure,
) -> Result<ExecutableEntrypointPackage, CompilerDriverError> {
    package_executable_entrypoint_mode(package, closure, false)
}

fn package_executable_entrypoint_mode(
    package: &CheckedCorePackage,
    closure: &TargetClosure,
    checked_program_abi: bool,
) -> Result<ExecutableEntrypointPackage, CompilerDriverError> {
    validate_entrypoint_closure_identity(package, closure)?;

    let mut unsupported_lanes = closure.report.unsupported_lanes.clone();
    let mut body_view_error = None;
    let selection = body_view_selection_for_closure(package, closure);
    let body_view =
        match checked_core_declaration_body_view(package, &selection, &closure.target.symbol) {
            Ok(view) => Some(view),
            Err(err) => {
                let lane = lane_from_body_view_error(&err);
                unsupported_lanes
                    .entry(closure.target.symbol.clone())
                    .or_insert_with(Vec::new)
                    .push(lane.clone());
                body_view_error = Some(lane);
                None
            }
        };

    if closure.target.kind != CompilerTargetKind::Executable {
        unsupported_lanes
            .entry(closure.target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "non_executable_entrypoint",
                "selected target is not declared as an executable target",
            ));
    }

    if let Some(status) = &closure.target.lowerability {
        if status.blocks_lowering() {
            unsupported_lanes
                .entry(closure.target.symbol.clone())
                .or_insert_with(Vec::new)
                .push(UnavailableLane::new(
                    "unsupported_target_lowerability",
                    format!("entrypoint target lowerability blocks execution: {status:?}"),
                ));
        }
    }

    if !closure.external_symbols.is_empty() {
        unsupported_lanes
            .entry(closure.target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "non_closed_entrypoint",
                "entrypoint closure contains external checked-core symbols",
            ));
    }

    if !closure.report.imported_declaration_refs.is_empty() {
        unsupported_lanes
            .entry(closure.target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "imported_dependency_entrypoint",
                "NC20 executable entrypoints must be Ken-only and cannot depend on imported declarations",
            ));
    }

    let has_foreign = closure
        .semantic
        .effects_foreign_metadata
        .values()
        .any(|metadata| metadata.boundary == crate::checked_core::EffectBoundary::Foreign);
    let has_effect = closure
        .semantic
        .effects_foreign_metadata
        .values()
        .any(|metadata| metadata.boundary == crate::checked_core::EffectBoundary::Effectful);
    if has_foreign {
        unsupported_lanes
            .entry(closure.target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "foreign_entrypoint_unavailable",
                "foreign calls are outside the native executable entrypoint boundary",
            ));
    }
    if has_effect {
        unsupported_lanes
            .entry(closure.target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "host_effect_lowering_unavailable",
                "host-effect lowering is supplied by PX5, not the base producer",
            ));
    }

    let argument_count = body_view
        .as_ref()
        .map(|view| top_level_lambda_count(&view.body))
        .unwrap_or(0);
    if argument_count > 0 && !(checked_program_abi && argument_count == 2) {
        unsupported_lanes
            .entry(closure.target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "entrypoint_runtime_arguments_unavailable",
                "NC20 v0 packages argument metadata but does not claim runtime CLI argument support",
            ));
    }

    let dependency_closure = if closure.external_symbols.is_empty()
        && closure.report.imported_declaration_refs.is_empty()
    {
        ExecutableDependencyClosure::ClosedKenOnly
    } else {
        ExecutableDependencyClosure::ImportsUnavailable {
            external_symbols: closure.external_symbols.clone(),
            imported_declaration_refs: closure.report.imported_declaration_refs.clone(),
        }
    };

    let mut required_runtime_support = BTreeSet::from([
        ExecutableRuntimeSupport::RuntimeValues,
        ExecutableRuntimeSupport::TrapReporting,
    ]);
    collect_runtime_support_from_semantic(&closure.semantic, &mut required_runtime_support);
    if let Some(view) = &body_view {
        collect_runtime_support_from_term(&view.body, &mut required_runtime_support);
    }

    let argument_packaging = ExecutableArgumentPackaging {
        shape: if let Some(lane) = body_view_error.clone() {
            ExecutableArgumentShape::Unavailable { lane }
        } else if argument_count == 0 {
            ExecutableArgumentShape::ClosedNullary
        } else if checked_program_abi && argument_count == 2 {
            ExecutableArgumentShape::CheckedProgramAbi
        } else {
            ExecutableArgumentShape::UnsupportedRuntimeArguments {
                parameter_count: argument_count,
            }
        },
        evidence_source: "CheckedCoreDeclarationBodyView target body".to_string(),
    };

    let result_observation = ExecutableResultObservation {
        shape: if let Some(lane) = body_view_error.clone() {
            ExecutableResultShape::Unavailable { lane }
        } else {
            ExecutableResultShape::RuntimeValue
        },
        evidence_source: "checked-core target body result observed as a RuntimeValue".to_string(),
    };

    let trap_contract = ExecutableTrapContract {
        shape: if let Some(lane) = body_view_error {
            ExecutableTrapShape::Unavailable { lane }
        } else {
            ExecutableTrapShape::RuntimeTrapReport
        },
        blocking_lanes: unsupported_lanes.clone(),
    };

    let closed_entry = if unsupported_lanes.is_empty() {
        ExecutableEntrypointVerdict::ClosedKenOnly
    } else {
        ExecutableEntrypointVerdict::Unavailable {
            lanes: flatten_lanes(&unsupported_lanes),
        }
    };

    let report_contract = ExecutableReportContract {
        target_closure_identity: closure.closure_identity,
        target_closure_report_hash: target_closure_report_fingerprint(&closure.report),
        evidence_source: "TargetClosureReport from exact checked-core package".to_string(),
    };

    let mut entrypoint = ExecutableEntrypointPackage {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: closure.target.symbol.clone(),
        target_kind: closure.target.kind.clone(),
        closure_identity: closure.closure_identity,
        closure_semantic_hash: closure.report.closure_semantic_hash,
        metadata_identity: 0,
        closed_entry,
        dependency_closure,
        required_runtime_support,
        argument_packaging,
        result_observation,
        trap_contract,
        report_contract,
        unsupported_lanes,
    };
    entrypoint.metadata_identity = executable_entrypoint_fingerprint(&entrypoint);
    Ok(entrypoint)
}

fn validate_entrypoint_closure_identity(
    package: &CheckedCorePackage,
    closure: &TargetClosure,
) -> Result<(), CompilerDriverError> {
    require_entrypoint_symbol_match(
        "package_identity",
        &package.header.package_identity,
        &closure.package_identity,
    )?;
    require_entrypoint_symbol_match(
        "target.package_identity",
        &package.header.package_identity,
        &closure.target.package_identity,
    )?;
    require_entrypoint_symbol_match(
        "report.package_identity",
        &package.header.package_identity,
        &closure.report.package_identity,
    )?;
    require_entrypoint_u64_match(
        "package_core_semantic_hash",
        package.core_semantic_hash,
        closure.report.package_core_semantic_hash,
    )?;
    require_entrypoint_u64_match(
        "package_artifact_hash",
        package.artifact_hash,
        closure.report.package_artifact_hash,
    )?;
    require_entrypoint_symbol_match(
        "target_symbol",
        &closure.target.symbol,
        &closure.report.target_symbol,
    )?;
    require_entrypoint_u64_match(
        "closure_identity",
        closure.closure_identity,
        closure.report.closure_identity,
    )?;
    Ok(())
}

fn require_entrypoint_symbol_match(
    field: &'static str,
    expected: &StableSymbol,
    found: &StableSymbol,
) -> Result<(), CompilerDriverError> {
    if expected == found {
        Ok(())
    } else {
        Err(CompilerDriverError::EntrypointClosurePackageMismatch {
            field,
            expected: expected.to_string(),
            found: found.to_string(),
        })
    }
}

fn require_entrypoint_u64_match(
    field: &'static str,
    expected: u64,
    found: u64,
) -> Result<(), CompilerDriverError> {
    if expected == found {
        Ok(())
    } else {
        Err(CompilerDriverError::EntrypointClosurePackageMismatch {
            field,
            expected: format!("{expected:016x}"),
            found: format!("{found:016x}"),
        })
    }
}

/// The declarations that `root` still calls once every selected body is
/// normalized, itself included. Normalization settles a match on a known
/// value, so a call that stood only in a dropped arm is gone here although the
/// source closure still has it.
fn called_after_normalization(
    package: &CheckedCorePackage,
    selection: &CheckedCoreBodyViewSelection,
    root: &StableSymbol,
) -> Result<BTreeSet<StableSymbol>, CompilerDriverError> {
    let package = validated_checked_core_package(package)?;
    let mut called = BTreeSet::new();
    let mut queue = vec![root.clone()];
    while let Some(symbol) = queue.pop() {
        if !called.insert(symbol.clone()) {
            continue;
        }
        let declaration =
            validated_declaration_body_view(package, selection, &symbol).map_err(|error| {
                CompilerDriverError::CheckedCoreBodyView {
                    section: "normalized native closure",
                    symbol: symbol.clone(),
                    error,
                }
            })?;
        let mut references = BTreeSet::new();
        crate::erasure::collect_checked_body_declaration_refs(&declaration.body, &mut references);
        queue.extend(
            references
                .into_iter()
                .filter(|reference| selection.reachable_declarations.contains(reference)),
        );
    }
    Ok(called)
}

fn body_view_selection_for_closure(
    package: &CheckedCorePackage,
    closure: &TargetClosure,
) -> CheckedCoreBodyViewSelection {
    CheckedCoreBodyViewSelection {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: closure.target.symbol.clone(),
        reachable_declarations: closure.reachable_declarations.clone(),
        external_symbols: closure.external_symbols.clone(),
        dependency_semantic_hashes: closure.report.dependency_semantic_hashes.clone(),
    }
}

fn lane_from_body_view_error(err: &CheckedCoreBodyViewError) -> UnavailableLane {
    UnavailableLane::new(
        err.lane(),
        format!("checked-core body view is unavailable for entrypoint packaging: {err}"),
    )
}

fn top_level_lambda_count(term: &CheckedCoreBodyTerm) -> usize {
    match term {
        CheckedCoreBodyTerm::Lambda { body, .. } => 1 + top_level_lambda_count(body),
        _ => 0,
    }
}

fn collect_runtime_support_from_semantic(
    semantic: &CheckedCoreSemanticInputs,
    support: &mut BTreeSet<ExecutableRuntimeSupport>,
) {
    if !semantic.primitive_metadata.is_empty() || !semantic.primitive_refs.is_empty() {
        support.insert(ExecutableRuntimeSupport::PrimitiveValues);
    }
    if !semantic.data_metadata.is_empty() {
        support.insert(ExecutableRuntimeSupport::AlgebraicData);
    }
    if !semantic.record_sigma_metadata.is_empty() {
        support.insert(ExecutableRuntimeSupport::RecordsSigma);
    }
    if !semantic.class_instance_metadata.is_empty() {
        support.insert(ExecutableRuntimeSupport::Dictionaries);
    }
    if !semantic.recursion_metadata.is_empty() {
        support.insert(ExecutableRuntimeSupport::Recursion);
    }
}

fn collect_runtime_support_from_term(
    term: &CheckedCoreBodyTerm,
    support: &mut BTreeSet<ExecutableRuntimeSupport>,
) {
    match term {
        CheckedCoreBodyTerm::Variable { .. }
        | CheckedCoreBodyTerm::ChildResult { .. }
        | CheckedCoreBodyTerm::IntegerLiteral { .. }
        | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
        | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
        | CheckedCoreBodyTerm::PrimitiveLiteral(_)
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm
        | CheckedCoreBodyTerm::Unreachable => {}
        CheckedCoreBodyTerm::RecursiveDeclarationCall(_) => {
            support.insert(ExecutableRuntimeSupport::Recursion);
        }
        CheckedCoreBodyTerm::PrimitiveApplication(view) => {
            support.insert(ExecutableRuntimeSupport::PrimitiveOperations);
            for argument in &view.arguments {
                collect_runtime_support_from_term(argument, support);
            }
        }
        CheckedCoreBodyTerm::Lambda { body, .. } => {
            support.insert(ExecutableRuntimeSupport::FunctionCalls);
            collect_runtime_support_from_term(body, support);
        }
        CheckedCoreBodyTerm::Application { function, argument } => {
            support.insert(ExecutableRuntimeSupport::FunctionCalls);
            collect_runtime_support_from_term(function, support);
            collect_runtime_support_from_term(argument, support);
        }
        CheckedCoreBodyTerm::Let { value, body, .. } => {
            collect_runtime_support_from_term(value, support);
            collect_runtime_support_from_term(body, support);
        }
        CheckedCoreBodyTerm::Match(view) => {
            support.insert(ExecutableRuntimeSupport::PatternMatching);
            collect_runtime_support_from_term(&view.scrutinee, support);
            for branch in &view.branches {
                collect_runtime_support_from_term(&branch.method, support);
            }
        }
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            support.insert(ExecutableRuntimeSupport::RecordsSigma);
            collect_runtime_support_from_term(first, support);
            collect_runtime_support_from_term(second, support);
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair)
        | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
            support.insert(ExecutableRuntimeSupport::RecordsSigma);
            collect_runtime_support_from_term(pair, support);
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
            support.insert(ExecutableRuntimeSupport::RecordsSigma);
            for field in &view.fields {
                if let crate::checked_core::CheckedCoreRecordSigmaFieldValue::Runtime {
                    value,
                    ..
                } = field
                {
                    collect_runtime_support_from_term(value, support);
                }
            }
        }
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
            support.insert(ExecutableRuntimeSupport::RecordsSigma);
            collect_runtime_support_from_term(&view.base, support);
        }
        CheckedCoreBodyTerm::DictionaryConstruction(view) => {
            support.insert(ExecutableRuntimeSupport::Dictionaries);
            for field in &view.fields {
                if let crate::checked_core::CheckedCoreDictionaryFieldValue::Runtime {
                    value, ..
                } = field
                {
                    collect_runtime_support_from_term(value, support);
                }
            }
        }
    }
}

fn flatten_lanes(lanes: &BTreeMap<StableSymbol, Vec<UnavailableLane>>) -> Vec<UnavailableLane> {
    lanes
        .values()
        .flat_map(|symbol_lanes| symbol_lanes.iter().cloned())
        .collect()
}

/// What the declarations of a package leave to be shown.
#[derive(Default)]
struct PackageObligations {
    /// Each recorded obligation, open or proved, with its owner.
    checked: Vec<(GlobalId, String, ObligationTriple)>,
    /// Each obligation that a `temporal` declaration delegates.
    delegated: Vec<DelegatedObligation>,
}

struct DelegatedObligation {
    /// The name of the declaration.
    owner: String,
    /// As the export of `71` names it, such as `f.temporal.0`.
    id: String,
    goal: Vec<u8>,
}

impl PackageObligations {
    fn of(declarations: &[ElabResult], examples: &[ElabResult]) -> Self {
        let mut obligations = Self::default();
        obligations.add(declarations, examples);
        obligations
    }

    /// An example is not shipped. What it leaves open is reported, but a
    /// property that it states is no claim of the package.
    fn add(&mut self, declarations: &[ElabResult], examples: &[ElabResult]) {
        self.checked.extend(owned_v2_obligations(declarations));
        self.checked.extend(owned_v2_obligations(examples));
        for result in declarations {
            let delegated = result.temporal_obligations.iter();
            self.delegated
                .extend(delegated.map(|obligation| DelegatedObligation {
                    owner: result.name.clone(),
                    id: obligation.id.clone(),
                    goal: canonical_temporal_bytes(&obligation.formula),
                }));
        }
    }
}

fn owned_v2_obligations(results: &[ElabResult]) -> Vec<(GlobalId, String, ObligationTriple)> {
    results
        .iter()
        .flat_map(|result| {
            let owner = result.def_id;
            v2_extract_with_suffixes(result)
                .into_iter()
                .map(move |(suffix, triple)| (owner, suffix, triple))
        })
        .collect()
}

fn add_obligation_metadata(
    obligations: &[(GlobalId, String, ObligationTriple)],
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    package_table: &StableSymbolTable,
    example_table: &StableSymbolTable,
    example_ids: &BTreeSet<GlobalId>,
    outside: &impl Fn(&StableSymbol, CanonicalEncodingError) -> CompilerDriverError,
    claim_proved: &impl Fn(GlobalId) -> bool,
    semantic: &mut CheckedCoreSemanticInputs,
) -> Result<(), CompilerDriverError> {
    for (owner, suffix, triple) in obligations {
        let origin = symbols
            .get(owner)
            .cloned()
            .ok_or(CompilerDriverError::MissingStableSymbol { id: *owner })?;
        // The owner can be shadowed in `globals`; the checked stable symbol
        // retains its distinct `#n` identity independently of that spelling.
        let obligation =
            StableSymbol::obligation(format!("{}.{}", origin.components[1..].join("."), suffix));
        if let Some(prior) = semantic.obligation_metadata.get(&obligation) {
            return Err(CompilerDriverError::DuplicateObligationId {
                obligation,
                first_owner: prior.origin.clone(),
                second_owner: origin,
            });
        }
        // An example's own obligation report is not admitted content. Its
        // checked goal may mention earlier example bindings; admitted owners
        // still close over the package's symbols.
        let goal = if example_ids.contains(owner) {
            canonical_term_bytes(&triple.goal_closed, example_table)?
        } else {
            canonical_term_bytes(&triple.goal_closed, package_table)
                .map_err(|error| outside(&origin, error))?
        };
        let status = match &triple.provenance.kind {
            ProvKind::FfiRuntimeCheck => ObligationStatus::Tested,
            ProvKind::Ensures { .. }
            | ProvKind::Prove
            | ProvKind::LawField { .. }
            | ProvKind::CallRequires
            | ProvKind::PartialPrim
            | ProvKind::RefinementIntroduction => match claim_proved(triple.hole_id) {
                true => ObligationStatus::Proved,
                false => ObligationStatus::Unknown,
            },
        };
        semantic.symbols.insert(obligation.clone());
        semantic.obligations.insert(obligation.clone(), goal);
        semantic.obligation_metadata.insert(
            obligation,
            ObligationMetadata {
                status,
                origin,
                affects_runtime_meaning: true,
            },
        );
    }
    Ok(())
}

/// Record each `temporal` declaration as a delegated obligation (`46` §6). It
/// stands beside the checked declarations: it has a name in the package, but no
/// entry among them and none in the trusted base.
fn add_delegated_metadata(
    package_name: &str,
    delegated: &[DelegatedObligation],
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    semantic: &mut CheckedCoreSemanticInputs,
) -> Result<(), CompilerDriverError> {
    for DelegatedObligation { owner, id, goal } in delegated {
        // The name may be one that a checked declaration has as well, such as
        // one of the prelude's. That declaration keeps the symbol.
        let mut origin = declaration_symbol(package_name, owner);
        if symbols.values().any(|symbol| *symbol == origin) {
            origin = declaration_symbol(package_name, &format!("{owner}#temporal"));
        }
        let obligation = StableSymbol::obligation(id.clone());
        if let Some(prior) = semantic.obligation_metadata.get(&obligation) {
            return Err(CompilerDriverError::DuplicateObligationId {
                obligation,
                first_owner: prior.origin.clone(),
                second_owner: origin,
            });
        }
        semantic.symbols.insert(origin.clone());
        semantic.symbols.insert(obligation.clone());
        semantic.obligations.insert(obligation.clone(), goal.clone());
        semantic.obligation_metadata.insert(
            obligation,
            ObligationMetadata {
                status: ObligationStatus::Delegated,
                origin,
                affects_runtime_meaning: false,
            },
        );
    }
    Ok(())
}

/// True when `ty`, after whnf-peeling its Π telescope, is a sort: the
/// declaration it types is a type former.
fn codomain_is_sort(env: &GlobalEnv, ty: &Term) -> bool {
    let mut ctx = Context::new();
    let mut t = ken_kernel::whnf(env, &ctx, ty);
    loop {
        match t {
            Term::Pi(domain, codomain) => {
                ctx.push((*domain).clone());
                t = ken_kernel::whnf(env, &ctx, &codomain);
            }
            Term::Type(_) | Term::Omega(_) => return true,
            _ => return false,
        }
    }
}

/// Store one checked transparent body and its plan as a single body-version
/// write. The plan is classified over the exact Term encoded into `bytes`;
/// the independent canonical-byte traversal must agree before either entry
/// replaces the previous version in the semantic package.
fn write_checked_transparent_declaration(
    semantic: &mut CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
    decl: &Decl,
    body: &Term,
    ty: &Term,
    env: &GlobalEnv,
    table: &StableSymbolTable,
    memo: &mut crate::omega_erasure::ClassifyMemo,
    encode_error: impl FnOnce(CanonicalEncodingError) -> CompilerDriverError,
) -> Result<(), CompilerDriverError> {
    if !matches!(decl, Decl::Transparent { body: stored_body, ty: stored_ty, .. }
        if std::ptr::eq(stored_body, body) && std::ptr::eq(stored_ty, ty))
    {
        return Err(CompilerDriverError::OmegaErasurePlan {
            symbol: symbol.clone(),
            reason: "plan source is not the declaration body and type".into(),
        });
    }
    let bytes = canonical_decl_bytes(decl, table).map_err(encode_error)?;
    let (plan, term_nodes) = crate::omega_erasure::omega_erasure_plan_with_memo(
        env, body, ty, memo,
    )
    .map_err(|error| CompilerDriverError::OmegaErasurePlan {
        symbol: symbol.clone(),
        reason: error.to_string(),
    })?;
    let encoded_nodes =
        crate::checked_core::canonical_body_node_count(&bytes).map_err(|reason| {
            CompilerDriverError::OmegaErasurePlan {
                symbol: symbol.clone(),
                reason,
            }
        })?;
    if usize::try_from(term_nodes).ok() != Some(encoded_nodes) {
        return Err(CompilerDriverError::OmegaErasurePlan {
            symbol: symbol.clone(),
            reason: format!(
                "kernel Term preorder has {term_nodes} nodes but canonical body has {encoded_nodes}"
            ),
        });
    }
    semantic.declarations.insert(symbol.clone(), bytes);
    semantic.omega_erasure_plans.insert(symbol.clone(), plan);
    Ok(())
}

fn emit_package_from_env(
    manifest: &CompilerManifest,
    sources: &[CompilerSource],
    env: &ElabEnv,
    admitted: &[GlobalId],
    obligations: &PackageObligations,
    example_ids: &BTreeSet<GlobalId>,
    native_entrypoint_plan: Option<Vec<u8>>,
) -> Result<CheckedCorePackage, CompilerDriverError> {
    emit_package_with_libraries(
        manifest,
        sources,
        env,
        admitted,
        obligations,
        example_ids,
        native_entrypoint_plan,
        &ImportedLibraries::default(),
        None,
    )
}

/// The functions of `libraries` stand in the package as operations, without their
/// checked definitions: a native package that has them has a native entrypoint plan.
/// `written` is a definition with the body that stands in the package instead of its own.
#[allow(clippy::too_many_arguments)]
fn emit_package_with_libraries(
    manifest: &CompilerManifest,
    sources: &[CompilerSource],
    env: &ElabEnv,
    admitted: &[GlobalId],
    obligations: &PackageObligations,
    example_ids: &BTreeSet<GlobalId>,
    native_entrypoint_plan: Option<Vec<u8>>,
    libraries: &ImportedLibraries,
    written: Option<(GlobalId, &Term)>,
) -> Result<CheckedCorePackage, CompilerDriverError> {
    let admitted = &admitted
        .iter()
        .copied()
        .filter(|id| !libraries.gives(*id))
        .collect::<Vec<_>>()[..];
    let package_identity = package_identity(&manifest.package_name);
    let mut semantic = CheckedCoreSemanticInputs::default();
    let native_primitives = native_entrypoint_plan.is_some();
    let (mut symbols, mut table) =
        stable_symbols_for_env(&manifest.package_name, env, native_primitives)?;
    libraries.name(&mut symbols, &mut table);

    // Encode admitted content against exactly the package's symbol set. The
    // shared elaboration environment can still resolve an earlier source's
    // example-fence binding; encoding against the full table would serialize
    // a dangling reference while validation sees only section keys.
    let package_table = table.without(example_ids);
    for (id, symbol) in &symbols {
        if !example_ids.contains(id) {
            semantic.symbols.insert(symbol.clone());
        }
    }
    let outside = |declaration: &StableSymbol, error: CanonicalEncodingError| {
        let referenced = match error {
            CanonicalEncodingError::MissingStableSymbol(id) => symbols.get(&id),
            CanonicalEncodingError::MissingLiteralValue(_) => None,
        };
        match referenced {
            Some(referenced) => CompilerDriverError::PackageReferenceOutsidePackage {
                declaration: declaration.clone(),
                referenced: referenced.clone(),
            },
            None => error.into(),
        }
    };

    let mut omega_memo = crate::omega_erasure::ClassifyMemo::new();
    for id in admitted {
        let symbol = symbols
            .get(id)
            .cloned()
            .ok_or(CompilerDriverError::MissingStableSymbol { id: *id })?;
        let decl = env
            .env
            .lookup(*id)
            .ok_or(CompilerDriverError::MissingStableSymbol { id: *id })?;
        let decl = match (decl, written) {
            (
                Decl::Transparent {
                    id,
                    level_params,
                    ty,
                    ..
                },
                Some((of, body)),
            ) if *id == of => std::borrow::Cow::Owned(Decl::Transparent {
                id: *id,
                level_params: level_params.clone(),
                ty: ty.clone(),
                body: body.clone(),
            }),
            _ => std::borrow::Cow::Borrowed(decl),
        };
        let decl = &*decl;
        if let Decl::Transparent { ty, body, .. } = decl {
            write_checked_transparent_declaration(
                &mut semantic,
                &symbol,
                decl,
                body,
                ty,
                &env.env,
                &package_table,
                &mut omega_memo,
                |error| outside(&symbol, error),
            )?;
        } else {
            let bytes = canonical_decl_bytes(decl, &package_table)
                .map_err(|error| outside(&symbol, error))?;
            semantic.declarations.insert(symbol.clone(), bytes);
        }
        semantic
            .lowerability
            .insert(symbol, LowerabilityStatus::Supported);
    }

    // `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a` — produce the complete runtime
    // role record here, after the exact `stable_symbols_for_env` call above and
    // while the live `ElabEnv` is still in scope, and store it in the versioned
    // semantic lane so it participates in `core_semantic_hash`.
    let runtime_symbols = checked_runtime_symbols_v1(&env.prelude_env, &symbols)?;
    semantic.metadata.insert(
        checked_runtime_symbols_v1_key(),
        canonical_checked_runtime_symbols_v1_bytes(&runtime_symbols),
    );

    // `D1b-role-c1` — the same treatment for the pre-source trusted-base
    // roster, and for the same reason: it is projected through THIS
    // `stable_symbols_for_env` table (`symbols`), not re-derived, and stored in
    // the versioned semantic lane so it is covered by `core_semantic_hash`.
    // A roster that were not hash-covered could be edited without moving the
    // package's identity, which would make the admission it feeds worthless.
    let native_trusted_base = checked_native_trusted_base_v1(&env.prelude_env, &symbols)?;
    semantic.metadata.insert(
        checked_native_trusted_base_v1_key(),
        canonical_checked_native_trusted_base_v1_bytes(&native_trusted_base),
    );

    // A record and a class are chains of pairs, and the names of their fields stand in no
    // term. Without this entry two packages that differ in them alone have one hash.
    if let Some(names) = canonical_checked_field_names_v1_bytes(env, admitted, &symbols) {
        semantic.metadata.insert(checked_field_names_v1_key(), names);
    }

    add_data_metadata(env, &symbols, example_ids, &mut semantic);
    add_admitted_recursion_metadata(
        &manifest.package_name,
        env,
        admitted,
        &symbols,
        &mut semantic,
    );
    if native_primitives {
        add_native_primitive_metadata(env, &symbols, example_ids, &mut semantic);
    }
    libraries.describe(&package_table, &outside, &mut semantic)?;
    apply_manifest_target_metadata(manifest, &mut semantic);
    add_trusted_base_metadata(env, &symbols, example_ids, &mut semantic);
    add_obligation_metadata(
        &obligations.checked,
        &symbols,
        &package_table,
        &table,
        example_ids,
        &outside,
        &|hole| env.claim_proved(hole),
        &mut semantic,
    )?;
    add_delegated_metadata(
        &manifest.package_name,
        &obligations.delegated,
        &symbols,
        &mut semantic,
    )?;
    if let Some(plan) = native_entrypoint_plan {
        let symbol = StableSymbol::new(
            SymbolNamespace::Metadata,
            vec![
                manifest.package_name.clone(),
                "NativeEntrypointPlanV1".to_string(),
            ],
        );
        semantic.symbols.insert(symbol.clone());
        semantic.metadata.insert(symbol, plan);
    }

    let mut source_identity = BTreeMap::new();
    for source in sources {
        source_identity.insert(
            source.name.clone(),
            format!("fnv64:{:016x}", fingerprint(source.text.as_bytes())),
        );
    }

    let mut header = CheckedCorePackageHeader::v0(
        PRODUCER,
        KERNEL_REF,
        SPEC_REF,
        PRIMITIVE_REGISTRY_REF,
        package_identity,
    );
    header
        .dependency_semantic_hashes
        .clone_from(&semantic.dependency_semantic_hashes);
    let package = emit_checked_core_package(
        header,
        CheckedCoreArtifactInputs {
            semantic,
            source_identity,
            annotations: BTreeMap::new(),
        },
    )?;
    Ok(package)
}

fn add_admitted_recursion_metadata(
    package_name: &str,
    env: &ElabEnv,
    admitted: &[GlobalId],
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    semantic: &mut CheckedCoreSemanticInputs,
) {
    let admitted = admitted.iter().copied().collect::<BTreeSet<_>>();
    let mut graph = BTreeMap::<GlobalId, BTreeSet<GlobalId>>::new();
    for id in &admitted {
        let Some(Decl::Transparent { body, .. }) = env.env.lookup(*id) else {
            continue;
        };
        let mut references = BTreeSet::new();
        collect_term_constants(body, &mut references);
        references.retain(|reference| admitted.contains(reference));
        graph.insert(*id, references);
    }

    let mut remaining = graph.keys().copied().collect::<BTreeSet<_>>();
    let mut scc_index = 0usize;
    while let Some(seed) = remaining.iter().next().copied() {
        let forward = reachable_declarations(seed, &graph);
        let mut reverse_graph = BTreeMap::<GlobalId, BTreeSet<GlobalId>>::new();
        for (owner, references) in &graph {
            reverse_graph.entry(*owner).or_default();
            for reference in references {
                reverse_graph.entry(*reference).or_default().insert(*owner);
            }
        }
        let reverse = reachable_declarations(seed, &reverse_graph);
        let component = forward
            .intersection(&reverse)
            .copied()
            .collect::<BTreeSet<_>>();
        remaining.retain(|id| !component.contains(id));
        let recursive = component.len() > 1
            || graph
                .get(&seed)
                .is_some_and(|references| references.contains(&seed));
        if !recursive {
            continue;
        }
        let members = component
            .iter()
            .filter_map(|id| symbols.get(id).cloned())
            .collect::<Vec<_>>();
        if members.len() != component.len() {
            continue;
        }
        let group = StableSymbol::new(
            SymbolNamespace::Metadata,
            vec![
                package_name.to_string(),
                format!("AdmittedRecursionScc{scc_index}"),
            ],
        );
        semantic.symbols.insert(group.clone());
        semantic
            .lowerability
            .insert(group.clone(), LowerabilityStatus::Supported);
        semantic.recursion_metadata.insert(
            group,
            RecursionMetadata {
                group_members: members,
                // A transparent cyclic SCC can only exist after the kernel's
                // recursive-group SCT gate accepted it. The emitted artifact
                // consumes that admission; it does not re-prove termination.
                admission: RecursionAdmission::AcceptedSizeChange,
                scc_index,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        scc_index += 1;
    }
}

/// The record of functions that native code compiles once beside those of the program, each
/// with one emission. `groups` holds those that call each other.
fn add_function_metadata(
    package_name: &str,
    kind: &str,
    groups: impl IntoIterator<Item = Vec<StableSymbol>>,
    admission: RecursionAdmission,
    semantic: &mut CheckedCoreSemanticInputs,
) {
    for (index, group_members) in groups.into_iter().enumerate() {
        let group = StableSymbol::new(
            SymbolNamespace::Metadata,
            vec![package_name.to_string(), format!("{kind}{index}")],
        );
        semantic.symbols.insert(group.clone());
        semantic
            .lowerability
            .insert(group.clone(), LowerabilityStatus::Supported);
        let scc_index = semantic.recursion_metadata.len();
        semantic.recursion_metadata.insert(
            group,
            RecursionMetadata {
                group_members,
                admission: admission.clone(),
                scc_index,
                lowerability: LowerabilityStatus::Supported,
            },
        );
    }
}

fn reachable_declarations(
    seed: GlobalId,
    graph: &BTreeMap<GlobalId, BTreeSet<GlobalId>>,
) -> BTreeSet<GlobalId> {
    let mut reached = BTreeSet::new();
    let mut queue = vec![seed];
    while let Some(id) = queue.pop() {
        if !reached.insert(id) {
            continue;
        }
        if let Some(next) = graph.get(&id) {
            queue.extend(next.iter().copied());
        }
    }
    reached
}

fn collect_term_constants(term: &Term, output: &mut BTreeSet<GlobalId>) {
    match term {
        Term::Const { id, .. } => {
            output.insert(*id);
        }
        Term::Var(_)
        | Term::Type(_)
        | Term::Omega(_)
        | Term::IntLit(_)
        | Term::Pi(_, _)
        | Term::Sigma(_, _)
        | Term::Eq(_, _, _)
        | Term::Refl(_)
        | Term::Quot(_, _, _)
        | Term::QuotClass(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. } => {}
        Term::Lam(_, body) => collect_term_constants(body, output),
        Term::Pair(left, right) | Term::App(left, right) => {
            collect_term_constants(left, output);
            collect_term_constants(right, output);
        }
        Term::Proj1(value) | Term::Proj2(value) | Term::Trunc(value) | Term::TruncProj(value) => {
            collect_term_constants(value, output)
        }
        Term::Ascript(value, _) => collect_term_constants(value, output),
        Term::J(_, method, equality) => {
            collect_term_constants(method, output);
            collect_term_constants(equality, output);
        }
        Term::Cast(_, _, _, value) => collect_term_constants(value, output),
        Term::Let { val, body, .. } => {
            collect_term_constants(val, output);
            collect_term_constants(body, output);
        }
        Term::Elim { methods, scrut, .. } => {
            for value in methods {
                collect_term_constants(value, output);
            }
            collect_term_constants(scrut, output);
        }
        Term::QuotElim { method, scrut, .. } => {
            collect_term_constants(method, output);
            collect_term_constants(scrut, output);
        }
        Term::Absurd(_, proof) => collect_term_constants(proof, output),
    }
}

fn native_entrypoint_plan(
    checked: &CheckedMainDescriptor,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
) -> Result<NativeEntrypointPlanV1, CompilerDriverError> {
    let resolve = |id: GlobalId| {
        symbols
            .get(&id)
            .cloned()
            .ok_or(CompilerDriverError::MissingStableSymbol { id })
    };
    Ok(NativeEntrypointPlanV1 {
        main: resolve(checked.main)?,
        process_input: resolve(checked.process_input)?,
        process_input_constructor: resolve(checked.process_input_constructor)?,
        program_caps: resolve(checked.program_caps)?,
        program_caps_constructor: resolve(checked.program_caps_constructor)?,
        cap: resolve(checked.cap)?,
        authority_constructor: resolve(checked.authority_constructor)?,
        host_io: resolve(checked.host_io)?,
        host_exit: resolve(checked.host_exit)?,
        exit_code: resolve(checked.exit_code)?,
        success_constructor: resolve(checked.success_constructor)?,
        failure_constructor: resolve(checked.failure_constructor)?,
        ret_constructor: resolve(checked.ret_constructor)?,
        list_nil_constructor: resolve(checked.list_nil_constructor)?,
        list_cons_constructor: resolve(checked.list_cons_constructor)?,
        prod_constructor: resolve(checked.prod_constructor)?,
        authority_name: checked.authority_name.clone(),
        fs_root_spec: checked.fs_root_spec.clone(),
        symlink: checked.symlink,
        resolve_table: checked.resolve_table.clone(),
        process_declared: checked.process_declared,
        net_scope: ken_host::NetScopeV1::from_classes(&checked.net_classes).bits(),
        allow_root_execution: checked.allow_root_execution,
    })
}

fn validate_bracket_release_host_operation(
    bracket_symbol: &StableSymbol,
    operations: &BTreeMap<StableSymbol, ken_host::HostOpV1>,
) -> Result<(), CompilerDriverError> {
    match operations.get(bracket_symbol).copied() {
        Some(ken_host::HostOpV1::ResourceRelease) => Ok(()),
        found => Err(CompilerDriverError::InvalidBracketReleaseHostOperation { found }),
    }
}

fn checked_host_operation_pairs(
    prelude: &crate::prelude::PreludeEnv,
) -> impl Iterator<Item = (GlobalId, ken_host::HostOpV1)> {
    let roles = &prelude.runtime_roles;
    [
        (roles.op_console_read, ken_host::HostOpV1::ConsoleRead),
        (roles.op_console_write, ken_host::HostOpV1::ConsoleWrite),
        (roles.op_console_flush, ken_host::HostOpV1::ConsoleFlush),
        (
            roles.op_console_is_terminal,
            ken_host::HostOpV1::ConsoleIsTerminal,
        ),
        (roles.op_clock_wall_now, ken_host::HostOpV1::ClockWallNow),
        (
            roles.op_clock_monotonic_now,
            ken_host::HostOpV1::ClockMonotonicNow,
        ),
        (
            roles.op_clock_sleep_until,
            ken_host::HostOpV1::ClockSleepUntil,
        ),
        (
            roles.op_entropy_random_bytes,
            ken_host::HostOpV1::EntropyRandomBytes,
        ),
        (roles.op_fs_read_file, ken_host::HostOpV1::FsReadFile),
        (roles.op_fs_write_file, ken_host::HostOpV1::FsWriteFile),
        (roles.op_fs_append_file, ken_host::HostOpV1::FsAppendFile),
        (roles.op_fs_metadata, ken_host::HostOpV1::FsMetadata),
        (
            roles.op_fs_create_directory,
            ken_host::HostOpV1::FsCreateDirectory,
        ),
        (roles.op_fs_remove_file, ken_host::HostOpV1::FsRemoveFile),
        (
            roles.op_fs_remove_directory,
            ken_host::HostOpV1::FsRemoveDirectory,
        ),
        (roles.op_fs_rename, ken_host::HostOpV1::FsRename),
        (roles.op_fs_change_mode, ken_host::HostOpV1::FsChangeMode),
        (roles.op_fs_read_link, ken_host::HostOpV1::FsReadLink),
        (roles.op_fs_create_symbolic_link, ken_host::HostOpV1::FsCreateSymbolicLink),
        (roles.op_fs_create_hard_link, ken_host::HostOpV1::FsCreateHardLink),
        (roles.op_fs_set_times, ken_host::HostOpV1::FsSetTimes),
        (roles.op_fs_change_owner, ken_host::HostOpV1::FsChangeOwner),
        (prelude.private_fs_open_id, ken_host::HostOpV1::FsOpen),
        (prelude.private_fs_open_directory_id, ken_host::HostOpV1::FsOpenDirectory),
        (prelude.private_fs_enter_directory_id, ken_host::HostOpV1::FsEnterDirectory),
        (prelude.private_fs_read_directory_batch_id, ken_host::HostOpV1::FsReadDirectoryBatch),
        (prelude.private_fs_set_length_id, ken_host::HostOpV1::FsSetLength),
        (prelude.private_fs_sync_id, ken_host::HostOpV1::FsSync),
        (
            prelude.private_fs_open_standard_stream_id,
            ken_host::HostOpV1::FsOpenStandardStream,
        ),
        (
            prelude.private_fs_handle_metadata_id,
            ken_host::HostOpV1::FsHandleMetadata,
        ),
        (
            prelude.private_buffer_allocate_id,
            ken_host::HostOpV1::BufferAllocate,
        ),
        (prelude.private_fs_read_at_id, ken_host::HostOpV1::FsReadAt),
        (
            prelude.private_fs_write_at_id,
            ken_host::HostOpV1::FsWriteAt,
        ),
        (
            prelude.private_fs_read_next_id,
            ken_host::HostOpV1::FsReadNext,
        ),
        (
            prelude.private_fs_write_next_id,
            ken_host::HostOpV1::FsWriteNext,
        ),
        (
            prelude.private_buffer_freeze_id,
            ken_host::HostOpV1::BufferFreeze,
        ),
        (
            prelude.private_resource_release_id,
            ken_host::HostOpV1::ResourceRelease,
        ),
        (
            prelude.private_bracket_release_id,
            ken_host::HostOpV1::ResourceRelease,
        ),
        (
            prelude.private_mapping_allocate_id,
            ken_host::HostOpV1::MappingAllocate,
        ),
        (
            prelude.private_mapping_read_view_id,
            ken_host::HostOpV1::MappingReadView,
        ),
        (
            prelude.private_mapping_write_view_id,
            ken_host::HostOpV1::MappingWriteView,
        ),
        (
            prelude.private_mapping_acquire_file_id,
            ken_host::HostOpV1::MappingAcquireFile,
        ),
        (prelude.px10_op_ids[0], ken_host::HostOpV1::ProcessPlanOpen),
        (prelude.px10_op_ids[1], ken_host::HostOpV1::ProcessPlanPush),
        (prelude.px10_op_ids[2], ken_host::HostOpV1::ProcessSpawn),
        (prelude.px10_op_ids[3], ken_host::HostOpV1::ProcessTakePipe),
        (prelude.px10_op_ids[4], ken_host::HostOpV1::ProcessTakePipe),
        (prelude.px10_op_ids[5], ken_host::HostOpV1::ProcessWait),
        (prelude.px10_op_ids[6], ken_host::HostOpV1::ResourceStreamRead),
        (prelude.px10_op_ids[7], ken_host::HostOpV1::ResourceStreamWrite),
        (prelude.px10_op_ids[8], ken_host::HostOpV1::ProcessSignal),
        (prelude.px10_op_ids[9], ken_host::HostOpV1::ProcessChangeNiceness),
        (prelude.px11_op_ids[0], ken_host::HostOpV1::NetListen),
        (prelude.px11_op_ids[1], ken_host::HostOpV1::NetAccept),
        (prelude.px11_op_ids[2], ken_host::HostOpV1::NetConnect),
        (prelude.px11_op_ids[3], ken_host::HostOpV1::NetReceive),
        (prelude.px11_op_ids[4], ken_host::HostOpV1::NetSend),
        (prelude.px11_op_ids[5], ken_host::HostOpV1::NetShutdown),
        (prelude.px11_op_ids[6], ken_host::HostOpV1::NetLocalAddress),
        (prelude.px11_op_ids[7], ken_host::HostOpV1::NetDatagramBind),
        (prelude.px11_op_ids[8], ken_host::HostOpV1::NetDatagramSendTo),
        (prelude.px11_op_ids[9], ken_host::HostOpV1::NetDatagramReceiveFrom),
        (prelude.px11_op_ids[10], ken_host::HostOpV1::NetDatagramLocalAddress),
        (prelude.px11_op_ids[11], ken_host::HostOpV1::NetListenReusable),
        (prelude.px11_op_ids[12], ken_host::HostOpV1::NetStreamOptionSet),
        (prelude.px11_op_ids[13], ken_host::HostOpV1::NetStreamOptionGet),
        (prelude.resolve_op_id, ken_host::HostOpV1::ResolveName),
        (prelude.system_op_ids[0], ken_host::HostOpV1::SystemNames),
        (prelude.system_op_ids[1], ken_host::HostOpV1::SystemProcessors),
        (prelude.system_op_ids[2], ken_host::HostOpV1::SystemIdentity),
        (prelude.system_op_ids[3], ken_host::HostOpV1::SystemUser),
        (prelude.system_op_ids[4], ken_host::HostOpV1::SystemGroup),
        (prelude.system_op_ids[5], ken_host::HostOpV1::SystemUserGroups),
        (prelude.system_op_ids[6], ken_host::HostOpV1::SystemNiceness),
        (prelude.px12_op_ids[0], ken_host::HostOpV1::ReadinessOpen),
        (prelude.px12_op_ids[1], ken_host::HostOpV1::ReadinessRegister),
        (prelude.px12_op_ids[2], ken_host::HostOpV1::ReadinessDeregister),
        (prelude.px12_op_ids[3], ken_host::HostOpV1::ReadinessWait),
        (prelude.px12_op_ids[4], ken_host::HostOpV1::ReadinessRearm),
        (prelude.px12_counter_op_ids[0], ken_host::HostOpV1::EventCounterOpen),
        (prelude.px12_counter_op_ids[1], ken_host::HostOpV1::EventCounterAdd),
        (prelude.px12_counter_op_ids[2], ken_host::HostOpV1::EventCounterTake),
        (prelude.px12_timer_op_ids[0], ken_host::HostOpV1::MonotonicTimerOpen),
        (prelude.px12_timer_op_ids[1], ken_host::HostOpV1::MonotonicTimerArm),
        (prelude.px12_timer_op_ids[2], ken_host::HostOpV1::MonotonicTimerDisarm),
        (prelude.px12_timer_op_ids[3], ken_host::HostOpV1::MonotonicTimerTake),
        (prelude.px12_signal_op_ids[0], ken_host::HostOpV1::SignalClaimOpen),
        (prelude.px12_signal_op_ids[1], ken_host::HostOpV1::SignalClaimTake),
        (prelude.private_buffer_thaw_id, ken_host::HostOpV1::BufferThaw),
        (prelude.px12_nonblocking_op_ids[0], ken_host::HostOpV1::NetAcceptNonblocking),
        (prelude.px12_nonblocking_op_ids[1], ken_host::HostOpV1::NetReceiveNonblocking),
        (prelude.px12_nonblocking_op_ids[2], ken_host::HostOpV1::NetSendNonblocking),
        (prelude.px12_nonblocking_op_ids[3], ken_host::HostOpV1::NetDatagramSendToNonblocking),
        (prelude.px12_nonblocking_op_ids[4], ken_host::HostOpV1::NetDatagramReceiveFromNonblocking),
    ]
    .into_iter()
}

fn checked_host_spine_v1(
    prelude: &crate::prelude::PreludeEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
) -> Result<crate::erasure::CheckedHostSpineV1, CompilerDriverError> {
    // `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a`. Every role below is selected
    // by the immutable canonical `GlobalId` captured at prelude registration and
    // then mapped through this exact stable-symbol table.
    //
    // ⛔ **This takes `&PreludeEnv`, not `&ElabEnv`, and that is the guarantee.**
    // Package source has been elaborated by the time either producer runs, so a
    // role spelling can denote a package declaration rather than the prelude's.
    // Narrowing the parameter makes `env.globals` unnameable here: source-name
    // authority cannot be reintroduced by an ordinary edit, only by widening
    // this signature, which a reviewer sees and the compiler forces through
    // every call site. An earlier revision took the whole `ElabEnv` and leaned
    // on a test enumerating today's roles — that proved the roles *reviewed*
    // were sound, not that no other role could be added.
    let roles = &prelude.runtime_roles;
    let resolve_id = |id: GlobalId| {
        symbols
            .get(&id)
            .cloned()
            .ok_or(CompilerDriverError::MissingStableSymbol { id })
    };
    let mut operations = BTreeMap::new();
    for (id, operation) in checked_host_operation_pairs(prelude) {
        operations.insert(resolve_id(id)?, operation);
    }
    validate_bracket_release_host_operation(
        &resolve_id(prelude.private_bracket_release_id)?,
        &operations,
    )?;
    let resource_kind_symbols = ken_host::resource_kind_population_v1()
        .expect("checked host ABI resource-kind catalog")
        .into_iter()
        .map(|(kind, _)| {
            use ken_host::ResourceKindV1::*;
            resolve_id(match kind {
                FsHandle => prelude.fs_handle_id,
                Buffer => roles.resource_kind_buffer,
                Mapping => roles.resource_kind_mapping,
                SpawnPlan => prelude.px10_kind_ids[0],
                ChildProcess => prelude.px10_kind_ids[1],
                PipeRead => prelude.px10_kind_ids[2],
                PipeWrite => prelude.px10_kind_ids[3],
                SocketListener => prelude.px11_kind_ids[0],
                SocketStream => prelude.px11_kind_ids[1],
                SocketDatagram => prelude.px11_kind_ids[2],
                ReadinessSet => prelude.px12_kind_ids[0],
                EventCounter => prelude.px12_kind_ids[1],
                MonotonicTimer => prelude.px12_kind_ids[2],
                SignalClaim => prelude.px12_kind_ids[3],
            })
        })
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .expect("one checked symbol per host resource kind");
    Ok(crate::erasure::CheckedHostSpineV1 {
        resource_kind_symbols,
        host_io: resolve_id(roles.host_io_type)?,
        ret: resolve_id(roles.ret)?,
        vis: resolve_id(roles.vis)?,
        in_l: resolve_id(roles.in_l)?,
        in_r: resolve_id(roles.in_r)?,
        fs_family: resolve_id(roles.fs_family)?,
        console_family: resolve_id(roles.console_family)?,
        clock_family: resolve_id(roles.clock_family)?,
        entropy_family: resolve_id(roles.entropy_family)?,
        capability: resolve_id(roles.capability)?,
        result_err: resolve_id(roles.result_err)?,
        result_ok: resolve_id(roles.result_ok)?,
        option_some: resolve_id(roles.option_some)?,
        option_none: resolve_id(roles.option_none)?,
        file_error: resolve_id(roles.file_error)?,
        file_operation_read: resolve_id(roles.file_operation_read)?,
        file_operation_write: resolve_id(roles.file_operation_write)?,
        file_operation_change_mode: resolve_id(roles.file_operation_change_mode)?,
        file_operation_append: resolve_id(roles.file_operation_append)?,
        file_operation_metadata: resolve_id(roles.file_operation_metadata)?,
        file_metadata: resolve_id(roles.file_metadata)?,
        file_kind_file: resolve_id(roles.file_kind_file)?,
        file_kind_directory: resolve_id(roles.file_kind_directory)?,
        file_kind_symlink: resolve_id(roles.file_kind_symlink)?,
        file_kind_other: resolve_id(roles.file_kind_other)?,
        file_kind_fifo: resolve_id(roles.file_kind_fifo)?,
        file_kind_socket: resolve_id(roles.file_kind_socket)?,
        file_kind_block_device: resolve_id(roles.file_kind_block_device)?,
        file_kind_char_device: resolve_id(roles.file_kind_char_device)?,
        file_operation_rename: resolve_id(roles.file_operation_rename)?,
        file_operation_read_directory: resolve_id(roles.file_operation_read_directory)?,
        file_operation_create_directory: resolve_id(roles.file_operation_create_directory)?,
        file_operation_remove_file: resolve_id(roles.file_operation_remove_file)?,
        file_operation_remove_directory: resolve_id(roles.file_operation_remove_directory)?,
        dir_entry: resolve_id(roles.dir_entry)?,
        directory_entries: resolve_id(roles.directory_entries)?,
        directory_end: resolve_id(roles.directory_end)?,
        resource_mapping_limit: resolve_id(roles.resource_mapping_limit)?,
        px10_exit_symbols: [
            resolve_id(prelude.px10_exit_ids[0])?,
            resolve_id(prelude.px10_exit_ids[1])?,
        ],
        px11_address_symbols: [
            resolve_id(prelude.px11_address_ids[0])?,
            resolve_id(prelude.px11_address_ids[1])?,
            resolve_id(prelude.px11_address_ids[2])?,
        ],
        px11_datagram_symbols: [
            resolve_id(prelude.px11_datagram_ids[0])?,
            resolve_id(prelude.px11_datagram_ids[1])?,
            resolve_id(prelude.px11_datagram_ids[2])?,
            resolve_id(prelude.px11_datagram_ids[3])?,
        ],
        px12_readiness_symbols: [
            resolve_id(prelude.px12_outcome_ids[0])?,
            resolve_id(prelude.px12_outcome_ids[1])?,
            resolve_id(prelude.px12_event_ids[0])?,
            resolve_id(prelude.px12_event_ids[1])?,
            resolve_id(prelude.px12_interest_ids[0])?,
            resolve_id(prelude.px12_interest_ids[1])?,
            resolve_id(prelude.px12_interest_ids[2])?,
            resolve_id(prelude.px12_interest_ids[3])?,
            resolve_id(prelude.px12_mode_ids[0])?,
            resolve_id(prelude.px12_mode_ids[1])?,
            resolve_id(prelude.px12_mode_ids[2])?,
        ],
        px12_nonblocking_symbols: [
            resolve_id(prelude.px12_nonblocking_ids[0])?,
            resolve_id(prelude.px12_nonblocking_ids[1])?,
        ],
        px12_signal_symbols: [
            resolve_id(prelude.px12_signal_ids[0])?,
            resolve_id(prelude.px12_signal_ids[1])?,
            resolve_id(prelude.px12_signal_ids[2])?,
            resolve_id(prelude.px12_signal_ids[3])?,
            resolve_id(prelude.px12_signal_ids[4])?,
        ],
        utf8_invalid: resolve_id(roles.utf8_invalid)?,
        file_operation_read_link: resolve_id(roles.file_operation_read_link)?,
        system_names: resolve_id(roles.system_names)?,
        system_processors: resolve_id(roles.system_processors)?,
        process_identity: resolve_id(roles.process_identity)?,
        file_operation_create_symbolic_link: resolve_id(roles.file_operation_create_symbolic_link)?,
        file_operation_create_hard_link: resolve_id(roles.file_operation_create_hard_link)?,
        file_operation_set_times: resolve_id(roles.file_operation_set_times)?,
        file_operation_change_owner: resolve_id(roles.file_operation_change_owner)?,
        user_account: resolve_id(roles.user_account)?,
        group_account: resolve_id(roles.group_account)?,
        private_directory_grant: resolve_id(prelude.private_directory_grant_id)?,
        process_take_pipe_write_constructor: resolve_id(prelude.px10_op_ids[3])?,
        // Order is the contract — the roster documents it at the capture site.
        io_errors: [
            roles.io_error_not_found,
            roles.io_error_permission_denied,
            roles.io_error_capability_denied,
            roles.io_error_broken_pipe,
            roles.io_error_interrupted,
            roles.io_error_already_exists,
            roles.io_error_invalid_input,
            roles.io_error_is_directory,
            roles.io_error_not_directory,
            roles.io_error_not_empty,
            roles.io_error_unsupported,
            roles.io_error_revoked,
            roles.io_error_other,
        ]
        .into_iter()
        .map(resolve_id)
        .collect::<Result<Vec<_>, _>>()?,
        resource_host_io: resolve_id(prelude.resource_host_io_id)?,
        resource_closed: resolve_id(prelude.closed_id)?,
        resource_malformed: resolve_id(prelude.malformed_resource_id)?,
        resource_right_not_held: resolve_id(prelude.right_not_held_id)?,
        resource_release_failed: resolve_id(prelude.release_failed_id)?,
        resource_kind_mismatch: resolve_id(roles.resource_kind_mismatch)?,
        resource_buffer_limit: resolve_id(roles.resource_buffer_limit)?,
        resource_allocation_failed: resolve_id(roles.resource_allocation_failed)?,
        resource_invalid_offset: resolve_id(roles.resource_invalid_offset)?,
        resource_invalid_bounds: resolve_id(roles.resource_invalid_bounds)?,
        resource_no_progress: resolve_id(roles.resource_no_progress)?,
        resource_trace_identity: resolve_id(prelude.private_resource_trace_identity_id)?,
        nat_zero: resolve_id(prelude.zero_id)?,
        nat_suc: resolve_id(prelude.suc_id)?,
        private_buffer_span: resolve_id(prelude.private_buffer_span_id)?,
        private_transfer_count: resolve_id(prelude.private_transfer_count_id)?,
        read_some: resolve_id(roles.read_some)?,
        read_eof: resolve_id(roles.read_eof)?,
        wrote: resolve_id(roles.wrote)?,
        mk_instant: resolve_id(roles.mk_instant)?,
        mk_monotonic_instant: resolve_id(roles.monotonic_instant_constructor)?,
        mk_deadline: resolve_id(roles.deadline_constructor)?,
        read_chunk: resolve_id(roles.read_chunk)?,
        read_result_eof: resolve_id(roles.read_result_eof)?,
        unit: resolve_id(roles.unit)?,
        bool_false: resolve_id(roles.bool_false)?,
        bool_true: resolve_id(roles.bool_true)?,
        bracket_finalizer_constructor: Some(resolve_id(prelude.private_bracket_release_id)?),
        operations,
    })
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-a` — build the COMPLETE role record.
///
/// The spine half is the existing resolver; the six entry-plan roles are
/// resolved here **through the same table**, so the record is complete on a
/// generic package emission that builds no plan. ⛔ The starter-only plan is
/// neither consulted nor persisted.
fn checked_runtime_symbols_v1(
    prelude: &crate::prelude::PreludeEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
) -> Result<crate::erasure::CheckedRuntimeSymbolsV1, CompilerDriverError> {
    let spine = checked_host_spine_v1(prelude, symbols)?;
    // Same authority and the same narrowed boundary as the spine: a package that
    // declares its own `Nil`/`Cons` must not be able to redirect Runtime's list
    // roles onto its constructors, and with only `&PreludeEnv` in hand there is
    // no package namespace here to redirect them through.
    let roles = &prelude.runtime_roles;
    let resolve_id = |id: GlobalId| {
        symbols
            .get(&id)
            .cloned()
            .ok_or(CompilerDriverError::MissingStableSymbol { id })
    };
    Ok(crate::erasure::CheckedRuntimeSymbolsV1 {
        spine,
        process_input: resolve_id(roles.process_input)?,
        list_nil: resolve_id(roles.list_nil)?,
        list_cons: resolve_id(roles.list_cons)?,
        prod: resolve_id(roles.prod)?,
        exit_success: resolve_id(roles.exit_success)?,
        exit_failure: resolve_id(roles.exit_failure)?,
    })
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — project the immutable
/// pre-source trusted-base roster onto stable symbols.
///
/// ⛔ Narrowed to `&PreludeEnv` for exactly the reason the role record is: with
/// no `ElabEnv` in scope there is no `env.globals` to consult, so this cannot
/// silently re-derive the roster from post-source state. It projects the ids
/// captured before elaboration through **the caller's own**
/// `stable_symbols_for_env` table and nothing else.
///
/// ⛔ A missing id is an **error**, never a skipped entry.
///
/// This is the fail-closed direction, and the tempting alternative is wrong in
/// a way that is invisible downstream. Dropping an unnameable id would emit a
/// **smaller authoritative roster**, and admission compares a package's trust
/// targets against exactly that artifact — so it would compare against the
/// already-shrunk set and never learn that a captured trust root could not be
/// named. The whole mechanism rests on the roster being the *complete*
/// pre-source trusted base; a silent shrink here forges that completeness.
///
/// A clean carrier measuring 107 targets against 107 roster entries proves the
/// table is complete **today**. It does not make the discard safe: any later
/// producer or table drift would silently narrow the roster instead of
/// refusing, and nothing downstream could tell the difference.
fn checked_native_trusted_base_v1(
    prelude: &crate::prelude::PreludeEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
) -> Result<crate::erasure::CheckedNativeTrustedBaseV1, CompilerDriverError> {
    let mut targets = std::collections::BTreeSet::new();
    for id in &prelude.native_trusted_base {
        let symbol = symbols
            .get(id)
            .cloned()
            .ok_or(CompilerDriverError::MissingStableSymbol { id: *id })?;
        targets.insert(symbol);
    }
    Ok(crate::erasure::CheckedNativeTrustedBaseV1 { targets })
}

/// Canonical, versioned bytes for the trusted-base roster.
///
/// `BTreeSet` iteration is ordered, so the encoding is deterministic without a
/// separate sort — the same property the role record relies on.
pub(crate) fn canonical_checked_native_trusted_base_v1_bytes(
    record: &crate::erasure::CheckedNativeTrustedBaseV1,
) -> Vec<u8> {
    let mut out = b"CheckedNativeTrustedBaseV1\0".to_vec();
    out.extend_from_slice(&(record.targets.len() as u64).to_le_bytes());
    for target in &record.targets {
        let text = target.to_string();
        out.extend_from_slice(&(text.len() as u64).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    out
}

/// The semantic-metadata key the trusted-base roster is stored under.
pub const CHECKED_NATIVE_TRUSTED_BASE_V1_KEY: &str = "checked-native-trusted-base-v1";

/// The key as a `StableSymbol`, built once so producer and decoder cannot drift.
pub fn checked_native_trusted_base_v1_key() -> StableSymbol {
    StableSymbol::new(
        SymbolNamespace::Declaration,
        [CHECKED_NATIVE_TRUSTED_BASE_V1_KEY.to_string()],
    )
}

/// Canonical, versioned bytes for the record above.
///
/// The header carries the version so a decoder can reject an unknown or
/// corrupted record rather than read it short — the same discipline as the
/// spine encoding below.
pub(crate) fn canonical_checked_runtime_symbols_v1_bytes(
    record: &crate::erasure::CheckedRuntimeSymbolsV1,
) -> Vec<u8> {
    let mut out = b"CheckedRuntimeSymbolsV1\0".to_vec();
    out.extend_from_slice(&canonical_checked_host_spine_v1_bytes(&record.spine));
    for role in [
        &record.process_input,
        &record.list_nil,
        &record.list_cons,
        &record.prod,
        &record.exit_success,
        &record.exit_failure,
    ] {
        let bytes = role.to_string();
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(bytes.as_bytes());
    }
    out
}

/// The semantic-metadata key the record is stored under.
pub const CHECKED_RUNTIME_SYMBOLS_V1_KEY: &str = "checked-runtime-symbols-v1";

/// The key as a `StableSymbol`, built once so producer and decoder cannot drift.
pub fn checked_runtime_symbols_v1_key() -> StableSymbol {
    StableSymbol::new(
        SymbolNamespace::Declaration,
        [CHECKED_RUNTIME_SYMBOLS_V1_KEY.to_string()],
    )
}

/// Canonical, versioned bytes for the field names, in their order, of each record and
/// class among `admitted`. By the octets of their symbols, so the order of the declarations
/// is no part of it. `None` without a record or a class: such a package has no entry.
fn canonical_checked_field_names_v1_bytes(
    env: &ElabEnv,
    admitted: &[GlobalId],
    symbols: &BTreeMap<GlobalId, StableSymbol>,
) -> Option<Vec<u8>> {
    let owners = admitted.iter().filter_map(|id| {
        let fields = env.class_env.projection_by_type_id(*id)?.field_names;
        let kind = match env.class_env.class_by_id(*id) {
            Some(_) => "class",
            None => "record",
        };
        let symbol = &symbols[id];
        Some((canonical_symbol_bytes(symbol), (symbol, kind, fields)))
    });
    let owners = owners.collect::<BTreeMap<_, _>>();
    if owners.is_empty() {
        return None;
    }
    let mut out = b"CheckedFieldNamesV1\0".to_vec();
    let text = |out: &mut Vec<u8>, text: &str| {
        out.extend_from_slice(&(text.len() as u64).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    };
    out.extend_from_slice(&(owners.len() as u64).to_le_bytes());
    for (symbol, kind, fields) in owners.into_values() {
        text(&mut out, &symbol.to_string());
        text(&mut out, kind);
        out.extend_from_slice(&(fields.len() as u64).to_le_bytes());
        fields.iter().for_each(|field| text(&mut out, field));
    }
    Some(out)
}

/// The semantic-metadata key that the field names are stored under.
pub const CHECKED_FIELD_NAMES_V1_KEY: &str = "checked-field-names-v1";

pub fn checked_field_names_v1_key() -> StableSymbol {
    StableSymbol::new(
        SymbolNamespace::Declaration,
        [CHECKED_FIELD_NAMES_V1_KEY.to_string()],
    )
}

fn canonical_checked_host_spine_v1_bytes(spine: &crate::erasure::CheckedHostSpineV1) -> Vec<u8> {
    let mut out = b"HostEffectSpineV1\0".to_vec();
    for symbol in [
        &spine.ret,
        &spine.vis,
        &spine.in_l,
        &spine.in_r,
        &spine.fs_family,
        &spine.console_family,
        &spine.clock_family,
        &spine.entropy_family,
        &spine.capability,
        &spine.result_err,
        &spine.result_ok,
        &spine.option_some,
        &spine.file_error,
        &spine.file_operation_read,
        &spine.file_operation_write,
        &spine.file_operation_change_mode,
        &spine.resource_host_io,
        &spine.resource_closed,
        &spine.resource_malformed,
        &spine.resource_right_not_held,
        &spine.resource_release_failed,
        &spine.resource_kind_mismatch,
        &spine.resource_buffer_limit,
        &spine.resource_allocation_failed,
        &spine.resource_invalid_offset,
        &spine.resource_invalid_bounds,
        &spine.resource_no_progress,
        &spine.resource_trace_identity,
        &spine.nat_zero,
        &spine.nat_suc,
        &spine.private_buffer_span,
        &spine.private_transfer_count,
        &spine.read_some,
        &spine.read_eof,
        &spine.wrote,
        &spine.mk_instant,
        &spine.read_chunk,
        &spine.read_result_eof,
        &spine.unit,
        &spine.bool_false,
        &spine.bool_true,
        // ABI-A2 appends rather than displacing an established role index.
        &spine.file_operation_append,
        &spine.file_operation_metadata,
        &spine.file_metadata,
        &spine.file_kind_file,
        &spine.file_kind_directory,
        &spine.file_kind_symlink,
        &spine.file_kind_other,
        &spine.file_operation_rename,
        // ABI-A3 appends without changing any established positional identity.
        &spine.file_operation_read_directory,
        &spine.file_operation_create_directory,
        &spine.file_operation_remove_file,
        &spine.file_operation_remove_directory,
        &spine.dir_entry,
        // ABI-S6 D4 appends without moving established positional identities.
        &spine.resource_mapping_limit,
        // ABI-S6 D5a appends the now-native Mapping resource-kind role.
        &spine.px10_exit_symbols[0],
        &spine.px10_exit_symbols[1],
        &spine.option_none,
        // ABI-S2 appends in the same order as the runtime role decoder.
        &spine.directory_entries,
        &spine.directory_end,
        // Clock promotion appends in that same order.
        &spine.mk_monotonic_instant,
        &spine.mk_deadline,
        // PX11 Inc2 socket address roles append after Clock's, in the same order.
        &spine.px11_address_symbols[0],
        &spine.px11_address_symbols[1],
        &spine.px11_address_symbols[2],
        &spine.px11_datagram_symbols[0],
        &spine.px11_datagram_symbols[1],
        &spine.px11_datagram_symbols[2],
        &spine.px11_datagram_symbols[3],
        &spine.px12_readiness_symbols[0],
        &spine.px12_readiness_symbols[1],
        &spine.px12_readiness_symbols[2],
        &spine.px12_readiness_symbols[3],
        &spine.px12_readiness_symbols[4],
        &spine.px12_readiness_symbols[5],
        &spine.px12_readiness_symbols[6],
        &spine.px12_readiness_symbols[7],
        &spine.px12_readiness_symbols[8],
        &spine.px12_readiness_symbols[9],
        &spine.px12_readiness_symbols[10],
        &spine.px12_nonblocking_symbols[0],
        &spine.px12_nonblocking_symbols[1],
        &spine.px12_signal_symbols[0],
        &spine.px12_signal_symbols[1],
        &spine.px12_signal_symbols[2],
        &spine.px12_signal_symbols[3],
        &spine.px12_signal_symbols[4],
        // The rest of the Linux file kinds append in the same order.
        &spine.file_kind_fifo,
        &spine.file_kind_socket,
        &spine.file_kind_block_device,
        &spine.file_kind_char_device,
        // The bytes_decode error appends after every host role, as in the decoder.
        &spine.utf8_invalid,
        // `read_link` appends its operation.
        &spine.file_operation_read_link,
        // Spec 38 §1.17: the answers of the `System` operations append in order.
        &spine.system_names,
        &spine.system_processors,
        &spine.process_identity,
        // The operations that make a link append in order.
        &spine.file_operation_create_symbolic_link,
        &spine.file_operation_create_hard_link,
        // The operation that sets times appends after them.
        &spine.file_operation_set_times,
        // The answers of the account look-ups append after it.
        &spine.user_account,
        &spine.group_account,
        // The operation that changes an owner appends after them.
        &spine.file_operation_change_owner,
        // The answer of the directory bracket appends after it.
        &spine.private_directory_grant,
    ] {
        let field = symbol.to_string();
        out.extend_from_slice(&(field.len() as u64).to_le_bytes());
        out.extend_from_slice(field.as_bytes());
    }
    for symbol in &spine.resource_kind_symbols {
        let field = symbol.to_string();
        out.extend_from_slice(&(field.len() as u64).to_le_bytes());
        out.extend_from_slice(field.as_bytes());
    }
    out.extend_from_slice(&(spine.io_errors.len() as u64).to_le_bytes());
    for symbol in &spine.io_errors {
        let field = symbol.to_string();
        out.extend_from_slice(&(field.len() as u64).to_le_bytes());
        out.extend_from_slice(field.as_bytes());
    }
    out.extend_from_slice(&(spine.operations.len() as u64).to_le_bytes());
    for (symbol, operation) in &spine.operations {
        let field = symbol.to_string();
        out.extend_from_slice(&(field.len() as u64).to_le_bytes());
        out.extend_from_slice(field.as_bytes());
        out.extend_from_slice(&(*operation as u16).to_le_bytes());
    }
    out
}

fn canonical_native_entrypoint_plan_bytes(plan: &NativeEntrypointPlanV1) -> Vec<u8> {
    let fields = [
        plan.main.to_string(),
        plan.process_input.to_string(),
        plan.process_input_constructor.to_string(),
        plan.program_caps.to_string(),
        plan.program_caps_constructor.to_string(),
        plan.cap.to_string(),
        plan.authority_constructor.to_string(),
        plan.host_io.to_string(),
        plan.host_exit.to_string(),
        plan.exit_code.to_string(),
        plan.success_constructor.to_string(),
        plan.failure_constructor.to_string(),
        plan.ret_constructor.to_string(),
        plan.list_nil_constructor.to_string(),
        plan.list_cons_constructor.to_string(),
        plan.prod_constructor.to_string(),
        plan.authority_name.clone(),
    ];
    let mut out = b"NativeEntrypointPlanV1\0".to_vec();
    for field in fields {
        out.extend_from_slice(&(field.len() as u64).to_le_bytes());
        out.extend_from_slice(field.as_bytes());
    }
    out.push(u8::from(plan.allow_root_execution));
    out.push(u8::from(plan.process_declared));
    out.push(plan.net_scope);
    out.extend_from_slice(&plan.fs_root_spec.tag_v1().to_le_bytes());
    out.extend_from_slice(&(plan.fs_root_spec.bytes().len() as u64).to_le_bytes());
    out.extend_from_slice(plan.fs_root_spec.bytes());
    out.push(match plan.symlink {
        ken_host::SymlinkPolicy::NoFollow => 0,
        ken_host::SymlinkPolicy::FollowWithinScope => 1,
    });
    out.push(u8::from(plan.resolve_table.is_some()));
    if let Some(spec) = &plan.resolve_table {
        out.extend_from_slice(&spec.tag_v1().to_le_bytes());
        out.extend_from_slice(&(spec.bytes().len() as u64).to_le_bytes());
        out.extend_from_slice(spec.bytes());
    }
    out
}

pub(crate) fn stable_symbols_for_env(
    package_name: &str,
    env: &ElabEnv,
    native_primitives: bool,
) -> Result<(BTreeMap<GlobalId, StableSymbol>, StableSymbolTable), CompilerDriverError> {
    let live = crate::names_by_id(&env.globals);
    let pre_source = &env.prelude_env.pre_source_names;
    let name_of = |id: GlobalId| match pre_source.get(&id) {
        Some(name) => name.clone(), // even `None` is an immutable pre-source identity
        None => live.get(&id).cloned(),
    };
    let fallback = |id: GlobalId| -> Result<String, CompilerDriverError> {
        let (owner, ordinal) = env
            .decl_owner
            .get(&id)
            .ok_or(CompilerDriverError::MissingStableSymbol { id })?;
        Ok(format!("{owner}#{ordinal}"))
    };

    let mut symbols = BTreeMap::new();
    let mut reserved = BTreeSet::new();
    // Compiler declarations reserve their original symbols before a package
    // declaration can reuse a spelling. The latter takes the existing
    // displaced-declaration fallback rather than renaming the compiler id.
    for compiler_pass in [true, false] {
        for decl in env.env.decls() {
            if pre_source.contains_key(&decl.id()) != compiler_pass {
                continue;
            }
            if native_primitives {
                if let Decl::Primitive { id, reduction, .. } = decl {
                    let registry_symbol = match reduction {
                        ken_kernel::PrimReduction::Op { symbol } => Some((*symbol).to_string()),
                        ken_kernel::PrimReduction::Literal => literal_native_symbol(env, *id),
                        ken_kernel::PrimReduction::OpaqueType => None,
                    };
                    if let Some(registry_symbol) = registry_symbol {
                        symbols.insert(*id, StableSymbol::primitive(registry_symbol));
                        continue;
                    }
                }
            }
            let mut symbol = declaration_symbol(
                package_name,
                &match name_of(decl.id()) {
                    Some(name) => name,
                    None => fallback(decl.id())?,
                },
            );
            if compiler_pass {
                reserved.insert(symbol.clone());
            } else if reserved.contains(&symbol) {
                symbol = declaration_symbol(package_name, &fallback(decl.id())?);
            }
            symbols.insert(decl.id(), symbol);
        }
    }

    for decl in env.env.decls() {
        if let Decl::Inductive(ind) = decl {
            let Some(parent) = symbols.get(&ind.id).cloned() else {
                continue;
            };
            // A scoped family's constructors are written `T.C` in source, but
            // scoping is a surface binding property (`34 §1.1`): the artifact
            // symbol stays `T::C`, taken from the family's checked members.
            let scoped_leaves = env.module_state.scoped_constructor_leaves(ind.id);
            for (index, ctor) in ind.constructors.iter().enumerate() {
                let name = scoped_leaves
                    .as_ref()
                    .and_then(|leaves| leaves.get(&ctor.id).cloned())
                    .or_else(|| name_of(ctor.id))
                    .unwrap_or_else(|| format!("ctor_{index}"));
                symbols.insert(ctor.id, StableSymbol::constructor(&parent, name));
            }
        }
    }

    // The table is id-keyed, but package sections and trust targets are keyed
    // by stable symbol. Never silently merge two declaration/constructor ids;
    // native registry and literal primitive symbols are many-to-one by design.
    let mut holders = BTreeMap::<StableSymbol, GlobalId>::new();
    for (id, symbol) in &symbols {
        if matches!(
            symbol.namespace,
            SymbolNamespace::Declaration | SymbolNamespace::Constructor
        ) {
            if let Some(first) = holders.insert(symbol.clone(), *id) {
                return Err(CompilerDriverError::DuplicateStableSymbol {
                    symbol: symbol.clone(),
                    first,
                    second: *id,
                });
            }
        }
    }

    let mut table = StableSymbolTable::new();
    for (id, symbol) in &symbols {
        table.insert_global(*id, symbol.clone());
    }
    for decl in env.env.decls() {
        if let Some((_, value)) = literal_payload(env, decl) {
            table.insert_literal(decl.id(), value);
        }
    }
    Ok((symbols, table))
}

// Kernel-checked String payload is the single authority for native lowering;
// Char literals are core IntLit values, and Int/Bytes literals retain the
// elaborator's original side table.
fn literal_native_symbol(env: &ElabEnv, id: GlobalId) -> Option<String> {
    match env.env.checked_literal(id) {
        Some(value) => Some(format!("lit_string_{}", value.as_str())),
        None => match env.num_values.get(&id) {
            Some(crate::NumericLitVal::Int(value)) => Some(format!("lit_int_{value}")),
            Some(crate::NumericLitVal::Str(value)) => Some(format!("lit_string_{value}")),
            Some(crate::NumericLitVal::Bytes(value)) => Some(format!(
                "lit_bytes_hex_{}",
                value
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
            )),
            _ => None,
        },
    }
}

fn add_native_primitive_metadata(
    env: &ElabEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    example_ids: &BTreeSet<GlobalId>,
    semantic: &mut CheckedCoreSemanticInputs,
) {
    for decl in env.env.decls() {
        let Decl::Primitive { id, reduction, .. } = decl else {
            continue;
        };
        if example_ids.contains(id) {
            continue;
        }
        let (registry_symbol, reduction) = match reduction {
            ken_kernel::PrimReduction::Op { symbol } => {
                ((*symbol).to_string(), PrimitiveReductionMetadata::Op)
            }
            ken_kernel::PrimReduction::Literal => match literal_native_symbol(env, *id) {
                Some(symbol) => (symbol, PrimitiveReductionMetadata::Literal),
                None => continue,
            },
            ken_kernel::PrimReduction::OpaqueType => continue,
        };
        let Some(stable) = symbols.get(id).cloned() else {
            continue;
        };
        semantic.primitive_refs.insert(
            stable.clone(),
            format!("primitive-registry:{registry_symbol}"),
        );
        semantic.primitive_metadata.insert(
            stable.clone(),
            PrimitiveMetadata {
                registry_symbol,
                reduction,
                partiality: PartialityMetadata::Total,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        semantic
            .lowerability
            .insert(stable, LowerabilityStatus::Supported);
    }
}

fn declaration_symbol(package_name: &str, name: &str) -> StableSymbol {
    let mut parts = name.split('.').filter(|part| !part.is_empty()).peekable();
    let mut components = vec![package_name.to_string()];
    while let Some(part) = parts.next() {
        components.push(part.to_string());
    }
    StableSymbol::new(SymbolNamespace::Declaration, components)
}

#[cfg(test)]
mod native_pre_source_stable_symbols {
    use super::*;

    /// Promise class: durable invariant. MEASURED: each checked host
    /// constructor's first field type agrees with host admission, and every
    /// capability-bearing op has a constructor. CLAIMED: the explicit operand
    /// split matches the checked surface. THE GAP: execution is not observed.
    #[test]
    fn host_capability_operands_agree_with_checked_constructor_types() {
        use ken_host::HostOpV1;

        let env = ElabEnv::new().expect("checked prelude");
        let cap_id = env.prelude_env.runtime_roles.capability;
        let (symbols, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        let mut checked_ops = BTreeSet::new();
        for (id, operation) in checked_host_operation_pairs(&env.prelude_env) {
            let (family, index) = env.env.constructor(id).expect("checked host constructor");
            let first = family.constructors[index].args.first();
            let head = first.map(|ty| term_application_spine(ty).map_or(ty, |(head, _)| head));
            let has_cap = matches!(head, Some(Term::Const { id, .. }) if *id == cap_id);
            assert_eq!(
                has_cap,
                operation.takes_capability_operand(),
                "{} ({operation:?}, checked name {:?})",
                symbols[&id],
                env.prelude_env.pre_source_display_names.get(&id),
            );
            checked_ops.insert(operation as u16);
        }
        for op in HostOpV1::ALL
            .into_iter()
            .filter(|op| op.takes_capability_operand())
        {
            assert!(
                checked_ops.contains(&(op as u16)),
                "no checked constructor for {op:?}"
            );
        }
        eprintln!(
            "host operations: {}; operations with checked constructors: {}",
            HostOpV1::ALL.len(),
            checked_ops.len()
        );
    }

    /// Promise class: durable invariant. MEASURED: every emitted Net effect
    /// in the public-wrapper fixture, the four datagram and three option-family
    /// operations included, retains the checked semantic arity and has a
    /// capability exactly for listen, connect, datagram bind and the reusable
    /// listen. CLAIMED: erasure splits
    /// the right operands. THE GAP: this does not exercise object emission;
    /// the default test-thread stack overflowed during native preparation,
    /// before any operand assertion (no finer frame was sampled).
    #[test]
    fn public_net_operations_keep_their_erased_operand_shapes() {
        // Baseline provisioning: the default test stack overflowed; use the
        // same 256 MiB as the CLI elaboration worker, not an ambient override.
        const BUILD_STACK_BYTES: usize = 256 * 1024 * 1024;
        std::thread::Builder::new()
            .name("px11-erased-operand-shapes".to_owned())
            .stack_size(BUILD_STACK_BYTES)
            .spawn(assert_public_net_operation_shapes)
            .expect("spawn stated-stack Net erasure fixture")
            .join()
            .expect("Net erasure fixture thread");
    }

    fn assert_public_net_operation_shapes() {
        use ken_host::HostOpV1 as Op;
        use ken_runtime::{RuntimeDeclarationKind, RuntimeExpr};

        fn visit<'a>(expr: &'a RuntimeExpr, f: &mut impl FnMut(&'a RuntimeExpr)) {
            use RuntimeExpr::*;
            f(expr);
            match expr {
                CheckedBracketFinalizer { body, .. }
                | CheckedJoinSite { body, .. }
                | CheckedSubcontinuationFrame { body, .. }
                | CheckedRecursiveInvocation { body, .. }
                | CheckedComputationalIHSlots { body, .. }
                | CheckedComputationalIHInvocation { body, .. }
                | Project { record: body, .. }
                | Closure { body, .. } => visit(body, f),
                Let { value, body } => {
                    visit(value, f);
                    visit(body, f);
                }
                If {
                    scrutinee,
                    then_expr,
                    else_expr,
                } => {
                    visit(scrutinee, f);
                    visit(then_expr, f);
                    visit(else_expr, f);
                }
                Match {
                    scrutinee, cases, ..
                } => {
                    visit(scrutinee, f);
                    for case in cases {
                        visit(&case.body, f);
                    }
                }
                ComputationalMatch {
                    scrutinee, cases, ..
                } => {
                    visit(scrutinee, f);
                    for case in cases {
                        visit(&case.body, f);
                    }
                }
                Record { fields } => {
                    for (_, field) in fields {
                        visit(field, f);
                    }
                }
                PrimitiveCall { args, .. } | Construct { args, .. } => {
                    for arg in args {
                        visit(arg, f);
                    }
                }
                Call { callee, args } => {
                    visit(callee, f);
                    for arg in args {
                        visit(arg, f);
                    }
                }
                LexicalClosure { body, captures, .. } => {
                    for capture in captures {
                        visit(capture, f);
                    }
                    visit(body, f);
                }
                Effect {
                    capability, args, ..
                } => {
                    if let Some(capability) = capability {
                        visit(&capability.value, f);
                    }
                    for arg in args {
                        visit(arg, f);
                    }
                }
                Value(_)
                | Var(_)
                | DeclarationRef { .. }
                | ImportedDeclarationRef { .. }
                | Trap(_) => {}
            }
        }

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        let source = include_str!("../tests/fixtures/px11_erased_operand_shape.ken");
        let prepared = prepare_native_program_sources(
            "native-program",
            vec![CompilerSource::new("src/main.ken", source).with_roots(vec![root])],
        )
        .expect("erased public Net program");
        let env = ElabEnv::new().expect("checked prelude for the arity oracle");
        let expected = checked_host_operation_pairs(&env.prelude_env)
            .filter_map(|(id, op)| {
                let has_cap = match op {
                    Op::NetListen | Op::NetConnect | Op::NetDatagramBind
                    | Op::NetListenReusable => true,
                    Op::NetAccept
                    | Op::NetReceive
                    | Op::NetSend
                    | Op::NetShutdown
                    | Op::NetLocalAddress
                    | Op::NetDatagramSendTo
                    | Op::NetDatagramReceiveFrom
                    | Op::NetDatagramLocalAddress
                    | Op::NetStreamOptionSet
                    | Op::NetStreamOptionGet => false,
                    _ => return None,
                };
                let (family, index) = env.env.constructor(id).expect("checked Net constructor");
                Some((op as u16, (has_cap, family.constructors[index].args.len())))
            })
            .collect::<BTreeMap<_, _>>();
        // The required set is independent of the production registration table.
        let required = [
            Op::NetListen,
            Op::NetConnect,
            Op::NetAccept,
            Op::NetReceive,
            Op::NetSend,
            Op::NetShutdown,
            Op::NetLocalAddress,
            Op::NetDatagramBind,
            Op::NetDatagramSendTo,
            Op::NetDatagramReceiveFrom,
            Op::NetDatagramLocalAddress,
            Op::NetListenReusable,
            Op::NetStreamOptionSet,
            Op::NetStreamOptionGet,
        ]
        .map(|op| op as u16);
        let mut seen = BTreeSet::new();
        for decl in &prepared.runtime_program().declarations {
            if let RuntimeDeclarationKind::Transparent { body } = &decl.kind {
                visit(body, &mut |expr| {
                    if let RuntimeExpr::Effect {
                        operation,
                        capability,
                        args,
                        ..
                    } = expr
                    {
                        if required.contains(&(*operation as u16)) {
                            let (has_cap, field_count) = expected[&(*operation as u16)];
                            assert_eq!(capability.is_some(), has_cap, "{operation:?}");
                            assert_eq!(
                                args.len(),
                                field_count - usize::from(has_cap),
                                "{operation:?}"
                            );
                            seen.insert(*operation as u16);
                        }
                    }
                });
            }
        }
        assert_eq!(seen, BTreeSet::from(required));
    }

    /// Promise class: durable invariant. MEASURED: stable symbol suffixes of
    /// the five registered prelude IDs. CLAIMED: the Net seat planner can
    /// select the checked constructors without exposing private names.
    /// THE GAP: this does not run the lowering observer.
    #[test]
    fn px11_socket_seat_constructors_have_checked_symbol_suffixes() {
        let env = ElabEnv::new().expect("checked prelude");
        let (symbols, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        for (id, suffix) in env
            .prelude_env
            .px11_address_ids
            .into_iter()
            .chain(env.prelude_env.px11_target_ids)
            .zip([
                "::SocketAddress::PrivateSocketIPv4",
                "::SocketAddress::PrivateSocketIPv6",
                "::SocketAddress::PrivateSocketUnix",
                "::SocketTarget::ListeningSocket",
                "::SocketTarget::ConnectedSocket",
            ])
        {
            let symbol = &symbols[&id];
            assert!(
                symbol.to_string().ends_with(suffix),
                "{symbol} must end with {suffix}"
            );
        }
    }

    /// Promise class: durable invariant. MEASURED: every compiler declaration
    /// and every checked constructor is a key in the pre-source snapshot.
    /// CLAIMED: compiler membership cannot be inferred from a source spelling
    /// or silently omitted when a registration stage adds declarations.
    /// THE GAP: this covers the initial boundary; rollback has its own test.
    #[test]
    fn snapshot_covers_every_checked_compiler_identity() {
        let env = ElabEnv::new().expect("complete pre-source registration");
        let mut checked = BTreeSet::new();
        for decl in env.env.decls() {
            checked.insert(decl.id());
            if let Decl::Inductive(ind) = decl {
                checked.extend(ind.constructors.iter().map(|ctor| ctor.id));
            }
        }
        let recorded = env
            .prelude_env
            .pre_source_names
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        assert!(
            !checked.is_empty(),
            "the compiler registered no declarations"
        );
        assert_eq!(
            recorded, checked,
            "every checked compiler id must be captured"
        );
    }

    /// Promise class: durable invariant. MEASURED: the checked constructor
    /// IDs of every compiler-scoped family map to artifact symbols whose last
    /// component is the registered bare leaf, without a dot. CLAIMED: source
    /// qualification cannot change constructor artifact identity. THE GAP:
    /// this checks compiler families and their canonical symbol table; the
    /// native px8f consumer independently exercises ITree's Ret recognition.
    #[test]
    fn scoped_constructor_artifact_symbols_use_checked_family_leaves() {
        let env = ElabEnv::new().expect("complete pre-source registration");
        let (symbols, table) =
            stable_symbols_for_env("itree-symbol-control", &env, true).expect("artifact symbols");
        for family_name in [
            "ConsoleStream",
            "ResourceKind",
            "ExitCode",
            "ProgramCaps",
            "Coproduct",
            "ITree",
            "Instant",
            "IOError",
            "CreatePolicy",
            "FileTime",
            "ResourceError",
        ] {
            let family_id = env.globals[family_name];
            let family = env.env.inductive(family_id).expect("checked scoped family");
            let leaves = env
                .module_state
                .scoped_constructor_leaves(family_id)
                .expect("checked scoped family leaves");
            let expected_ids = family
                .constructors
                .iter()
                .map(|ctor| ctor.id)
                .collect::<BTreeSet<_>>();
            assert_eq!(
                leaves.keys().copied().collect::<BTreeSet<_>>(),
                expected_ids,
                "{family_name}: all checked constructors have leaves"
            );
            let parent = &symbols[&family_id];
            for ctor in &family.constructors {
                let leaf = &leaves[&ctor.id];
                assert!(!leaf.contains('.'), "{family_name}: bare leaf {leaf}");
                assert_eq!(
                    env.globals[&format!("{family_name}.{leaf}")],
                    ctor.id,
                    "{family_name}: checked qualified source path"
                );
                let artifact = table
                    .resolve_global(ctor.id)
                    .expect("constructor id in table");
                assert_eq!(
                    artifact,
                    &StableSymbol::constructor(parent, leaf.clone()),
                    "{family_name}: artifact leaf derives from the checked id"
                );
                assert_eq!(artifact.components.last(), Some(leaf));
            }
        }
        // Constructor-private families retain checked leaves for artifact
        // identity, but neither bare nor qualified source globals may expose
        // their constructors after the prelude hides those checked IDs.
        for family_name in ["BufferSpan", "TransferCount"] {
            let family_id = env.globals[family_name];
            let family = env
                .env
                .inductive(family_id)
                .expect("checked private family");
            let leaves = env
                .module_state
                .scoped_constructor_leaves(family_id)
                .expect("private checked family leaves");
            assert_eq!(leaves.len(), family.constructors.len());
            for ctor in &family.constructors {
                let leaf = &leaves[&ctor.id];
                assert!(!env.globals.contains_key(leaf));
                assert!(!env.globals.contains_key(&format!("{family_name}.{leaf}")));
                assert_eq!(
                    table.resolve_global(ctor.id),
                    Ok(&StableSymbol::constructor(
                        &symbols[&family_id],
                        leaf.clone()
                    ))
                );
            }
        }
    }

    /// Promise class: durable invariant. MEASURED: the artifact table looked
    /// up by ITree's checked Ret id displays the native-recognized suffix.
    /// CLAIMED: source qualification does not change the native Ret identity.
    /// THE GAP: the sibling inventory pin covers the other scoped families.
    #[test]
    fn itree_ret_artifact_symbol_keeps_native_checked_suffix() {
        let env = ElabEnv::new().expect("complete pre-source registration");
        let (_, table) =
            stable_symbols_for_env("itree-symbol-control", &env, true).expect("artifact symbols");
        let ret = table
            .resolve_global(env.prelude_env.ret_id)
            .expect("checked ITree Ret symbol");
        assert_eq!(
            ret.to_string(),
            "ctor:itree-symbol-control::ITree::Ret",
            "native backend's ITree Ret suffix stays stable"
        );
    }

    /// Promise class: durable invariant. MEASURED: pre-source family and
    /// constructor ids retain exact names while source takes both spellings,
    /// and the user declaration takes its owner-derived collision fallback.
    /// CLAIMED: package source cannot rename or collide with compiler symbols.
    /// THE GAP: native execution and the primitive registry are separate
    /// consumers, exercised by their own tests.
    #[test]
    fn stream_and_stdout_shadows_keep_distinct_prelude_symbols() {
        let mut env = ElabEnv::new().expect("pre-source environment");
        let stream = env.prelude_env.stream_id;
        let stdout = env.prelude_env.stdout_id;
        let (before, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        let family = StableSymbol::declaration("native-program", &[], "Stream");
        let constructor = StableSymbol::constructor(&family, "Stdout");
        assert_eq!(before[&stream], family);
        assert_eq!(before[&stdout], constructor);

        env.elaborate_file("const Stream : Nat = Zero\nconst Stdout : Nat = Zero\n")
            .expect("separate source declarations may rebind prelude names");
        let user_stream = env.globals["Stream"];
        let user_stdout = env.globals["Stdout"];
        assert_ne!(user_stream, stream);
        assert_ne!(user_stdout, stdout);
        let (symbols, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        assert_eq!(symbols[&stream], family);
        assert_eq!(symbols[&stdout], constructor);
        let (owner, ordinal) = &env.decl_owner[&user_stream];
        assert_eq!(owner, "Stream");
        assert_eq!(
            symbols[&user_stream],
            StableSymbol::declaration("native-program", &[], format!("Stream#{ordinal}"))
        );
        assert_ne!(symbols[&user_stream], symbols[&stream]);
        assert_eq!(
            symbols[&user_stdout],
            StableSymbol::declaration("native-program", &[], "Stdout")
        );
        assert_ne!(symbols[&user_stdout], symbols[&stdout]);
    }

    /// Promise class: durable invariant. MEASURED: a compiler declaration
    /// unnamed at capture keeps its owner/ordinal symbol even if the live
    /// spelling map is later given an alias for that same checked id.
    /// CLAIMED: captured `None` is an identity, not an invitation to read the
    /// mutable name table. THE GAP: the actual package route uses this producer.
    #[test]
    fn unnamed_compiler_identity_ignores_a_later_live_alias() {
        let mut env = ElabEnv::new().expect("pre-source environment");
        let id = env
            .prelude_env
            .pre_source_names
            .iter()
            .find_map(|(id, name)| {
                (name.is_none()
                    && env
                        .env
                        .lookup(*id)
                        .is_some_and(|decl| !matches!(decl, Decl::Primitive { .. })))
                .then_some(*id)
            })
            .expect("prelude has an admitted unnamed declaration");
        let (before, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        let (owner, ordinal) = &env.decl_owner[&id];
        let expected =
            StableSymbol::declaration("native-program", &[], format!("{owner}#{ordinal}"));
        assert_eq!(before[&id], expected);
        env.globals.insert("zz_new_alias_for_unnamed".into(), id);
        let (after, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        assert_eq!(after[&id], expected);
        assert_ne!(
            after[&id],
            StableSymbol::declaration("native-program", &[], "zz_new_alias_for_unnamed")
        );
    }

    /// Promise class: durable invariant. MEASURED: changing an unrelated
    /// source binding leaves every earlier emitted compiler symbol unchanged.
    /// CLAIMED: the pre-source snapshot does not rename intact programs.
    /// THE GAP: package hashes/rosters have separate targeted pins.
    #[test]
    fn unrelated_source_leaves_prelude_symbol_table_unchanged() {
        let mut env = ElabEnv::new().expect("pre-source environment");
        let (before, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        env.elaborate_file("const zz_unrelated : Nat = Zero\n")
            .expect("unrelated source declaration");
        let (after, _) = stable_symbols_for_env("native-program", &env, true).unwrap();
        for (id, symbol) in before {
            assert_eq!(after.get(&id), Some(&symbol), "compiler id {id}");
        }
    }

    /// Promise class: durable invariant. MEASURED: intentionally duplicated
    /// checked snapshot names fail at the exact typed projection guard, for
    /// declaration and unscoped constructor namespaces separately. CLAIMED:
    /// emission cannot silently merge two distinct ids through a symbol-keyed
    /// section. THE GAP: ordinary source cannot forge this snapshot; scoped
    /// families take leaves from module_state rather than this name feed.
    #[test]
    fn duplicate_declaration_and_constructor_symbols_are_typed_refusals() {
        let mut env = ElabEnv::new().expect("pre-source environment");
        let stream = env.prelude_env.stream_id;
        let option = env.prelude_env.option_id;
        env.prelude_env
            .pre_source_names
            .insert(option, Some("Stream".into()));
        match stable_symbols_for_env("native-program", &env, true) {
            Err(CompilerDriverError::DuplicateStableSymbol {
                symbol,
                first,
                second,
            }) => {
                assert_eq!(
                    symbol,
                    StableSymbol::declaration("native-program", &[], "Stream")
                );
                assert_eq!(
                    BTreeSet::from([first, second]),
                    BTreeSet::from([stream, option])
                );
            }
            other => panic!("expected declaration-identity collision: {other:?}"),
        }
        let mut env = ElabEnv::new().expect("pre-source environment");
        let none = env.prelude_env.none_id;
        let some = env.prelude_env.some_id;
        env.prelude_env
            .pre_source_names
            .insert(some, Some("None".into()));
        match stable_symbols_for_env("native-program", &env, true) {
            Err(CompilerDriverError::DuplicateStableSymbol {
                symbol,
                first,
                second,
            }) => {
                let parent = StableSymbol::declaration("native-program", &[], "Option");
                assert_eq!(symbol, StableSymbol::constructor(&parent, "None"));
                assert_eq!(
                    BTreeSet::from([first, second]),
                    BTreeSet::from([none, some])
                );
            }
            other => panic!("expected constructor-identity collision: {other:?}"),
        }
    }
}

fn package_identity(package_name: &str) -> StableSymbol {
    StableSymbol::new(SymbolNamespace::Module, vec![package_name.to_string()])
}

fn apply_manifest_target_metadata(
    manifest: &CompilerManifest,
    semantic: &mut CheckedCoreSemanticInputs,
) {
    for target in &manifest.targets {
        semantic.symbols.insert(target.symbol.clone());
        if let Some(status) = &target.lowerability {
            semantic
                .lowerability
                .insert(target.symbol.clone(), status.clone());
            if status.blocks_lowering() {
                semantic.unsupported.insert(
                    target.symbol.clone(),
                    format!("manifest target metadata blocks lowering: {status:?}").into_bytes(),
                );
            }
        }
    }
}

fn add_data_metadata(
    env: &ElabEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    example_ids: &BTreeSet<GlobalId>,
    semantic: &mut CheckedCoreSemanticInputs,
) {
    for decl in env.env.decls() {
        let Decl::Inductive(ind) = decl else {
            continue;
        };
        if example_ids.contains(&ind.id) {
            continue;
        }
        let Some(family) = symbols.get(&ind.id).cloned() else {
            continue;
        };
        semantic
            .lowerability
            .entry(family.clone())
            .or_insert(LowerabilityStatus::Supported);

        let support_origin = env.env.all_support_origin(ind.id);
        let constructors = ind
            .constructors
            .iter()
            .enumerate()
            .filter_map(|(ordinal, constructor)| {
                let symbol = symbols.get(&constructor.id).cloned()?;
                let recursive_positions: Vec<usize> = constructor
                    .args
                    .iter()
                    .enumerate()
                    .filter_map(|(position, arg)| {
                        is_recursive_constructor_arg(arg, ind.id).then_some(position)
                    })
                    .collect();
                let shapes = ken_kernel::inductive::recursive_shapes(
                    &env.env, constructor, ind.id, ind.params.len(),
                ).ok();
                let shape_positions: Option<Vec<usize>> = shapes.as_ref()
                    .map(|shapes| shapes.iter().map(|shape| shape.position).collect());
                let binder_positions = shapes.as_ref().map(|shapes| shapes.iter()
                    .filter(|shape| matches!(shape.shape, ken_kernel::inductive::RecursiveShape::Pi { .. }))
                    .map(|shape| shape.position)
                    .collect()).unwrap_or_default();
                let (lifted_ih_positions, binder_ih_positions, mut lowerability) = match shape_positions {
                    Some(shape_positions)
                        if recursive_positions.iter().all(|p| shape_positions.contains(p)) =>
                    {
                        (
                            shape_positions.into_iter().filter(|p| !recursive_positions.contains(p)).collect(),
                            binder_positions,
                            LowerabilityStatus::Supported,
                        )
                    }
                    _ => (
                        Vec::new(),
                        Vec::new(),
                        LowerabilityStatus::Unsupported {
                            reason: "kernel recursive shapes disagree with direct recursive positions".to_string(),
                        },
                    ),
                };
                let mut support_evidence = Vec::new();
                if support_origin.is_some() {
                    let evidence = ken_kernel::inductive::all_support_evidence_positions(
                        &env.env, ind.id, ordinal,
                    )
                    .ok()
                    .and_then(|positions| {
                        let fields = constructor.args.len().checked_sub(positions.len())?;
                        positions.into_iter().enumerate().map(|(k, source_position)| {
                            if source_position >= fields {
                                return None;
                            }
                            let binder = fields + k;
                            // The predicate is the last support parameter. The
                            // Direct carrier applies it to the exact source field.
                            let direct_leaf = matches!(&constructor.args[binder],
                                Term::App(f, a) if matches!(**f, Term::Var(i) if i == binder)
                                    && matches!(**a, Term::Var(j) if j == binder - 1 - source_position));
                            Some(SupportEvidence { source_position, direct_leaf })
                        }).collect::<Option<Vec<_>>>()
                    });
                    match evidence {
                        Some(evidence) => support_evidence = evidence,
                        None => lowerability = LowerabilityStatus::Unsupported {
                            reason: "kernel support evidence positions disagree with the constructor telescope".into(),
                        },
                    }
                }
                semantic
                    .lowerability
                    .entry(symbol.clone())
                    .or_insert_with(|| lowerability.clone());
                Some(ConstructorMetadata {
                    symbol,
                    argument_count: constructor.args.len(),
                    target_index_count: constructor.target_indices.len(),
                    recursive_positions,
                    lifted_ih_positions,
                    binder_ih_positions,
                    support_evidence,
                    lowerability,
                })
            })
            .collect();

        semantic.data_metadata.insert(
            family.clone(),
            DataMetadata {
                parameter_count: ind.params.len(),
                index_count: ind.indices.len(),
                constructors,
                eliminator: LowerabilityStatus::Supported,
                lowerability: LowerabilityStatus::Supported,
            },
        );
        if let Some((origin, _, _)) = support_origin {
            if let Some(origin) = symbols.get(&origin) {
                semantic.all_support_origins.insert(family, origin.clone());
            }
        }
    }
}

fn is_recursive_constructor_arg(arg: &Term, family: GlobalId) -> bool {
    match arg {
        Term::IndFormer { id, .. } => *id == family,
        Term::App(function, _) => is_recursive_constructor_arg(function, family),
        Term::Pi(_, codomain) => is_recursive_constructor_arg(codomain, family),
        _ => false,
    }
}

fn add_trusted_base_metadata(
    env: &ElabEnv,
    symbols: &BTreeMap<GlobalId, StableSymbol>,
    example_ids: &BTreeSet<GlobalId>,
    semantic: &mut CheckedCoreSemanticInputs,
) {
    for id in env.env.trusted_base() {
        if example_ids.contains(&id) {
            continue;
        }
        let Some(target) = symbols.get(&id).cloned() else {
            continue;
        };
        let assumption = StableSymbol::assumption(&target, "trusted_base");
        semantic.symbols.insert(target.clone());
        semantic.symbols.insert(assumption.clone());
        semantic.assumptions.insert(
            assumption.clone(),
            format!("trusted-base assumption for {target}").into_bytes(),
        );
        semantic.assumption_trust_metadata.insert(
            assumption.clone(),
            AssumptionTrustMetadata {
                kind: AssumptionTrustKind::Postulate,
                target: target.clone(),
                affects_runtime_meaning: true,
            },
        );
        semantic.trusted_base_delta.insert(
            target.clone(),
            format!("trusted-base {target}").into_bytes(),
        );
    }
}

fn select_targets(
    manifest: &CompilerManifest,
    package: &CheckedCorePackage,
    selector: TargetSelector,
) -> Result<Vec<SelectedTargetReport>, CompilerDriverError> {
    validate_checked_core_package(package)?;
    match selector {
        TargetSelector::StableSymbol {
            package_identity,
            symbol,
            kind,
        } => {
            require_package_identity(&package.header.package_identity, &package_identity)?;
            require_symbol_package(&manifest.package_name, &symbol)?;
            require_package_symbol(package, &symbol)?;
            Ok(vec![selected_target_report(package, symbol, kind)])
        }
        TargetSelector::Manifest => match manifest.targets.as_slice() {
            [target] => {
                if let Some(identity) = &target.package_identity {
                    require_package_identity(&package.header.package_identity, identity)?;
                }
                require_symbol_package(&manifest.package_name, &target.symbol)?;
                require_package_symbol(package, &target.symbol)?;
                Ok(vec![selected_target_report(
                    package,
                    target.symbol.clone(),
                    target.kind.clone(),
                )])
            }
            [] => Err(CompilerDriverError::MissingTarget {
                symbol: package.header.package_identity.clone(),
            }),
            many => Err(CompilerDriverError::AmbiguousManifestTarget {
                package_identity: package.header.package_identity.clone(),
                count: many.len(),
            }),
        },
    }
}

fn require_package_identity(
    expected: &StableSymbol,
    found: &StableSymbol,
) -> Result<(), CompilerDriverError> {
    if expected == found {
        Ok(())
    } else {
        Err(CompilerDriverError::MismatchedPackageIdentity {
            expected: expected.clone(),
            found: found.clone(),
        })
    }
}

fn require_symbol_package(
    expected_package: &str,
    symbol: &StableSymbol,
) -> Result<(), CompilerDriverError> {
    if symbol.components.first().map(String::as_str) == Some(expected_package) {
        Ok(())
    } else {
        Err(CompilerDriverError::TargetFromDifferentPackage {
            expected_package: expected_package.to_string(),
            symbol: symbol.clone(),
        })
    }
}

fn require_package_symbol(
    package: &CheckedCorePackage,
    symbol: &StableSymbol,
) -> Result<(), CompilerDriverError> {
    if package.artifact.semantic.declarations.contains_key(symbol) {
        Ok(())
    } else {
        Err(CompilerDriverError::MissingTarget {
            symbol: symbol.clone(),
        })
    }
}

fn selected_target_report(
    package: &CheckedCorePackage,
    symbol: StableSymbol,
    kind: CompilerTargetKind,
) -> SelectedTargetReport {
    let lowerability = package.artifact.semantic.lowerability.get(&symbol).cloned();
    let mut lanes = Vec::new();
    if kind == CompilerTargetKind::NonRuntime {
        lanes.push(UnavailableLane::new(
            "non_runtime_target",
            "selected target is package metadata/proof-only and is not a runtime target",
        ));
    }
    match &lowerability {
        Some(status) if status.blocks_lowering() => lanes.push(UnavailableLane::new(
            "unsupported_target_metadata",
            format!("checked-core lowerability blocks runtime lowering: {status:?}"),
        )),
        None => lanes.push(UnavailableLane::new(
            "missing_target_lowerability",
            "checked-core package has no lowerability metadata for the selected target",
        )),
        Some(LowerabilityStatus::Supported) => {}
        Some(_) => {}
    }
    if lanes.is_empty() {
        lanes.push(UnavailableLane::new(
            "runtime_lowering_unavailable",
            "NC10 selects targets only; runtime lowering starts in later NC work",
        ));
    }

    SelectedTargetReport {
        package_identity: package.header.package_identity.clone(),
        symbol,
        kind,
        lowerability,
        lanes,
    }
}

fn build_target_selection_report(
    package: &CheckedCorePackage,
    selected_targets: Vec<SelectedTargetReport>,
) -> TargetSelectionReport {
    let mut unsupported_lanes = BTreeMap::new();
    for target in &selected_targets {
        let lanes = target
            .lanes
            .iter()
            .filter(|lane| lane.lane != "runtime_lowering_unavailable")
            .cloned()
            .collect::<Vec<_>>();
        if !lanes.is_empty() {
            unsupported_lanes.insert(target.symbol.clone(), lanes);
        }
    }
    for symbol in package.artifact.semantic.unsupported.keys() {
        unsupported_lanes.entry(symbol.clone()).or_insert_with(|| {
            vec![UnavailableLane::new(
                "checked_core_unsupported",
                "checked-core package carries an explicit unsupported lane",
            )]
        });
    }

    let runtime_lane = selected_targets
        .iter()
        .flat_map(|target| target.lanes.iter())
        .find(|lane| lane.lane != "runtime_lowering_unavailable")
        .cloned()
        .unwrap_or_else(|| {
            UnavailableLane::new(
                "runtime_lowering_unavailable",
                "NC10 does not emit RuntimeProgram artifacts",
            )
        });

    let mut report = TargetSelectionReport {
        package_identity: package.header.package_identity.clone(),
        core_semantic_hash: package.core_semantic_hash,
        artifact_hash: package.artifact_hash,
        report_identity: 0,
        checked_core_emission: ReportFact::Emitted,
        selected_targets,
        runtime_lowering: ReportFact::Unavailable(runtime_lane),
        native_artifact: ReportFact::Unavailable(UnavailableLane::new(
            "native_artifact_unavailable",
            "NC10 stops before native artifact emission",
        )),
        validation_facts: ReportFact::Unavailable(UnavailableLane::new(
            "validation_facts_unavailable",
            "NC10 makes no NC8/NC9 validation or proof claim",
        )),
        dependency_semantic_hashes: package.artifact.semantic.dependency_semantic_hashes.clone(),
        obligations: package
            .artifact
            .semantic
            .obligations
            .keys()
            .cloned()
            .collect(),
        assumptions: package
            .artifact
            .semantic
            .assumptions
            .keys()
            .cloned()
            .collect(),
        unsupported_lanes,
        trusted_base_delta: package
            .artifact
            .semantic
            .trusted_base_delta
            .keys()
            .cloned()
            .collect(),
    };
    report.report_identity = target_report_fingerprint(&report);
    report
}

fn build_target_closures(
    package: &CheckedCorePackage,
    selected_targets: &[SelectedTargetReport],
) -> Result<Vec<TargetClosure>, CompilerDriverError> {
    build_target_closures_with_type_arguments(package, selected_targets, BodyTypeArguments::Carry)
}

fn build_target_closures_with_type_arguments(
    package: &CheckedCorePackage,
    selected_targets: &[SelectedTargetReport],
    type_arguments: BodyTypeArguments,
) -> Result<Vec<TargetClosure>, CompilerDriverError> {
    let validated = validated_checked_core_package(package)?;
    let mut index = OnDemandDependencyIndex {
        type_arguments,
        ..OnDemandDependencyIndex::new(validated)
    };
    let mut closures = Vec::with_capacity(selected_targets.len());
    for target in selected_targets {
        closures.push(build_target_closure(package, target, &mut index)?);
    }
    Ok(closures)
}

fn build_target_closure(
    package: &CheckedCorePackage,
    target: &SelectedTargetReport,
    index: &mut impl DeclarationDependencySource,
) -> Result<TargetClosure, CompilerDriverError> {
    let semantic = &package.artifact.semantic;
    validate_closure_metadata(semantic)?;
    let mut reachable_declarations = BTreeSet::from([target.symbol.clone()]);
    let mut closure_symbols = BTreeSet::from([target.symbol.clone()]);
    let mut external_symbols = BTreeSet::new();
    let mut queue = vec![target.symbol.clone()];

    while let Some(symbol) = queue.pop() {
        if let Some(dependencies) = index.dependencies(&symbol) {
            for dependency in &dependencies.runtime {
                include_closure_symbol(
                    semantic,
                    dependency.clone(),
                    &mut closure_symbols,
                    &mut reachable_declarations,
                    &mut external_symbols,
                    &mut queue,
                );
            }
            for dependency in &dependencies.semantic {
                if dependencies.runtime.contains(dependency) {
                    continue;
                }
                include_non_runtime_closure_symbol(
                    semantic,
                    dependency.clone(),
                    &mut closure_symbols,
                    &mut external_symbols,
                );
            }
        }

        for dependency in metadata_dependencies_for_symbol(semantic, &symbol) {
            include_closure_symbol(
                semantic,
                dependency,
                &mut closure_symbols,
                &mut reachable_declarations,
                &mut external_symbols,
                &mut queue,
            );
        }
    }

    let closure_semantic =
        slice_closure_semantic(semantic, &closure_symbols, &reachable_declarations);
    validate_closure_metadata(&closure_semantic)?;
    let report = build_target_closure_report(
        package,
        target,
        &closure_semantic,
        &reachable_declarations,
        &external_symbols,
    );

    Ok(TargetClosure {
        package_identity: package.header.package_identity.clone(),
        target: target.clone(),
        closure_identity: report.closure_identity,
        reachable_declarations,
        external_symbols,
        semantic: closure_semantic,
        report,
    })
}

struct DeclarationDependencies {
    runtime: BTreeSet<StableSymbol>,
    semantic: BTreeSet<StableSymbol>,
}

trait DeclarationDependencySource {
    /// None exactly when `symbol` is not a key of semantic.declarations.
    fn dependencies(&mut self, symbol: &StableSymbol) -> Option<&DeclarationDependencies>;
}

/// The package's encoded symbols, indexed for the spelling-substring test.
/// `occurring` finds exactly the symbols whose non-empty encoding occurs in
/// the input bytes, including distinct symbols with identical encodings.
struct SpellingIndex {
    anchor: Vec<u8>,
    by_length: BTreeMap<usize, BTreeMap<Vec<u8>, Vec<StableSymbol>>>,
}

impl SpellingIndex {
    fn new(encoded_symbols: &[(StableSymbol, Vec<u8>)]) -> Self {
        let mut anchor: Option<Vec<u8>> = None;
        let mut by_length = BTreeMap::<usize, BTreeMap<Vec<u8>, Vec<StableSymbol>>>::new();
        for (symbol, encoding) in encoded_symbols {
            if encoding.is_empty() {
                continue;
            }
            match &mut anchor {
                None => anchor = Some(encoding.clone()),
                Some(prefix) => {
                    let common = prefix
                        .iter()
                        .zip(encoding)
                        .take_while(|(a, b)| a == b)
                        .count();
                    prefix.truncate(common);
                }
            }
            by_length
                .entry(encoding.len())
                .or_default()
                .entry(encoding.clone())
                .or_default()
                .push(symbol.clone());
        }
        Self {
            anchor: anchor.unwrap_or_default(),
            by_length,
        }
    }

    fn occurring(&self, bytes: &[u8]) -> BTreeSet<StableSymbol> {
        let mut found = BTreeSet::new();
        for start in 0..bytes.len() {
            let tail = &bytes[start..];
            if !tail.starts_with(&self.anchor) {
                continue;
            }
            for (&length, needles) in &self.by_length {
                let Some(window) = tail.get(..length) else {
                    break; // The remaining lengths are larger.
                };
                if let Some(symbols) = needles.get(window) {
                    found.extend(symbols.iter().cloned());
                }
            }
        }
        found
    }
}

struct OnDemandDependencyIndex<'a> {
    validated: ValidatedCheckedCorePackage<'a>,
    /// Every declaration key, built once per package.
    selection: CheckedCoreBodyViewSelection,
    spelling: SpellingIndex,
    memo: BTreeMap<StableSymbol, DeclarationDependencies>,
    type_arguments: BodyTypeArguments,
}

impl<'a> OnDemandDependencyIndex<'a> {
    fn new(validated: ValidatedCheckedCorePackage<'a>) -> Self {
        let package = validated.package();
        let semantic = &package.artifact.semantic;
        let encoded_symbols = semantic
            .symbols
            .iter()
            .map(|symbol| (symbol.clone(), canonical_symbol_bytes(symbol)))
            .collect::<Vec<_>>();
        Self {
            validated,
            selection: CheckedCoreBodyViewSelection {
                package_identity: package.header.package_identity.clone(),
                package_core_semantic_hash: package.core_semantic_hash,
                package_artifact_hash: package.artifact_hash,
                // Replaced before every body-view request.
                target_symbol: package.header.package_identity.clone(),
                reachable_declarations: semantic.declarations.keys().cloned().collect(),
                external_symbols: BTreeSet::new(),
                dependency_semantic_hashes: semantic.dependency_semantic_hashes.clone(),
            },
            spelling: SpellingIndex::new(&encoded_symbols),
            memo: BTreeMap::new(),
            type_arguments: BodyTypeArguments::Carry,
        }
    }
}

impl DeclarationDependencySource for OnDemandDependencyIndex<'_> {
    fn dependencies(&mut self, symbol: &StableSymbol) -> Option<&DeclarationDependencies> {
        let bytes = self
            .validated
            .package()
            .artifact
            .semantic
            .declarations
            .get(symbol)?;
        Some(self.memo.entry(symbol.clone()).or_insert_with(|| {
            self.selection.target_symbol = symbol.clone();
            let mut spelled = self.spelling.occurring(bytes);
            spelled.remove(symbol);
            DeclarationDependencies {
                runtime: runtime_declaration_dependencies(
                    self.validated,
                    &self.selection,
                    symbol,
                    &spelled,
                    self.type_arguments,
                ),
                semantic: spelled,
            }
        }))
    }
}

fn runtime_declaration_dependencies(
    validated: ValidatedCheckedCorePackage<'_>,
    selection: &CheckedCoreBodyViewSelection,
    owner: &StableSymbol,
    spelled: &BTreeSet<StableSymbol>,
    type_arguments: BodyTypeArguments,
) -> BTreeSet<StableSymbol> {
    let view = match type_arguments {
        BodyTypeArguments::Carry => validated_declaration_body_view(validated, selection, owner),
        BodyTypeArguments::Structural => validated_declaration_body_view_with_type_arguments(
            validated,
            selection,
            owner,
            type_arguments,
        ),
    };
    match view {
        Ok(view) => {
            let mut dependencies = BTreeSet::new();
            collect_runtime_declaration_dependencies(&view.body, &mut dependencies);
            dependencies.remove(owner);
            dependencies
        }
        Err(_) => {
            // Unsupported bodies remain reportable by the established
            // entrypoint lane. Preserve the conservative dependency scan
            // for those declarations; supported bodies use the executable
            // term view so type-only names never enter runtime reachability.
            spelled.clone()
        }
    }
}

fn collect_runtime_declaration_dependencies(
    term: &CheckedCoreBodyTerm,
    dependencies: &mut BTreeSet<StableSymbol>,
) {
    match term {
        CheckedCoreBodyTerm::DirectDeclarationCall { symbol, .. } => {
            dependencies.insert(symbol.clone());
        }
        CheckedCoreBodyTerm::RecursiveDeclarationCall(view) => {
            dependencies.insert(view.symbol.clone());
        }
        CheckedCoreBodyTerm::PrimitiveApplication(view) => {
            for argument in &view.arguments {
                collect_runtime_declaration_dependencies(argument, dependencies);
            }
        }
        CheckedCoreBodyTerm::Lambda { body, .. } => {
            collect_runtime_declaration_dependencies(body, dependencies);
        }
        CheckedCoreBodyTerm::Application { function, argument } => {
            collect_runtime_declaration_dependencies(function, dependencies);
            collect_runtime_declaration_dependencies(argument, dependencies);
        }
        CheckedCoreBodyTerm::Let { value, body, .. } => {
            collect_runtime_declaration_dependencies(value, dependencies);
            collect_runtime_declaration_dependencies(body, dependencies);
        }
        CheckedCoreBodyTerm::Match(view) => {
            collect_runtime_declaration_dependencies(&view.scrutinee, dependencies);
            for branch in &view.branches {
                collect_runtime_declaration_dependencies(&branch.method, dependencies);
            }
        }
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            collect_runtime_declaration_dependencies(first, dependencies);
            collect_runtime_declaration_dependencies(second, dependencies);
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair)
        | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
            collect_runtime_declaration_dependencies(pair, dependencies);
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
            for field in &view.fields {
                if let crate::checked_core::CheckedCoreRecordSigmaFieldValue::Runtime {
                    value,
                    ..
                } = field
                {
                    collect_runtime_declaration_dependencies(value, dependencies);
                }
            }
        }
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
            collect_runtime_declaration_dependencies(&view.base, dependencies);
        }
        CheckedCoreBodyTerm::DictionaryConstruction(view) => {
            for field in &view.fields {
                if let crate::checked_core::CheckedCoreDictionaryFieldValue::Runtime {
                    value, ..
                } = field
                {
                    collect_runtime_declaration_dependencies(value, dependencies);
                }
            }
        }
        CheckedCoreBodyTerm::Variable { .. }
        | CheckedCoreBodyTerm::ChildResult { .. }
        | CheckedCoreBodyTerm::IntegerLiteral { .. }
        | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
        | CheckedCoreBodyTerm::PrimitiveLiteral(_)
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm
        | CheckedCoreBodyTerm::Unreachable => {}
    }
}

fn include_closure_symbol(
    semantic: &CheckedCoreSemanticInputs,
    symbol: StableSymbol,
    closure_symbols: &mut BTreeSet<StableSymbol>,
    reachable_declarations: &mut BTreeSet<StableSymbol>,
    external_symbols: &mut BTreeSet<StableSymbol>,
    queue: &mut Vec<StableSymbol>,
) {
    if semantic.declarations.contains_key(&symbol) {
        if reachable_declarations.insert(symbol.clone()) {
            queue.push(symbol.clone());
        }
        closure_symbols.insert(symbol);
    } else {
        if !has_semantic_entry(semantic, &symbol)
            || semantic.dependency_declaration_refs.contains_key(&symbol)
        {
            external_symbols.insert(symbol.clone());
        }
        closure_symbols.insert(symbol);
    }
}

fn include_non_runtime_closure_symbol(
    semantic: &CheckedCoreSemanticInputs,
    symbol: StableSymbol,
    closure_symbols: &mut BTreeSet<StableSymbol>,
    external_symbols: &mut BTreeSet<StableSymbol>,
) {
    if (!has_semantic_entry(semantic, &symbol) && !semantic.declarations.contains_key(&symbol))
        || semantic.dependency_declaration_refs.contains_key(&symbol)
    {
        external_symbols.insert(symbol.clone());
    }
    closure_symbols.insert(symbol);
}

fn has_semantic_entry(semantic: &CheckedCoreSemanticInputs, symbol: &StableSymbol) -> bool {
    semantic.primitive_refs.contains_key(symbol)
        || semantic.primitive_metadata.contains_key(symbol)
        || semantic.data_metadata.contains_key(symbol)
        || semantic.record_sigma_metadata.contains_key(symbol)
        || semantic.class_instance_metadata.contains_key(symbol)
        || semantic.recursion_metadata.contains_key(symbol)
        || semantic.effects_foreign_metadata.contains_key(symbol)
        || semantic.metadata.contains_key(symbol)
        || semantic.lowerability.contains_key(symbol)
        || semantic.obligation_metadata.contains_key(symbol)
        || semantic.assumption_trust_metadata.contains_key(symbol)
        || semantic.obligations.contains_key(symbol)
        || semantic.assumptions.contains_key(symbol)
        || semantic.trusted_base_delta.contains_key(symbol)
        || semantic.dependency_semantic_hashes.contains_key(symbol)
        || semantic.dependency_declaration_refs.contains_key(symbol)
        || semantic.unsupported.contains_key(symbol)
}

fn metadata_dependencies_for_symbol(
    semantic: &CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> Vec<StableSymbol> {
    let mut dependencies = Vec::new();

    if let Some(meta) = semantic.primitive_metadata.get(symbol) {
        match &meta.partiality {
            crate::checked_core::PartialityMetadata::Total => {}
            crate::checked_core::PartialityMetadata::CheckedPartial { obligation } => {
                dependencies.push(obligation.clone());
            }
            crate::checked_core::PartialityMetadata::TrustedPartial { assumption } => {
                dependencies.push(assumption.clone());
            }
        }
    }
    if let Some(meta) = semantic.data_metadata.get(symbol) {
        dependencies.extend(meta.constructors.iter().map(|ctor| ctor.symbol.clone()));
    }
    if let Some(meta) = semantic.record_sigma_metadata.get(symbol) {
        dependencies.extend(meta.fields.iter().map(|field| field.ty.clone()));
    }
    if let Some(meta) = semantic.class_instance_metadata.get(symbol) {
        dependencies.extend(meta.class_symbol.iter().cloned());
        dependencies.extend(meta.dictionary_symbol.iter().cloned());
        dependencies.extend(meta.head_symbol.iter().cloned());
    }
    if let Some(meta) = semantic.recursion_metadata.get(symbol) {
        dependencies.extend(meta.group_members.iter().cloned());
    }
    if let Some(meta) = semantic.effects_foreign_metadata.get(symbol) {
        dependencies.extend(meta.capabilities.iter().cloned());
        dependencies.extend(meta.runtime_checks.iter().cloned());
    }

    for (obligation, meta) in &semantic.obligation_metadata {
        if &meta.origin == symbol {
            dependencies.push(obligation.clone());
        }
    }
    for (assumption, meta) in &semantic.assumption_trust_metadata {
        if &meta.target == symbol {
            dependencies.push(assumption.clone());
        }
    }

    dependencies
}

fn slice_closure_semantic(
    semantic: &CheckedCoreSemanticInputs,
    closure_symbols: &BTreeSet<StableSymbol>,
    reachable_declarations: &BTreeSet<StableSymbol>,
) -> CheckedCoreSemanticInputs {
    let mut sliced = CheckedCoreSemanticInputs::default();
    sliced.symbols.extend(closure_symbols.iter().cloned());
    sliced.declarations = filter_map_by_keys(&semantic.declarations, reachable_declarations);
    sliced.omega_erasure_plans =
        filter_map_by_keys(&semantic.omega_erasure_plans, reachable_declarations);
    sliced.primitive_refs = filter_map_by_keys(&semantic.primitive_refs, closure_symbols);
    sliced.primitive_metadata = filter_map_by_keys(&semantic.primitive_metadata, closure_symbols);
    sliced.data_metadata = filter_map_by_keys(&semantic.data_metadata, closure_symbols);
    sliced.record_sigma_metadata =
        filter_map_by_keys(&semantic.record_sigma_metadata, closure_symbols);
    sliced.class_instance_metadata =
        filter_map_by_keys(&semantic.class_instance_metadata, closure_symbols);
    sliced.recursion_metadata = filter_map_by_keys(&semantic.recursion_metadata, closure_symbols);
    sliced.effects_foreign_metadata =
        filter_map_by_keys(&semantic.effects_foreign_metadata, closure_symbols);
    sliced.metadata = filter_map_by_keys(&semantic.metadata, closure_symbols);
    sliced.lowerability = filter_map_by_keys(&semantic.lowerability, closure_symbols);
    sliced.obligation_metadata = filter_map_by_keys(&semantic.obligation_metadata, closure_symbols);
    sliced.assumption_trust_metadata =
        filter_map_by_keys(&semantic.assumption_trust_metadata, closure_symbols);
    sliced.obligations = filter_map_by_keys(&semantic.obligations, closure_symbols);
    sliced.assumptions = filter_map_by_keys(&semantic.assumptions, closure_symbols);
    sliced.trusted_base_delta = filter_map_by_keys(&semantic.trusted_base_delta, closure_symbols);
    sliced.dependency_semantic_hashes = semantic.dependency_semantic_hashes.clone();
    sliced.dependency_declaration_refs =
        filter_map_by_keys(&semantic.dependency_declaration_refs, closure_symbols);
    sliced.unsupported = filter_map_by_keys(&semantic.unsupported, closure_symbols);
    sliced
        .symbols
        .extend(sliced.dependency_semantic_hashes.keys().cloned());
    sliced
        .symbols
        .extend(sliced.dependency_declaration_refs.values().cloned());
    sliced
}

fn filter_map_by_keys<T: Clone>(
    map: &BTreeMap<StableSymbol, T>,
    keys: &BTreeSet<StableSymbol>,
) -> BTreeMap<StableSymbol, T> {
    map.iter()
        .filter(|(symbol, _)| keys.contains(*symbol))
        .map(|(symbol, value)| (symbol.clone(), value.clone()))
        .collect()
}

fn validate_closure_metadata(
    semantic: &CheckedCoreSemanticInputs,
) -> Result<(), CompilerDriverError> {
    for symbol in semantic.obligations.keys() {
        if !semantic.obligation_metadata.contains_key(symbol) {
            return Err(CompilerDriverError::MissingClosureMetadata {
                section: "obligation",
                symbol: symbol.clone(),
            });
        }
    }
    for symbol in semantic.assumptions.keys() {
        if !semantic.assumption_trust_metadata.contains_key(symbol) {
            return Err(CompilerDriverError::MissingClosureMetadata {
                section: "assumption",
                symbol: symbol.clone(),
            });
        }
    }
    Ok(())
}

fn build_target_closure_report(
    package: &CheckedCorePackage,
    target: &SelectedTargetReport,
    semantic: &CheckedCoreSemanticInputs,
    reachable_declarations: &BTreeSet<StableSymbol>,
    external_symbols: &BTreeSet<StableSymbol>,
) -> TargetClosureReport {
    let mut unsupported_lanes = BTreeMap::new();

    for lane in target
        .lanes
        .iter()
        .filter(|lane| lane.lane != "runtime_lowering_unavailable")
    {
        unsupported_lanes
            .entry(target.symbol.clone())
            .or_insert_with(Vec::new)
            .push(lane.clone());
    }

    for (symbol, status) in &semantic.lowerability {
        if status.blocks_lowering() {
            unsupported_lanes
                .entry(symbol.clone())
                .or_insert_with(Vec::new)
                .push(UnavailableLane::new(
                    "non_lowerable_closure_member",
                    format!("closure member blocks runtime lowering: {status:?}"),
                ));
        }
    }

    for symbol in semantic.unsupported.keys() {
        unsupported_lanes
            .entry(symbol.clone())
            .or_insert_with(Vec::new)
            .push(UnavailableLane::new(
                "checked_core_unsupported",
                "reachable checked-core unsupported lane blocks runtime lowering",
            ));
    }

    for symbol in external_symbols {
        if let Some(dependency) = semantic.dependency_declaration_refs.get(symbol) {
            if !semantic.dependency_semantic_hashes.contains_key(dependency) {
                unsupported_lanes
                    .entry(symbol.clone())
                    .or_insert_with(Vec::new)
                    .push(UnavailableLane::new(
                        "missing_dependency_identity",
                        "imported declaration ref names a dependency without semantic hash",
                    ));
            }
        } else {
            unsupported_lanes
                .entry(symbol.clone())
                .or_insert_with(Vec::new)
                .push(UnavailableLane::new(
                    "unresolved_checked_core_symbol",
                    "closure references a stable symbol without an in-package declaration or dependency body",
                ));
        }
    }

    let mut dictionary_runtime_fields = BTreeMap::new();
    let mut dictionary_erased_fields = BTreeMap::new();
    for (symbol, meta) in &semantic.class_instance_metadata {
        if meta.kind == crate::checked_core::ClassInstanceKind::Dictionary {
            dictionary_runtime_fields.insert(symbol.clone(), meta.runtime_fields.clone());
            let erased = meta
                .field_order
                .iter()
                .filter(|field| !meta.runtime_fields.contains(*field))
                .cloned()
                .collect::<BTreeSet<_>>();
            dictionary_erased_fields.insert(symbol.clone(), erased);
        }
    }

    let runtime_lane = unsupported_lanes
        .values()
        .flat_map(|lanes| lanes.iter())
        .next()
        .cloned()
        .unwrap_or_else(|| {
            UnavailableLane::new(
                "runtime_lowering_unavailable",
                "NC11 computes checked-core target closure only; runtime lowering starts in later NC work",
            )
        });

    let mut report = TargetClosureReport {
        package_identity: package.header.package_identity.clone(),
        target_symbol: target.symbol.clone(),
        target_kind: target.kind.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        closure_semantic_hash: semantic_fingerprint(semantic),
        closure_identity: 0,
        reachable_declarations: reachable_declarations.clone(),
        external_symbols: external_symbols.clone(),
        dependency_semantic_hashes: semantic.dependency_semantic_hashes.clone(),
        imported_declaration_refs: semantic.dependency_declaration_refs.clone(),
        dictionary_runtime_fields,
        dictionary_erased_fields,
        obligations: semantic.obligations.keys().cloned().collect(),
        assumptions: semantic.assumptions.keys().cloned().collect(),
        lowerability: semantic.lowerability.clone(),
        unsupported_lanes,
        trusted_base_delta: semantic.trusted_base_delta.keys().cloned().collect(),
        runtime_lowering: ReportFact::Unavailable(runtime_lane),
    };
    report.closure_identity = target_closure_report_fingerprint(&report);
    report
}

#[cfg(test)]
fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn executable_entrypoint_fingerprint(entrypoint: &ExecutableEntrypointPackage) -> u64 {
    let mut bytes = Vec::new();
    push_str(&mut bytes, &entrypoint.package_identity.to_string());
    push_str(
        &mut bytes,
        &format!("{:016x}", entrypoint.package_core_semantic_hash),
    );
    push_str(
        &mut bytes,
        &format!("{:016x}", entrypoint.package_artifact_hash),
    );
    push_str(&mut bytes, &entrypoint.target_symbol.to_string());
    push_compiler_target_kind(&mut bytes, &entrypoint.target_kind);
    push_str(&mut bytes, &format!("{:016x}", entrypoint.closure_identity));
    push_str(
        &mut bytes,
        &format!("{:016x}", entrypoint.closure_semantic_hash),
    );
    push_entrypoint_verdict(&mut bytes, &entrypoint.closed_entry);
    push_dependency_closure(&mut bytes, &entrypoint.dependency_closure);
    for support in &entrypoint.required_runtime_support {
        push_runtime_support(&mut bytes, support);
    }
    push_argument_packaging(&mut bytes, &entrypoint.argument_packaging);
    push_result_observation(&mut bytes, &entrypoint.result_observation);
    push_trap_contract(&mut bytes, &entrypoint.trap_contract);
    push_str(
        &mut bytes,
        &format!(
            "{:016x}",
            entrypoint.report_contract.target_closure_identity
        ),
    );
    push_str(
        &mut bytes,
        &format!(
            "{:016x}",
            entrypoint.report_contract.target_closure_report_hash
        ),
    );
    push_str(&mut bytes, &entrypoint.report_contract.evidence_source);
    for (symbol, lanes) in &entrypoint.unsupported_lanes {
        push_str(&mut bytes, &symbol.to_string());
        for lane in lanes {
            push_lane(&mut bytes, lane);
        }
    }
    fingerprint(&bytes)
}

fn push_entrypoint_verdict(bytes: &mut Vec<u8>, verdict: &ExecutableEntrypointVerdict) {
    match verdict {
        ExecutableEntrypointVerdict::ClosedKenOnly => push_str(bytes, "closed_ken_only"),
        ExecutableEntrypointVerdict::Unavailable { lanes } => {
            push_str(bytes, "unavailable");
            for lane in lanes {
                push_lane(bytes, lane);
            }
        }
    }
}

fn push_dependency_closure(bytes: &mut Vec<u8>, closure: &ExecutableDependencyClosure) {
    match closure {
        ExecutableDependencyClosure::ClosedKenOnly => push_str(bytes, "closed_ken_only"),
        ExecutableDependencyClosure::ImportsUnavailable {
            external_symbols,
            imported_declaration_refs,
        } => {
            push_str(bytes, "imports_unavailable");
            for symbol in external_symbols {
                push_str(bytes, &symbol.to_string());
            }
            for (declaration, dependency) in imported_declaration_refs {
                push_str(bytes, &declaration.to_string());
                push_str(bytes, &dependency.to_string());
            }
        }
    }
}

fn push_runtime_support(bytes: &mut Vec<u8>, support: &ExecutableRuntimeSupport) {
    let tag = match support {
        ExecutableRuntimeSupport::RuntimeValues => "runtime_values",
        ExecutableRuntimeSupport::FunctionCalls => "function_calls",
        ExecutableRuntimeSupport::PrimitiveValues => "primitive_values",
        ExecutableRuntimeSupport::PrimitiveOperations => "primitive_operations",
        ExecutableRuntimeSupport::AlgebraicData => "algebraic_data",
        ExecutableRuntimeSupport::PatternMatching => "pattern_matching",
        ExecutableRuntimeSupport::RecordsSigma => "records_sigma",
        ExecutableRuntimeSupport::Dictionaries => "dictionaries",
        ExecutableRuntimeSupport::Recursion => "recursion",
        ExecutableRuntimeSupport::TrapReporting => "trap_reporting",
    };
    push_str(bytes, tag);
}

fn push_argument_packaging(bytes: &mut Vec<u8>, packaging: &ExecutableArgumentPackaging) {
    match &packaging.shape {
        ExecutableArgumentShape::ClosedNullary => push_str(bytes, "closed_nullary"),
        ExecutableArgumentShape::CheckedProgramAbi => push_str(bytes, "checked_program_abi"),
        ExecutableArgumentShape::UnsupportedRuntimeArguments { parameter_count } => {
            push_str(bytes, "unsupported_runtime_arguments");
            push_str(bytes, &parameter_count.to_string());
        }
        ExecutableArgumentShape::Unavailable { lane } => {
            push_str(bytes, "unavailable");
            push_lane(bytes, lane);
        }
    }
    push_str(bytes, &packaging.evidence_source);
}

fn push_result_observation(bytes: &mut Vec<u8>, observation: &ExecutableResultObservation) {
    match &observation.shape {
        ExecutableResultShape::RuntimeValue => push_str(bytes, "runtime_value"),
        ExecutableResultShape::Unavailable { lane } => {
            push_str(bytes, "unavailable");
            push_lane(bytes, lane);
        }
    }
    push_str(bytes, &observation.evidence_source);
}

fn push_trap_contract(bytes: &mut Vec<u8>, contract: &ExecutableTrapContract) {
    match &contract.shape {
        ExecutableTrapShape::RuntimeTrapReport => push_str(bytes, "runtime_trap_report"),
        ExecutableTrapShape::Unavailable { lane } => {
            push_str(bytes, "unavailable");
            push_lane(bytes, lane);
        }
    }
    for (symbol, lanes) in &contract.blocking_lanes {
        push_str(bytes, &symbol.to_string());
        for lane in lanes {
            push_lane(bytes, lane);
        }
    }
}

fn push_compiler_target_kind(bytes: &mut Vec<u8>, kind: &CompilerTargetKind) {
    let tag = match kind {
        CompilerTargetKind::Executable => "executable",
        CompilerTargetKind::Library => "library",
        CompilerTargetKind::NonRuntime => "non_runtime",
    };
    push_str(bytes, tag);
}

fn push_lane(bytes: &mut Vec<u8>, lane: &UnavailableLane) {
    push_str(bytes, &lane.lane);
    push_str(bytes, &lane.reason);
}

fn target_report_fingerprint(report: &TargetSelectionReport) -> u64 {
    let mut bytes = Vec::new();
    push_str(&mut bytes, &report.package_identity.to_string());
    push_str(&mut bytes, &format!("{:016x}", report.core_semantic_hash));
    push_str(&mut bytes, &format!("{:016x}", report.artifact_hash));
    push_report_fact(&mut bytes, &report.checked_core_emission);
    push_report_fact(&mut bytes, &report.runtime_lowering);
    push_report_fact(&mut bytes, &report.native_artifact);
    push_report_fact(&mut bytes, &report.validation_facts);
    for target in &report.selected_targets {
        push_str(&mut bytes, &target.package_identity.to_string());
        push_str(&mut bytes, &target.symbol.to_string());
        push_str(&mut bytes, &format!("{:?}", target.kind));
        for lane in &target.lanes {
            push_str(&mut bytes, &lane.lane);
            push_str(&mut bytes, &lane.reason);
        }
    }
    for (symbol, lanes) in &report.unsupported_lanes {
        push_str(&mut bytes, &symbol.to_string());
        for lane in lanes {
            push_str(&mut bytes, &lane.lane);
            push_str(&mut bytes, &lane.reason);
        }
    }
    for (dependency, hash) in &report.dependency_semantic_hashes {
        push_str(&mut bytes, &dependency.to_string());
        push_str(&mut bytes, hash);
    }
    for obligation in &report.obligations {
        push_str(&mut bytes, &obligation.to_string());
    }
    for assumption in &report.assumptions {
        push_str(&mut bytes, &assumption.to_string());
    }
    for trusted in &report.trusted_base_delta {
        push_str(&mut bytes, &trusted.to_string());
    }
    fingerprint(&bytes)
}

fn target_closure_report_fingerprint(report: &TargetClosureReport) -> u64 {
    let mut bytes = Vec::new();
    push_str(&mut bytes, &report.package_identity.to_string());
    push_str(&mut bytes, &report.target_symbol.to_string());
    push_str(&mut bytes, &format!("{:?}", report.target_kind));
    push_str(
        &mut bytes,
        &format!("{:016x}", report.package_core_semantic_hash),
    );
    push_str(
        &mut bytes,
        &format!("{:016x}", report.package_artifact_hash),
    );
    push_str(
        &mut bytes,
        &format!("{:016x}", report.closure_semantic_hash),
    );
    push_report_fact(&mut bytes, &report.runtime_lowering);
    for symbol in &report.reachable_declarations {
        push_str(&mut bytes, &symbol.to_string());
    }
    for symbol in &report.external_symbols {
        push_str(&mut bytes, &symbol.to_string());
    }
    for (dependency, hash) in &report.dependency_semantic_hashes {
        push_str(&mut bytes, &dependency.to_string());
        push_str(&mut bytes, hash);
    }
    for (declaration, dependency) in &report.imported_declaration_refs {
        push_str(&mut bytes, &declaration.to_string());
        push_str(&mut bytes, &dependency.to_string());
    }
    for (dictionary, fields) in &report.dictionary_runtime_fields {
        push_str(&mut bytes, &dictionary.to_string());
        for field in fields {
            push_str(&mut bytes, field);
        }
    }
    for (dictionary, fields) in &report.dictionary_erased_fields {
        push_str(&mut bytes, &dictionary.to_string());
        for field in fields {
            push_str(&mut bytes, field);
        }
    }
    for obligation in &report.obligations {
        push_str(&mut bytes, &obligation.to_string());
    }
    for assumption in &report.assumptions {
        push_str(&mut bytes, &assumption.to_string());
    }
    for (symbol, status) in &report.lowerability {
        push_str(&mut bytes, &symbol.to_string());
        push_str(&mut bytes, &format!("{status:?}"));
    }
    for (symbol, lanes) in &report.unsupported_lanes {
        push_str(&mut bytes, &symbol.to_string());
        for lane in lanes {
            push_str(&mut bytes, &lane.lane);
            push_str(&mut bytes, &lane.reason);
        }
    }
    for trusted in &report.trusted_base_delta {
        push_str(&mut bytes, &trusted.to_string());
    }
    fingerprint(&bytes)
}

fn push_report_fact(bytes: &mut Vec<u8>, fact: &ReportFact) {
    match fact {
        ReportFact::Emitted => push_str(bytes, "emitted"),
        ReportFact::Unavailable(lane) => {
            push_str(bytes, "unavailable");
            push_str(bytes, &lane.lane);
            push_str(bytes, &lane.reason);
        }
    }
}

fn push_str(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
fn native_fixture_roots() -> Vec<std::path::PathBuf> {
    vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

#[cfg(test)]
fn native_fixture_source(name: &str, source: &str, imports: &str) -> CompilerSource {
    let (header, body) = source
        .split_once('\n')
        .expect("native fixture has a header");
    assert!(header.starts_with("program capabilities "));
    CompilerSource::new(name, format!("{header}\n{imports}{body}"))
        .with_roots(native_fixture_roots())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checked_core::{
        emit_checked_core_package, CheckedCoreArtifactInputs, ClassInstanceKind,
        ClassInstanceMetadata, ObligationMetadata, ObligationStatus,
    };
    use crate::erasure::erase_checked_core_package_for_target;

    /// Durable invariant. MEASURED: set membership for checked declarations
    /// varying codomain, transparency and recursion independently. CLAIMED:
    /// the native body fold set contains only acyclic transparent sort-valued
    /// definitions. THE GAP: this tests the producer; use of the set at the
    /// native body call is covered by the native-build cost control.
    #[test]
    fn native_body_type_level_folds_exclude_recursive_and_value_declarations() {
        use ken_kernel::{declare_def, declare_postulate, declare_recursive_group, Level};

        let mut elab = ElabEnv::new().expect("checked prelude");
        let nat_id = elab.prelude_env.nat_id;
        let nat = Term::indformer(nat_id, vec![]);
        let env = &mut elab.env;
        let type_0 = Term::Type(Level::zero());
        let omega_0 = Term::Omega(Level::zero());
        let prelude_folds = native_body_type_level_folds(env);
        let type_family = declare_def(
            env,
            vec![],
            Term::pi(nat.clone(), Term::pi(nat.clone(), type_0.clone())),
            Term::lam(nat.clone(), Term::lam(nat.clone(), nat.clone())),
        )
        .expect("acyclic Type-valued definition under two binders");
        let proposition = declare_postulate(env, "P".into(), vec![], omega_0.clone())
            .expect("opaque Omega-valued control");
        let omega_family = declare_def(
            env,
            vec![],
            Term::pi(nat.clone(), omega_0),
            Term::lam(nat.clone(), Term::const_(proposition, vec![])),
        )
        .expect("acyclic Omega-valued definition");
        let value = declare_def(
            env,
            vec![],
            Term::pi(nat.clone(), nat.clone()),
            Term::lam(nat.clone(), Term::var(0)),
        )
        .expect("acyclic value function");
        let sort_alias = declare_def(env, vec![], Term::Type(Level::zero().suc()), type_0.clone())
            .expect("acyclic sort alias");
        let alias_typed = declare_def(env, vec![], Term::const_(sort_alias, vec![]), nat.clone())
            .expect("definition whose codomain unfolds to Type but is not syntactically Type");
        let recursive = declare_recursive_group(
            env,
            vec![(vec![], Term::pi(nat.clone(), type_0.clone()))],
            |ids| {
                // Family Zero = Nat; Family (Suc n) = Family n.
                let motive = Term::Ascript(
                    Box::new(Term::lam(nat.clone(), type_0.clone())),
                    Box::new(Term::pi(nat.clone(), Term::Type(Level::zero().suc()))),
                );
                let step = Term::lam(
                    nat.clone(),
                    Term::lam(
                        type_0.clone(),
                        Term::app(Term::const_(ids[0], vec![]), Term::var(1)),
                    ),
                );
                vec![Term::lam(
                    nat.clone(),
                    Term::Elim {
                        fam: nat_id,
                        level_args: vec![],
                        params: vec![],
                        motive: Box::new(motive),
                        methods: vec![nat.clone(), step],
                        indices: vec![],
                        scrut: Box::new(Term::var(0)),
                    },
                )]
            },
        )
        .expect("SCT admits the structurally decreasing Type-valued family")[0];
        assert!(env.is_recursive_transparent(recursive));

        let folds = native_body_type_level_folds(env);
        assert!(!folds.contains(&recursive), "recursive Type-valued family");
        assert!(!folds.contains(&value), "non-sort-valued function");
        assert!(!folds.contains(&proposition), "opaque proposition");
        assert!(
            !folds.contains(&alias_typed),
            "codomain is syntactically a constant"
        );
        let expected = prelude_folds
            .into_iter()
            .chain([type_family, omega_family, sort_alias]);
        assert_eq!(folds, expected.collect());
    }

    /// SOURCE: docs/program/issues/RT-NATIVE-PLANNER-REPEATED-WORK.md, AC-1 and
    /// deliverable 2. No spec section states a compiler's cost.
    /// Durable invariant. MEASURED: preparing a program with matches over host
    /// computations normalizes fewer method types than the methods have
    /// binders. CLAIMED: a binder costs no normalization of the rest
    /// of its method's type. GAP: that the domains taken out of the one normal
    /// form are the ones each binder had before is shown by equal object files,
    /// not here.
    #[test]
    fn a_method_type_is_normalized_once_for_all_its_binders() {
        let source = include_str!(
            "../../ken-cli/tests/fixtures/native_closure_argument_nested_bracket/direct_console_write.ken"
        );
        let counts = || (METHOD_BINDERS.with(std::cell::Cell::get), METHOD_TYPES.with(std::cell::Cell::get));
        let before = counts();
        prepare_native_program_sources(
            "method-types",
            vec![CompilerSource::new("src/main.ken", source).with_roots(native_fixture_roots())],
        )
        .expect("the program prepares");
        let after = counts();
        let (binders, types) = (after.0 - before.0, after.1 - before.1);
        assert!(types > 0, "a computational method is prepared on this thread");
        assert!(types < binders, "{binders} binders of methods, {types} normal types");
    }

    /// Durable invariant. MEASURED: the checked body of `first` carries `f a`
    /// into catalog `nth` with its canonical bytes intact and leaves `xs` as
    /// a value. CLAIMED: a variable-headed type application is carried, not
    /// evaluated. GAP: native/interpreter exit parity on this fixture cannot
    /// distinguish a runtime application of the placeholder from a carried
    /// type argument.
    #[test]
    fn variable_headed_type_argument_is_carried_in_checked_body() {
        use crate::checked_core::checked_core_declaration_body_view;

        const PACKAGE: &str = "polyind_family";
        let source = include_str!("../tests/fixtures/polyind_x4_family_param.ken");
        let prepared = prepare_native_program_sources(
            PACKAGE,
            vec![CompilerSource::new("src/main.ken", source).with_roots(native_fixture_roots())],
        )
        .expect("prepare the real native package with the catalog closure");
        let first = StableSymbol::declaration(PACKAGE, &[], "first");
        // Main normalizes independently. Select the original polymorphic
        // declaration, not an instantiated copy from main's closure.
        let closures = compute_target_closures(
            &CompilerManifest::new(PACKAGE, Vec::new()),
            &prepared.package,
            TargetSelector::StableSymbol {
                package_identity: prepared.package.header.package_identity.clone(),
                symbol: first.clone(),
                kind: CompilerTargetKind::Library,
            },
        )
        .expect("select the unspecialized first");
        let [closure] = closures.as_slice() else {
            panic!("expected one closure for first");
        };
        let selection = body_view_selection_for_closure(&prepared.package, closure);
        let view = checked_core_declaration_body_view(&prepared.package, &selection, &first)
            .expect("checked body of first");
        let mut body = &view.body;
        for _ in 0..3 {
            let CheckedCoreBodyTerm::Lambda { body: inner, .. } = body else {
                panic!("expected binders f, a and xs in first: {body:?}");
            };
            body = inner;
        }
        let CheckedCoreBodyTerm::Application { function, argument } = body else {
            panic!("expected nth (f a) Zero xs: {body:?}");
        };
        assert!(
            matches!(
                **argument,
                CheckedCoreBodyTerm::Variable {
                    de_bruijn_index: 0,
                    ..
                }
            ),
            "{argument:?}"
        );
        let CheckedCoreBodyTerm::Application { function, .. } = &**function else {
            panic!("expected nth (f a) Zero: {function:?}");
        };
        let CheckedCoreBodyTerm::Application { function, argument } = &**function else {
            panic!("expected nth (f a): {function:?}");
        };
        let callee = match &**function {
            CheckedCoreBodyTerm::DirectDeclarationCall { symbol, .. } => symbol,
            CheckedCoreBodyTerm::RecursiveDeclarationCall(call) => &call.symbol,
            other => panic!("expected catalog nth: {other:?}"),
        };
        let nth = StableSymbol::declaration(PACKAGE, &["Data", "Collections", "Derived"], "nth");
        assert_eq!(callee, &nth);
        let CheckedCoreBodyTerm::CarriedTypeArgument { term } = &**argument else {
            panic!("nth's f a argument must be carried: {argument:?}");
        };
        let f_a = Term::app(Term::var(2), Term::var(1));
        assert_eq!(
            *term,
            canonical_term_bytes(&f_a, &StableSymbolTable::new()).unwrap()
        );
    }

    /// Promise class: durable invariant. MEASURED: one closed source with a
    /// symbolic recursive call inside a Vis operation's discarded payload
    /// exports at stated 16 MiB on rooted and rootless source routes.
    /// CLAIMED: reading a checked operation head never forces that payload.
    /// THE GAP: this pins a direct L5 head on both routes and the rooted InL
    /// pipe head; existing B1/PX8 rows cover other arms and obligations.
    #[test]
    fn rooted_and_rootless_recursive_payload_keep_exact_operation_heads() {
        const PACKAGE: &str = "head_decode";
        const SOURCE: &str = r#"
            data LocalOp = Ping Nat | Pong
            fn response (_op : LocalOp) : Type = Unit
            fn descend (n : Nat) : Nat =
              match n { Zero |-> Zero; Suc k |-> descend k }
            proc target (n : Nat)
              : ITree LocalOp response Unit visits [Local] =
              ITree.Vis LocalOp response Unit (Ping (descend n))
                (\_response. ITree.Ret LocalOp response Unit MkUnit)
        "#;
        // Fixed by AC-1 as an instrument: unlike the ambient runner's stack,
        // this stated 16 MiB bound distinguishes finite head reduction from
        // the full-normalization overflow in AC-2. Builder::stack_size takes
        // precedence over an inherited RUST_MIN_STACK for this thread.
        const DECODE_STACK_BYTES: usize = 16 * 1024 * 1024;

        // The sole source operation is Ping. Pong is declared but never
        // performed, and the recursive Nat payload is not an operation.
        let family = StableSymbol::declaration(PACKAGE, &[], "LocalOp");
        let expected = BTreeSet::from([CheckedPerformNodeV1::L5 {
            family_symbol: family.clone(),
            operation_symbol: StableSymbol::constructor(&family, "Ping"),
        }]);
        std::thread::Builder::new()
            .name("checked-operation-head-decode".into())
            .stack_size(DECODE_STACK_BYTES)
            .spawn(move || {
                let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/packages");
                for (route, source) in [
                    (
                        "rooted default",
                        CompilerSource::new("recursive-payload.ken", SOURCE)
                            .with_roots(vec![root.clone()]),
                    ),
                    (
                        "rootless default",
                        CompilerSource::new("recursive-payload.ken", SOURCE),
                    ),
                ] {
                    let denotation = compile_checked_target_denotation(PACKAGE, source, "target")
                        .unwrap_or_else(|error| panic!("{route} export failed: {error:?}"));
                    assert_eq!(
                        denotation.perform_nodes, expected,
                        "{route} operation identities"
                    );
                }

                // The landed Process fixture reaches the same defect through
                // InL (PrivateResourceStreamWrite ...) and a recursive span
                // projection. Its imports require catalog roots; the separate
                // import-free L5 source above probes both dispatch routes with
                // textually identical source.
                const PIPE: &str = include_str!(
                    "../../ken-cli/tests/fixtures/lang_process_child_pipe_write_home.ken"
                );
                let pipe = compile_checked_target_denotation(
                    PACKAGE,
                    CompilerSource::new("pipe-write.ken", PIPE).with_roots(vec![root]),
                    "main",
                )
                .expect("rooted Strict pipe-write fixture exports at stated stack");
                let fs_family = StableSymbol::declaration(PACKAGE, &[], "FSOp");
                let pipe_operations = [
                    ken_host::HostOpV1::BufferAllocate,
                    ken_host::HostOpV1::ResourceRelease,
                    ken_host::HostOpV1::ProcessPlanOpen,
                    ken_host::HostOpV1::ProcessPlanPush,
                    ken_host::HostOpV1::ProcessSpawn,
                    ken_host::HostOpV1::ProcessTakePipe,
                    ken_host::HostOpV1::ProcessWait,
                    ken_host::HostOpV1::ResourceStreamRead,
                    ken_host::HostOpV1::ResourceStreamWrite,
                ];
                let expected_pipe = pipe_operations
                    .into_iter()
                    .map(|operation| CheckedPerformNodeV1::Host {
                        family_symbol: fs_family.clone(),
                        operation,
                    })
                    .collect::<BTreeSet<_>>();
                assert_eq!(
                    pipe.perform_nodes, expected_pipe,
                    "rooted pipe operation identities"
                );
            })
            .expect("spawn stated-stack denotation export")
            .join()
            .expect("denotation export thread completed");
    }

    /// Promise class: durable checked-ID-to-host-op validation. The negative
    /// map changes the actual private finalizer entry, not the identity used
    /// to extract a normalized region; missing and wrong mappings both refuse.
    #[test]
    fn bracket_finalizer_host_mapping_refuses_wrong_or_absent_operation() {
        let bracket = StableSymbol::new(
            SymbolNamespace::Declaration,
            vec!["prelude".to_string(), "PrivateBracketRelease".to_string()],
        );
        let mut operations = BTreeMap::new();
        operations.insert(bracket.clone(), ken_host::HostOpV1::ResourceRelease);
        validate_bracket_release_host_operation(&bracket, &operations)
            .expect("the actual release operation is admitted");
        operations.insert(bracket.clone(), ken_host::HostOpV1::ConsoleWrite);
        assert!(matches!(
            validate_bracket_release_host_operation(&bracket, &operations),
            Err(CompilerDriverError::InvalidBracketReleaseHostOperation {
                found: Some(ken_host::HostOpV1::ConsoleWrite)
            })
        ));
        operations.remove(&bracket);
        assert!(matches!(
            validate_bracket_release_host_operation(&bracket, &operations),
            Err(CompilerDriverError::InvalidBracketReleaseHostOperation { found: None })
        ));
    }

    /// Promise class: durable invariant. MEASURED: an unscoped kernel
    /// declaration makes stable-symbol projection fail with its exact ID.
    /// CLAIMED: a newly reachable unnamed declaration cannot silently fall
    /// back to producer-local allocation. THE GAP: the kernel environment is
    /// public to direct clients; this row proves refusal at the emitter seam.
    #[test]
    fn stable_symbol_projection_refuses_an_unowned_declaration() {
        let mut env = ElabEnv::new().expect("prelude");
        stable_symbols_for_env("unowned_control", &env, false).expect("owned prelude");
        let raw = ken_kernel::declare_postulate(
            &mut env.env,
            "unscoped".into(),
            vec![],
            ken_kernel::Term::omega(ken_kernel::Level::Zero),
        )
        .expect("unowned control declaration");
        let error = stable_symbols_for_env("unowned_control", &env, false)
            .expect_err("an unnamed declaration without an owner must refuse");
        assert!(matches!(error, CompilerDriverError::MissingStableSymbol { id } if id == raw));
    }

    /// Promise class: durable invariant (`46` §3.2). MEASURED: two checked
    /// owners presenting the same package obligation key refuse at the one
    /// emitter insertion point, even when their goal and symbol agree.
    /// CLAIMED: no owned obligation is silently displaced in the semantic map.
    /// THE GAP: source-level collisions are independently exercised by the
    /// package witness suite; this private test reaches the otherwise
    /// unreachable same-stable-symbol collision arm of the shared emitter.
    #[test]
    fn obligation_metadata_refuses_duplicate_stable_owner_and_same_goal() {
        use crate::extract::{ObligationId, Provenance};

        let first = GlobalId(901);
        let second = GlobalId(902);
        let owner = StableSymbol::declaration("duplicate_probe", &[], "x");
        let triple = ObligationTriple {
            id: ObligationId("x.requires.0".into()),
            hole_id: GlobalId(903),
            context: vec![],
            phi: Term::IntLit(1.into()),
            goal_closed: Term::IntLit(1.into()),
            provenance: Provenance {
                kind: ProvKind::CallRequires,
                span: crate::error::Span::zero(),
            },
        };
        let table = StableSymbolTable::new();
        for later in [second, first] {
            let symbols = BTreeMap::from([(first, owner.clone()), (later, owner.clone())]);
            let rows = vec![
                (first, "requires.0".to_string(), triple.clone()),
                (later, "requires.0".to_string(), triple.clone()),
            ];
            let mut semantic = CheckedCoreSemanticInputs::default();
            let error = add_obligation_metadata(
                &rows,
                &symbols,
                &table,
                &table,
                &BTreeSet::new(),
                &|_, _| panic!("closed goal needs no external symbol"),
                &|_| false,
                &mut semantic,
            )
            .expect_err("a second owner must not replace the first goal");
            let obligation = StableSymbol::obligation("x.requires.0");
            assert!(matches!(
                error,
                CompilerDriverError::DuplicateObligationId {
                    obligation: found,
                    first_owner,
                    second_owner,
                } if found == obligation && first_owner == owner && second_owner == owner
            ));
            assert_eq!(semantic.obligations.len(), 1);
            assert_eq!(semantic.obligation_metadata[&obligation].origin, owner);
        }
    }

    // K2 emitter controls use the same source shapes as the package-refusal
    // integration suite. The package route loads PRE and A; only the B
    // declarations use the legal session-reentry route before private emission.
    const K2_PRE: &str = "class Pick carrier { sel : carrier -> Int }\nconst need1 : Int requires Equal Int 0 1 = 0\nconst need2 : Int requires Equal Int 0 2 = 0\nconst k : Nat = Zero\n";
    const K2_INSTANCE_A: &str =
        "data Foo : Type where { MkOld : Foo }\ninstance Pick Foo { sel = \\x. need1 }\n";
    const K2_INSTANCE_B: &str =
        "data Foo : Type where { MkNew : Foo }\ninstance Pick Foo { sel = \\x. need2 }\n";
    const K2_USER_A: &str = "const x : Int = need1\nconst y : Int = x\n";
    const K2_USER_B: &str = "const x : Int = need2\n";
    const K2_CLASS_A: &str =
        "data Foo : Type where { MkFoo : Foo }\ninstance Pick Foo { sel = \\x. need1 }\n";
    const K2_CLASS_B: &str =
        "class Pick carrier { sel : carrier -> Int }\ninstance Pick Foo { sel = \\x. need2 }\n";
    const K2_PACKAGE: &str = "verify_shadowed_obligation_owner";

    fn k2_symbol(name: &str) -> StableSymbol {
        StableSymbol::declaration(K2_PACKAGE, &[], name)
    }

    fn k2_emitter_after_session_rebind(
        first: &str,
        second: &str,
    ) -> Result<CheckedCorePackage, ElabError> {
        let mut env = ElabEnv::new().expect("checked prelude");
        let mut results = env.elaborate_file_v1(K2_PRE).expect("package PRE admits");
        results.extend(
            env.elaborate_file_v1(first)
                .expect("package first file admits"),
        );
        for declaration in second.lines().filter(|line| !line.is_empty()) {
            results.extend(env.elaborate_session_decl_results_v1(declaration)?);
        }
        let admitted = results
            .iter()
            .map(|result| result.def_id)
            .collect::<Vec<_>>();
        let obligations = PackageObligations::of(&results, &[]);
        Ok(emit_package_from_env(
            &CompilerManifest::new(K2_PACKAGE, vec![]),
            &[],
            &env,
            &admitted,
            &obligations,
            &BTreeSet::new(),
            None,
        )
        .expect("the legal two-owner session state must emit without losing a premise"))
    }

    // Build an independent canonical goal fragment, not one looked up from
    // the emitted obligation whose coverage this test must measure.
    fn k2_predicate_fragment(value: i64) -> Vec<u8> {
        let env = ElabEnv::new().expect("checked Int and Equal prelude");
        let mut table = StableSymbolTable::new();
        for name in ["Int", "Equal"] {
            table.insert_global(env.globals[name], k2_symbol(name));
        }
        let goal = Term::app(
            Term::app(
                Term::app(
                    Term::const_(env.globals["Equal"], vec![]),
                    Term::const_(env.globals["Int"], vec![]),
                ),
                Term::IntLit(0.into()),
            ),
            Term::IntLit(value.into()),
        );
        canonical_term_bytes(&goal, &table).expect("hand-built checked predicate")
    }

    fn k2_goal_contains(haystack: &[u8], fragment: &[u8]) -> bool {
        haystack
            .windows(fragment.len())
            .any(|entry| entry == fragment)
    }

    fn k2_assert_two_owners(package: &CheckedCorePackage, name: &str, old: i64, new: i64) {
        let semantic = &package.artifact.semantic;
        let original = format!("{name}#1");
        let expected: BTreeSet<_> = [
            StableSymbol::obligation(format!("{original}.requires.0")),
            StableSymbol::obligation(format!("{name}.requires.0")),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            semantic
                .obligations
                .keys()
                .cloned()
                .collect::<BTreeSet<_>>(),
            expected
        );
        assert_eq!(
            semantic
                .obligation_metadata
                .keys()
                .cloned()
                .collect::<BTreeSet<_>>(),
            expected
        );
        for (owner, value, other) in [(original.as_str(), old, new), (name, new, old)] {
            let id = StableSymbol::obligation(format!("{owner}.requires.0"));
            let goal = &semantic.obligations[&id];
            assert!(
                k2_goal_contains(goal, &k2_predicate_fragment(value)),
                "{id} must retain Equal Int 0 {value}"
            );
            assert!(
                !k2_goal_contains(goal, &k2_predicate_fragment(other)),
                "{id} must not carry Equal Int 0 {other}"
            );
            assert_eq!(semantic.obligation_metadata[&id].origin, k2_symbol(owner));
        }
    }

    fn k2_assert_retained_reference(package: &CheckedCorePackage, user: &str, owner: &str) {
        let body = &package.artifact.semantic.declarations[&k2_symbol(user)];
        assert!(
            k2_goal_contains(body, &canonical_symbol_bytes(&k2_symbol(owner))),
            "{user} must retain the checked owner {owner}"
        );
    }

    /// Promise class: durable invariant (22 §1, 46 §3.2). MEASURED: both
    /// file orders admitted through package then session retain distinct
    /// instance-owner obligation ids, goal fragments and matching origins.
    /// CLAIMED: re-entry cannot collapse an earlier checked owner's premise.
    /// THE GAP: only the test-only private emitter, not production package
    /// compilation, reaches this legal two-owner environment.
    #[test]
    fn session_rebound_instances_keep_both_emitted_premises_in_both_orders() {
        let ab = k2_emitter_after_session_rebind(K2_INSTANCE_A, K2_INSTANCE_B)
            .expect("session can re-enter the second instance source");
        let ba = k2_emitter_after_session_rebind(K2_INSTANCE_B, K2_INSTANCE_A)
            .expect("session can re-enter the first instance source");
        k2_assert_two_owners(&ab, "Pick_instance_Foo", 1, 2);
        k2_assert_two_owners(&ba, "Pick_instance_Foo", 2, 1);
    }

    /// Promise class: durable invariant (22 §1, 46 §3.2). MEASURED: `z`
    /// retains the first instance's checked reference and both source goals
    /// survive the second session declaration. CLAIMED: a later re-entry
    /// cannot erase a retained dictionary premise. THE GAP: this does not
    /// execute `z`; it inspects the kernel-checked emission.
    #[test]
    fn session_retained_dictionary_use_keeps_first_premise() {
        let first = format!("{K2_INSTANCE_A}const z : Int where Pick Foo = d.sel MkOld\n");
        let package = k2_emitter_after_session_rebind(&first, K2_INSTANCE_B)
            .expect("session can re-enter a dictionary source");
        k2_assert_retained_reference(&package, "z", "Pick_instance_Foo#1");
        k2_assert_two_owners(&package, "Pick_instance_Foo", 1, 2);
    }

    /// Promise class: durable invariant (22 §1, 46 §3.2). MEASURED: `y`
    /// retains the first `x` while both source obligations keep separate
    /// goals, ids and origins. CLAIMED: checked owner identity survives a
    /// lawful session re-entry. THE GAP: package compilation refuses this
    /// same two-file spelling, as the integration test separately pins.
    #[test]
    fn session_retained_user_shadow_keeps_both_premises() {
        let package = k2_emitter_after_session_rebind(K2_USER_A, K2_USER_B)
            .expect("session can re-enter a user-declared owner");
        k2_assert_retained_reference(&package, "y", "x#1");
        k2_assert_two_owners(&package, "x", 1, 2);
    }

    /// Promise class: durable invariant (22 §1, 46 §3.2). MEASURED: when
    /// class re-entry is legal, the two checked instance owners retain their
    /// own goals, ids and origins. CLAIMED: class shadowing cannot displace
    /// an older instance premise. THE GAP: a session refusal is pinned as
    /// its own diagnostic instead of fabricating a two-owner state.
    #[test]
    fn session_rebound_class_keeps_both_instance_premises_if_admitted() {
        let package = k2_emitter_after_session_rebind(K2_CLASS_A, K2_CLASS_B)
            .expect("session class re-entry admits the fixture");
        k2_assert_two_owners(&package, "Pick_instance_Foo", 1, 2);
    }

    const CALLER_OPEN_SOURCE: &str = r#"program capabilities FS ReadOnly
const ac0_need : String requires Equal Int 0 0 = "ac0-run"
const ac0_use : String = ac0_need
proc main
      (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  host_program ReadOnly (print_line ac0_use)
"#;

    const CALLER_REFINEMENT_SOURCE: &str = r#"program capabilities FS ReadOnly
const ac0_use : String = ("ac0-run" : { text : String | Equal Int 0 1 })
proc main
      (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  host_program ReadOnly (print_line ac0_use)
"#;

    const CALLER_NONE_SOURCE: &str = r#"program capabilities FS ReadOnly
const ac0_use : String = "ac0-run"
proc main
      (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  host_program ReadOnly (print_line ac0_use)
"#;

    const CALLER_DISCHARGED_SOURCE: &str = r#"program capabilities FS ReadOnly
const ac0_need : String requires Equal Int 0 0 = "ac0-run"
fn ac0_use (p : Top) : String = ac0_need
proc main
      (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  host_program ReadOnly (print_line (ac0_use Proved))
"#;

    fn assert_one_unknown_obligation(
        package_name: &str,
        package: &CheckedCorePackage,
        report: &TargetSelectionReport,
        id_prefix: &str,
        owner_name: &str,
    ) {
        let matching = report
            .obligations
            .iter()
            .filter(|symbol| {
                symbol.namespace == SymbolNamespace::Obligation
                    && symbol
                        .components
                        .first()
                        .is_some_and(|id| id.starts_with(id_prefix))
            })
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1, "obligations: {:?}", report.obligations);
        assert_eq!(report.obligations.len(), 1);
        let obligation = matching[0];
        let semantic = &package.artifact.semantic;
        assert_eq!(semantic.obligations.len(), 1);
        assert_eq!(semantic.obligation_metadata.len(), 1);
        let metadata = semantic
            .obligation_metadata
            .get(obligation)
            .expect("open obligation metadata");
        assert_eq!(metadata.status, ObligationStatus::Unknown);
        assert_eq!(
            metadata.origin,
            StableSymbol::declaration(package_name, &[], owner_name)
        );
        assert!(metadata.affects_runtime_meaning);
        assert!(semantic.obligations.contains_key(obligation));
    }

    fn assert_one_unknown_requires(
        package_name: &str,
        package: &CheckedCorePackage,
        report: &TargetSelectionReport,
    ) {
        assert_one_unknown_obligation(
            package_name,
            package,
            report,
            "ac0_use.requires.",
            "ac0_use",
        );
    }

    fn report_for_denotation(
        package_name: &str,
        denotation: &CheckedTargetDenotationV1,
    ) -> TargetSelectionReport {
        let manifest = manifest(package_name);
        let selected = select_targets(
            &manifest,
            &denotation.package,
            selector(package_name, main_symbol(package_name)),
        )
        .expect("denotation target is selected");
        build_target_selection_report(&denotation.package, selected)
    }

    /// Promise class: durable invariant.
    /// MEASURED: the package route succeeds with one `Unknown` obligation-map
    /// entry owned by the declaration containing the open call.
    /// THE GAP: success alone would also permit an empty obligation map.
    #[test]
    fn package_route_reports_open_requires_and_succeeds() {
        let package_name = "caller_reporting_open_package";
        let output = compile_ken_source(
            package_name,
            native_fixture_source(
                "src/main.ken",
                CALLER_OPEN_SOURCE,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            ),
            selector(package_name, main_symbol(package_name)),
        )
        .expect("package driver compiles an open obligation");
        assert_one_unknown_requires(package_name, &output.package, &output.report);
    }

    /// Promise class: durable invariant.
    /// MEASURED: the denotation route and its carried package retain one open
    /// obligation while returning success. THE GAP: checking `Ok` alone would
    /// not detect a dropped package report.
    #[test]
    fn denotation_route_reports_open_requires_and_succeeds() {
        let package_name = "caller_reporting_open_denotation";
        let denotation = compile_checked_target_denotation(
            package_name,
            native_fixture_source(
                "src/main.ken",
                CALLER_OPEN_SOURCE,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            ),
            "main",
        )
        .expect("denotation driver keeps flagged success");
        let report = report_for_denotation(package_name, &denotation);
        assert_one_unknown_requires(package_name, &denotation.package, &report);
    }

    /// Promise class: durable invariant.
    /// MEASURED: a source-level refinement introduction produces one package
    /// obligation with `Unknown` status and the introducing declaration as its
    /// origin. CLAIMED: open refinement obligations are not promoted to tested.
    /// THE GAP: this package-route row does not cover every other caller route.
    #[test]
    fn package_route_reports_unknown_refinement_introduction() {
        let package_name = "caller_reporting_refinement_introduction";
        let output = compile_ken_source(
            package_name,
            native_fixture_source(
                "src/main.ken",
                CALLER_REFINEMENT_SOURCE,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            ),
            selector(package_name, main_symbol(package_name)),
        )
        .expect("package driver compiles an open refinement introduction");
        assert_one_unknown_obligation(
            package_name,
            &output.package,
            &output.report,
            "ac0_use.refinement.",
            "ac0_use",
        );
    }

    /// Promise class: durable invariant.
    /// MEASURED: native preparation succeeds with one obligation-map entry and
    /// one rendered report line. THE GAP: a successful artifact preparation
    /// could otherwise omit the hole.
    #[test]
    fn native_route_reports_open_requires_and_succeeds() {
        let package_name = "caller_reporting_open_native";
        let preparation = prepare_native_program_sources(
            package_name,
            vec![native_fixture_source(
                "src/main.ken",
                CALLER_OPEN_SOURCE,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            )],
        )
        .expect("native preparation accepts open obligations");
        let report =
            build_target_selection_report(&preparation.package, preparation.selected.clone());
        assert_one_unknown_requires(package_name, &preparation.package, &report);
        let rendered = preparation.open_obligation_reports();
        assert_eq!(rendered.len(), 1);
        assert!(rendered[0].starts_with("unknown ac0_use.requires."));
    }

    fn caller_reporting_controls() -> [(&'static str, &'static str); 2] {
        [
            ("none", CALLER_NONE_SOURCE),
            ("discharged", CALLER_DISCHARGED_SOURCE),
        ]
    }

    #[inline(never)]
    fn package_control_core_semantic_hash(package_name: &str, source: &str) -> u64 {
        let output = compile_ken_source(
            package_name,
            native_fixture_source(
                "src/main.ken",
                source,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            ),
            selector(package_name, main_symbol(package_name)),
        )
        .expect("control package compiles");
        assert!(output.report.obligations.is_empty());
        assert!(output.package.artifact.semantic.obligations.is_empty());
        output.package.core_semantic_hash
    }

    /// Promise class: durable invariant.
    /// MEASURED: both controls have empty reports and semantic obligation maps;
    /// compiling each control twice preserves its core semantic hash.
    /// CLAIMED: no-open-obligation packages remain deterministic.
    /// THE GAP: these controls do not exercise an open report.
    #[test]
    fn package_controls_have_no_open_obligations() {
        for (name, source) in caller_reporting_controls() {
            let package_name = format!("caller_reporting_base_{name}");
            let first = package_control_core_semantic_hash(&package_name, source);
            let repeated = package_control_core_semantic_hash(&package_name, source);
            assert_eq!(first, repeated);
        }
    }

    #[inline(never)]
    fn denotation_control_core_semantic_hash(package_name: &str, source: &str) -> u64 {
        let denotation = compile_checked_target_denotation(
            package_name,
            native_fixture_source(
                "src/main.ken",
                source,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            ),
            "main",
        )
        .expect("control denotation compiles");
        assert!(denotation.package.artifact.semantic.obligations.is_empty());
        denotation.core_semantic_hash
    }

    /// Promise class: durable invariant.
    /// MEASURED: both controls have empty semantic obligation maps; compiling
    /// each control twice preserves its core semantic hash.
    /// CLAIMED: no-open-obligation denotations remain deterministic.
    /// THE GAP: this route does not exercise an open report.
    #[test]
    fn denotation_controls_have_no_open_obligations() {
        for (name, source) in caller_reporting_controls() {
            let package_name = format!("caller_reporting_denotation_{name}");
            let first = denotation_control_core_semantic_hash(&package_name, source);
            let repeated = denotation_control_core_semantic_hash(&package_name, source);
            assert_eq!(first, repeated);
        }
    }

    #[inline(never)]
    fn native_control_core_semantic_hash(package_name: &str, source: &str) -> u64 {
        let preparation = prepare_native_program_sources(
            package_name,
            vec![native_fixture_source(
                "src/main.ken",
                source,
                "import Capability.Console.Text (print_line)\nimport Capability.Process.Exit (host_program)\n",
            )],
        )
        .expect("control native preparation succeeds");
        assert!(preparation.package.artifact.semantic.obligations.is_empty());
        assert!(preparation.open_obligation_reports().is_empty());
        preparation.package.core_semantic_hash
    }

    /// Promise class: durable invariant.
    /// MEASURED: both controls have empty semantic obligation maps and rendered
    /// reports; compiling each control twice preserves its core semantic hash.
    /// CLAIMED: no-open-obligation native preparations remain deterministic.
    /// THE GAP: these controls do not exercise an open report.
    #[test]
    fn native_controls_have_no_open_obligations() {
        for (name, source) in caller_reporting_controls() {
            let package_name = format!("caller_reporting_native_{name}");
            let first = native_control_core_semantic_hash(&package_name, source);
            let repeated = native_control_core_semantic_hash(&package_name, source);
            assert_eq!(first, repeated);
        }
    }

    // Durable invariant: read the actual emitted record for a checked Node.
    // This does not exercise erasure or claim a runtime representation for its IH.
    #[test]
    fn node_metadata_separates_lifted_ih_from_direct_recursion() {
        let mut env = ElabEnv::new().expect("prelude");
        let tree_id = env
            .elaborate_decl("data Tree : Type where { Node : Nat -> List Tree -> Tree }")
            .expect("checked Tree declaration");
        let (symbols, _) = stable_symbols_for_env("nested_ih_metadata", &env, false).unwrap();
        let mut semantic = CheckedCoreSemanticInputs::default();
        add_data_metadata(&env, &symbols, &BTreeSet::new(), &mut semantic);
        let [node] = semantic.data_metadata[&symbols[&tree_id]].constructors.as_slice() else {
            panic!("Tree should have the declared Node constructor");
        };
        assert_eq!(
            node.symbol,
            StableSymbol::constructor(&symbols[&tree_id], "Node")
        );
        assert_eq!(node.argument_count, 2);
        assert!(node.recursive_positions.is_empty());
        assert_eq!(node.lifted_ih_positions, [1]);
        assert!(node.binder_ih_positions.is_empty());
        assert_eq!(node.lowerability, LowerabilityStatus::Supported);
    }

    // Durable invariant: the emitted field metadata distinguishes a recursive
    // continuation from an eager recursive argument. This does not test native
    // trap execution or the lookup at a particular constructor occurrence.
    #[test]
    fn recursive_pi_field_metadata_excludes_direct_fields() {
        let env = ElabEnv::new().expect("complete pre-source registration");
        let (symbols, _) = stable_symbols_for_env("binder-field-metadata", &env, true).unwrap();
        let mut semantic = CheckedCoreSemanticInputs::default();
        add_data_metadata(&env, &symbols, &BTreeSet::new(), &mut semantic);
        let constructor = |family, leaf| {
            let family = &symbols[&family];
            let target = StableSymbol::constructor(family, leaf);
            semantic.data_metadata[family].constructors.iter()
                .find(|ctor| ctor.symbol == target).expect("checked constructor")
        };
        let vis = constructor(env.globals["ITree"], "Vis");
        assert_eq!(vis.binder_ih_positions, [1]);
        let suc = constructor(env.prelude_env.nat_id, "Suc");
        assert_eq!(suc.recursive_positions, [0]);
        assert!(suc.binder_ih_positions.is_empty());
    }

    /// Transition sentinel (`spec/10-kernel/14-inductive.md` §3.2):
    /// both motives refuse live lifted IH use over the same open nested Sigma
    /// family. Retire the refusal when native realization supports these lifts.
    #[test]
    fn open_parameterized_lifted_ih_refuses_nat_and_function_motives() {
        use crate::erasure::{erase_checked_core_package_for_target, ErasureError};
        use ken_kernel::{declare_def, inductive::method_type_in, Level};

        let pkg = "open_lifted_ih";
        let mut env = ElabEnv::new().expect("prelude");
        let rose = env
            .elaborate_decl(
                "data Rose (a : Type) (b : Type) : Type where {
                    Leaf : a -> Rose a b;
                    Branch : ((label : b) × Rose a b) -> Rose a b
                }",
            )
            .expect("checked nested Sigma family");
        let rose_type = |a, b| Term::app(Term::app(Term::indformer(rose, vec![]), a), b);
        let type0 = Term::ty(Level::zero());
        let nat = Term::indformer(env.globals["Nat"], vec![]);
        let zero = Term::Constructor {
            id: env.globals["Zero"],
            level_args: vec![],
        };
        let mut method_ctx = Context::new();
        method_ctx.extend_tel(&[type0.clone(), type0.clone(), rose_type(Term::var(1), Term::var(0))]);
        let params = [Term::var(2), Term::var(1)]; // Γ = [a, b, r]
        let instance = rose_type(params[0].clone(), params[1].clone());
        for function_result in [false, true] {
            let result = if function_result {
                Term::pi(nat.clone(), nat.clone())
            } else {
                nat.clone()
            };
            let motive = Term::Ascript(
                Box::new(Term::lam(instance.clone(), result.clone())),
                Box::new(Term::pi(instance.clone(), type0.clone())),
            );
            let family = env.env.inductive(rose).expect("kernel Rose");
            let Term::Pi(leaf_field, _) =
                method_type_in(&env.env, &method_ctx, family, 0, &motive, &params, &[])
                    .expect("Leaf method")
            else {
                panic!("Leaf binds a field of type a")
            };
            let Term::Pi(branch_field, ih_pi) =
                method_type_in(&env.env, &method_ctx, family, 1, &motive, &params, &[])
                    .expect("Branch method")
            else {
                panic!("Branch binds the nested Sigma field")
            };
            let Term::Pi(ih, _) = *ih_pi else {
                panic!("Branch binds a lifted IH")
            };
            assert_eq!(*leaf_field, Term::var(2)); // a in [a, b, r]
            assert_eq!(
                *branch_field,
                Term::sigma(Term::var(1), rose_type(Term::var(3), Term::var(2))),
            ); // b and Rose a b under the Sigma binder
            let leaf_body = if function_result {
                Term::lam(nat.clone(), Term::var(0))
            } else {
                zero.clone()
            };
            // Same live IH reference and open constructor field on both sides.
            let elimination = Term::Elim {
                fam: rose,
                level_args: vec![],
                params: params.to_vec(),
                motive: Box::new(motive),
                methods: vec![
                    Term::lam(*leaf_field, leaf_body),
                    Term::lam(*branch_field, Term::lam(*ih, Term::var(0))),
                ],
                indices: vec![],
                scrut: Box::new(Term::var(0)),
            };
            let wrap = |binder: fn(Term, Term) -> Term, inner| {
                binder(
                    type0.clone(),
                    binder(
                        type0.clone(),
                        binder(rose_type(Term::var(1), Term::var(0)), inner),
                    ),
                )
            };
            let id = declare_def(
                &mut env.env,
                vec![],
                wrap(Term::pi, result),
                wrap(Term::lam, elimination),
            )
            .expect("kernel checks the open eliminator under both type parameters");
            let name = if function_result {
                "fold_function"
            } else {
                "fold_nat"
            };
            env.globals.insert(name.into(), id);
            let target = declaration_symbol(pkg, name);
            let manifest = CompilerManifest::new(pkg, vec![ManifestTarget::executable(target.clone())]);
            let package =
                emit_package_from_env(
                    &manifest,
                    &[],
                    &env,
                    &[id],
                    &PackageObligations::default(),
                    &BTreeSet::new(),
                    None,
                )
                    .expect("emit checked generic target and data metadata");
            let data = &package.artifact.semantic.data_metadata[&declaration_symbol(pkg, "Rose")];
            let branch = &data.constructors[1];
            assert_eq!(data.parameter_count, 2);
            assert_eq!(branch.lifted_ih_positions, [0]);
            assert!(branch.binder_ih_positions.is_empty());
            assert!(branch.recursive_positions.is_empty());

            let outcome = erase_checked_core_package_for_target(&package, [&target]);
            assert!(matches!(outcome, Err(ErasureError::ExpressionLowering {
                symbol, lane: "nested_lifted_ih_use", ..
            }) if symbol == target));
        }
    }

    #[test]
    fn native_literal_metadata_uses_only_live_checked_provenance_after_rollback() {
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_decl("const zz_lit : String = \"zz\"")
            .unwrap();
        let failed = env.elaborate_decl("fn bad (s : String) : String = bad \"zz\"");
        assert!(matches!(
            failed,
            Err(crate::ElabError::KernelRejected {
                error: ken_kernel::KernelError::NotTerminating(_),
                ..
            })
        ));
        for name in ["p0", "p1"] {
            env.elaborate_decl(&format!(
                "foreign {name} : String = \"sym_{name}\" \"libc.so\" pure"
            ))
            .unwrap();
        }
        let reused = env.globals["p1"];
        assert!(env.env.checked_literal(reused).is_none());
        assert_eq!(literal_native_symbol(&env, reused), None);
        env.elaborate_decl("const fresh : String = \"az\"").unwrap();
        let (_, body) = env.env.transparent_body(env.globals["fresh"]).unwrap();
        let ken_kernel::Term::Const { id: literal, .. } = body else {
            panic!("fresh String is backed by a checked literal")
        };
        assert_eq!(
            literal_native_symbol(&env, literal).as_deref(),
            Some("lit_string_az")
        );
    }

    /// Promise class: normative compatibility vector. Bytes literal symbols
    /// encode the checked payload as lowercase hex, including empty bytes.
    /// MEASURED: two distinct checked literal IDs map to the ABI decoder's
    /// nonempty and empty symbols. CLAIMED: native compilation preserves raw
    /// Bytes literals. THE GAP: object emission and execution remain separate;
    /// the PX10 native smoke exercises them after the bracket planner is fixed.
    #[test]
    fn native_bytes_literals_have_exact_symbols_including_empty() {
        let mut env = ElabEnv::new().expect("prelude");
        for (name, source, expected) in [
            (
                "zz_bytes",
                r#"const zz_bytes : Bytes = b"\x0a\xff""#,
                "lit_bytes_hex_0aff",
            ),
            (
                "zz_empty",
                r#"const zz_empty : Bytes = b"""#,
                "lit_bytes_hex_",
            ),
        ] {
            env.elaborate_decl(source).expect("Bytes literal checks");
            let (_, body) = env
                .env
                .transparent_body(env.globals[name])
                .expect("constant body");
            let ken_kernel::Term::Const { id: literal, .. } = body else {
                panic!("{name} must be backed by a checked Bytes literal");
            };
            assert_eq!(
                literal_native_symbol(&env, literal).as_deref(),
                Some(expected)
            );
        }
    }

    const GATE_4A_EQUALITY_SOURCE: &str = r#"program capabilities FS ReadOnly
fn walk (fuel : Nat) (state : Bool) : HostIO ReadOnly ExitCode =
  match fuel {
    Zero |-> match state {
      False |-> host_pure ReadOnly ExitCode (ExitCode.Failure 7);
      True |-> host_pure ReadOnly ExitCode ExitCode.Success
    };
    Suc smaller |-> walk smaller (match state {
      False |-> True;
      True |-> False
    })
  }

fn seed (input : ProcessInput) : Nat =
  match input {
    MkProcessInput arguments _environment _cwd |-> match arguments {
      Nil |-> Zero;
      Cons _argv0 rest |-> match rest {
        Nil |-> Zero;
        Cons _argument _tail |-> Suc (Suc (Suc Zero))
      }
    }
  }

fn main (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode =
  walk (seed input) True
"#;

    fn exact_metadata_bytes(
        package: &CheckedCorePackage,
        package_name: &str,
        metadata_name: &str,
    ) -> Vec<u8> {
        let symbol = StableSymbol::new(
            SymbolNamespace::Metadata,
            vec![package_name.to_string(), metadata_name.to_string()],
        );
        package
            .artifact
            .semantic
            .metadata
            .get(&symbol)
            .unwrap_or_else(|| panic!("missing exact metadata symbol {symbol}"))
            .clone()
    }

    /// Transition sentinel for the ruled non-forking equality control.
    ///
    /// MEASURED: the survey found no already-green native source retaining more
    /// than `[main]`. This source was written for the transition sentinel;
    /// preparation retains two declarations, but full completion refuses at
    /// `RT-CLOSURE-BOUNDARY-LANE` before equality can be observed.
    ///
    /// CLAIMED: once an already-green source retains more than `[main]`, the
    /// gate-4a read and full native build must observe one producer transaction.
    ///
    /// MEASURED: the checked fixture now reaches these assertions under the
    /// ordinary test invocation. This is one transaction witness, not proof of
    /// general closure-lane clearance or native differential equivalence.
    #[test]
    fn gate_4a_preparation_and_full_build_are_one_transaction() {
        let package_name = "r3_gate_4a_equality";
        let preparation = prepare_native_program_sources(
            package_name,
            vec![native_fixture_source(
                "src/main.ken",
                GATE_4A_EQUALITY_SOURCE,
                "import Capability.Process.Exit (host_pure)\n",
            )],
        )
        .expect("the already-green recursive native source reaches preparation");

        assert!(
            preparation.runtime_program().declarations.len() > 1,
            "the equality control must retain more than the folded [main] husk"
        );
        let program_identity = preparation.runtime_program() as *const ken_runtime::RuntimeProgram;
        let declarations_identity = &preparation.runtime_program().declarations
            as *const Vec<ken_runtime::RuntimeDeclaration>;
        let examples_identity =
            &preparation.runtime_program().examples as *const Vec<ken_runtime::RuntimeExample>;
        let package_identity = preparation.runtime_program().package_identity.clone();
        let erased_core = preparation.runtime_program().erased_core.clone();
        let join_plan_bytes =
            exact_metadata_bytes(&preparation.package, package_name, "NativeJoinPlanV1");
        let oriented_plan_bytes = exact_metadata_bytes(
            &preparation.package,
            package_name,
            "OrientedSubcontinuationPlanV1",
        );

        let output_dir = std::env::temp_dir().join(format!(
            "ken-r3-gate-4a-equality-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time after epoch")
                .as_nanos()
        ));
        let output = complete_native_program_preparation(
            preparation,
            &output_dir,
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
        .expect("the already-green source completes native object emission");
        let _ = std::fs::remove_dir_all(&output_dir);

        assert_eq!(
            program_identity,
            output.runtime_program.as_ref() as *const ken_runtime::RuntimeProgram,
            "completion must return the exact prepared RuntimeProgram allocation"
        );
        assert_eq!(
            declarations_identity,
            &output.runtime_program.declarations as *const Vec<ken_runtime::RuntimeDeclaration>,
            "declarations cross the closure wall by object identity"
        );
        assert_eq!(
            examples_identity,
            &output.runtime_program.examples as *const Vec<ken_runtime::RuntimeExample>,
            "examples cross the closure wall by object identity"
        );
        assert_eq!(output.runtime_program.package_identity, package_identity);
        assert_eq!(output.runtime_program.erased_core, erased_core);
        assert_eq!(
            exact_metadata_bytes(&output.package, package_name, "NativeJoinPlanV1"),
            join_plan_bytes,
            "the exact embedded NativeJoinPlanV1 bytes must not fork"
        );
        assert_eq!(
            exact_metadata_bytes(
                &output.package,
                package_name,
                "OrientedSubcontinuationPlanV1",
            ),
            oriented_plan_bytes,
            "the exact embedded OrientedSubcontinuationPlanV1 bytes must not fork"
        );
    }

    fn px8ta_match_fixture(body: CheckedCoreBodyTerm) -> crate::checked_core::CheckedCoreMatchView {
        use crate::checked_core::{
            CheckedCoreConstructorView, CheckedCoreMatchBranchView, CheckedCoreMatchView,
        };
        let family = StableSymbol::declaration("px8ta-runtime-census", &[], "Tree");
        let constructor = StableSymbol::constructor(&family, "Step");
        let constructor_view = CheckedCoreConstructorView {
            checked_node_id: None,
            symbol: constructor,
            family_symbol: family.clone(),
            level_args: Vec::new(),
            family_parameter_count: 0,
            family_index_count: 0,
            argument_count: 1,
            target_index_count: 0,
            recursive_positions: vec![0],
            lifted_ih_positions: Vec::new(),
            support_evidence: Vec::new(),
            constructor_lowerability: LowerabilityStatus::Supported,
            family_lowerability: LowerabilityStatus::Supported,
        };
        CheckedCoreMatchView {
            family_symbol: family,
            level_args: Vec::new(),
            parameters: Vec::new(),
            motive: Vec::new(),
            indices: Vec::new(),
            scrutinee: Box::new(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }),
            branches: vec![CheckedCoreMatchBranchView {
                constructor: constructor_view,
                method: CheckedCoreBodyTerm::Lambda {
                    parameter_type: Vec::new(),
                    erased_parameter: false,
                    body: Box::new(CheckedCoreBodyTerm::Lambda {
                        parameter_type: Vec::new(),
                        erased_parameter: false,
                        body: Box::new(body),
                    }),
                },
            }],
            computational_recursive_hypotheses: true,
            convoy_erased_proof_binder: false,
            arguments: Vec::new(),
            support_elimination: None,
            lifted_host_match_ordinal: None,
            checked_node_id: None,
        }
    }

    #[test]
    fn erased_type_only_ih_reference_does_not_claim_the_following_runtime_ordinal() {
        let erased_ih_reference = canonical_term_bytes(&Term::var(0), &StableSymbolTable::new())
            .expect("a variable has no global symbol dependency");
        let erased_only = px8ta_match_fixture(CheckedCoreBodyTerm::Lambda {
            parameter_type: erased_ih_reference,
            erased_parameter: false,
            body: Box::new(CheckedCoreBodyTerm::IntegerLiteral {
                value: num_bigint::BigInt::from(0),
            }),
        });
        let genuine = px8ta_match_fixture(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None });
        let runtime_body = CheckedCoreBodyTerm::Let {
            value_type: Vec::new(),
            erased_value: false,
            value: Box::new(CheckedCoreBodyTerm::Match(erased_only)),
            body: Box::new(CheckedCoreBodyTerm::Match(genuine)),
        };
        let census = crate::checked_core::checked_runtime_match_census(&runtime_body)
            .expect("both checked matches are well formed");
        assert_eq!(
            census
                .iter()
                .map(|occurrence| occurrence.computational_ordinal)
                .collect::<Vec<_>>(),
            vec![None, Some(0)],
            "the following genuine computational match claims ordinal zero"
        );
    }

    #[test]
    fn erased_whole_match_does_not_precede_the_runtime_match_census() {
        use ken_kernel::{declare_inductive, CtorSpec, InductiveSpec, Level};

        let mut env = GlobalEnv::new();
        let family_id = declare_inductive(&mut env, |family_id| InductiveSpec {
            level_params: Vec::new(),
            params: Vec::new(),
            indices: Vec::new(),
            level: Level::zero(),
            constructors: vec![
                CtorSpec {
                    args: Vec::new(),
                    target_indices: Vec::new(),
                },
                CtorSpec {
                    args: vec![Term::indformer(family_id, Vec::new())],
                    target_indices: Vec::new(),
                },
            ],
        })
        .expect("the discriminator family is strictly positive");
        let inductive = env
            .inductive(family_id)
            .expect("the discriminator family was registered");
        let leaf_id = inductive.constructors[0].id;
        let step_id = inductive.constructors[1].id;
        let family = StableSymbol::declaration("px8ta-runtime-census", &[], "Tree");
        let leaf = StableSymbol::constructor(&family, "Leaf");
        let step = StableSymbol::constructor(&family, "Step");
        let owner = StableSymbol::declaration("px8ta-runtime-census", &[], "main");
        let symbol_map = BTreeMap::from([
            (family_id, family.clone()),
            (leaf_id, leaf.clone()),
            (step_id, step.clone()),
        ]);
        let mut symbol_table = StableSymbolTable::new();
        for (id, symbol) in &symbol_map {
            symbol_table.insert_global(*id, symbol.clone());
        }
        let tree_type = Term::indformer(family_id, Vec::new());
        let leaf_value = Term::constructor(leaf_id, Vec::new());
        let step_leaf = Term::app(Term::constructor(step_id, Vec::new()), leaf_value.clone());
        let erased_whole_match = Term::Elim {
            fam: family_id,
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(Term::lam(tree_type.clone(), Term::Type(Level::zero()))),
            methods: vec![
                tree_type.clone(),
                Term::lam(
                    tree_type.clone(),
                    Term::lam(Term::Type(Level::zero()), Term::var(0)),
                ),
            ],
            indices: Vec::new(),
            scrut: Box::new(leaf_value.clone()),
        };
        let genuine_match = Term::Elim {
            fam: family_id,
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(Term::lam(tree_type.clone(), tree_type.clone())),
            methods: vec![
                leaf_value.clone(),
                Term::lam(
                    tree_type.clone(),
                    Term::lam(tree_type.clone(), Term::var(0)),
                ),
            ],
            indices: Vec::new(),
            scrut: Box::new(step_leaf),
        };
        let raw_body = Term::Let {
            ty: Box::new(erased_whole_match.clone()),
            val: Box::new(genuine_match),
            body: Box::new(Term::var(0)),
        };

        let constructor_view = |symbol, argument_count, recursive_positions| {
            crate::checked_core::CheckedCoreConstructorView {
                checked_node_id: None,
                symbol,
                family_symbol: family.clone(),
                level_args: Vec::new(),
                family_parameter_count: 0,
                family_index_count: 0,
                argument_count,
                target_index_count: 0,
                recursive_positions,
                lifted_ih_positions: Vec::new(),
                support_evidence: Vec::new(),
                constructor_lowerability: LowerabilityStatus::Supported,
                family_lowerability: LowerabilityStatus::Supported,
            }
        };
        let leaf_view = constructor_view(leaf, 0, Vec::new());
        let step_view = constructor_view(step, 1, vec![0]);
        let tree_type_bytes = canonical_term_bytes(&tree_type, &symbol_table)
            .expect("the discriminator family has an exact stable identity");
        let genuine_runtime_match = crate::checked_core::CheckedCoreMatchView {
            family_symbol: family,
            level_args: Vec::new(),
            parameters: Vec::new(),
            motive: Vec::new(),
            indices: Vec::new(),
            scrutinee: Box::new(CheckedCoreBodyTerm::Application {
                function: Box::new(CheckedCoreBodyTerm::ConstructorReference(step_view.clone())),
                argument: Box::new(CheckedCoreBodyTerm::ConstructorReference(leaf_view.clone())),
            }),
            branches: vec![
                crate::checked_core::CheckedCoreMatchBranchView {
                    constructor: leaf_view.clone(),
                    method: CheckedCoreBodyTerm::ConstructorReference(leaf_view),
                },
                crate::checked_core::CheckedCoreMatchBranchView {
                    constructor: step_view,
                    method: CheckedCoreBodyTerm::Lambda {
                        parameter_type: tree_type_bytes.clone(),
                        erased_parameter: false,
                        body: Box::new(CheckedCoreBodyTerm::Lambda {
                            parameter_type: tree_type_bytes,
                            erased_parameter: false,
                            // The IH head, with a stand-in decoder node id.
                            body: Box::new(CheckedCoreBodyTerm::Variable {
                                de_bruijn_index: 0,
                                checked_node_id: Some(0),
                            }),
                        }),
                    },
                },
            ],
            computational_recursive_hypotheses: true,
            convoy_erased_proof_binder: false,
            arguments: Vec::new(),
            support_elimination: None,
            lifted_host_match_ordinal: None,
            checked_node_id: None,
        };
        let runtime_body = CheckedCoreBodyTerm::Let {
            value_type: canonical_term_bytes(&erased_whole_match, &symbol_table)
                .expect("the erased whole eliminator has canonical checked bytes"),
            erased_value: false,
            value: Box::new(CheckedCoreBodyTerm::Match(genuine_runtime_match)),
            body: Box::new(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }),
        };
        let census = crate::checked_core::checked_runtime_match_census(&runtime_body)
            .expect("the genuine Runtime match is well formed");
        assert_eq!(
            census,
            vec![crate::checked_core::CheckedRuntimeMatchOccurrence {
                computational_ordinal: Some(0),
            }],
            "the whole eliminator hidden in Let.value_type emits no occurrence"
        );

        let mut collector = ComputationalIHTemplateCollector {
            env: &env,
            symbols: &symbol_map,
            symbol_table: &symbol_table,
            next_slot_template_id: 0,
            next_call_template_id: 0,
            runtime_match_census: BTreeMap::from([(owner.clone(), census)]),
            next_runtime_match_index: BTreeMap::new(),
                slots: Vec::new(),
            calls: Vec::new(),
            node_ids: checked_body_preorder_node_ids(&raw_body).unwrap(),
            collapsed_sigmas: BTreeSet::new(),
        };
        collector
            .visit(
                &owner,
                &raw_body,
                &runtime_body,
                &mut Context::new(),
                &mut Vec::new(),
                false,
            )
            .expect("the exact checked Runtime occurrence path reaches plan production");
        assert_eq!(
            collector.slots.len(),
            1,
            "only the Runtime match emits a slot"
        );
        assert_eq!(collector.slots[0].match_ordinal, 0);
        assert_eq!(collector.slots[0].branch_ordinal, 1);
        assert_eq!(collector.slots[0].recursive_position, 0);
        assert_eq!(collector.calls.len(), 1, "the selected IH is consumed once");
        assert_eq!(
            collector.calls[0].slot_template_id,
            collector.slots[0].slot_template_id
        );
        assert_eq!(
            ken_kernel::normalize(&env, &Context::new(), &raw_body),
            leaf_value,
            "the genuine ordinal-zero match executes after the erased type match"
        );
    }

    #[test]
    fn recursive_vec_method_under_dropped_cast_seeds_its_ih_call() {
        use ken_kernel::{declare_inductive, CtorSpec, InductiveSpec, Level};

        let mut env = GlobalEnv::new();
        let nat = declare_inductive(&mut env, |id| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
                CtorSpec {
                    args: vec![Term::indformer(id, vec![])],
                    target_indices: vec![],
                },
            ],
        })
        .unwrap();
        let nat_ty = Term::indformer(nat, vec![]);
        let zero = env.inductive(nat).unwrap().constructors[0].id;
        let suc = env.inductive(nat).unwrap().constructors[1].id;
        let succ = |term| Term::app(Term::constructor(suc, vec![]), term);
        let zero_value = Term::constructor(zero, vec![]);
        let vec = declare_inductive(&mut env, |id| InductiveSpec {
            level_params: vec![],
            params: vec![Term::ty(Level::zero())],
            indices: vec![nat_ty.clone()],
            level: Level::zero(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![zero_value.clone()],
                },
                CtorSpec {
                    args: vec![
                        nat_ty.clone(),
                        Term::var(1),
                        Term::app(
                            Term::app(Term::indformer(id, vec![]), Term::var(2)),
                            Term::var(1),
                        ),
                    ],
                    target_indices: vec![succ(Term::var(2))],
                },
            ],
        })
        .unwrap();
        let nil = env.inductive(vec).unwrap().constructors[0].id;
        let cons = env.inductive(vec).unwrap().constructors[1].id;
        let vec_nat = |index| {
            Term::app(
                Term::app(Term::indformer(vec, vec![]), nat_ty.clone()),
                index,
            )
        };
        let vnil = Term::app(Term::constructor(nil, vec![]), nat_ty.clone());
        let vcons = |length, head, tail| {
            [nat_ty.clone(), length, head, tail]
                .into_iter()
                .fold(Term::constructor(cons, vec![]), Term::app)
        };
        let cons_result_type = vec_nat(succ(Term::var(3)));
        let result = vcons(Term::var(3), Term::var(2), Term::var(0));
        // Use a reflexive type cast: it is legal even for the open method,
        // and isolates the collector's alignment from the cast predicate.
        let cast = Term::Cast(
            Box::new(cons_result_type.clone()),
            Box::new(cons_result_type.clone()),
            Box::new(Term::Refl(Box::new(cons_result_type))),
            Box::new(result),
        );
        let domains = [
            nat_ty.clone(),
            nat_ty.clone(),
            vec_nat(Term::var(1)),
            vec_nat(Term::var(2)),
        ];
        let cons_method = domains
            .iter()
            .rev()
            .cloned()
            .fold(cast, |body, domain| Term::lam(domain, body));
        let raw = Term::Elim {
            fam: vec,
            level_args: vec![],
            params: vec![nat_ty.clone()],
            motive: Box::new(Term::Ascript(
                Box::new(Term::lam(
                    nat_ty.clone(),
                    Term::lam(vec_nat(Term::var(0)), vec_nat(Term::var(1))),
                )),
                Box::new(Term::pi(
                    nat_ty.clone(),
                    Term::pi(vec_nat(Term::var(0)), Term::ty(Level::zero())),
                )),
            )),
            methods: vec![vnil.clone(), cons_method],
            indices: vec![succ(zero_value.clone())],
            scrut: Box::new(vcons(zero_value.clone(), zero_value, vnil)),
        };
        ken_kernel::infer(&env, &Context::new(), &raw)
            .expect("kernel-checked Vec recursor with a cast in its VCons method");

        let declaration = |name| StableSymbol::declaration("indexed-cast-census", &[], name);
        let owner = declaration("copy");
        let nat_family = declaration("Nat");
        let family = declaration("Vec");
        let symbol_map = BTreeMap::from([
            (nat, nat_family.clone()),
            (zero, StableSymbol::constructor(&nat_family, "Zero")),
            (suc, StableSymbol::constructor(&nat_family, "Suc")),
            (vec, family.clone()),
            (nil, StableSymbol::constructor(&family, "VNil")),
            (cons, StableSymbol::constructor(&family, "VCons")),
        ]);
        let mut symbol_table = StableSymbolTable::new();
        for (id, symbol) in &symbol_map {
            symbol_table.insert_global(*id, symbol.clone());
        }
        let encode = |term| canonical_term_bytes(term, &symbol_table).unwrap();
        let constructor = |id, argument_count, recursive_positions| {
            crate::checked_core::CheckedCoreConstructorView {
                checked_node_id: None,
                symbol: symbol_map[&id].clone(),
                family_symbol: family.clone(),
                level_args: vec![],
                family_parameter_count: 1,
                family_index_count: 1,
                argument_count,
                target_index_count: 1,
                recursive_positions,
                lifted_ih_positions: Vec::new(),
                support_evidence: Vec::new(),
                constructor_lowerability: LowerabilityStatus::Supported,
                family_lowerability: LowerabilityStatus::Supported,
            }
        };
        let vnil = constructor(nil, 0, vec![]);
        let vcons = constructor(cons, 3, vec![2]);
        let apply = |function, argument| CheckedCoreBodyTerm::Application {
            function: Box::new(function),
            argument: Box::new(argument),
        };
        // Stand-in decoder ids: distinct per variable, so the seed must carry
        // the IH head's own id.
        let var = |de_bruijn_index: usize| CheckedCoreBodyTerm::Variable {
            de_bruijn_index,
            checked_node_id: Some(100 + de_bruijn_index as u32),
        };
        let instantiate = |ctor| {
            apply(
                CheckedCoreBodyTerm::ConstructorReference(ctor),
                CheckedCoreBodyTerm::ErasedConstructorArgument {
                    term: encode(&nat_ty),
                },
            )
        };
        let runtime_value = [var(3), var(2), var(0)]
            .into_iter()
            .fold(instantiate(vcons.clone()), apply);
        let runtime_method =
            domains
                .iter()
                .rev()
                .fold(runtime_value, |body, domain| CheckedCoreBodyTerm::Lambda {
                    parameter_type: encode(domain),
                    erased_parameter: false,
                    body: Box::new(body),
                });
        let Term::Elim {
            motive, indices, ..
        } = &raw
        else {
            unreachable!()
        };
        let nat_zero = CheckedCoreBodyTerm::ConstructorReference(
            crate::checked_core::CheckedCoreConstructorView {
                checked_node_id: None,
                symbol: symbol_map[&zero].clone(),
                family_symbol: nat_family,
                level_args: vec![],
                family_parameter_count: 0,
                family_index_count: 0,
                argument_count: 0,
                target_index_count: 0,
                recursive_positions: vec![],
                lifted_ih_positions: Vec::new(),
                support_evidence: Vec::new(),
                constructor_lowerability: LowerabilityStatus::Supported,
                family_lowerability: LowerabilityStatus::Supported,
            },
        );
        let checked_scrutinee = [nat_zero.clone(), nat_zero, instantiate(vnil.clone())]
            .into_iter()
            .fold(instantiate(vcons.clone()), apply);
        let runtime = CheckedCoreBodyTerm::Match(crate::checked_core::CheckedCoreMatchView {
            family_symbol: family,
            level_args: vec![],
            parameters: vec![encode(&nat_ty)],
            motive: encode(motive),
            indices: indices.iter().map(encode).collect(),
            scrutinee: Box::new(checked_scrutinee),
            branches: vec![
                crate::checked_core::CheckedCoreMatchBranchView {
                    constructor: vnil.clone(),
                    method: instantiate(vnil),
                },
                crate::checked_core::CheckedCoreMatchBranchView {
                    constructor: vcons,
                    method: runtime_method,
                },
            ],
            computational_recursive_hypotheses: true,
            convoy_erased_proof_binder: false,
            arguments: Vec::new(),
            support_elimination: None,
            lifted_host_match_ordinal: None,
            checked_node_id: None,
        });
        let census = crate::checked_core::checked_runtime_match_census(&runtime).unwrap();
        let mut collector = ComputationalIHTemplateCollector {
            env: &env,
            symbols: &symbol_map,
            symbol_table: &symbol_table,
            next_slot_template_id: 0,
            next_call_template_id: 0,
            runtime_match_census: BTreeMap::from([(owner.clone(), census)]),
            next_runtime_match_index: BTreeMap::new(),
                slots: Vec::new(),
            calls: Vec::new(),
            node_ids: checked_body_preorder_node_ids(&raw).unwrap(),
            collapsed_sigmas: BTreeSet::new(),
        };
        collector
            .visit(
                &owner,
                &raw,
                &runtime,
                &mut Context::new(),
                &mut Vec::new(),
                false,
            )
            .expect("the raw cast aligns with its decoded application");
        let [slot] = collector.slots.as_slice() else {
            panic!("expected one Vec IH slot")
        };
        assert_eq!(
            (
                slot.match_ordinal,
                slot.branch_ordinal,
                slot.recursive_position
            ),
            (0, 1, 2)
        );
        let [call] = collector.calls.as_slice() else {
            panic!("expected one call under VCons")
        };
        assert_eq!(
            (call.slot_template_id, call.checked_node_id, call.arity),
            (slot.slot_template_id, 100, 0)
        );
        // The slot type is scoped before the IH binder; the result type
        // is scoped under it. Both encode Vec Nat at the same outer index.
        let answer = |index| {
            checked_answer_interface_from_term(
                b"computational-ih-type",
                &vec_nat(Term::var(index)),
                &symbol_table,
            )
            .unwrap()
        };
        assert_eq!(slot.ih_interface, answer(2));
        assert_eq!(call.result_interface, answer(3));
    }

    #[test]
    fn erased_constructor_parameter_and_live_ih_argument_emit_one_call_template() {
        let owner = StableSymbol::declaration("px8ta-runtime-call-census", &[], "main");
        let family = StableSymbol::declaration("px8ta-runtime-call-census", &[], "Box");
        let constructor = StableSymbol::constructor(&family, "MkBox");
        let constructor_view = crate::checked_core::CheckedCoreConstructorView {
            checked_node_id: None,
            symbol: constructor,
            family_symbol: family,
            level_args: Vec::new(),
            family_parameter_count: 1,
            family_index_count: 0,
            argument_count: 1,
            target_index_count: 0,
            recursive_positions: Vec::new(),
            lifted_ih_positions: Vec::new(),
            support_evidence: Vec::new(),
            constructor_lowerability: LowerabilityStatus::Supported,
            family_lowerability: LowerabilityStatus::Supported,
        };
        let constructor_id = GlobalId(91);
        let raw = Term::app(
            Term::app(Term::constructor(constructor_id, Vec::new()), Term::var(0)),
            Term::var(0),
        );
        let erased_ih = canonical_term_bytes(&Term::var(0), &StableSymbolTable::new())
            .expect("a local variable needs no global identity");
        let runtime = CheckedCoreBodyTerm::Application {
            function: Box::new(CheckedCoreBodyTerm::Application {
                function: Box::new(CheckedCoreBodyTerm::ConstructorReference(constructor_view)),
                argument: Box::new(CheckedCoreBodyTerm::ErasedConstructorArgument {
                    term: erased_ih,
                }),
            }),
            argument: Box::new(CheckedCoreBodyTerm::Variable {
                de_bruijn_index: 0,
                checked_node_id: Some(5),
            }),
        };
        let env = GlobalEnv::new();
        let mut context = Context::new();
        context.push(Term::Type(ken_kernel::Level::zero()));
        let mut bindings = vec![Some(ComputationalIHBinding {
            slot_template_id: 7,
        })];
        let symbol_map = BTreeMap::new();
        let symbol_table = StableSymbolTable::new();
        let mut collector = ComputationalIHTemplateCollector {
            env: &env,
            symbols: &symbol_map,
            symbol_table: &symbol_table,
            next_slot_template_id: 8,
            next_call_template_id: 0,
            runtime_match_census: BTreeMap::new(),
            next_runtime_match_index: BTreeMap::new(),
                slots: Vec::new(),
            calls: Vec::new(),
            node_ids: checked_body_preorder_node_ids(&raw).unwrap(),
            collapsed_sigmas: BTreeSet::new(),
        };

        collector
            .visit(&owner, &raw, &runtime, &mut context, &mut bindings, false)
            .expect("the paired Runtime constructor path is accepted");
        assert_eq!(
            collector.calls.len(),
            1,
            "the erased family parameter must not mint an IH call template"
        );
        assert_eq!(collector.calls[0].slot_template_id, 7);
        assert_eq!(collector.calls[0].checked_node_id, 5);
        assert_eq!(collector.calls[0].arity, 0);
    }

    /// READ-RANGE AC-1. Promise class: durable invariant. The call-local
    /// absence walk proves what `subst::shift(t, -k, 0)` needs: on every term
    /// it clears, shifting down by k and back up is the identity, and on every
    /// term it flags, that round trip is not. One cleared and one flagged case
    /// per binder form, so each depth-raising arm is exercised.
    #[test]
    fn call_local_absence_walk_agrees_with_shift_round_trip_oracle() {
        use ken_kernel::subst::shift;
        let ty = || Term::Type(ken_kernel::Level::zero());
        let let_in = |val: Term, body: Term| Term::Let {
            ty: Box::new(ty()),
            val: Box::new(val),
            body: Box::new(body),
        };
        let call_local = 2;
        let round_trips =
            |term: &Term| shift(&shift(term, -(call_local as i64), 0), call_local as i64, 0) == *term;
        let cleared = [
            Term::var(2),
            Term::app(Term::var(5), ty()),
            Term::pair(Term::var(3), Term::var(2)),
            Term::pi(Term::var(2), Term::var(0)),
            Term::pi(ty(), Term::var(3)),
            Term::lam(ty(), Term::app(Term::var(0), Term::var(4))),
            Term::sigma(Term::var(3), Term::var(0)),
            let_in(Term::var(2), Term::var(3)),
            let_in(ty(), Term::var(0)),
        ];
        for term in &cleared {
            assert!(!mentions_context_binder_below(term, call_local), "{term:?}");
            assert!(round_trips(term), "{term:?}");
        }
        let flagged = [
            Term::var(0),
            Term::app(Term::var(4), Term::var(1)),
            Term::pair(Term::var(2), Term::var(1)),
            Term::pi(Term::var(1), ty()),
            Term::pi(ty(), Term::var(2)),
            Term::lam(ty(), Term::var(1)),
            Term::sigma(ty(), Term::var(2)),
            let_in(Term::var(0), ty()),
            let_in(ty(), Term::var(1)),
        ];
        for term in &flagged {
            assert!(mentions_context_binder_below(term, call_local), "{term:?}");
            assert!(!round_trips(term), "{term:?}");
        }
        // With no call-local binder the walk clears everything and the shift
        // is the identity.
        for term in cleared.iter().chain(&flagged) {
            assert!(!mentions_context_binder_below(term, 0));
            assert_eq!(shift(term, 0, 0), *term);
        }
    }

    /// READ-RANGE AC-1 (QA respin). Promise class: durable invariant. Every
    /// `Term` variant, with a variable placed in each of its child positions
    /// in turn (two elements of each `Elim` vector), gets the verdict the
    /// `subst::shift` round trip gives it. The case is checked at the top
    /// level and again under one `Lam`, so an arm that walks a child at the
    /// wrong depth disagrees with the oracle. Leaf variants carry no variable
    /// and must clear.
    #[test]
    fn call_local_absence_walk_agrees_with_shift_on_every_term_child() {
        use ken_kernel::subst::shift;
        type Build = fn(Vec<Term>) -> Term;
        let ty = || Term::Type(ken_kernel::Level::zero());
        let call_local = 2usize;
        let round_trips = |term: &Term| {
            shift(&shift(term, -(call_local as i64), 0), call_local as i64, 0) == *term
        };
        fn take<const N: usize>(children: Vec<Term>) -> [Box<Term>; N] {
            let children: [Term; N] = children.try_into().expect("builder arity");
            children.map(Box::new)
        }
        // One builder per variant with children, and its child count.
        let builders: [(&str, usize, Build); 20] = [
            ("Pi", 2, |c| {
                let [a, b] = take(c);
                Term::Pi(a, b)
            }),
            ("Lam", 2, |c| {
                let [a, b] = take(c);
                Term::Lam(a, b)
            }),
            ("Sigma", 2, |c| {
                let [a, b] = take(c);
                Term::Sigma(a, b)
            }),
            ("Let", 3, |c| {
                let [ty, val, body] = take(c);
                Term::Let { ty, val, body }
            }),
            ("App", 2, |c| {
                let [a, b] = take(c);
                Term::App(a, b)
            }),
            ("Pair", 2, |c| {
                let [a, b] = take(c);
                Term::Pair(a, b)
            }),
            ("Ascript", 2, |c| {
                let [a, b] = take(c);
                Term::Ascript(a, b)
            }),
            ("Absurd", 2, |c| {
                let [a, b] = take(c);
                Term::Absurd(a, b)
            }),
            ("Proj1", 1, |c| {
                let [a] = take(c);
                Term::Proj1(a)
            }),
            ("Proj2", 1, |c| {
                let [a] = take(c);
                Term::Proj2(a)
            }),
            ("Refl", 1, |c| {
                let [a] = take(c);
                Term::Refl(a)
            }),
            ("QuotClass", 1, |c| {
                let [a] = take(c);
                Term::QuotClass(a)
            }),
            ("Trunc", 1, |c| {
                let [a] = take(c);
                Term::Trunc(a)
            }),
            ("TruncProj", 1, |c| {
                let [a] = take(c);
                Term::TruncProj(a)
            }),
            ("Eq", 3, |c| {
                let [a, b, d] = take(c);
                Term::Eq(a, b, d)
            }),
            ("J", 3, |c| {
                let [a, b, d] = take(c);
                Term::J(a, b, d)
            }),
            ("Quot", 3, |c| {
                let [a, b, d] = take(c);
                Term::Quot(a, b, d)
            }),
            ("Cast", 4, |c| {
                let [a, b, d, e] = take(c);
                Term::Cast(a, b, d, e)
            }),
            ("QuotElim", 4, |c| {
                let [motive, method, respect, scrut] = take(c);
                Term::QuotElim {
                    motive,
                    method,
                    respect,
                    scrut,
                }
            }),
            // Two elements in each vector, so a walk that reads only the
            // first element of `params`, `methods` or `indices` disagrees.
            ("Elim", 8, |c| {
                let [p0, p1, motive, m0, m1, i0, i1, scrut] = take(c);
                Term::Elim {
                    fam: GlobalId(7),
                    level_args: Vec::new(),
                    params: vec![*p0, *p1],
                    motive,
                    methods: vec![*m0, *m1],
                    indices: vec![*i0, *i1],
                    scrut,
                }
            }),
        ];
        for (name, arity, build) in builders {
            for position in 0..arity {
                // Indices 0..=4 cover a call-local index, the first owner
                // index, and their images under one enclosing binder.
                for index in 0..=4 {
                    let children = (0..arity)
                        .map(|slot| {
                            if slot == position {
                                Term::Var(index)
                            } else {
                                ty()
                            }
                        })
                        .collect();
                    let term = build(children);
                    for wrapped in [term.clone(), Term::lam(ty(), term)] {
                        assert_eq!(
                            mentions_context_binder_below(&wrapped, call_local),
                            !round_trips(&wrapped),
                            "{name} child {position}, Var({index}): {wrapped:?}"
                        );
                    }
                }
            }
        }
        for leaf in [
            ty(),
            Term::Omega(ken_kernel::Level::zero()),
            Term::const_(GlobalId(7), Vec::new()),
            Term::indformer(GlobalId(7), Vec::new()),
            Term::constructor(GlobalId(7), Vec::new()),
            Term::IntLit(num_bigint::BigInt::from(3)),
        ] {
            assert!(
                !mentions_context_binder_below(&leaf, call_local),
                "{leaf:?}"
            );
            assert!(round_trips(&leaf), "{leaf:?}");
        }
    }

    fn main_symbol(package: &str) -> StableSymbol {
        StableSymbol::declaration(package, &[], "main")
    }

    fn package_id(package: &str) -> StableSymbol {
        StableSymbol::new(SymbolNamespace::Module, vec![package.to_string()])
    }

    fn real_source() -> CompilerSource {
        CompilerSource::new("src/main.ken", "const main : Bool = True")
    }

    fn dependent_source(helper_body: &str) -> CompilerSource {
        CompilerSource::new(
            "src/main.ken",
            format!("const helper : Bool = {helper_body}\nconst main : Bool = helper"),
        )
    }

    fn selector(package: &str, symbol: StableSymbol) -> TargetSelector {
        TargetSelector::StableSymbol {
            package_identity: package_id(package),
            symbol,
            kind: CompilerTargetKind::Executable,
        }
    }

    fn manifest(package: &str) -> CompilerManifest {
        CompilerManifest::new(package, Vec::new())
    }

    fn reemit_with_semantic(
        package: &CheckedCorePackage,
        semantic: CheckedCoreSemanticInputs,
    ) -> CheckedCorePackage {
        let mut header = package.header.clone();
        header.dependency_semantic_hashes = semantic.dependency_semantic_hashes.clone();
        emit_checked_core_package(
            header,
            CheckedCoreArtifactInputs {
                semantic,
                source_identity: package.artifact.source_identity.clone(),
                annotations: package.artifact.annotations.clone(),
            },
        )
        .unwrap()
    }

    fn has_lane(
        lanes: &BTreeMap<StableSymbol, Vec<UnavailableLane>>,
        symbol: &StableSymbol,
        expected: &str,
    ) -> bool {
        lanes
            .get(symbol)
            .into_iter()
            .flatten()
            .any(|lane| lane.lane == expected)
    }

    fn runtime_entrypoint(
        entrypoint: &ExecutableEntrypointPackage,
    ) -> ken_runtime::ExecutableEntrypointPackageMetadata {
        let mut converted = ken_runtime::ExecutableEntrypointPackageMetadata {
            package_identity: entrypoint.package_identity.to_string(),
            package_core_semantic_hash: entrypoint.package_core_semantic_hash,
            package_artifact_hash: entrypoint.package_artifact_hash,
            target_symbol: entrypoint.target_symbol.to_string(),
            target_kind: match entrypoint.target_kind {
                CompilerTargetKind::Executable => {
                    ken_runtime::ExecutableEntrypointTargetKind::Executable
                }
                CompilerTargetKind::Library => ken_runtime::ExecutableEntrypointTargetKind::Library,
                CompilerTargetKind::NonRuntime => {
                    ken_runtime::ExecutableEntrypointTargetKind::NonRuntime
                }
            },
            closure_identity: entrypoint.closure_identity,
            closure_semantic_hash: entrypoint.closure_semantic_hash,
            metadata_identity: entrypoint.metadata_identity,
            closed_entry: runtime_entrypoint_verdict(&entrypoint.closed_entry),
            dependency_closure: runtime_dependency_closure(&entrypoint.dependency_closure),
            required_runtime_support: entrypoint
                .required_runtime_support
                .iter()
                .map(runtime_support)
                .collect(),
            argument_packaging: ken_runtime::ExecutableArgumentPackaging {
                shape: runtime_argument_shape(&entrypoint.argument_packaging.shape),
                evidence_source: entrypoint.argument_packaging.evidence_source.clone(),
            },
            result_observation: ken_runtime::ExecutableResultObservation {
                shape: runtime_result_shape(&entrypoint.result_observation.shape),
                evidence_source: entrypoint.result_observation.evidence_source.clone(),
            },
            trap_contract: ken_runtime::ExecutableTrapContract {
                shape: runtime_trap_shape(&entrypoint.trap_contract.shape),
                blocking_lanes: runtime_lane_map(&entrypoint.trap_contract.blocking_lanes),
            },
            report_contract: ken_runtime::ExecutableReportContract {
                target_closure_identity: entrypoint.report_contract.target_closure_identity,
                target_closure_report_hash: entrypoint.report_contract.target_closure_report_hash,
                evidence_source: entrypoint.report_contract.evidence_source.clone(),
            },
            unsupported_lanes: runtime_lane_map(&entrypoint.unsupported_lanes),
        };
        converted.metadata_identity = ken_runtime::executable_entrypoint_metadata_hash(&converted);
        converted
    }

    fn runtime_entrypoint_verdict(
        verdict: &ExecutableEntrypointVerdict,
    ) -> ken_runtime::ExecutableEntrypointVerdict {
        match verdict {
            ExecutableEntrypointVerdict::ClosedKenOnly => {
                ken_runtime::ExecutableEntrypointVerdict::ClosedKenOnly
            }
            ExecutableEntrypointVerdict::Unavailable { lanes } => {
                ken_runtime::ExecutableEntrypointVerdict::Unavailable {
                    lanes: lanes.iter().map(runtime_lane).collect(),
                }
            }
        }
    }

    fn runtime_dependency_closure(
        closure: &ExecutableDependencyClosure,
    ) -> ken_runtime::ExecutableDependencyClosure {
        match closure {
            ExecutableDependencyClosure::ClosedKenOnly => {
                ken_runtime::ExecutableDependencyClosure::ClosedKenOnly
            }
            ExecutableDependencyClosure::ImportsUnavailable {
                external_symbols,
                imported_declaration_refs,
            } => ken_runtime::ExecutableDependencyClosure::ImportsUnavailable {
                external_symbols: external_symbols.iter().map(ToString::to_string).collect(),
                imported_declaration_refs: imported_declaration_refs
                    .iter()
                    .map(|(declaration, dependency)| {
                        (declaration.to_string(), dependency.to_string())
                    })
                    .collect(),
            },
        }
    }

    fn runtime_support(
        support: &ExecutableRuntimeSupport,
    ) -> ken_runtime::ExecutableRuntimeSupport {
        match support {
            ExecutableRuntimeSupport::RuntimeValues => {
                ken_runtime::ExecutableRuntimeSupport::RuntimeValues
            }
            ExecutableRuntimeSupport::FunctionCalls => {
                ken_runtime::ExecutableRuntimeSupport::FunctionCalls
            }
            ExecutableRuntimeSupport::PrimitiveValues => {
                ken_runtime::ExecutableRuntimeSupport::PrimitiveValues
            }
            ExecutableRuntimeSupport::PrimitiveOperations => {
                ken_runtime::ExecutableRuntimeSupport::PrimitiveOperations
            }
            ExecutableRuntimeSupport::AlgebraicData => {
                ken_runtime::ExecutableRuntimeSupport::AlgebraicData
            }
            ExecutableRuntimeSupport::PatternMatching => {
                ken_runtime::ExecutableRuntimeSupport::PatternMatching
            }
            ExecutableRuntimeSupport::RecordsSigma => {
                ken_runtime::ExecutableRuntimeSupport::RecordsSigma
            }
            ExecutableRuntimeSupport::Dictionaries => {
                ken_runtime::ExecutableRuntimeSupport::Dictionaries
            }
            ExecutableRuntimeSupport::Recursion => ken_runtime::ExecutableRuntimeSupport::Recursion,
            ExecutableRuntimeSupport::TrapReporting => {
                ken_runtime::ExecutableRuntimeSupport::TrapReporting
            }
        }
    }

    fn runtime_argument_shape(
        shape: &ExecutableArgumentShape,
    ) -> ken_runtime::ExecutableArgumentShape {
        match shape {
            ExecutableArgumentShape::ClosedNullary => {
                ken_runtime::ExecutableArgumentShape::ClosedNullary
            }
            ExecutableArgumentShape::CheckedProgramAbi => {
                ken_runtime::ExecutableArgumentShape::ProcessInput {
                    arguments: Vec::new(),
                    environment: Vec::new(),
                    working_directory: Vec::new(),
                }
            }
            ExecutableArgumentShape::UnsupportedRuntimeArguments { parameter_count } => {
                ken_runtime::ExecutableArgumentShape::UnsupportedRuntimeArguments {
                    parameter_count: *parameter_count,
                }
            }
            ExecutableArgumentShape::Unavailable { lane } => {
                ken_runtime::ExecutableArgumentShape::Unavailable {
                    lane: runtime_lane(lane),
                }
            }
        }
    }

    fn runtime_result_shape(shape: &ExecutableResultShape) -> ken_runtime::ExecutableResultShape {
        match shape {
            ExecutableResultShape::RuntimeValue => ken_runtime::ExecutableResultShape::RuntimeValue,
            ExecutableResultShape::Unavailable { lane } => {
                ken_runtime::ExecutableResultShape::Unavailable {
                    lane: runtime_lane(lane),
                }
            }
        }
    }

    fn runtime_trap_shape(shape: &ExecutableTrapShape) -> ken_runtime::ExecutableTrapShape {
        match shape {
            ExecutableTrapShape::RuntimeTrapReport => {
                ken_runtime::ExecutableTrapShape::RuntimeTrapReport
            }
            ExecutableTrapShape::Unavailable { lane } => {
                ken_runtime::ExecutableTrapShape::Unavailable {
                    lane: runtime_lane(lane),
                }
            }
        }
    }

    fn runtime_lane_map(
        lanes: &BTreeMap<StableSymbol, Vec<UnavailableLane>>,
    ) -> BTreeMap<String, Vec<ken_runtime::ExecutableEntrypointUnavailableLane>> {
        lanes
            .iter()
            .map(|(symbol, lanes)| {
                (
                    symbol.to_string(),
                    lanes.iter().map(runtime_lane).collect::<Vec<_>>(),
                )
            })
            .collect()
    }

    fn runtime_lane(lane: &UnavailableLane) -> ken_runtime::ExecutableEntrypointUnavailableLane {
        ken_runtime::ExecutableEntrypointUnavailableLane {
            lane: lane.lane.clone(),
            reason: lane.reason.clone(),
        }
    }

    #[test]
    fn real_source_reaches_checked_core_and_selects_stable_target() {
        let target = main_symbol("nc10_demo");
        let out = compile_ken_source(
            "nc10_demo",
            real_source(),
            TargetSelector::StableSymbol {
                package_identity: package_id("nc10_demo"),
                symbol: target.clone(),
                kind: CompilerTargetKind::Executable,
            },
        )
        .expect("real source compiles through checked-core");

        validate_checked_core_package(&out.package).unwrap();
        assert_eq!(out.report.package_identity, package_id("nc10_demo"));
        assert_eq!(out.report.selected_targets.len(), 1);
        assert_eq!(out.report.selected_targets[0].symbol, target);
        assert_eq!(out.closures.len(), 1);
        assert_eq!(out.closures[0].target.symbol, target);
        assert_eq!(out.executable_entrypoints.len(), 1);
        let entrypoint = &out.executable_entrypoints[0];
        assert_eq!(entrypoint.package_identity, package_id("nc10_demo"));
        assert_eq!(entrypoint.target_symbol, target);
        assert_eq!(
            entrypoint.closure_identity,
            out.closures[0].closure_identity
        );
        assert!(matches!(
            entrypoint.closed_entry,
            ExecutableEntrypointVerdict::ClosedKenOnly
        ));
        assert_eq!(
            entrypoint.dependency_closure,
            ExecutableDependencyClosure::ClosedKenOnly
        );
        assert!(matches!(
            entrypoint.argument_packaging.shape,
            ExecutableArgumentShape::ClosedNullary
        ));
        assert!(entrypoint
            .required_runtime_support
            .contains(&ExecutableRuntimeSupport::RuntimeValues));
        assert!(matches!(
            entrypoint.result_observation.shape,
            ExecutableResultShape::RuntimeValue
        ));
        assert!(matches!(
            entrypoint.trap_contract.shape,
            ExecutableTrapShape::RuntimeTrapReport
        ));
        assert_eq!(
            entrypoint.report_contract.target_closure_identity,
            out.closures[0].closure_identity
        );
        assert_eq!(out.report.checked_core_emission, ReportFact::Emitted);
        assert!(matches!(
            out.report.runtime_lowering,
            ReportFact::Unavailable(UnavailableLane { ref lane, .. })
                if lane == "runtime_lowering_unavailable"
        ));
        assert!(matches!(
            out.report.native_artifact,
            ReportFact::Unavailable(UnavailableLane { ref lane, .. })
                if lane == "native_artifact_unavailable"
        ));
        assert!(matches!(
            out.report.validation_facts,
            ReportFact::Unavailable(UnavailableLane { ref lane, .. })
                if lane == "validation_facts_unavailable"
        ));
    }

    #[test]
    fn compiler_produced_entrypoint_materializes_runtime_packaging() {
        let target = main_symbol("nc20_demo");
        let out = compile_ken_source("nc20_demo", real_source(), selector("nc20_demo", target))
            .expect("real source compiles through checked-core");
        let closure = out.closures.first().expect("selected target closure");
        let program = erase_checked_core_package_for_target(
            &out.package,
            closure.reachable_declarations.iter(),
        )
        .expect("compiler-produced closure lowers to runtime IR");
        let report = ken_runtime::summarize_runtime_ir_program(&program);
        let contract = ken_runtime::executable_artifact_contract_for_runtime_report(
            &program,
            &report,
            out.executable_entrypoints[0].target_symbol.to_string(),
            "ken-elaborator compiler-driver test",
        )
        .expect("runtime contract materializes");
        let entrypoint = runtime_entrypoint(&out.executable_entrypoints[0]);

        let package = ken_runtime::executable_entrypoint_package_for_runtime_contract(
            &program,
            &report,
            &contract,
            entrypoint,
            "ken-elaborator compiler-driver test",
        )
        .expect("runtime entrypoint package materializes");

        assert_eq!(
            package.header.target,
            out.executable_entrypoints[0].target_symbol.to_string()
        );
        assert_eq!(
            package.runtime_artifact,
            ken_runtime::RuntimeArtifactIdentity::from_program(&program)
        );
        assert_eq!(
            package.runtime_report_hash,
            ken_runtime::runtime_ir_program_report_hash(&report)
        );
        assert_eq!(
            package.executable_contract_hash,
            ken_runtime::executable_artifact_contract_hash(&contract)
        );
        assert!(package.header.package_hash != 0);
    }

    #[test]
    fn executable_entrypoint_metadata_identity_is_deterministic_and_content_addressed() {
        let target_selector = selector("entry_stable", main_symbol("entry_stable"));
        let a = compile_ken_source("entry_stable", real_source(), target_selector.clone()).unwrap();
        let b = compile_ken_source("entry_stable", real_source(), target_selector).unwrap();
        assert_eq!(
            a.executable_entrypoints[0].metadata_identity,
            b.executable_entrypoints[0].metadata_identity
        );

        let changed = compile_ken_package_sources(
            &manifest("entry_stable"),
            vec![dependent_source("False")],
            selector("entry_stable", main_symbol("entry_stable")),
        )
        .unwrap();
        assert_ne!(
            a.executable_entrypoints[0].metadata_identity,
            changed.executable_entrypoints[0].metadata_identity,
            "entrypoint identity must move when checked-core closure content moves"
        );
    }

    #[test]
    fn executable_entrypoint_rejects_stale_package_identity() {
        let target = main_symbol("entry_stale");
        let out = compile_ken_source(
            "entry_stale",
            real_source(),
            selector("entry_stale", target),
        )
        .unwrap();
        let mut stale_closure = out.closures[0].clone();
        stale_closure.package_identity = package_id("different_package");

        let err = package_executable_entrypoint(&out.package, &stale_closure).unwrap_err();
        assert!(matches!(
            err,
            CompilerDriverError::EntrypointClosurePackageMismatch {
                field: "package_identity",
                ..
            }
        ));
    }

    #[test]
    fn executable_entrypoint_reports_imported_dependency_as_non_closed() {
        let package_name = "entry_import";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let imported = StableSymbol::declaration("dep_pkg", &["Dep"], "value");
        let dependency = StableSymbol::new(
            SymbolNamespace::Dependency,
            vec!["dep_pkg".to_string(), "checked-core".to_string()],
        );
        let mut table = StableSymbolTable::new();
        table.insert_global(GlobalId(1), target.clone());
        table.insert_global(GlobalId(90), imported.clone());
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::Const {
                id: GlobalId(90),
                level_args: Vec::new(),
            },
            body: Term::Const {
                id: GlobalId(90),
                level_args: Vec::new(),
            },
        };
        let mut semantic = out.package.artifact.semantic.clone();
        semantic.symbols.insert(imported.clone());
        semantic.symbols.insert(dependency.clone());
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic
            .lowerability
            .insert(imported.clone(), LowerabilityStatus::Supported);
        semantic
            .dependency_semantic_hashes
            .insert(dependency.clone(), "sha256:dep".to_string());
        semantic
            .dependency_declaration_refs
            .insert(imported.clone(), dependency);
        let package = reemit_with_semantic(&out.package, semantic);
        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target.clone()),
        )
        .unwrap();
        let entrypoint = package_executable_entrypoint(&package, &closures[0]).unwrap();

        assert!(has_lane(
            &entrypoint.unsupported_lanes,
            &target,
            "non_closed_entrypoint"
        ));
        assert!(has_lane(
            &entrypoint.unsupported_lanes,
            &target,
            "imported_dependency_entrypoint"
        ));
        assert!(matches!(
            entrypoint.dependency_closure,
            ExecutableDependencyClosure::ImportsUnavailable { .. }
        ));
        assert!(matches!(
            entrypoint.closed_entry,
            ExecutableEntrypointVerdict::Unavailable { .. }
        ));
    }

    #[test]
    fn executable_entrypoint_reports_unresolved_dependency_lane() {
        let package_name = "entry_unresolved";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let bool_symbol = StableSymbol::declaration(package_name, &[], "Bool");
        let true_symbol = StableSymbol::constructor(&bool_symbol, "True");
        let mut semantic = out.package.artifact.semantic.clone();
        semantic.data_metadata.remove(&bool_symbol);
        semantic.lowerability.remove(&bool_symbol);
        semantic.lowerability.remove(&true_symbol);
        let package = reemit_with_semantic(&out.package, semantic);
        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target),
        )
        .unwrap();
        let entrypoint = package_executable_entrypoint(&package, &closures[0]).unwrap();

        assert!(entrypoint
            .unsupported_lanes
            .values()
            .flatten()
            .any(|lane| lane.lane == "unresolved_checked_core_symbol"));
        assert!(matches!(
            entrypoint.closed_entry,
            ExecutableEntrypointVerdict::Unavailable { .. }
        ));
    }

    #[test]
    fn executable_entrypoint_reports_unsupported_lowerability_before_native_work() {
        let target = main_symbol("entry_unsupported");
        let mut manifest_target = ManifestTarget::executable(target.clone());
        manifest_target.lowerability = Some(LowerabilityStatus::RequiresFeature {
            feature: "fixture-runtime-feature".to_string(),
            reason: "fixture blocks executable entrypoint packaging".to_string(),
        });
        let manifest = CompilerManifest::new("entry_unsupported", vec![manifest_target]);
        let out =
            compile_ken_package_sources(&manifest, vec![real_source()], TargetSelector::Manifest)
                .unwrap();
        let entrypoint = &out.executable_entrypoints[0];

        assert!(has_lane(
            &entrypoint.unsupported_lanes,
            &target,
            "unsupported_target_lowerability"
        ));
        assert!(matches!(
            entrypoint.closed_entry,
            ExecutableEntrypointVerdict::Unavailable { .. }
        ));
    }

    #[test]
    fn executable_entrypoint_packages_but_rejects_runtime_arguments() {
        let package_name = "entry_args";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let bool_symbol = StableSymbol::declaration(package_name, &[], "Bool");
        let mut table = StableSymbolTable::new();
        table.insert_global(GlobalId(1), target.clone());
        table.insert_global(GlobalId(2), bool_symbol);
        let bool_ty = Term::Const {
            id: GlobalId(2),
            level_args: Vec::new(),
        };
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::pi(bool_ty.clone(), bool_ty.clone()),
            body: Term::lam(bool_ty, Term::var(0)),
        };
        let mut semantic = out.package.artifact.semantic.clone();
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        let package = reemit_with_semantic(&out.package, semantic);
        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target.clone()),
        )
        .unwrap();
        let entrypoint = package_executable_entrypoint(&package, &closures[0]).unwrap();

        assert!(has_lane(
            &entrypoint.unsupported_lanes,
            &target,
            "entrypoint_runtime_arguments_unavailable"
        ));
        assert!(matches!(
            entrypoint.argument_packaging.shape,
            ExecutableArgumentShape::UnsupportedRuntimeArguments { parameter_count: 1 }
        ));
        assert!(entrypoint
            .required_runtime_support
            .contains(&ExecutableRuntimeSupport::FunctionCalls));
    }

    #[test]
    fn target_closure_reaches_declaration_dependencies_and_changes_with_content() {
        let package = "closure_pkg";
        let target = main_symbol(package);
        let helper = StableSymbol::declaration(package, &[], "helper");
        let selector = selector(package, target.clone());
        let true_out = compile_ken_package_sources(
            &manifest(package),
            vec![dependent_source("True")],
            selector.clone(),
        )
        .unwrap();
        let false_out = compile_ken_package_sources(
            &manifest(package),
            vec![dependent_source("False")],
            selector,
        )
        .unwrap();

        let closure = &true_out.closures[0];
        assert!(closure.reachable_declarations.contains(&target));
        assert!(
            closure.reachable_declarations.contains(&helper),
            "helper must be discovered from checked-core declaration bytes, not a hand table"
        );
        assert_ne!(
            true_out.closures[0].closure_identity, false_out.closures[0].closure_identity,
            "reachable checked-core body changes must change target closure identity"
        );
    }

    #[test]
    fn target_closure_preserves_obligations_trust_and_dependencies() {
        let package_name = "closure_meta";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let mut semantic = out.package.artifact.semantic.clone();
        let obligation = StableSymbol::obligation("main.ensures.0");
        let assumption = StableSymbol::assumption(&target, "trusted-fixture");
        let dependency = StableSymbol::new(
            SymbolNamespace::Dependency,
            vec!["dep-pkg".to_string(), "checked-core".to_string()],
        );
        semantic.symbols.insert(obligation.clone());
        semantic.symbols.insert(assumption.clone());
        semantic.symbols.insert(dependency.clone());
        semantic
            .obligations
            .insert(obligation.clone(), b"goal-core".to_vec());
        semantic
            .assumptions
            .insert(assumption.clone(), b"trusted fixture assumption".to_vec());
        semantic.obligation_metadata.insert(
            obligation.clone(),
            ObligationMetadata {
                status: ObligationStatus::Unknown,
                origin: target.clone(),
                affects_runtime_meaning: true,
            },
        );
        semantic.assumption_trust_metadata.insert(
            assumption.clone(),
            AssumptionTrustMetadata {
                kind: AssumptionTrustKind::Hole,
                target: target.clone(),
                affects_runtime_meaning: true,
            },
        );
        semantic
            .trusted_base_delta
            .insert(target.clone(), b"trusted fixture target".to_vec());
        semantic
            .dependency_semantic_hashes
            .insert(dependency.clone(), "sha256:dependency".to_string());
        let package = reemit_with_semantic(&out.package, semantic);

        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target.clone()),
        )
        .unwrap();
        let closure = &closures[0];
        assert!(closure.semantic.obligations.contains_key(&obligation));
        assert!(closure
            .semantic
            .obligation_metadata
            .contains_key(&obligation));
        assert!(closure.semantic.assumptions.contains_key(&assumption));
        assert!(closure
            .semantic
            .assumption_trust_metadata
            .contains_key(&assumption));
        assert!(closure.semantic.trusted_base_delta.contains_key(&target));
        assert!(closure.report.assumptions.contains(&assumption));
        assert!(closure.report.trusted_base_delta.contains(&target));
        assert_eq!(
            closure.report.dependency_semantic_hashes.get(&dependency),
            Some(&"sha256:dependency".to_string())
        );
    }

    #[test]
    fn target_closure_reports_imported_refs_and_dictionary_runtime_fields() {
        let package_name = "closure_nc17";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let imported = StableSymbol::declaration("dep_pkg", &["Dep"], "value");
        let dependency = StableSymbol::new(
            SymbolNamespace::Dependency,
            vec!["dep_pkg".to_string(), "checked-core".to_string()],
        );
        let dictionary = StableSymbol::declaration(package_name, &[], "EqBoolDict");
        let class = StableSymbol::declaration(package_name, &[], "Eq");
        let head = StableSymbol::declaration(package_name, &[], "Bool");
        let table = {
            let mut table = StableSymbolTable::new();
            table.insert_global(GlobalId(1), target.clone());
            table.insert_global(GlobalId(10), dictionary.clone());
            table.insert_global(GlobalId(90), imported.clone());
            table
        };
        let decl = Decl::Transparent {
            id: GlobalId(1),
            level_params: Vec::new(),
            ty: Term::Const {
                id: GlobalId(10),
                level_args: Vec::new(),
            },
            body: Term::Const {
                id: GlobalId(90),
                level_args: Vec::new(),
            },
        };
        let mut semantic = out.package.artifact.semantic.clone();
        for symbol in [&imported, &dependency, &dictionary, &class, &head] {
            semantic.symbols.insert(symbol.clone());
        }
        semantic
            .declarations
            .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
        semantic
            .lowerability
            .insert(imported.clone(), LowerabilityStatus::Supported);
        semantic
            .lowerability
            .insert(dictionary.clone(), LowerabilityStatus::Supported);
        semantic
            .dependency_semantic_hashes
            .insert(dependency.clone(), "sha256:dep".to_string());
        semantic
            .dependency_declaration_refs
            .insert(imported.clone(), dependency.clone());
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
        let package = reemit_with_semantic(&out.package, semantic);

        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target),
        )
        .unwrap();
        let report = &closures[0].report;

        assert_eq!(
            report.imported_declaration_refs.get(&imported),
            Some(&dependency)
        );
        assert!(report.external_symbols.contains(&imported));
        assert!(!report
            .unsupported_lanes
            .values()
            .flatten()
            .any(|lane| lane.lane == "unresolved_checked_core_symbol"));
        assert_eq!(
            report.dictionary_runtime_fields.get(&dictionary),
            Some(&BTreeSet::from(["eq".to_string()]))
        );
        assert_eq!(
            report.dictionary_erased_fields.get(&dictionary),
            Some(&BTreeSet::from(["law".to_string()]))
        );
    }

    #[test]
    fn target_closure_reports_unresolved_references_without_runtime_success() {
        let package_name = "closure_unresolved";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let closure = &out.closures[0];
        let bool_symbol = StableSymbol::declaration(package_name, &[], "Bool");
        let true_symbol = StableSymbol::constructor(&bool_symbol, "True");

        assert!(
            !closure.external_symbols.contains(&bool_symbol),
            "package data metadata resolves constructor families without external fallback"
        );
        assert!(closure.semantic.data_metadata.contains_key(&bool_symbol));

        let mut semantic = out.package.artifact.semantic.clone();
        semantic.data_metadata.remove(&bool_symbol);
        semantic.lowerability.remove(&bool_symbol);
        semantic.lowerability.remove(&true_symbol);
        let package = reemit_with_semantic(&out.package, semantic);
        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target),
        )
        .unwrap();
        let closure = &closures[0];

        assert!(
            closure.external_symbols.contains(&bool_symbol)
                || closure.external_symbols.contains(&true_symbol),
            "declaration references without package metadata must remain explicit externals"
        );
        assert!(closure
            .report
            .unsupported_lanes
            .values()
            .flatten()
            .any(|lane| lane.lane == "unresolved_checked_core_symbol"));
        assert!(matches!(
            closure.report.runtime_lowering,
            ReportFact::Unavailable(UnavailableLane { ref lane, .. })
                if lane == "unresolved_checked_core_symbol"
        ));
    }

    #[test]
    fn target_closure_rejects_dropped_reachable_metadata() {
        let package_name = "closure_gap";
        let target = main_symbol(package_name);
        let out = compile_ken_source(
            package_name,
            real_source(),
            selector(package_name, target.clone()),
        )
        .unwrap();
        let mut semantic = out.package.artifact.semantic.clone();
        let obligation = StableSymbol::obligation("main.ensures.0");
        semantic.symbols.insert(obligation.clone());
        semantic
            .obligations
            .insert(obligation.clone(), b"goal-core".to_vec());
        let package = reemit_with_semantic(&out.package, semantic);

        let err = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target),
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CompilerDriverError::MissingClosureMetadata { section: "obligation", symbol }
                if symbol == obligation
        ));
    }

    #[test]
    fn target_closure_reports_non_lowerable_reachable_members() {
        let package_name = "closure_unsupported";
        let target = main_symbol(package_name);
        let helper = StableSymbol::declaration(package_name, &[], "helper");
        let out = compile_ken_package_sources(
            &manifest(package_name),
            vec![dependent_source("True")],
            selector(package_name, target.clone()),
        )
        .unwrap();
        let mut semantic = out.package.artifact.semantic.clone();
        let status = LowerabilityStatus::Unsupported {
            reason: "fixture helper blocks lowering".to_string(),
        };
        semantic.lowerability.insert(helper.clone(), status);
        semantic
            .unsupported
            .insert(helper.clone(), b"helper blocked".to_vec());
        let package = reemit_with_semantic(&out.package, semantic);

        let closures = compute_target_closures(
            &manifest(package_name),
            &package,
            selector(package_name, target),
        )
        .unwrap();
        assert!(closures[0]
            .report
            .unsupported_lanes
            .get(&helper)
            .unwrap()
            .iter()
            .any(|lane| lane.lane == "non_lowerable_closure_member"));
        assert!(matches!(
            closures[0].report.runtime_lowering,
            ReportFact::Unavailable(_)
        ));
    }

    #[test]
    fn target_selection_report_identity_is_deterministic() {
        let selector = TargetSelector::StableSymbol {
            package_identity: package_id("stable_pkg"),
            symbol: main_symbol("stable_pkg"),
            kind: CompilerTargetKind::Executable,
        };
        let a = compile_ken_source("stable_pkg", real_source(), selector.clone()).unwrap();
        let b = compile_ken_source("stable_pkg", real_source(), selector).unwrap();

        assert_eq!(a.package.core_semantic_hash, b.package.core_semantic_hash);
        assert_eq!(a.package.artifact_hash, b.package.artifact_hash);
        assert_eq!(a.report.report_identity, b.report.report_identity);
    }

    #[test]
    fn manifest_declared_target_selects_library_target() {
        let target = main_symbol("manifest_pkg");
        let manifest = CompilerManifest::new(
            "manifest_pkg",
            vec![ManifestTarget::library(target.clone())],
        );

        let out =
            compile_ken_package_sources(&manifest, vec![real_source()], TargetSelector::Manifest)
                .expect("manifest target selected");

        assert_eq!(out.report.selected_targets[0].symbol, target);
        assert_eq!(
            out.report.selected_targets[0].kind,
            CompilerTargetKind::Library
        );
        assert!(has_lane(
            &out.executable_entrypoints[0].unsupported_lanes,
            &target,
            "non_executable_entrypoint"
        ));
    }

    #[test]
    fn missing_and_ambiguous_targets_reject() {
        let missing = StableSymbol::declaration("missing_pkg", &[], "absent");
        let err = compile_ken_source(
            "missing_pkg",
            real_source(),
            TargetSelector::StableSymbol {
                package_identity: package_id("missing_pkg"),
                symbol: missing.clone(),
                kind: CompilerTargetKind::Executable,
            },
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CompilerDriverError::MissingTarget { symbol } if symbol == missing
        ));

        let manifest = CompilerManifest::new(
            "ambiguous_pkg",
            vec![
                ManifestTarget::executable(main_symbol("ambiguous_pkg")),
                ManifestTarget::library(StableSymbol::declaration("ambiguous_pkg", &[], "other")),
            ],
        );
        let err = compile_ken_package_sources(
            &manifest,
            vec![CompilerSource::new(
                "src/lib.ken",
                "const main : Bool = True\nconst other : Bool = False",
            )],
            TargetSelector::Manifest,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CompilerDriverError::AmbiguousManifestTarget { count: 2, .. }
        ));
    }

    #[test]
    fn manifest_metadata_cannot_select_absent_target() {
        let absent = StableSymbol::declaration("manifest_gap", &[], "absent");
        let manifest = CompilerManifest::new(
            "manifest_gap",
            vec![ManifestTarget::executable(absent.clone())],
        );

        let err =
            compile_ken_package_sources(&manifest, vec![real_source()], TargetSelector::Manifest)
                .unwrap_err();

        assert!(matches!(
            err,
            CompilerDriverError::MissingTarget { symbol } if symbol == absent
        ));
    }

    #[test]
    fn non_runtime_target_is_reported_as_named_unavailable_lane() {
        let target = main_symbol("proof_pkg");
        let manifest = CompilerManifest::new(
            "proof_pkg",
            vec![ManifestTarget::non_runtime(target.clone())],
        );
        let out =
            compile_ken_package_sources(&manifest, vec![real_source()], TargetSelector::Manifest)
                .expect("non-runtime target is selected but marked unavailable");

        let lanes = &out.report.selected_targets[0].lanes;
        assert!(lanes.iter().any(|lane| lane.lane == "non_runtime_target"));
        assert!(out
            .report
            .unsupported_lanes
            .get(&target)
            .unwrap()
            .iter()
            .any(|lane| lane.lane == "non_runtime_target"));
        assert!(has_lane(
            &out.executable_entrypoints[0].unsupported_lanes,
            &target,
            "non_executable_entrypoint"
        ));
    }

    #[test]
    fn unsupported_target_metadata_is_reported_as_named_lane() {
        let target = main_symbol("unsupported_pkg");
        let mut manifest_target = ManifestTarget::executable(target.clone());
        manifest_target.lowerability = Some(LowerabilityStatus::Unsupported {
            reason: "fixture says no runtime lowering".to_string(),
        });
        let manifest = CompilerManifest::new("unsupported_pkg", vec![manifest_target]);

        let out =
            compile_ken_package_sources(&manifest, vec![real_source()], TargetSelector::Manifest)
                .expect("unsupported target metadata remains reportable");

        assert!(out.report.selected_targets[0]
            .lanes
            .iter()
            .any(|lane| lane.lane == "unsupported_target_metadata"));
        assert!(out
            .report
            .unsupported_lanes
            .get(&target)
            .unwrap()
            .iter()
            .any(|lane| lane.lane == "unsupported_target_metadata"));
    }

    #[test]
    fn stale_or_foreign_package_identity_rejects_target_selection() {
        let stale = compile_ken_source(
            "fresh_pkg",
            real_source(),
            TargetSelector::StableSymbol {
                package_identity: package_id("stale_pkg"),
                symbol: main_symbol("fresh_pkg"),
                kind: CompilerTargetKind::Executable,
            },
        )
        .unwrap_err();
        assert!(matches!(
            stale,
            CompilerDriverError::MismatchedPackageIdentity { .. }
        ));

        let foreign = compile_ken_source(
            "fresh_pkg",
            real_source(),
            TargetSelector::StableSymbol {
                package_identity: package_id("fresh_pkg"),
                symbol: main_symbol("other_pkg"),
                kind: CompilerTargetKind::Executable,
            },
        )
        .unwrap_err();
        assert!(matches!(
            foreign,
            CompilerDriverError::TargetFromDifferentPackage { .. }
        ));
    }

    #[test]
    fn root_execution_marker_is_part_of_the_plan_transport_hash() {
        let symbol = StableSymbol::declaration("root_plan", &[], "field");
        let mut plan = NativeEntrypointPlanV1 {
            main: symbol.clone(),
            process_input: symbol.clone(),
            process_input_constructor: symbol.clone(),
            program_caps: symbol.clone(),
            program_caps_constructor: symbol.clone(),
            cap: symbol.clone(),
            authority_constructor: symbol.clone(),
            host_io: symbol.clone(),
            host_exit: symbol.clone(),
            exit_code: symbol.clone(),
            success_constructor: symbol.clone(),
            failure_constructor: symbol.clone(),
            ret_constructor: symbol.clone(),
            list_nil_constructor: symbol.clone(),
            list_cons_constructor: symbol.clone(),
            prod_constructor: symbol,
            authority_name: "FullAccess".to_string(),
            fs_root_spec: ken_host::FsRootSpec::default(),
            symlink: ken_host::SymlinkPolicy::NoFollow,
            resolve_table: None,
            process_declared: false,
            net_scope: 0,
            allow_root_execution: false,
        };
        let stale_hash = fingerprint(&canonical_native_entrypoint_plan_bytes(&plan));
        assert!(plan.matches_transport_hash(stale_hash));
        plan.allow_root_execution = true;
        assert!(!plan.matches_transport_hash(stale_hash));

        plan.allow_root_execution = false;
        plan.fs_root_spec = ken_host::FsRootSpec::ExecutionStartCwd(b"data".to_vec());
        assert!(!plan.matches_transport_hash(stale_hash));

        plan.fs_root_spec = ken_host::FsRootSpec::default();
        assert!(plan.matches_transport_hash(stale_hash));
        plan.symlink = ken_host::SymlinkPolicy::FollowWithinScope;
        assert!(!plan.matches_transport_hash(stale_hash));

        plan.symlink = ken_host::SymlinkPolicy::NoFollow;
        assert!(plan.matches_transport_hash(stale_hash));
        plan.resolve_table = Some(ken_host::FsRootSpec::ExecutionStartCwd(b"hosts".to_vec()));
        assert!(!plan.matches_transport_hash(stale_hash));
        let declared_hash = fingerprint(&canonical_native_entrypoint_plan_bytes(&plan));
        plan.resolve_table = Some(ken_host::FsRootSpec::EffectiveUserHome(b"hosts".to_vec()));
        assert!(!plan.matches_transport_hash(declared_hash));
        plan.resolve_table = Some(ken_host::FsRootSpec::ExecutionStartCwd(b"other".to_vec()));
        assert!(!plan.matches_transport_hash(declared_hash));
    }
}

#[cfg(test)]
mod d1b_role_c1_roster_identity {
    use super::*;

    /// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — every emitted role symbol
    /// is the exact canonical `GlobalId` projection. Entry-only roles also
    /// project from their pre-source identities after their names are rebound.
    ///
    /// **This is the sibling-substitution detector**, and it lives here because
    /// this is the only place both operands exist: the canonical roster
    /// (`CanonicalRuntimeRoles::all()`) and the exact `stable_symbols_for_env`
    /// table. Erasure has neither — it holds no `GlobalId` and no symbol table —
    /// so the comparison cannot be made decode-side, and the decode-side
    /// protection is the semantic-fingerprint integrity check instead.
    ///
    /// ⚠ **The coverage division, because neither half covers the other.** This
    /// catches a **producer bug**: a role wired to the wrong canonical id,
    /// including a same-family sibling such as `IOError.PermissionDenied`
    /// standing in the `NotFound` role, which every arity, family-uniqueness and
    /// existence check accepts because the sibling is a perfectly valid nullary
    /// constructor of the right family. It runs in CI and **cannot** see a stale
    /// or tampered record inside a running process; the fingerprint check owns
    /// that direction.
    ///
    /// ⛔ Not a source scan and not a bare-name check. Each assertion compares a
    /// full `StableSymbol` against `exact_table[canonical_role_global_id]`.
    #[test]
    fn every_emitted_role_equals_its_canonical_global_id_projection() {
        let mut env = ElabEnv::new().expect("prelude env");
        let roles = &env.prelude_env.runtime_roles;
        // The spelling table here is independent of the registration macro:
        // wiring an entry role to a different prelude id must fail, even when
        // both the wrong id and its symbol are otherwise valid. None of these
        // roles occupies a checked-runtime record field, so their projection
        // is checked against the pre-source global identity instead.
        let entry_abi_roles: [(&str, &str, GlobalId); 24] = [
            (
                "process_input_type",
                "ProcessInput",
                roles.process_input_type,
            ),
            ("program_caps_type", "ProgramCaps", roles.program_caps_type),
            (
                "program_caps_constructor",
                "ProgramCaps.MkProgramCaps",
                roles.program_caps_constructor,
            ),
            ("authority_no_access", "NoAccess", roles.authority_no_access),
            ("authority_read_only", "ReadOnly", roles.authority_read_only),
            ("authority_full_access", "FullAccess", roles.authority_full_access),
            ("host_io_type", "HostIO", roles.host_io_type),
            ("host_exit", "host_exit", roles.host_exit),
            ("exit_code_type", "ExitCode", roles.exit_code_type),
            (
                "monotonic_instant_constructor",
                "MonotonicInstant.MkMonotonicInstant",
                roles.monotonic_instant_constructor,
            ),
            (
                "deadline_constructor",
                "Deadline.MkDeadline",
                roles.deadline_constructor,
            ),
            (
                "resource_open_read",
                "ResourceOpenMode.ResourceRead",
                roles.resource_open_read,
            ),
            (
                "resource_open_metadata",
                "ResourceOpenMode.ResourceMetadata",
                roles.resource_open_metadata,
            ),
            (
                "resource_open_write_create",
                "ResourceOpenMode.ResourceWriteCreate",
                roles.resource_open_write_create,
            ),
            (
                "resource_open_write_existing",
                "ResourceOpenMode.ResourceWriteExisting",
                roles.resource_open_write_existing,
            ),
            (
                "mapping_read_only",
                "MappingProt.ReadOnly",
                roles.mapping_read_only,
            ),
            (
                "mapping_read_write",
                "MappingProt.ReadWrite",
                roles.mapping_read_write,
            ),
            ("create_new", "CreatePolicy.CreateNew", roles.create_new),
            (
                "create_or_truncate",
                "CreatePolicy.CreateOrTruncate",
                roles.create_or_truncate,
            ),
            (
                "create_or_keep",
                "CreatePolicy.CreateOrKeep",
                roles.create_or_keep,
            ),
            (
                "create_new_private",
                "CreatePolicy.CreateNewPrivate",
                roles.create_new_private,
            ),
            (
                "file_time_unchanged",
                "FileTime.Unchanged",
                roles.file_time_unchanged,
            ),
            ("file_time_now", "FileTime.Now", roles.file_time_now),
            ("file_time_at", "FileTime.At", roles.file_time_at),
        ];
        for (field, spelling, id) in &entry_abi_roles {
            assert_eq!(
                env.globals.get(*spelling),
                Some(id),
                "entry role {field} must capture its own pre-source identity"
            );
        }
        env.elaborate_file("const two : Nat = Suc (Suc Zero)\nconst rebound : Nat = Zero\n")
            .expect("package source elaborates");
        let replacement = env.globals["rebound"];
        // Constructors cannot all be shadowed by valid source declarations:
        // the constructor-namespace guard rejects them before registration.
        // Perturb the mutable map directly to test this projection boundary
        // even for those roles, while actual source substitutions are covered
        // by the entry-ABI behavior suite.
        for (field, spelling, id) in &entry_abi_roles {
            assert_ne!(replacement, *id, "{field} must have a distinct replacement");
            env.globals.insert((*spelling).to_owned(), replacement);
            assert_ne!(
                env.globals.get(*spelling),
                Some(id),
                "entry role {field} needs an effective binding substitution"
            );
        }

        let (symbols, _table) = stable_symbols_for_env("roster_pkg", &env, false).unwrap();
        let record = checked_runtime_symbols_v1(&env.prelude_env, &symbols)
            .expect("the record builds from the canonical roster");

        // The canonical expectation: role field -> exact_table[canonical id].
        let canonical: BTreeMap<&'static str, StableSymbol> = env
            .prelude_env
            .runtime_roles
            .all()
            .into_iter()
            .map(|(field, id)| {
                let symbol = symbols
                    .get(&id)
                    .unwrap_or_else(|| panic!("canonical role {field} has no stable symbol"))
                    .clone();
                (field, symbol)
            })
            .collect();

        for (field, spelling, id) in &entry_abi_roles {
            assert_eq!(
                canonical.get(field),
                symbols.get(id),
                "entry role {field} must still project the captured {spelling} id"
            );
        }

        let emitted: Vec<(&'static str, StableSymbol)> = vec![
            ("ret", record.spine.ret.clone()),
            ("vis", record.spine.vis.clone()),
            ("in_l", record.spine.in_l.clone()),
            ("in_r", record.spine.in_r.clone()),
            ("fs_family", record.spine.fs_family.clone()),
            ("console_family", record.spine.console_family.clone()),
            ("clock_family", record.spine.clock_family.clone()),
            ("entropy_family", record.spine.entropy_family.clone()),
            ("capability", record.spine.capability.clone()),
            ("result_err", record.spine.result_err.clone()),
            ("result_ok", record.spine.result_ok.clone()),
            ("option_some", record.spine.option_some.clone()),
            ("option_none", record.spine.option_none.clone()),
            ("utf8_invalid", record.spine.utf8_invalid.clone()),
            (
                "file_operation_read_link",
                record.spine.file_operation_read_link.clone(),
            ),
            ("system_names", record.spine.system_names.clone()),
            ("system_processors", record.spine.system_processors.clone()),
            ("process_identity", record.spine.process_identity.clone()),
            (
                "file_operation_create_symbolic_link",
                record.spine.file_operation_create_symbolic_link.clone(),
            ),
            (
                "file_operation_create_hard_link",
                record.spine.file_operation_create_hard_link.clone(),
            ),
            (
                "file_operation_set_times",
                record.spine.file_operation_set_times.clone(),
            ),
            (
                "file_operation_change_owner",
                record.spine.file_operation_change_owner.clone(),
            ),
            ("user_account", record.spine.user_account.clone()),
            ("group_account", record.spine.group_account.clone()),
            ("file_error", record.spine.file_error.clone()),
            (
                "file_operation_read",
                record.spine.file_operation_read.clone(),
            ),
            (
                "file_operation_write",
                record.spine.file_operation_write.clone(),
            ),
            (
                "file_operation_change_mode",
                record.spine.file_operation_change_mode.clone(),
            ),
            (
                "resource_kind_mismatch",
                record.spine.resource_kind_mismatch.clone(),
            ),
            (
                "resource_buffer_limit",
                record.spine.resource_buffer_limit.clone(),
            ),
            (
                "resource_allocation_failed",
                record.spine.resource_allocation_failed.clone(),
            ),
            (
                "resource_invalid_offset",
                record.spine.resource_invalid_offset.clone(),
            ),
            (
                "resource_invalid_bounds",
                record.spine.resource_invalid_bounds.clone(),
            ),
            (
                "resource_no_progress",
                record.spine.resource_no_progress.clone(),
            ),
            (
                "resource_kind_buffer",
                record.spine.resource_kind_symbols[1].clone(),
            ),
            ("read_some", record.spine.read_some.clone()),
            ("read_eof", record.spine.read_eof.clone()),
            ("wrote", record.spine.wrote.clone()),
            ("mk_instant", record.spine.mk_instant.clone()),
            ("monotonic_instant_constructor", record.spine.mk_monotonic_instant.clone()),
            ("deadline_constructor", record.spine.mk_deadline.clone()),
            ("read_chunk", record.spine.read_chunk.clone()),
            ("read_result_eof", record.spine.read_result_eof.clone()),
            ("unit", record.spine.unit.clone()),
            ("bool_false", record.spine.bool_false.clone()),
            ("bool_true", record.spine.bool_true.clone()),
            (
                "file_operation_append",
                record.spine.file_operation_append.clone(),
            ),
            (
                "file_operation_metadata",
                record.spine.file_operation_metadata.clone(),
            ),
            ("file_metadata", record.spine.file_metadata.clone()),
            ("file_kind_file", record.spine.file_kind_file.clone()),
            (
                "file_kind_directory",
                record.spine.file_kind_directory.clone(),
            ),
            ("file_kind_symlink", record.spine.file_kind_symlink.clone()),
            ("file_kind_other", record.spine.file_kind_other.clone()),
            ("file_kind_fifo", record.spine.file_kind_fifo.clone()),
            ("file_kind_socket", record.spine.file_kind_socket.clone()),
            (
                "file_kind_block_device",
                record.spine.file_kind_block_device.clone(),
            ),
            (
                "file_kind_char_device",
                record.spine.file_kind_char_device.clone(),
            ),
            (
                "file_operation_rename",
                record.spine.file_operation_rename.clone(),
            ),
            (
                "file_operation_read_directory",
                record.spine.file_operation_read_directory.clone(),
            ),
            (
                "file_operation_create_directory",
                record.spine.file_operation_create_directory.clone(),
            ),
            (
                "file_operation_remove_file",
                record.spine.file_operation_remove_file.clone(),
            ),
            (
                "file_operation_remove_directory",
                record.spine.file_operation_remove_directory.clone(),
            ),
            ("dir_entry", record.spine.dir_entry.clone()),
            ("directory_entries", record.spine.directory_entries.clone()),
            ("directory_end", record.spine.directory_end.clone()),
            (
                "resource_mapping_limit",
                record.spine.resource_mapping_limit.clone(),
            ),
            (
                "resource_kind_mapping",
                record.spine.resource_kind_symbols[2].clone(),
            ),
            ("io_error_not_found", record.spine.io_errors[0].clone()),
            (
                "io_error_permission_denied",
                record.spine.io_errors[1].clone(),
            ),
            (
                "io_error_capability_denied",
                record.spine.io_errors[2].clone(),
            ),
            ("io_error_broken_pipe", record.spine.io_errors[3].clone()),
            ("io_error_interrupted", record.spine.io_errors[4].clone()),
            ("io_error_already_exists", record.spine.io_errors[5].clone()),
            ("io_error_invalid_input", record.spine.io_errors[6].clone()),
            ("io_error_is_directory", record.spine.io_errors[7].clone()),
            ("io_error_not_directory", record.spine.io_errors[8].clone()),
            ("io_error_not_empty", record.spine.io_errors[9].clone()),
            ("io_error_unsupported", record.spine.io_errors[10].clone()),
            ("io_error_revoked", record.spine.io_errors[11].clone()),
            ("io_error_other", record.spine.io_errors[12].clone()),
            ("process_input", record.process_input.clone()),
            ("list_nil", record.list_nil.clone()),
            ("list_cons", record.list_cons.clone()),
            ("prod", record.prod.clone()),
            ("exit_success", record.exit_success.clone()),
            ("exit_failure", record.exit_failure.clone()),
        ];

        for (field, symbol) in &emitted {
            let expected = canonical
                .get(field)
                .unwrap_or_else(|| panic!("no canonical roster entry named {field}"));
            assert_eq!(
                symbol, expected,
                "emitted role {field} is {symbol} but the canonical GlobalId projects to \
                 {expected} -- the producer wired this role to the wrong id. A same-family \
                 sibling passes every arity, family and existence check, so THIS is the \
                 assertion that catches it."
            );
        }

        // Operations are keyed by symbol rather than positional, so each
        // canonical operation symbol must be a KEY of the emitted map.
        for field in [
            "op_console_read",
            "op_console_write",
            "op_console_flush",
            "op_console_is_terminal",
            "op_clock_wall_now",
            "op_clock_monotonic_now",
            "op_clock_sleep_until",
            "op_entropy_random_bytes",
            "op_fs_read_file",
            "op_fs_write_file",
            "op_fs_append_file",
            "op_fs_metadata",
            "op_fs_create_directory",
            "op_fs_remove_file",
            "op_fs_remove_directory",
            "op_fs_rename",
            "op_fs_change_mode",
            "op_fs_read_link",
            "op_fs_create_symbolic_link",
            "op_fs_create_hard_link",
            "op_fs_set_times",
            "op_fs_change_owner",
        ] {
            let expected = canonical
                .get(field)
                .unwrap_or_else(|| panic!("no canonical roster entry named {field}"));
            assert!(
                record.spine.operations.contains_key(expected),
                "emitted operations map has no entry for canonical role {field} ({expected})"
            );
        }

        // COMPLETENESS, so the loops above cannot go quietly partial: every
        // canonical role has an emitted-record check or entry-ABI identity check.
        let mut covered: BTreeSet<&str> = emitted.iter().map(|(field, _)| *field).collect();
        covered.extend(entry_abi_roles.iter().map(|(field, _, _)| *field));
        covered.extend([
            "op_console_read",
            "op_console_write",
            "op_console_flush",
            "op_console_is_terminal",
            "op_clock_wall_now",
            "op_clock_monotonic_now",
            "op_clock_sleep_until",
            "op_entropy_random_bytes",
            "op_fs_read_file",
            "op_fs_write_file",
            "op_fs_append_file",
            "op_fs_metadata",
            "op_fs_create_directory",
            "op_fs_remove_file",
            "op_fs_remove_directory",
            "op_fs_rename",
            "op_fs_change_mode",
            "op_fs_read_link",
            "op_fs_create_symbolic_link",
            "op_fs_create_hard_link",
            "op_fs_set_times",
            "op_fs_change_owner",
        ]);
        let uncovered: Vec<&&'static str> = canonical
            .keys()
            .filter(|field| !covered.contains(*field))
            .collect();
        assert!(
            uncovered.is_empty(),
            "these canonical roles are asserted by nothing above: {uncovered:?}"
        );
    }
}

#[cfg(test)]
mod d1b_role_c1_roster_projection_is_fail_closed {
    use super::*;

    /// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — an unnameable captured
    /// trust root is a **refusal**, never a smaller roster.
    ///
    /// ⛔ MEASURED: severing exactly one captured id from the
    /// `stable_symbols_for_env` table makes `checked_native_trusted_base_v1`
    /// return `MissingStableSymbol` naming that id, and the positive control
    /// beside it shows the same inputs project a full roster when the mapping is
    /// intact. CLAIMED: the emitted roster is the complete pre-source trusted
    /// base, so admission compares against everything that was captured. THE
    /// GAP: this measures the producer's projection, not the whole emission
    /// path — a later stage could still drop the roster, which the decode-side
    /// integrity check owns.
    ///
    /// **Why the discard this replaces was unsafe, and why a green suite hid
    /// it.** Skipping an unnameable id emits a *smaller authoritative roster*,
    /// and admission compares a package's trust targets against exactly that
    /// artifact — so it would compare against the already-shrunk set and never
    /// learn a trust root went missing. The clean carrier's 107-vs-107 equality
    /// proves the table is complete today; it says nothing about what happens
    /// when it is not, because with a complete table both branches agree. Only
    /// severing a mapping separates them.
    ///
    /// PROMISE CLASS: durable invariant. It asserts a relation between the
    /// captured set and the table, with no count pinned, so a prelude that grows
    /// or shrinks keeps it green.
    #[test]
    fn a_captured_id_absent_from_the_symbol_table_refuses_instead_of_shrinking_the_roster() {
        let mut env = ElabEnv::new().expect("prelude env");
        env.elaborate_file("const two : Nat = Suc (Suc Zero)\n")
            .expect("package source elaborates");

        let (symbols, _table) = stable_symbols_for_env("roster_pkg", &env, false).unwrap();

        // POSITIVE CONTROL: with the table intact the projection succeeds, and
        // it names every captured id. Without this, the refusal below could be
        // caused by inputs that never worked at all.
        let intact = checked_native_trusted_base_v1(&env.prelude_env, &symbols)
            .expect("an intact table projects the whole captured roster");
        assert_eq!(
            intact.targets.len(),
            env.prelude_env.native_trusted_base.len(),
            "the intact projection is not one target per captured id, so the shrink this control \
             is about may already be happening"
        );
        assert!(
            !intact.targets.is_empty(),
            "the captured roster is empty, so severing an entry below would be impossible and \
             the whole control vacuous"
        );

        // THE DISCRIMINATOR: sever exactly one captured id's mapping.
        let victim = *env
            .prelude_env
            .native_trusted_base
            .iter()
            .next()
            .expect("the captured roster is non-empty, asserted above");
        let mut severed = symbols.clone();
        assert!(
            severed.remove(&victim).is_some(),
            "the victim id had no mapping to begin with, so removing it changes nothing and the \
             refusal below would not be caused by this control"
        );

        let error = checked_native_trusted_base_v1(&env.prelude_env, &severed)
            .expect_err("a captured trust root the package cannot name must refuse");
        assert!(
            matches!(
                error,
                CompilerDriverError::MissingStableSymbol { id } if id == victim
            ),
            "the refusal must name the unnameable captured id, got {error:?}"
        );
    }
}

#[cfg(test)]
#[path = "../tests/support/kernel_convoy_terms.rs"]
mod kernel_convoy_terms;

#[cfg(test)]
mod package_route_example_declarations {
    use super::*;

    const PACKAGE: &str = "verify_package_route_repro";
    const DECLARATION: &str = "const main : Bool = True\n";
    const LITERATE: &str = "# Repro\n\n```ken\nconst main : Bool = True\n```\n\n```ken example\nconst zz_example : Bool = main\n```\n";

    fn selector(package: &str) -> TargetSelector {
        TargetSelector::StableSymbol {
            package_identity: package_identity(package),
            symbol: StableSymbol::declaration(package, &[], "main"),
            kind: CompilerTargetKind::NonRuntime,
        }
    }

    fn source_ids(semantic: &CheckedCoreSemanticInputs) -> BTreeSet<StableSymbol> {
        semantic.declarations.keys().cloned().collect()
    }

    /// Promise class: durable invariant. MEASURED: compiling the same checked
    /// declaration as plain Ken and as literate Ken with an example fence
    /// produces identical declaration sets and semantic hashes on the package
    /// and denotation routes. CLAIMED: an example-only declaration cannot enter
    /// either route's admitted semantic closure. THE GAP: the fixture covers
    /// one obligation-free example declaration, not every example form; the
    /// pre-source prelude is shared by both arms, so its lawful growth changes
    /// both hashes together without weakening this comparison.
    #[test]
    fn package_and_denotation_exclude_example_declarations_from_admission() {
        let source_only = CompilerSource::new("repro.ken", DECLARATION);
        let literate = CompilerSource::new("repro.ken.md", LITERATE);

        let package_source =
            compile_ken_source(PACKAGE, source_only.clone(), selector(PACKAGE)).unwrap();
        let package_literate =
            compile_ken_source(PACKAGE, literate.clone(), selector(PACKAGE)).unwrap();
        let expected = BTreeSet::from([StableSymbol::declaration(PACKAGE, &[], "main")]);
        let example = StableSymbol::declaration(PACKAGE, &[], "zz_example");
        assert_eq!(
            source_ids(&package_source.package.artifact.semantic),
            expected
        );
        assert_eq!(
            source_ids(&package_literate.package.artifact.semantic),
            expected,
            "the example-only declaration must not enter semantic.declarations"
        );
        assert!(
            !package_literate
                .package
                .artifact
                .semantic
                .symbols
                .contains(&example),
            "an obligation-free example must not add a package symbol"
        );
        assert_eq!(
            package_literate.package.core_semantic_hash, package_source.package.core_semantic_hash,
            "a checked example without an open obligation must not change the package hash"
        );

        let denotation_source =
            compile_checked_target_denotation(PACKAGE, source_only, "main").unwrap();
        let denotation_literate =
            compile_checked_target_denotation(PACKAGE, literate, "main").unwrap();
        let denotation_declarations = source_ids(&denotation_source.package.artifact.semantic);
        assert!(denotation_declarations.contains(&StableSymbol::declaration(PACKAGE, &[], "main")));
        assert!(
            !denotation_declarations.contains(&StableSymbol::declaration(
                PACKAGE,
                &[],
                "zz_example"
            ))
        );
        assert_eq!(
            source_ids(&denotation_literate.package.artifact.semantic),
            denotation_declarations,
            "the denotation route must preserve its source-only declaration map"
        );
        assert!(
            !denotation_literate
                .package
                .artifact
                .semantic
                .symbols
                .contains(&example),
            "an obligation-free example must not add a denotation symbol"
        );
        assert_eq!(
            denotation_literate.package.core_semantic_hash,
            denotation_source.package.core_semantic_hash,
            "the example must not change the denotation package hash"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: an open call obligation from an example remains in both
    /// compiler-route obligation maps, with the example as origin and a
    /// materialized semantic symbol. CLAIMED: excluding example declarations
    /// from admission does not erase their obligation report. GAP: this row
    /// covers one call-site `requires` obligation.
    #[test]
    fn package_and_denotation_report_open_example_obligations() {
        const SOURCE: &str = r#"# Example obligation

```ken
const ac0_need : String requires Equal Int 0 0 = "ac0-run"
const main : Bool = True
```

```ken example
const zz_example : String = ac0_need
```
"#;
        let package_name = "verify_package_example_obligation";
        let source = CompilerSource::new("example_obligation.ken.md", SOURCE);
        let example = StableSymbol::declaration(package_name, &[], "zz_example");

        let package = compile_ken_source(package_name, source.clone(), selector(package_name))
            .unwrap()
            .package;
        assert!(package.artifact.semantic.symbols.contains(&example));
        assert_eq!(package.artifact.semantic.obligations.len(), 1);
        assert_eq!(package.artifact.semantic.obligation_metadata.len(), 1);
        let package_obligation = package
            .artifact
            .semantic
            .obligation_metadata
            .values()
            .next()
            .unwrap();
        assert_eq!(package_obligation.origin, example);
        assert_eq!(package_obligation.status, ObligationStatus::Unknown);

        let denotation = compile_checked_target_denotation(package_name, source, "main").unwrap();
        assert!(denotation
            .package
            .artifact
            .semantic
            .symbols
            .contains(&example));
        assert_eq!(denotation.package.artifact.semantic.obligations.len(), 1);
        assert_eq!(
            denotation
                .package
                .artifact
                .semantic
                .obligation_metadata
                .len(),
            1
        );
        let denotation_obligation = denotation
            .package
            .artifact
            .semantic
            .obligation_metadata
            .values()
            .next()
            .unwrap();
        assert_eq!(denotation_obligation.origin, example);
        assert_eq!(denotation_obligation.status, ObligationStatus::Unknown);
    }

    /// Promise class: durable invariant. MEASURED: the example creates a
    /// checked Primitive::Literal, but the B1 denotation package has the same
    /// semantic inputs and core hash with or without that example. CLAIMED:
    /// native primitive metadata excludes example-only checked literals.
    /// THE GAP: this reaches a native String literal, not every reduction
    /// class. The production skip mutant must turn this comparison red.
    #[test]
    fn denotation_excludes_example_only_checked_string_literal() {
        let plain = "```ken\nconst main : Bool = True\n```\n";
        let with_literal = "```ken\nconst main : Bool = True\n```\n\
                            ```ken example\nconst zz_ex : String = \"example-only\"\n```\n";
        let mut env = ElabEnv::new().expect("prelude");
        let before = env.env.decls().map(Decl::id).collect::<BTreeSet<_>>();
        env.elaborate_ken_md_file_v1(with_literal)
            .expect("the string-literal example must elaborate");
        assert!(env.globals.contains_key("zz_ex"));
        let literal_ids = env
            .env
            .decls()
            .filter(|decl| {
                !before.contains(&decl.id())
                    && matches!(
                        decl,
                        Decl::Primitive {
                            reduction: ken_kernel::PrimReduction::Literal,
                            ..
                        }
                    )
            })
            .map(Decl::id)
            .collect::<Vec<_>>();
        assert_eq!(
            literal_ids.len(),
            1,
            "the example owns a real literal primitive"
        );
        assert!(env.env.checked_literal(literal_ids[0]).is_some());

        let source = |text| CompilerSource::new("literal.ken.md", text);
        let plain = compile_checked_target_denotation(PACKAGE, source(plain), "main")
            .expect("denotation without example emits");
        let example = compile_checked_target_denotation(PACKAGE, source(with_literal), "main")
            .expect("denotation with example emits");
        assert!(
            example.package.artifact.semantic == plain.package.artifact.semantic,
            "example literal must not enter native primitive metadata or any other semantic lane"
        );
        assert_eq!(
            example.package.core_semantic_hash,
            plain.package.core_semantic_hash
        );
    }

    /// Promise class: durable invariant (42 §3.2, 46 §4). A kernel-checked
    /// Bool convoy may depend on the scrutinee only in its erased Eq domain.
    /// MEASURED: both backend paths return the same Int as an unconvoyed if.
    /// CLAIMED: the motive dependency adds no runtime parameter or argument.
    /// THE GAP: the package's typed erasure plan must feed the method decoder.
    /// The checked-eval leg is `bool_convoy_checked_eval` in
    /// `tests/kernel_convoy_checked_eval.rs`; the two backend legs run in
    /// separate test crates. Parity is by a shared fixture and constant.
    #[test]
    fn kernel_bool_convoy_matches_unconvoyed_runtime_value() {
        use ken_runtime::{
            evaluate_runtime_ir_expr, RuntimeDeclarationKind, RuntimeGroundValue,
            RuntimeIrSeedEnvironment, RuntimeObservation,
        };
        for convoy in [false, true] {
            let mut env = ElabEnv::new().expect("closed prelude");
            let id = super::kernel_convoy_terms::bool_convoy(&mut env.env, &env.globals, convoy).id;
            env.globals.insert("convoy_bool".into(), id);
            let name = if convoy { "bool_convoy" } else { "bool_plain" };
            let target = declaration_symbol(name, "convoy_bool");
            let manifest =
                CompilerManifest::new(name, vec![ManifestTarget::executable(target.clone())]);
            let package =
                emit_package_from_env(
                    &manifest,
                    &[],
                    &env,
                    &[id],
                    &PackageObligations::default(),
                    &BTreeSet::new(),
                    None,
                )
                    .expect("producer emits the checked Ω plan");
            let program =
                crate::erasure::erase_checked_core_package_for_target(&package, [&target])
                    .expect("native lowering consumes the checked plan");
            let lowered = program
                .declarations
                .iter()
                .find(|declaration| declaration.symbol == target.to_string())
                .expect("runtime target selected");
            let RuntimeDeclarationKind::Transparent { body: native } = &lowered.kind else {
                panic!("transparent target required")
            };
            assert_eq!(
                evaluate_runtime_ir_expr(&native, &RuntimeIrSeedEnvironment::empty())
                    .expect("native eval"),
                RuntimeObservation::Returned(RuntimeGroundValue::Int(
                    super::kernel_convoy_terms::EXPECTED.into(),
                )),
            );
        }
    }

    /// Promise class: durable invariant (42 §3.2, 46 §4). Unlike Bool, the
    /// Suc method carries an actual recursive IH binder before its proof.
    /// MEASURED: convoyed and plain Nat cases run at native/interp parity.
    /// CLAIMED: the extra proof slot does not shift n or its IH at runtime.
    /// THE GAP: the runtime match remapper must extend the source telescope.
    /// The checked-eval leg is `nat_convoy_checked_eval` in
    /// `tests/kernel_convoy_checked_eval.rs`; the two backend legs run in
    /// separate test crates. Parity is by a shared fixture and constant.
    #[test]
    fn kernel_nat_match_convoy_keeps_recursive_binders_and_erases_proof() {
        use ken_runtime::{
            evaluate_runtime_ir_expr, RuntimeDeclarationKind, RuntimeGroundValue,
            RuntimeIrSeedEnvironment, RuntimeObservation,
        };
        for convoy in [false, true] {
            let mut env = ElabEnv::new().expect("closed prelude");
            let id = super::kernel_convoy_terms::nat_convoy(&mut env.env, &env.globals, convoy).id;
            env.globals.insert("convoy_nat".into(), id);
            let name = if convoy { "nat_convoy" } else { "nat_plain" };
            let target = declaration_symbol(name, "convoy_nat");
            let manifest =
                CompilerManifest::new(name, vec![ManifestTarget::executable(target.clone())]);
            let package =
                emit_package_from_env(
                    &manifest,
                    &[],
                    &env,
                    &[id],
                    &PackageObligations::default(),
                    &BTreeSet::new(),
                    None,
                )
                    .expect("producer emits Nat plan");
            let program =
                crate::erasure::erase_checked_core_package_for_target(&package, [&target])
                    .expect("native Nat match lowers");
            let lowered = program
                .declarations
                .iter()
                .find(|declaration| declaration.symbol == target.to_string())
                .expect("runtime Nat target selected");
            let RuntimeDeclarationKind::Transparent { body: native } = &lowered.kind else {
                panic!("transparent target required")
            };
            assert_eq!(
                evaluate_runtime_ir_expr(&native, &RuntimeIrSeedEnvironment::empty())
                    .expect("native eval"),
                RuntimeObservation::Returned(RuntimeGroundValue::Int(
                    super::kernel_convoy_terms::EXPECTED.into(),
                )),
            );
        }
    }
}

#[cfg(test)]
mod native_program_example_exclusion {
    use super::*;

    const PKG: &str = "verify_native_example_exclusion";
    const PLAIN: &str = "```ken\nconst base : Bool = True\n```\n";
    const WITH_EXAMPLE: &str = "```ken\nconst base : Bool = True\n```\n\
        ```ken example\nconst zz_ex : Bool = base\n```\n";
    pub(super) const MAIN: &str = "program capabilities FS ReadOnly\n\
        fn main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)\n\
          : HostIO ReadOnly ExitCode = host_pure ReadOnly ExitCode ExitCode.Success\n";

    fn sources(first: &str, main: &str) -> Vec<CompilerSource> {
        vec![
            CompilerSource::new("src/dependency.ken.md", first).with_roots(native_fixture_roots()),
            native_fixture_source(
                "src/main.ken",
                main,
                "import Capability.Process.Exit (host_pure)\n",
            ),
        ]
    }

    // Baseline provisioning for native preparation, not a repair to an
    // existing test: the analogous native-preparation control in checked_core
    // measured 3,936 KiB resident on a fixed 256 MiB Builder stack, leaving
    // 258,208 KiB of numerical headroom. The default 2 MiB harness stack
    // overflows on this new full-program preparation fixture.
    pub(super) fn on_native_stack(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(f)
            .expect("spawn native preparation worker")
            .join()
            .expect("native preparation worker panicked");
    }

    /// Promise class: durable invariant. MEASURED: the same two-source native
    /// program emits the same semantic package, entrypoint plan and checked
    /// host spine with or without a checked example fence. CLAIMED: example
    /// declarations never ship, while ordinary source and prelude bindings do.
    /// THE GAP: the sibling refusal test covers a main that actually reaches
    /// the excluded binding rather than simply never mentioning it.
    #[test]
    fn two_source_native_program_excludes_example_without_changing_plan_or_spine() {
        on_native_stack(|| {
            let plain = prepare_native_program_sources(PKG, sources(PLAIN, MAIN))
                .expect("ordinary native preparation");
            let example = prepare_native_program_sources(PKG, sources(WITH_EXAMPLE, MAIN))
                .expect("a checked example does not enter the native package");
            let symbol = StableSymbol::declaration(PKG, &[], "zz_ex");
            let base = StableSymbol::declaration(PKG, &[], "base");
            let semantic = &example.package.artifact.semantic;
            let baseline = &plain.package.artifact.semantic;
            assert!(semantic.declarations.contains_key(&base));
            assert!(!semantic.declarations.contains_key(&symbol));
            assert!(!semantic.symbols.contains(&symbol));
            assert_eq!(semantic, baseline);
            assert_eq!(
                example.package.core_semantic_hash,
                plain.package.core_semantic_hash
            );
            assert_eq!(example.plan_bytes(), plain.plan_bytes());
            let spine = StableSymbol::new(
                SymbolNamespace::Metadata,
                vec![PKG.to_string(), "HostEffectSpineV1".to_string()],
            );
            assert!(semantic.metadata.contains_key(&spine));
            assert_eq!(semantic.metadata[&spine], baseline.metadata[&spine]);
        });
    }

    /// Promise class: durable invariant. MEASURED: a main in the second source
    /// cannot resolve a checked example declared only in the first; native
    /// preparation returns UnboundName rather than a package. CLAIMED: no
    /// dangling example dependency is laundered into native output. THE GAP:
    /// the E0073 package-closure guard remains covered by the separate package
    /// path in verify_package_example_binding_scope.rs.
    #[test]
    fn native_main_referencing_example_refuses_before_emit() {
        on_native_stack(|| {
            let main = MAIN.replace(
                "host_pure ReadOnly ExitCode ExitCode.Success",
                "host_pure ReadOnly ExitCode (match zz_ex { True |-> ExitCode.Success; False |-> ExitCode.Failure 1 })",
            );
            assert_ne!(main, MAIN, "example-reference fixture must change main");
            let error = prepare_native_program_sources(PKG, sources(WITH_EXAMPLE, &main))
                .expect_err("a main cannot resolve another source's example");
            match error {
                NativeProgramBuildError::Driver(CompilerDriverError::Elaboration(
                    ElabError::UnboundName { name, .. },
                )) => assert_eq!(name, "zz_ex"),
                other => panic!("expected missing example name, got {other:?}"),
            }
        });
    }
}
