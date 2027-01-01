//! Object and linker packaging for starter Ken-only executables.
//!
//! NC23 sits above the executable contract, entrypoint package, platform
//! runtime support report, and Cranelift runtime-IR comparison path. It records
//! object/linker/build facts and smoke-run evidence for one narrow starter host
//! target. Native bytes and linker success remain evidence artifacts, not Ken
//! semantic authority or proof evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cranelift_backend::{
    emit_runtime_ir_object_with_authority, run_runtime_ir_report_with_authority,
};
use crate::platform_runtime_support::validate_entrypoint_metadata_payload;
use crate::{
    CraneliftBackendError, CraneliftObjectArtifact, EXECUTABLE_ENTRYPOINT_PACKAGE_KIND,
    EXECUTABLE_ENTRYPOINT_PACKAGE_VERSION, NativeDifferentialStage,
    NativeRuntimeIrComparisonVerdict, NativeSeedEnvironment, PLATFORM_RUNTIME_SUPPORT_KIND,
    PLATFORM_RUNTIME_SUPPORT_VERSION, PlatformRuntimeEvidenceFact, PlatformRuntimeEvidenceLane,
    PlatformRuntimeSupportReport, RuntimeArtifactIdentity, RuntimeExecutableEntrypointPackage,
    RuntimeExpr, RuntimeGroundValue, RuntimeIrRunReport, RuntimeObservation, RuntimeProgram,
    RuntimeSymbol, LoweringCause, fnv1a_64, platform_runtime_support_report_hash,
    runtime_executable_entrypoint_package_hash,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundProcessEntrypoint {
    pub target_symbol: RuntimeSymbol,
    pub program_caps_constructor: RuntimeSymbol,
    pub authority: u8,
    pub fs_root_spec: ken_host::FsRootSpec,
    pub symlink: ken_host::SymlinkPolicy,
    pub process_declared: bool,
    pub net_scope: u8,
    pub fs_root_binding: u64,
    pub resolve_table: Option<ken_host::FsRootSpec>,
    pub resolve_table_binding: u64,
    pub plan_hash: u64,
    pub allow_root_execution: bool,
    pub root_execution_binding: u64,
    pub ret_constructor: RuntimeSymbol,
    pub process_symbols: crate::NativeProcessSymbols,
}

impl BoundProcessEntrypoint {
    pub fn root_execution_binding_is_valid(&self) -> bool {
        self.root_execution_binding
            == root_execution_plan_binding_v1(self.plan_hash, self.allow_root_execution)
    }

    pub fn fs_root_binding_is_valid(&self) -> bool {
        self.fs_root_binding == fs_root_plan_binding_v1(self.plan_hash, &self.fs_root_spec, self.symlink)
    }

    pub fn resolve_table_binding_is_valid(&self) -> bool {
        self.resolve_table_binding
            == resolve_table_plan_binding_v1(self.plan_hash, self.resolve_table.as_ref())
    }
}

pub fn root_execution_plan_binding_v1(plan_hash: u64, allow_root_execution: bool) -> u64 {
    let mut bytes = b"ken.root-execution-plan-binding.v1\0".to_vec();
    bytes.extend_from_slice(&plan_hash.to_le_bytes());
    bytes.push(u8::from(allow_root_execution));
    fnv1a_64(&bytes)
}

/// The launcher's spelling of the declared symlink policy.
fn follow_flag(symlink: ken_host::SymlinkPolicy) -> u8 {
    match symlink {
        ken_host::SymlinkPolicy::NoFollow => 0,
        ken_host::SymlinkPolicy::FollowWithinScope => 1,
    }
}

pub fn fs_root_plan_binding_v1(
    plan_hash: u64,
    spec: &ken_host::FsRootSpec,
    symlink: ken_host::SymlinkPolicy,
) -> u64 {
    let mut bytes = b"ken.fs-root-plan-binding.v1\0".to_vec();
    bytes.extend_from_slice(&plan_hash.to_le_bytes());
    bytes.extend_from_slice(&spec.tag_v1().to_le_bytes());
    bytes.extend_from_slice(&(spec.bytes().len() as u64).to_le_bytes());
    bytes.extend_from_slice(spec.bytes());
    bytes.push(follow_flag(symlink));
    fnv1a_64(&bytes)
}

pub fn resolve_table_plan_binding_v1(plan_hash: u64, spec: Option<&ken_host::FsRootSpec>) -> u64 {
    let mut bytes = b"ken.resolve-table-plan-binding.v1\0".to_vec();
    bytes.extend_from_slice(&plan_hash.to_le_bytes());
    bytes.push(u8::from(spec.is_some()));
    if let Some(spec) = spec {
        bytes.extend_from_slice(&spec.tag_v1().to_le_bytes());
        bytes.extend_from_slice(&(spec.bytes().len() as u64).to_le_bytes());
        bytes.extend_from_slice(spec.bytes());
    }
    fnv1a_64(&bytes)
}

/// The object of a process, in memory ([`emit_bound_process_object`]).
#[derive(Clone, Debug)]
pub struct BoundProcessObject {
    runtime_artifact: RuntimeArtifactIdentity,
    object_bytes: Vec<u8>,
    trap_catalog: BoundPlannerTrapCatalog,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundProcessExecutableArtifact {
    pub runtime_artifact: RuntimeArtifactIdentity,
    pub target_symbol: RuntimeSymbol,
    pub executable_path: PathBuf,
    pub executable_hash: u64,
    boundary_resource_profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
    trap_catalog: BoundPlannerTrapCatalog,
}

/// The planner catalog carried with, and bound to, one linked runtime artifact.
///
/// Fields stay private so a caller cannot substitute a catalog independently
/// of the artifact identity. This is the same catalog emitted by Cranelift,
/// not a reporter-owned reconstruction.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BoundPlannerTrapCatalog {
    runtime_artifact: RuntimeArtifactIdentity,
    traps: Vec<crate::RuntimeTrap>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeEffectRunOptionsV1 {
    pub arguments: Vec<OsString>,
    pub environment: Vec<(OsString, OsString)>,
    pub cwd: PathBuf,
    pub plan_hash: u64,
}

#[derive(Debug)]
pub enum NativeEffectRunErrorV1 {
    Io(std::io::Error),
    MalformedTrace,
    BindingMismatch,
    ObservationBoundaryUnavailable,
    OperationUnavailable { operation: ken_host::HostOpV1 },
    UnclassifiedRuntimeTrap { terminal_value: i64 },
}

impl fmt::Display for NativeEffectRunErrorV1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "native effect launcher I/O failed: {error}"),
            Self::MalformedTrace => formatter.write_str("native effect trace is malformed"),
            Self::BindingMismatch => {
                formatter.write_str("native effect trace binding does not match the artifact")
            }
            Self::ObservationBoundaryUnavailable => formatter.write_str(
                "native effect observation sink cannot be placed outside the capability root",
            ),
            Self::OperationUnavailable { operation } => write!(
                formatter,
                "host operation {operation:?} is unavailable to native code"
            ),
            Self::UnclassifiedRuntimeTrap { terminal_value } => write!(
                formatter,
                "linked runtime trap token {terminal_value} is malformed or names no trap in the artifact-bound planner catalog"
            ),
        }
    }
}

impl std::error::Error for NativeEffectRunErrorV1 {}

impl From<std::io::Error> for NativeEffectRunErrorV1 {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

fn snapshot_effect_root_v1(
    root: &Path,
) -> Result<BTreeMap<Vec<u8>, ken_host::FsNodeObservationV1>, std::io::Error> {
    fn walk(
        root: &Path,
        relative: &Path,
        output: &mut BTreeMap<Vec<u8>, ken_host::FsNodeObservationV1>,
    ) -> Result<(), std::io::Error> {
        #[cfg(unix)]
        use std::os::unix::ffi::OsStrExt;
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        let directory = root.join(relative);
        let mut entries = fs::read_dir(&directory)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by(|left, right| {
            #[cfg(unix)]
            {
                left.file_name()
                    .as_bytes()
                    .cmp(right.file_name().as_bytes())
            }
            #[cfg(not(unix))]
            {
                left.file_name().cmp(&right.file_name())
            }
        });
        for entry in entries {
            let child = relative.join(entry.file_name());
            let path = root.join(&child);
            let metadata = fs::symlink_metadata(&path)?;
            #[cfg(unix)]
            let key = child.as_os_str().as_bytes().to_vec();
            #[cfg(not(unix))]
            let key = child.to_string_lossy().as_bytes().to_vec();
            let node = if metadata.file_type().is_symlink() {
                let target = fs::read_link(&path)?;
                #[cfg(unix)]
                let target = target.as_os_str().as_bytes().to_vec();
                #[cfg(not(unix))]
                let target = target.to_string_lossy().as_bytes().to_vec();
                ken_host::FsNodeObservationV1 {
                    kind: ken_host::FsNodeKindV1::Symlink,
                    file_bytes: None,
                    symlink_target: Some(target),
                    mode: None,
                }
            } else if metadata.is_dir() {
                ken_host::FsNodeObservationV1 {
                    kind: ken_host::FsNodeKindV1::Directory,
                    file_bytes: None,
                    symlink_target: None,
                    #[cfg(unix)]
                    mode: Some((metadata.mode() & 0o7777) as u16),
                    #[cfg(not(unix))]
                    mode: None,
                }
            } else if metadata.is_file() {
                ken_host::FsNodeObservationV1 {
                    kind: ken_host::FsNodeKindV1::File,
                    file_bytes: Some(fs::read(&path)?),
                    symlink_target: None,
                    #[cfg(unix)]
                    mode: Some((metadata.mode() & 0o7777) as u16),
                    #[cfg(not(unix))]
                    mode: None,
                }
            } else {
                ken_host::FsNodeObservationV1 {
                    kind: ken_host::FsNodeKindV1::Other,
                    file_bytes: None,
                    symlink_target: None,
                    mode: None,
                }
            };
            output.insert(key, node);
            if metadata.is_dir() {
                walk(root, &child, output)?;
            }
        }
        Ok(())
    }

    let mut output = BTreeMap::new();
    walk(root, Path::new(""), &mut output)?;
    Ok(output)
}

fn filesystem_delta_v1(
    before: &BTreeMap<Vec<u8>, ken_host::FsNodeObservationV1>,
    after: &BTreeMap<Vec<u8>, ken_host::FsNodeObservationV1>,
) -> Vec<ken_host::FsDeltaV1> {
    let keys = before
        .keys()
        .chain(after.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    keys.into_iter()
        .filter_map(
            |relative_path| match (before.get(&relative_path), after.get(&relative_path)) {
                (None, Some(node)) => Some(ken_host::FsDeltaV1::Created {
                    relative_path,
                    node: node.clone(),
                }),
                (Some(node), None) => Some(ken_host::FsDeltaV1::Removed {
                    relative_path,
                    node: node.clone(),
                }),
                (Some(before), Some(after)) if before != after => {
                    Some(ken_host::FsDeltaV1::Modified {
                        relative_path,
                        before: before.clone(),
                        after: after.clone(),
                    })
                }
                _ => None,
            },
        )
        .collect()
}

fn decode_signed_root_trap(
    terminal_value: i64,
    catalog: &[crate::RuntimeTrap],
) -> Result<ken_host::RuntimeTrapProvenanceV1, NativeEffectRunErrorV1> {
    let refuse = || NativeEffectRunErrorV1::UnclassifiedRuntimeTrap { terminal_value };
    if terminal_value >= 0 {
        return Err(refuse());
    }
    if let Some(operation) = ken_host::HostOpV1::ALL
        .into_iter()
        .find(|operation| ken_host::operation_unavailable_status_v1(*operation) == terminal_value)
    {
        return Err(NativeEffectRunErrorV1::OperationUnavailable { operation });
    }
    // Unsigned two's-complement negation is defined even for i64::MIN. The
    // token parser then rejects any magnitude that is malformed or absent from
    // this exact artifact's finite catalog.
    let magnitude = (terminal_value as u64).wrapping_neg();
    let index = crate::cranelift_backend::compiled::root_trap_catalog_index(magnitude)
        .ok_or_else(|| refuse())?;
    let trap = catalog.get(index).cloned().ok_or_else(|| refuse())?;
    let planned_identity = index
        .checked_add(1)
        .and_then(|identity| u32::try_from(identity).ok())
        .ok_or_else(|| refuse())?;
    Ok(ken_host::RuntimeTrapProvenanceV1 {
        planned_identity,
        trap,
    })
}

/// Runs the linked checked-source artifact and returns its complete canonical
/// observation. The trace sink is launcher-owned and outside the capability
/// root; stdout/stderr and filesystem deltas are observed by this same call.
/// Admit only a fault whose source, requested units and stated effective
/// limit are consistent with the artifact's authorized deployment profile.
/// Region reservations can fail below their declared bound when the physical
/// backing cannot represent or allocate it; unlike epoch exhaustion their
/// request is the attempted whole reservation, not the declared limit + 1.
/// The control stack has no declared grant, so only its physical backing claim is checked.
fn capacity_failure_matches_profile(
    fault: ken_host::CapacityExhaustedV1,
    profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
) -> bool {
    use ken_host::{CapacityResourceV1 as Resource, CapacityScopeV1 as Scope};
    let (declared, physical_maximum) = match (fault.scope, fault.resource) {
        (Scope::Runtime, Resource::InvocationEpochs) => {
            let limit = u128::from(profile.runtime.invocation_epochs);
            return fault.limit == limit && fault.requested == limit + 1;
        }
        (Scope::Invocation, Resource::EventGenerations) => {
            let limit = u128::from(profile.call_events.event_generations);
            return fault.limit == limit && fault.requested == limit + 1;
        }
        (Scope::Invocation, Resource::LivePendingSlots) => {
            let limit = profile.call_events.live_pending_slots as u128;
            return (fault.limit == limit && fault.requested == limit + 1)
                || (fault.requested == limit && fault.limit < limit);
        }
        (Scope::Invocation, Resource::ControlStackWords) => {
            let word_max = (isize::MAX as usize / std::mem::size_of::<u64>()) as u128;
            return fault.limit <= word_max && fault.limit < fault.requested;
        }
        (Scope::Invocation | Scope::Persistent, resource) => {
            let region = if fault.scope == Scope::Invocation { profile.invocation } else { profile.persistent };
            let word_max = (isize::MAX as usize / std::mem::size_of::<u64>()) as u128;
            let node_words = (crate::boundary_value::BOUNDARY_NODE_STRIDE as usize / 8) as u128;
            match resource {
                Resource::Nodes => (region.nodes as u128, word_max / node_words),
                Resource::Words => (region.words as u128, word_max),
                Resource::DataBytes => (region.data_bytes as u128, isize::MAX as u128),
                Resource::NativeIntLimbs => (region.native_int_limbs as u128, word_max),
                Resource::InvocationEpochs | Resource::EventGenerations | Resource::LivePendingSlots
                | Resource::ControlStackWords => return false,
            }
        }
        _ => return false,
    };
    (fault.requested == declared
        && fault.limit <= physical_maximum
        && fault.limit < fault.requested)
        || (fault.limit == declared && fault.requested > declared)
}

pub fn run_bound_process_effect_observation(
    artifact: &BoundProcessExecutableArtifact,
    options: &NativeEffectRunOptionsV1,
) -> Result<ken_host::EffectObservation, NativeEffectRunErrorV1> {
    run_bound_process_effect_observation_with_stdin(artifact, options, &[])
}

/// Run a linked artifact with one launcher-owned stdin fixture. The fixture is
/// presented as a finite file, so consuming its last byte is followed by a
/// deterministic EOF without pipe scheduling becoming part of the evidence.
pub fn run_bound_process_effect_observation_with_stdin(
    artifact: &BoundProcessExecutableArtifact,
    options: &NativeEffectRunOptionsV1,
    stdin: &[u8],
) -> Result<ken_host::EffectObservation, NativeEffectRunErrorV1> {
    run_bound_process_effect_observation_with_region_end(artifact, options, stdin)
        .map(|(observation, _)| observation)
}

/// [`run_bound_process_effect_observation_with_stdin`], also returning the
/// activation's region counts at entry return. The counts are a native-only
/// side record: the interpreter has no arena, so they are not part of the
/// shared [`ken_host::EffectObservation`].
pub fn run_bound_process_effect_observation_with_region_end(
    artifact: &BoundProcessExecutableArtifact,
    options: &NativeEffectRunOptionsV1,
    stdin: &[u8],
) -> Result<
    (ken_host::EffectObservation, Option<ken_host::ActivationRegionEndV1>),
    NativeEffectRunErrorV1,
> {
    run_bound_process_observation(artifact, options, stdin, None)
}

/// Run a metadata-only witness without reading directory entries or file
/// contents. Both can perturb the very timestamps the witness is measuring.
/// The caller supplies scratch space outside the observed root; no filesystem
/// delta is asserted on this route.
pub fn run_bound_process_metadata_observation(
    artifact: &BoundProcessExecutableArtifact,
    options: &NativeEffectRunOptionsV1,
    scratch: &std::path::Path,
) -> Result<ken_host::EffectObservation, NativeEffectRunErrorV1> {
    let (observation, _) = run_bound_process_observation(artifact, options, &[], Some(scratch))?;
    if observation.effect_trace.iter().any(|event| {
        !matches!(
            event.request,
            ken_host::CanonicalRequestV1::FsMetadata { .. }
                | ken_host::CanonicalRequestV1::FsOpen {
                    mode: ken_host::FsOpenModeV1::Metadata,
                    ..
                }
                | ken_host::CanonicalRequestV1::FsHandleMetadata
                | ken_host::CanonicalRequestV1::ResourceRelease
        )
    }) {
        return Err(NativeEffectRunErrorV1::ObservationBoundaryUnavailable);
    }
    Ok(observation)
}

/// Whether the process ended as `ken_end_by_signal` of its starter ends it: by
/// SIGABRT, because every exit code can be the program's own answer.
fn ended_by_the_starter(status: std::process::ExitStatus) -> bool {
    #[cfg(unix)]
    {
        // SIGABRT has this number on every Unix.
        std::os::unix::process::ExitStatusExt::signal(&status) == Some(6)
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        false
    }
}

fn run_bound_process_observation(
    artifact: &BoundProcessExecutableArtifact,
    options: &NativeEffectRunOptionsV1,
    stdin: &[u8],
    metadata_scratch: Option<&std::path::Path>,
) -> Result<
    (
        ken_host::EffectObservation,
        Option<ken_host::ActivationRegionEndV1>,
    ),
    NativeEffectRunErrorV1,
> {
    if artifact.trap_catalog.runtime_artifact != artifact.runtime_artifact {
        return Err(NativeEffectRunErrorV1::BindingMismatch);
    }
    let cwd = fs::canonicalize(&options.cwd)?;
    let (observation_root, before) = match metadata_scratch {
        Some(scratch) => (scratch, None),
        None => (
            cwd.parent()
                .ok_or(NativeEffectRunErrorV1::ObservationBoundaryUnavailable)?,
            Some(snapshot_effect_root_v1(&cwd)?),
        ),
    };
    let trace_path = observation_root.join(format!(
        "ken-effect-observation-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| NativeEffectRunErrorV1::MalformedTrace)?
            .as_nanos()
    ));
    let stdin_path = observation_root.join(format!(
        "ken-effect-stdin-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| NativeEffectRunErrorV1::MalformedTrace)?
            .as_nanos()
    ));
    fs::write(&stdin_path, stdin)?;
    let stdin_file = fs::File::open(&stdin_path)?;
    let output = Command::new(&artifact.executable_path)
        .args(&options.arguments)
        .env_clear()
        .envs(options.environment.iter().cloned())
        .env("KEN_HOST_OBSERVATION_PATH", &trace_path)
        .current_dir(&cwd)
        .stdin(stdin_file)
        .output();
    let _ = fs::remove_file(&stdin_path);
    let mut output = output?;
    let filesystem_delta = match before {
        Some(before) => filesystem_delta_v1(&before, &snapshot_effect_root_v1(&cwd)?),
        None => Vec::new(),
    };
    let trace_bytes = fs::read(&trace_path)?;
    let _ = fs::remove_file(&trace_path);
    let trace = ken_host::decode_linked_effect_trace(&trace_bytes)
        .map_err(|_| NativeEffectRunErrorV1::MalformedTrace)?;
    if trace.plan_hash != options.plan_hash
        || trace.target_abi_hash != ken_host::TARGET_ABI_MANIFEST_HASH
        || trace.host_effect_abi_hash != ken_host::HOST_EFFECT_ABI_V1_HASH
    {
        return Err(NativeEffectRunErrorV1::BindingMismatch);
    }
    let exit_status = output.status.code().unwrap_or(1);
    // A typed capacity terminal is valid only when its reserved root status
    // and exact bound profile agree. Neither a bare -7 nor an arbitrary
    // negative paired with a forged terminal variant grants fault authority.
    match &trace.terminal_error {
        Some(ken_host::TerminalErrorV1::CapacityExhausted(failure)) => {
            if trace.terminal_value != ken_host::CAPACITY_EXHAUSTED_STATUS_V1
                || !capacity_failure_matches_profile(*failure, artifact.boundary_resource_profile)
                || !ended_by_the_starter(output.status)
            {
                return Err(NativeEffectRunErrorV1::MalformedTrace);
            }
        }
        Some(ken_host::TerminalErrorV1::SelectedCallIntegrity(_)) => {
            if trace.terminal_value != ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1
                || !ended_by_the_starter(output.status)
            {
                return Err(NativeEffectRunErrorV1::MalformedTrace);
            }
        }
        _ => {}
    }
    let terminal_error = if trace.terminal_error.is_some() {
        trace.terminal_error
    } else if output.status.code().is_none() {
        Some(ken_host::TerminalErrorV1::DriverFailure)
    } else if trace.terminal_value < 0 {
        let provenance =
            decode_signed_root_trap(trace.terminal_value, &artifact.trap_catalog.traps)?;
        output.stderr.extend_from_slice(
            format!(
                "ken native trap: {:?}: {}\n",
                provenance.trap.code, provenance.trap.message
            )
            .as_bytes(),
        );
        Some(ken_host::TerminalErrorV1::RuntimeTrap(provenance))
    } else if trace.terminal_value != i64::from(exit_status) {
        Some(ken_host::TerminalErrorV1::MalformedHostAbiField)
    } else {
        None
    };
    // A live count past its region's bound limit cannot come from the bump
    // allocator, which refuses before it stores; refuse the record instead.
    // What loops released has no bound to check.
    if let Some(end) = trace.region_end {
        let profile = artifact.boundary_resource_profile;
        for (counts, limits) in [
            (end.invocation.live, profile.invocation),
            (end.persistent.live, profile.persistent),
        ] {
            if counts.nodes > limits.nodes as u64
                || counts.words > limits.words as u64
                || counts.data_bytes > limits.data_bytes as u64
                || counts.native_int_limbs > limits.native_int_limbs as u64
            {
                return Err(NativeEffectRunErrorV1::MalformedTrace);
            }
        }
    }
    Ok((
        ken_host::EffectObservation {
            stdout: output.stdout,
            stderr: output.stderr,
            filesystem_delta,
            terminal_error,
            effect_trace: trace.effect_trace,
            terminal_exit: trace.terminal_exit,
            exit_status,
        },
        trace.region_end,
    ))
}

pub const OBJECT_LINKER_PACKAGE_KIND: &str = "KenObjectLinkerExecutablePackage";
pub const OBJECT_LINKER_PACKAGE_VERSION: u32 = 1;
pub const OBJECT_LINKER_PACKAGE_SPEC_REF: &str = "docs/program/wp/NC23-object-linker-packaging.md";
pub const STARTER_ENTRY_SYMBOL: &str = "ken_nc23_entrypoint";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerExecutablePackage {
    pub header: ObjectLinkerPackageHeader,
    pub runtime_artifact: RuntimeArtifactIdentity,
    pub runtime_report_hash: u64,
    pub entrypoint_package_hash: u64,
    pub platform_runtime_support_hash: u64,
    pub object_artifact: ObjectLinkerArtifactFile,
    pub executable_artifact: ObjectLinkerArtifactFile,
    pub toolchain: ObjectLinkerToolchainFacts,
    pub smoke: ObjectLinkerSmokeReport,
    pub unavailable_lanes: BTreeSet<ObjectLinkerUnavailableLane>,
    pub unsupported_lanes: BTreeSet<ObjectLinkerUnsupportedLane>,
    /// **`RT-FNSPLIT-C3-ACTIVATION` `D5` — the profile this package was
    /// authorized with, recorded as provenance.**
    ///
    /// ⭐ And it is **included in the package identity** (see
    /// `canonical_object_linker_package_bytes`), which is the half that matters:
    /// recording it in metadata alone would let two packages with **different
    /// authorized resource policy** share one identity, and a consumer checking
    /// identity would not be able to tell them apart. ⇒ Two profiles, two
    /// packages.
    pub boundary_resource_profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerPackageHeader {
    pub package_kind: String,
    pub version: u32,
    pub producer: String,
    pub spec_ref: String,
    pub starter_platform_target: String,
    pub target_symbol: RuntimeSymbol,
    pub package_hash: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerArtifactFile {
    pub kind: ObjectLinkerArtifactKind,
    pub relative_path: String,
    pub artifact_hash: u64,
    pub byte_len: u64,
    pub evidence_source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectLinkerArtifactKind {
    CraneliftObject,
    StarterExecutable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerToolchainFacts {
    pub ken_runtime: ObjectLinkerEvidenceFact,
    pub native_backend: ObjectLinkerEvidenceFact,
    pub backend_verifier: ObjectLinkerEvidenceFact,
    pub object_emission: ObjectLinkerEvidenceFact,
    pub linker_or_finalizer: ObjectLinkerEvidenceFact,
    pub host_platform: ObjectLinkerEvidenceFact,
    pub library_abi: ObjectLinkerEvidenceFact,
    pub c_abi_interop: ObjectLinkerEvidenceFact,
    pub rust_interop: ObjectLinkerEvidenceFact,
    pub cross_package_native_linking: ObjectLinkerEvidenceFact,
    pub whole_compiler_proof: ObjectLinkerEvidenceFact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectLinkerEvidenceFact {
    Available {
        value: String,
        evidence_source: String,
        lane: ObjectLinkerEvidenceLane,
    },
    Unavailable {
        reason: String,
        lane: ObjectLinkerEvidenceLane,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectLinkerEvidenceLane {
    SemanticAuthority,
    Tested,
    BuildArtifact,
    Unavailable,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObjectLinkerUnavailableLane {
    LibraryAbi,
    CAbiInterop,
    RustInterop,
    CrossPackageNativeLinking,
    DynamicLinkDependencySemantics,
    ForeignAbi,
    HostEffectOrFfiExecution,
    TranslationValidation,
    WholeCompilerProof,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObjectLinkerUnsupportedLane {
    NonStarterPlatform,
    NonScalarSmokeObservation,
    StaleArtifactIdentity,
    MissingToolchain,
    LinkerFailure,
    SmokeExecutionFailure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerSmokeReport {
    pub executable_relative_path: String,
    pub expected_stdout: String,
    pub stdout: String,
    pub exit_status: i32,
    pub passed: bool,
    pub evidence_source: String,
}

/// The stack of a native program whose profile does not state one: 1 GiB of
/// addresses. A page of it takes memory only when the program uses it.
pub const PROGRAM_STACK_BYTES: usize = 1 << 30;

/// What a deployment grants a native program: the limits that the runtime support
/// enforces, and the stack that the starter maps.
///
/// The stack stands beside the limits because the runtime support never reads it.
/// Unlike them it has a default, which [`From`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramResourcesV1 {
    pub boundary: crate::boundary_resource_profile::BoundaryResourceProfileV3,
    pub stack_bytes: usize,
}

impl From<crate::boundary_resource_profile::BoundaryResourceProfileV3> for ProgramResourcesV1 {
    fn from(boundary: crate::boundary_resource_profile::BoundaryResourceProfileV3) -> Self {
        Self { boundary, stack_bytes: PROGRAM_STACK_BYTES }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerPackagingOptions {
    pub linker_command: String,
    pub object_relative_path: String,
    pub stub_relative_path: String,
    pub executable_relative_path: String,
    /// **`RT-FNSPLIT-C3-ACTIVATION` `D4`/`D5` — the deployment-authorized
    /// boundary resource profile for this package.**
    ///
    /// ⛔ `None` is a **packaging refusal**, not a default. `§3c`: the profile is
    /// deployment resource policy; the emitter may validate and carry it and
    /// ⛔ may not invent, widen or silently default it. ⇒ Absence is caught by
    /// `validate_options`, ⭐ **before any object is emitted or anything is
    /// linked** — which is `AC-7`'s whole point, and is a different observation
    /// from a starter that links, runs, and then declines to execute.
    pub boundary_resource_profile:
        Option<crate::boundary_resource_profile::BoundaryResourceProfileV3>,
    /// The size of the stack that the starter maps for the program.
    pub stack_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectLinkerPackagingError {
    pub stage: ObjectLinkerPackagingStage,
    pub field: &'static str,
    pub reason: String,
    /// Real linked nonprocess starter capacity refusal, decoded from the
    /// activation-owned typed terminal wire (never inferred from exit status).
    pub capacity_failure: Option<ken_host::CapacityExhaustedV1>,
    /// One-use selected-call gate refusal, decoded from the same owner-backed
    /// linked terminal rather than inferred from an arbitrary negative token.
    pub selected_call_integrity: Option<ken_host::SelectedCallIntegrityFaultV1>,
    /// Preserves a native comparison or object-emission backend cause across
    /// packaging; other stages use their typed stage or fault fields.
    pub source_cause: Option<LoweringCause>,
    /// What [`CraneliftBackendError::refuses_the_program`] says of the error of an object
    /// that was not made. Any other failure is none.
    pub refuses_the_program: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectLinkerPackagingStage {
    /// ⭐ `AC-7` — the deployment resource profile, refused before packaging.
    ResourceProfile,
    PlatformTarget,
    EntrypointPackage,
    PlatformRuntimeSupport,
    RuntimeIrRunReport,
    NativeComparison,
    ObjectEmission,
    Toolchain,
    LinkerOrFinalizer,
    SmokeExecution,
    Hash,
}

impl ObjectLinkerPackagingOptions {
    /// ⛔ **Carries NO profile** — see
    /// [`ObjectLinkerPackagingOptions::boundary_resource_profile`]. A caller
    /// that packages with these options and never names a profile is refused,
    /// which is exactly the intent: ⛔ there is no default resource policy.
    pub fn starter_host() -> Self {
        Self {
            linker_command: "cc".to_string(),
            object_relative_path: "ken-entrypoint.o".to_string(),
            stub_relative_path: "ken-entrypoint-main.c".to_string(),
            executable_relative_path: executable_name("ken-starter"),
            boundary_resource_profile: None,
            stack_bytes: PROGRAM_STACK_BYTES,
        }
    }

    /// The same options, with a deployment-authorized profile named.
    pub fn starter_host_with_profile(profile: impl Into<ProgramResourcesV1>) -> Self {
        let resources = profile.into();
        Self {
            boundary_resource_profile: Some(resources.boundary),
            stack_bytes: resources.stack_bytes,
            ..Self::starter_host()
        }
    }
}

impl ObjectLinkerPackagingError {
    pub fn code(&self) -> ken_diagnostic::Code {
        if self.capacity_failure.is_some() || self.selected_call_integrity.is_some() {
            return LoweringCause::ResourceEnforcement.code();
        }
        match self.stage {
            ObjectLinkerPackagingStage::ResourceProfile
            | ObjectLinkerPackagingStage::EntrypointPackage
            | ObjectLinkerPackagingStage::PlatformRuntimeSupport
            | ObjectLinkerPackagingStage::RuntimeIrRunReport => LoweringCause::Admission.code(),
            // A missing comparison cause is a broken reporter invariant, not
            // permission to relabel a native failure as package admission.
            ObjectLinkerPackagingStage::NativeComparison => self
                .source_cause
                .unwrap_or(LoweringCause::PlannerInvariant)
                .code(),
            // An object-emission I/O failure has no native source cause; a
            // typed backend refusal does and must not collapse to N0006.
            ObjectLinkerPackagingStage::ObjectEmission => self
                .source_cause
                .unwrap_or(LoweringCause::Backend)
                .code(),
            ObjectLinkerPackagingStage::PlatformTarget
            | ObjectLinkerPackagingStage::Toolchain
            | ObjectLinkerPackagingStage::LinkerOrFinalizer
            | ObjectLinkerPackagingStage::SmokeExecution
            | ObjectLinkerPackagingStage::Hash => LoweringCause::Backend.code(),
        }
    }
}

impl fmt::Display for ObjectLinkerPackagingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}/{}: {}", self.stage, self.field, self.reason)
    }
}

impl std::error::Error for ObjectLinkerPackagingError {}

pub fn package_starter_executable_artifact(
    program: &RuntimeProgram,
    entrypoint_package: &RuntimeExecutableEntrypointPackage,
    platform_support: &PlatformRuntimeSupportReport,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    output_dir: impl AsRef<Path>,
    producer: impl Into<String>,
    profile: impl Into<ProgramResourcesV1>,
) -> Result<ObjectLinkerExecutablePackage, ObjectLinkerPackagingError> {
    package_starter_executable_artifact_with_options(
        program,
        entrypoint_package,
        platform_support,
        run_report,
        env,
        output_dir,
        producer,
        &ObjectLinkerPackagingOptions::starter_host_with_profile(profile),
    )
}

/// Package a starter executable from a **package-backed** program.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`: ⛔ resolves the checked role
/// authority through the fail-closed lane before any native work happens. A
/// program that cannot produce one is refused here, not lowered against legacy
/// prelude spellings its own checked package never recorded.
pub fn package_starter_executable_artifact_with_options(
    program: &RuntimeProgram,
    entrypoint_package: &RuntimeExecutableEntrypointPackage,
    platform_support: &PlatformRuntimeSupportReport,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    output_dir: impl AsRef<Path>,
    producer: impl Into<String>,
    options: &ObjectLinkerPackagingOptions,
) -> Result<ObjectLinkerExecutablePackage, ObjectLinkerPackagingError> {
    // `D1b-role-c1`: full admission, not authority alone -- the packaging lane
    // must not admit a program whose trust fails to close against its own
    // pre-source roster.
    let admission = crate::native_program_admission(program).map_err(|err| {
        packaging_error_with_cause(
            ObjectLinkerPackagingStage::NativeComparison,
            LoweringCause::Admission,
            "checked_role_authority",
            err.to_string(),
        )
    })?;
    package_starter_executable_artifact_with_authority(
        program,
        entrypoint_package,
        platform_support,
        run_report,
        env,
        output_dir,
        producer,
        options,
        admission.compilation(),
    )
}

/// Package a starter executable from a **synthetic** hand-built program against
/// an explicitly supplied authority — the profile form, mirroring
/// `package_starter_executable_artifact`.
///
/// ⛔ `#[cfg(test)]`, and the `authority` argument is required.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn package_synthetic_starter_executable_artifact_with_profile(
    program: &RuntimeProgram,
    entrypoint_package: &RuntimeExecutableEntrypointPackage,
    platform_support: &PlatformRuntimeSupportReport,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    output_dir: impl AsRef<Path>,
    producer: impl Into<String>,
    profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
    authority: &crate::NativeProcessSymbols,
) -> Result<ObjectLinkerExecutablePackage, ObjectLinkerPackagingError> {
    package_starter_executable_artifact_with_authority(
        program,
        entrypoint_package,
        platform_support,
        run_report,
        env,
        output_dir,
        producer,
        &ObjectLinkerPackagingOptions::starter_host_with_profile(profile),
        crate::synthetic_admitted_compilation(authority),
    )
}

/// Package a starter executable from a **synthetic** hand-built program against
/// an explicitly supplied authority.
///
/// ⛔ `#[cfg(test)]`, and the `authority` argument is required — a synthetic
/// test cannot omit it and inherit a default. See
/// `crate::native_process_authority::synthetic_test_legacy_authority`.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn package_synthetic_starter_executable_artifact(
    program: &RuntimeProgram,
    entrypoint_package: &RuntimeExecutableEntrypointPackage,
    platform_support: &PlatformRuntimeSupportReport,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    output_dir: impl AsRef<Path>,
    producer: impl Into<String>,
    options: &ObjectLinkerPackagingOptions,
    authority: &crate::NativeProcessSymbols,
) -> Result<ObjectLinkerExecutablePackage, ObjectLinkerPackagingError> {
    package_starter_executable_artifact_with_authority(
        program,
        entrypoint_package,
        platform_support,
        run_report,
        env,
        output_dir,
        producer,
        options,
        crate::synthetic_admitted_compilation(authority),
    )
}

#[allow(clippy::too_many_arguments)]
fn package_starter_executable_artifact_with_authority(
    program: &RuntimeProgram,
    entrypoint_package: &RuntimeExecutableEntrypointPackage,
    platform_support: &PlatformRuntimeSupportReport,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    output_dir: impl AsRef<Path>,
    producer: impl Into<String>,
    options: &ObjectLinkerPackagingOptions,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> Result<ObjectLinkerExecutablePackage, ObjectLinkerPackagingError> {
    validate_options(options)?;
    validate_entrypoint_package(program, entrypoint_package)?;
    validate_platform_support(program, entrypoint_package, platform_support)?;
    validate_runtime_ir_run_report(program, entrypoint_package, run_report)?;

    let native_comparison =
        run_runtime_ir_report_with_authority(program, run_report.clone(), env, admitted);
    match &native_comparison.verdict {
        NativeRuntimeIrComparisonVerdict::RuntimeIrNativeAgreement {
            stage: NativeDifferentialStage::RuntimeIrNativeCompare,
        } => {}
        verdict => {
            return Err(packaging_error_with_cause(
                ObjectLinkerPackagingStage::NativeComparison,
                native_comparison
                    .cause
                    .unwrap_or(LoweringCause::PlannerInvariant),
                "native_runtime_ir_comparison",
                format!("native comparison did not produce starter agreement: {verdict:?}"),
            ));
        }
    }
    let expected_stdout = scalar_smoke_stdout(&run_report.observation.observation)?;

    let output_dir = output_dir.as_ref();
    fs::create_dir_all(output_dir).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "output_dir",
            format!("could not create output directory: {err}"),
        )
    })?;

    let object = emit_runtime_ir_object_with_authority(
        program,
        run_report,
        env,
        STARTER_ENTRY_SYMBOL,
        admitted,
    )
    .map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::ObjectEmission,
            "cranelift_object",
            err.to_string(),
        )
    })?;
    let object_path = output_dir.join(&options.object_relative_path);
    fs::write(&object_path, &object.object_bytes).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::ObjectEmission,
            "object_path",
            format!("could not write object artifact: {err}"),
        )
    })?;

    let stub_path = output_dir.join(&options.stub_relative_path);
    let profile = options.boundary_resource_profile.ok_or_else(|| {
        packaging_error(
            ObjectLinkerPackagingStage::ResourceProfile,
            "boundary_resource_profile",
            "no boundary resource profile reached stub emission".to_string(),
        )
    })?;
    fs::write(&stub_path, starter_c_stub(&profile, options.stack_bytes)).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "stub_path",
            format!("could not write starter finalizer source: {err}"),
        )
    })?;

    let executable_path = output_dir.join(&options.executable_relative_path);
    let linker_version = linker_version(&options.linker_command)?;
    link_starter_executable(
        &options.linker_command,
        &object_path,
        &stub_path,
        &executable_path,
        // ⭐ `C3` `D7` — the non-process starter now links the runtime archive too.
        // ⛔ It passed `None` before, and correctly so: the old stub declared the
        // native-`Int` layout itself and needed no Rust symbol at all. That is
        // exactly what `D7` removed, so the archive is no longer optional here —
        // ⚠ and the pre-existing smoke positives are what said so, by failing to
        // link rather than by failing to run.
        &[ken_runtime_staticlib()?],
    )?;

    let executable_bytes = fs::read(&executable_path).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "executable_path",
            format!("could not read linked executable artifact: {err}"),
        )
    })?;
    let smoke = smoke_executable(
        &executable_path,
        &options.executable_relative_path,
        &expected_stdout,
        profile,
    )?;

    let mut package = ObjectLinkerExecutablePackage {
        header: ObjectLinkerPackageHeader {
            package_kind: OBJECT_LINKER_PACKAGE_KIND.to_string(),
            version: OBJECT_LINKER_PACKAGE_VERSION,
            producer: producer.into(),
            spec_ref: OBJECT_LINKER_PACKAGE_SPEC_REF.to_string(),
            starter_platform_target: platform_support.header.platform_target.clone(),
            target_symbol: entrypoint_package.entrypoint.target_symbol.clone(),
            package_hash: 0,
        },
        runtime_artifact: RuntimeArtifactIdentity::from_program(program),
        runtime_report_hash: runtime_ir_program_report_hash_from_run(run_report),
        entrypoint_package_hash: entrypoint_package.header.package_hash,
        platform_runtime_support_hash: platform_support.header.support_hash,
        object_artifact: object_artifact_file(&object, options),
        executable_artifact: ObjectLinkerArtifactFile {
            kind: ObjectLinkerArtifactKind::StarterExecutable,
            relative_path: options.executable_relative_path.clone(),
            artifact_hash: fnv1a_64(&executable_bytes),
            byte_len: executable_bytes.len() as u64,
            evidence_source: "linked starter executable bytes read after exact linker run"
                .to_string(),
        },
        toolchain: toolchain_facts(&object, &linker_version, platform_support),
        smoke,
        unavailable_lanes: required_unavailable_lanes(),
        unsupported_lanes: BTreeSet::new(),
        boundary_resource_profile: profile,
    };
    package.header.package_hash = object_linker_executable_package_hash(&package);
    validate_package_hash(&package)?;
    Ok(package)
}

/// Build the tested process-shaped native starter used by PX4 and later native
/// lowering stages.
///
/// The produced artifact receives fresh OS argv, environment, and cwd on every
/// invocation. It is a validated runtime artifact, never a proof surface.
#[cfg(test)]
fn link_process_starter_object_artifact(
    object: crate::CraneliftObjectArtifact,
    output_dir: impl AsRef<Path>,
    profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
) -> Result<PathBuf, ObjectLinkerPackagingError> {
    let options = ObjectLinkerPackagingOptions::starter_host_with_profile(profile);
    let output_dir = output_dir.as_ref();
    fs::create_dir_all(output_dir).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "output_dir",
            format!("could not create process starter output directory: {err}"),
        )
    })?;
    let object_path = output_dir.join(&options.object_relative_path);
    fs::write(&object_path, object.object_bytes).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::ObjectEmission,
            "object_path",
            format!("could not write process object artifact: {err}"),
        )
    })?;
    let stub_path = output_dir.join(&options.stub_relative_path);
    let profile = options.boundary_resource_profile.ok_or_else(|| {
        packaging_error(
            ObjectLinkerPackagingStage::ResourceProfile,
            "boundary_resource_profile",
            "no boundary resource profile reached stub emission".to_string(),
        )
    })?;
    fs::write(&stub_path, process_starter_c_stub(&profile)).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "stub_path",
            format!("could not write process starter source: {err}"),
        )
    })?;
    let executable_path = output_dir.join(&options.executable_relative_path);
    link_starter_executable(
        &options.linker_command,
        &object_path,
        &stub_path,
        &executable_path,
        &[ken_runtime_staticlib()?],
    )?;
    Ok(executable_path)
}

#[cfg(test)]
fn build_process_starter_executable_artifact(
    entrypoint: &RuntimeExpr,
    output_dir: impl AsRef<Path>,
) -> Result<PathBuf, ObjectLinkerPackagingError> {
    let object =
        crate::emit_process_entrypoint_object_with_cranelift(entrypoint, STARTER_ENTRY_SYMBOL)
            .map_err(|err| {
                packaging_error(
                    ObjectLinkerPackagingStage::ObjectEmission,
                    "process_cranelift_object",
                    err.to_string(),
                )
            })?;
    link_process_starter_object_artifact(
        object,
        output_dir,
        crate::boundary_resource_profile::starter_smoke_profile(),
    )
}

#[cfg(test)]
fn build_px8tr_nested_post_effect_artifact(
    output_dir: impl AsRef<Path>,
    disable_repair: bool,
) -> Result<
    (
        PathBuf,
        Vec<crate::cranelift_backend::Px8trTrapProvenanceEvent>,
    ),
    ObjectLinkerPackagingError,
> {
    let route = crate::cranelift_backend::emit_px8tr_nested_post_effect_object(
        STARTER_ENTRY_SYMBOL,
        disable_repair,
    )
    .map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::ObjectEmission,
            "px8tr_nested_post_effect_object",
            err.to_string(),
        )
    })?;
    let executable = link_process_starter_object_artifact(
        route.artifact,
        output_dir,
        crate::boundary_resource_profile::starter_smoke_profile(),
    )?;
    Ok((executable, route.provenance))
}

/// Make the object of a process only from an identity-bound `RuntimeProgram` and
/// checked entrypoint metadata. The production surface cannot accept naked IR.
///
/// This writes no file, so a program that is refused leaves none.
pub fn emit_bound_process_object(
    program: &RuntimeProgram,
    entrypoint: &BoundProcessEntrypoint,
) -> Result<BoundProcessObject, ObjectLinkerPackagingError> {
    if !entrypoint.root_execution_binding_is_valid() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "root_execution_binding",
            "root-execution metadata does not match the checked plan binding",
        ));
    }
    if !entrypoint.fs_root_binding_is_valid() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "fs_root_binding",
            "filesystem-root metadata does not match the checked plan binding",
        ));
    }
    if !entrypoint.resolve_table_binding_is_valid() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "resolve_table_binding",
            "resolver-table metadata does not match the checked plan binding",
        ));
    }
    if !program
        .declarations
        .iter()
        .any(|declaration| declaration.symbol == entrypoint.target_symbol)
    {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "target_symbol",
            "checked process target is absent from the exact RuntimeProgram",
        ));
    }
    let caps = RuntimeExpr::Construct {
        constructor: entrypoint.program_caps_constructor.clone(),
        args: vec![RuntimeExpr::Var(1)],
    };
    // Calls carry source argument order. Declaration lowering installs them
    // de Bruijn-nearest first, so `ProgramCaps` becomes runtime binding zero
    // and `ProcessInput` binding one inside the checked main body.
    let tree = RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::DeclarationRef {
            symbol: entrypoint.target_symbol.clone(),
        }),
        args: vec![RuntimeExpr::Var(0), caps],
    };
    // Checked-host erasure deforests both `Ret`-only and effectful HostIO
    // roots. The target call therefore already produces the admitted result;
    // an effect-free root is not a residual ITree requiring a second match.
    let adapter = tree;

    let object = crate::cranelift_backend::emit_bound_process_program_object_with_cranelift(
        program,
        &adapter,
        &entrypoint.process_symbols,
        STARTER_ENTRY_SYMBOL,
    )
    .map_err(|err| emission_error("checked_process_object", &err))?;
    let runtime_artifact = RuntimeArtifactIdentity::from_program(program);
    let trap_catalog = BoundPlannerTrapCatalog {
        runtime_artifact: runtime_artifact.clone(),
        traps: object.trap_catalog,
    };
    Ok(BoundProcessObject {
        runtime_artifact,
        object_bytes: object.object_bytes,
        trap_catalog,
    })
}

/// Write `object`, which was made for this `entrypoint`, and link it to a program that
/// runs, in the folder `output_dir`.
///
/// `libraries` holds the archives that define the program's library functions. The
/// caller has checked them (`49-library-artifact-contract.md` section 6), and these
/// octets are what is linked.
pub fn link_bound_process_starter_executable_artifact(
    object: BoundProcessObject,
    entrypoint: &BoundProcessEntrypoint,
    libraries: &[Vec<u8>],
    output_dir: impl AsRef<Path>,
    profile: impl Into<ProgramResourcesV1>,
) -> Result<BoundProcessExecutableArtifact, ObjectLinkerPackagingError> {
    let BoundProcessObject {
        runtime_artifact,
        object_bytes,
        trap_catalog,
    } = object;
    let options = ObjectLinkerPackagingOptions::starter_host_with_profile(profile);
    let output_dir = output_dir.as_ref();
    fs::create_dir_all(output_dir).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "output_dir",
            format!("could not create checked process output directory: {err}"),
        )
    })?;
    let object_path = output_dir.join(&options.object_relative_path);
    fs::write(&object_path, object_bytes).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::ObjectEmission,
            "object_path",
            format!("could not write checked process object: {err}"),
        )
    })?;
    let stub_path = output_dir.join(&options.stub_relative_path);
    let profile = options.boundary_resource_profile.ok_or_else(|| {
        packaging_error(
            ObjectLinkerPackagingStage::ResourceProfile,
            "boundary_resource_profile",
            "no boundary resource profile reached stub emission".to_string(),
        )
    })?;
    fs::write(
        &stub_path,
        process_starter_c_stub_for_authority(
            entrypoint.authority,
            entrypoint.plan_hash,
            entrypoint.allow_root_execution,
            crate::process_exit_status(crate::ProcessExitCode::Failure(0)).status,
            &entrypoint.fs_root_spec,
            entrypoint.symlink,
            entrypoint.process_declared,
            entrypoint.net_scope,
            entrypoint.resolve_table.as_ref(),
            &profile,
            options.stack_bytes,
        ),
    )
    .map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "stub_path",
            format!("could not write checked process starter: {err}"),
        )
    })?;
    let executable_path = output_dir.join(&options.executable_relative_path);
    let mut archives = Vec::with_capacity(libraries.len() + 1);
    for (index, library) in libraries.iter().enumerate() {
        let path = output_dir.join(format!("library-{index}.a"));
        fs::write(&path, library).map_err(|err| {
            packaging_error(
                ObjectLinkerPackagingStage::LinkerOrFinalizer,
                "library_path",
                format!("could not write a checked library archive: {err}"),
            )
        })?;
        archives.push(path);
    }
    // Last, because it defines names that the libraries use.
    archives.push(ken_runtime_staticlib()?);
    link_starter_executable(
        &options.linker_command,
        &object_path,
        &stub_path,
        &executable_path,
        &archives,
    )?;
    let executable_bytes = fs::read(&executable_path).map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "executable_path",
            format!("could not read checked process executable: {err}"),
        )
    })?;
    Ok(BoundProcessExecutableArtifact {
        runtime_artifact,
        target_symbol: entrypoint.target_symbol.clone(),
        executable_path,
        executable_hash: fnv1a_64(&executable_bytes),
        boundary_resource_profile: profile,
        trap_catalog,
    })
}

pub fn object_linker_executable_package_hash(package: &ObjectLinkerExecutablePackage) -> u64 {
    fnv1a_64(&canonical_object_linker_package_bytes(package))
}

pub fn object_linker_runtime_ir_run_report_hash(run_report: &RuntimeIrRunReport) -> u64 {
    runtime_ir_program_report_hash_from_run(run_report)
}

fn validate_options(
    options: &ObjectLinkerPackagingOptions,
) -> Result<(), ObjectLinkerPackagingError> {
    for (field, value) in [
        ("linker_command", &options.linker_command),
        ("object_relative_path", &options.object_relative_path),
        ("stub_relative_path", &options.stub_relative_path),
        (
            "executable_relative_path",
            &options.executable_relative_path,
        ),
    ] {
        if value.trim().is_empty() {
            return Err(packaging_error(
                ObjectLinkerPackagingStage::Toolchain,
                field,
                "packaging option must be explicit",
            ));
        }
        if Path::new(value).is_absolute() || value.contains("..") {
            return Err(packaging_error(
                ObjectLinkerPackagingStage::Toolchain,
                field,
                "artifact layout records only relative paths, not host absolute paths",
            ));
        }
    }
    // ⭐ `AC-7` — absence of a profile is a refusal at CONFIGURATION time, before
    // an object is emitted or anything is linked. ⛔ Not at activation, and ⛔
    // never a linked executable that starts and then declines to run generated
    // code: that is `§0`'s banned shape.
    //
    // ⚠ Ordered AFTER the toolchain-field checks deliberately. Putting it first
    // reddened `missing_linker_is_explicit_toolchain_failure`, a pre-existing
    // positive that names the stage it expects — and a config error is a config
    // error either way, so there was no reason to renumber someone else's
    // diagnosis to suit a new check. ⭐ `AC-7` asks that the refusal be before
    // packaging, ⛔ not that it precede every other configuration error.
    if options.boundary_resource_profile.is_none() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::ResourceProfile,
            "boundary_resource_profile",
            "no boundary resource profile was supplied; it is deployment \
             resource policy and has no default"
                .to_string(),
        ));
    }
    Ok(())
}

fn validate_entrypoint_package(
    program: &RuntimeProgram,
    package: &RuntimeExecutableEntrypointPackage,
) -> Result<(), ObjectLinkerPackagingError> {
    if package.header.package_kind != EXECUTABLE_ENTRYPOINT_PACKAGE_KIND {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "package_kind",
            "entrypoint package kind is not KenExecutableEntrypointPackage",
        ));
    }
    if package.header.version != EXECUTABLE_ENTRYPOINT_PACKAGE_VERSION {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "version",
            "entrypoint package version is unsupported by NC23",
        ));
    }
    if package.header.package_hash != runtime_executable_entrypoint_package_hash(package) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "package_hash",
            "entrypoint package hash is stale",
        ));
    }
    validate_entrypoint_metadata_payload(package).map_err(|err| {
        packaging_error(
            match err.stage {
                crate::PlatformRuntimeSupportStage::Hash => ObjectLinkerPackagingStage::Hash,
                _ => ObjectLinkerPackagingStage::EntrypointPackage,
            },
            err.field,
            err.reason,
        )
    })?;
    if package.runtime_artifact != RuntimeArtifactIdentity::from_program(program) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "runtime_artifact",
            "entrypoint package was not produced from the exact RuntimeProgram",
        ));
    }
    if package.entrypoint.target_symbol != package.header.target {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "target_symbol",
            "entrypoint target identity is internally inconsistent",
        ));
    }
    Ok(())
}

fn validate_platform_support(
    program: &RuntimeProgram,
    package: &RuntimeExecutableEntrypointPackage,
    support: &PlatformRuntimeSupportReport,
) -> Result<(), ObjectLinkerPackagingError> {
    if support.header.support_kind != PLATFORM_RUNTIME_SUPPORT_KIND {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::PlatformRuntimeSupport,
            "support_kind",
            "platform runtime support report kind is not KenPlatformRuntimeSupport",
        ));
    }
    if support.header.version != PLATFORM_RUNTIME_SUPPORT_VERSION {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::PlatformRuntimeSupport,
            "version",
            "platform runtime support report version is unsupported by NC23",
        ));
    }
    if support.header.support_hash != platform_runtime_support_report_hash(support) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::Hash,
            "platform_runtime_support_hash",
            "platform runtime support report hash is stale",
        ));
    }
    if support.runtime_artifact != RuntimeArtifactIdentity::from_program(program) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::PlatformRuntimeSupport,
            "runtime_artifact",
            "platform runtime support report does not bind the exact RuntimeProgram",
        ));
    }
    if support.entrypoint_package_hash != package.header.package_hash
        || support.entrypoint_metadata_identity != package.entrypoint.metadata_identity
        || support.target != package.entrypoint.target_symbol
        || support.header.target_symbol != package.entrypoint.target_symbol
    {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::PlatformRuntimeSupport,
            "entrypoint_binding",
            "platform runtime support report does not bind the exact entrypoint package",
        ));
    }
    if support.header.platform_target != native_platform_target_name() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::PlatformTarget,
            "platform_target",
            "NC23 starter packaging only supports the exact host starter platform target",
        ));
    }
    if !matches!(
        support.support_facts.starter_platform_target,
        PlatformRuntimeEvidenceFact::Available {
            lane: PlatformRuntimeEvidenceLane::Tested,
            ..
        }
    ) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::PlatformTarget,
            "starter_platform_target",
            "platform support report does not mark the starter target as tested",
        ));
    }
    Ok(())
}

fn validate_runtime_ir_run_report(
    program: &RuntimeProgram,
    package: &RuntimeExecutableEntrypointPackage,
    run_report: &RuntimeIrRunReport,
) -> Result<(), ObjectLinkerPackagingError> {
    let artifact = RuntimeArtifactIdentity::from_program(program);
    if run_report.artifact != artifact || run_report.observation.artifact != artifact {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::RuntimeIrRunReport,
            "artifact",
            "RuntimeIrRunReport does not bind the exact RuntimeProgram artifact",
        ));
    }
    if run_report.evidence.package_identity != program.package_identity
        || run_report.evidence.core_semantic_hash != program.core_semantic_hash
        || run_report.evidence.runtime_artifact_hash != program.artifact_hash
    {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::RuntimeIrRunReport,
            "evidence",
            "RuntimeIrRunReport evidence identity does not match the exact RuntimeProgram",
        ));
    }
    if run_report.observation.target != run_report.target
        || run_report.evidence.target_example != run_report.target.example
        || run_report.evidence.checked_core_shape != run_report.target.checked_core_shape
    {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::RuntimeIrRunReport,
            "target",
            "RuntimeIrRunReport target evidence is internally inconsistent",
        ));
    }
    let mut matching_examples = program.examples.iter().filter(|example| {
        example.name == run_report.target.example
            && example.checked_core_shape == run_report.target.checked_core_shape
    });
    let Some(example) = matching_examples.next() else {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::RuntimeIrRunReport,
            "target",
            "RuntimeIrRunReport target is absent from the exact RuntimeProgram",
        ));
    };
    if matching_examples.next().is_some() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::RuntimeIrRunReport,
            "target",
            "RuntimeIrRunReport target is ambiguous in the exact RuntimeProgram",
        ));
    }
    if !matches!(
        &example.ir,
        crate::RuntimeExpr::DeclarationRef { symbol }
            if symbol == &package.entrypoint.target_symbol
    ) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::RuntimeIrRunReport,
            "target",
            "RuntimeIrRunReport does not evaluate the packaged entrypoint",
        ));
    }
    Ok(())
}

fn scalar_smoke_stdout(
    observation: &RuntimeObservation,
) -> Result<String, ObjectLinkerPackagingError> {
    match observation {
        RuntimeObservation::Returned(RuntimeGroundValue::Int(value)) => Ok(format!("{value}\n")),
        RuntimeObservation::Returned(RuntimeGroundValue::Bool(value)) => {
            Ok(format!("{}\n", i64::from(*value)))
        }
        RuntimeObservation::Returned(_) => Err(packaging_error(
            ObjectLinkerPackagingStage::SmokeExecution,
            "runtime_observation",
            "NC23 starter executable smoke only supports scalar Int/Bool observations",
        )),
        RuntimeObservation::Trapped(trap) => Err(packaging_error(
            ObjectLinkerPackagingStage::SmokeExecution,
            "runtime_observation",
            format!(
                "NC23 starter executable smoke does not yet package trap reports: {}",
                trap.message
            ),
        )),
    }
}

fn link_starter_executable(
    linker: &str,
    object_path: &Path,
    stub_path: &Path,
    executable_path: &Path,
    static_libraries: &[PathBuf],
) -> Result<(), ObjectLinkerPackagingError> {
    link_starter_executable_with_symbols(
        linker,
        object_path,
        stub_path,
        executable_path,
        static_libraries,
        false,
    )
}

// The product link always strips. Only the symbol-inspection tests retain a
// symbol table on a second link of the same object, stub and single archive.
fn link_starter_executable_with_symbols(
    linker: &str,
    object_path: &Path,
    stub_path: &Path,
    executable_path: &Path,
    static_libraries: &[PathBuf],
    retain_symbols: bool,
) -> Result<(), ObjectLinkerPackagingError> {
    let mut command = Command::new(linker);
    command.arg("-Wl,--gc-sections");
    if !retain_symbols {
        command.arg("-s");
    }
    command.arg(object_path).arg(stub_path);
    if !static_libraries.is_empty() {
        command
            .args(static_libraries)
            .arg("-ldl")
            .arg("-lpthread")
            .arg("-lm");
    }
    let output = command
        .arg("-o")
        .arg(executable_path)
        .output()
        .map_err(|err| {
            packaging_error(
                ObjectLinkerPackagingStage::Toolchain,
                "linker_command",
                format!("could not execute linker/finalizer command: {err}"),
            )
        })?;
    if !output.status.success() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "linker_command",
            format!(
                "linker/finalizer failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    Ok(())
}

/// The explicit producer's channel: the path of the support archive that
/// `scripts/build-runtime-support-archive` built on purpose. CI and
/// `scripts/ken-cargo` set it; the side-effect search below is only the
/// fallback when it is unset.
const KEN_RUNTIME_SUPPORT_STATICLIB_ENV: &str = "KEN_RUNTIME_SUPPORT_STATICLIB";

/// **`RT-FNSPLIT-C3-ACTIVATION` `D1`/`§3a` — the starter's ONE runtime-support
/// archive.**
///
/// ⛔ **It links `libken_runtime_support.a` and NOT also `libken_host.a`.**
/// The support archive owns `ken-runtime-support -> ken-host`; linking both
/// would be `§4`'s banned two-archive shape — and the reason it is banned is
/// that a second copy of the host symbols is a second authority for the same
/// contract.
///
/// ⚠ Renamed from `ken_host_staticlib` rather than pointed at a new file, so a
/// reader who knew the old name sees which archive replaced it and why.
/// Prefer the explicit producer's strict environment path; only when unset
/// fall back to finding Cargo's side-effect archive beside the executable.
fn ken_runtime_staticlib() -> Result<std::path::PathBuf, ObjectLinkerPackagingError> {
    if let Some(named) = std::env::var_os(KEN_RUNTIME_SUPPORT_STATICLIB_ENV) {
        let path = std::path::PathBuf::from(named);
        return if path.is_file() {
            Ok(path)
        } else {
            Err(packaging_error(
                ObjectLinkerPackagingStage::Toolchain,
                "ken_runtime_staticlib",
                format!(
                    "{KEN_RUNTIME_SUPPORT_STATICLIB_ENV} names {}, which is not a file",
                    path.display()
                ),
            ))
        };
    }
    let executable = std::env::current_exe().map_err(|error| {
        packaging_error(
            ObjectLinkerPackagingStage::Toolchain,
            "ken_runtime_staticlib",
            format!("cannot locate current Cargo target directory: {error}"),
        )
    })?;
    let mut candidates = Vec::new();
    for directory in executable.ancestors().take(4) {
        for search in [directory.to_path_buf(), directory.join("deps")] {
            if let Ok(entries) = fs::read_dir(search) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                        continue;
                    };
                    if (name == "libken_runtime_support.a"
                        || (name.starts_with("libken_runtime_support-") && name.ends_with(".a")))
                        && path.is_file()
                    {
                        candidates.push(path);
                    }
                }
            }
        }
    }
    candidates.sort_by_key(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok());
    if let Some(candidate) = candidates.pop() {
        return Ok(candidate);
    }
    Err(packaging_error(
        ObjectLinkerPackagingStage::Toolchain,
        "ken_runtime_staticlib",
        "neither KEN_RUNTIME_SUPPORT_STATICLIB nor a Cargo side-effect ken-runtime-support static archive was found",
    ))
}

fn smoke_executable(
    executable_path: &Path,
    executable_relative_path: &str,
    expected_stdout: &str,
    profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
) -> Result<ObjectLinkerSmokeReport, ObjectLinkerPackagingError> {
    let output = Command::new(executable_path).output().map_err(|err| {
        packaging_error(
            ObjectLinkerPackagingStage::SmokeExecution,
            "executable_artifact",
            format!("could not execute starter artifact: {err}"),
        )
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let status = output.status.code().unwrap_or(-1);
    // Only the actual linked starter's own failed-begin handle can write this
    // terminal in the ordinary packaging path. A forged/replaced executable is
    // outside this evidence boundary: the decoder checks the stated artifact
    // and policy, not executable authenticity.
    if status == 1 && output.stdout.is_empty() {
        if let Ok(trace) = ken_host::decode_linked_effect_trace(&output.stderr) {
            if trace.plan_hash == 0
                && trace.target_abi_hash == ken_host::TARGET_ABI_MANIFEST_HASH
                && trace.host_effect_abi_hash == ken_host::HOST_EFFECT_ABI_V1_HASH
                && trace.terminal_exit == ken_host::TerminalExitClass::ControlledTrap
                && trace.effect_trace.is_empty()
            {
                match trace.terminal_error {
                    Some(ken_host::TerminalErrorV1::CapacityExhausted(fault))
                        if trace.terminal_value == ken_host::CAPACITY_EXHAUSTED_STATUS_V1
                            && fault.resource != ken_host::CapacityResourceV1::ControlStackWords
                            && capacity_failure_matches_profile(fault, profile) =>
                    {
                        return Err(ObjectLinkerPackagingError {
                            stage: ObjectLinkerPackagingStage::SmokeExecution,
                            field: if fault.scope == ken_host::CapacityScopeV1::Runtime {
                                "runtime.invocation_epochs"
                            } else {
                                "boundary_resource_profile"
                            },
                            reason: format!("linked starter refused authentic named capacity: {fault:?}"),
                            capacity_failure: Some(fault),
                            selected_call_integrity: None,
                            source_cause: None,
                            refuses_the_program: false,
                        });
                    }
                    Some(ken_host::TerminalErrorV1::SelectedCallIntegrity(fault))
                        if trace.terminal_value == ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1 =>
                    {
                        return Err(ObjectLinkerPackagingError {
                            stage: ObjectLinkerPackagingStage::SmokeExecution,
                            field: "selected_call_integrity",
                            reason: format!("linked starter rejected a selected call ticket: {fault:?}"),
                            capacity_failure: None,
                            selected_call_integrity: Some(fault),
                            source_cause: None,
                            refuses_the_program: false,
                        });
                    }
                    _ => {}
                }
            }
        }
    }
    if !output.status.success() || stdout != expected_stdout {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::SmokeExecution,
            "stdout",
            format!(
                "starter smoke mismatch: status {status}, stdout {:?}, expected {:?}",
                stdout, expected_stdout
            ),
        ));
    }
    Ok(ObjectLinkerSmokeReport {
        executable_relative_path: executable_relative_path.to_string(),
        expected_stdout: expected_stdout.to_string(),
        stdout,
        exit_status: status,
        passed: true,
        evidence_source: "exact linked executable was run once by NC23 smoke packaging".to_string(),
    })
}

fn linker_version(linker: &str) -> Result<String, ObjectLinkerPackagingError> {
    let output = Command::new(linker)
        .arg("--version")
        .output()
        .map_err(|err| {
            packaging_error(
                ObjectLinkerPackagingStage::Toolchain,
                "linker_command",
                format!("could not execute linker/finalizer version command: {err}"),
            )
        })?;
    if !output.status.success() {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::Toolchain,
            "linker_command",
            "linker/finalizer version command failed",
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("unknown linker/finalizer")
        .to_string())
}

fn object_artifact_file(
    object: &CraneliftObjectArtifact,
    options: &ObjectLinkerPackagingOptions,
) -> ObjectLinkerArtifactFile {
    ObjectLinkerArtifactFile {
        kind: ObjectLinkerArtifactKind::CraneliftObject,
        relative_path: options.object_relative_path.clone(),
        artifact_hash: object.object_hash,
        byte_len: object.object_bytes.len() as u64,
        evidence_source: "Cranelift object bytes emitted from exact RuntimeProgram target"
            .to_string(),
    }
}

fn toolchain_facts(
    object: &CraneliftObjectArtifact,
    linker_version: &str,
    support: &PlatformRuntimeSupportReport,
) -> ObjectLinkerToolchainFacts {
    ObjectLinkerToolchainFacts {
        ken_runtime: ObjectLinkerEvidenceFact::Available {
            value: format!("ken-runtime {}", env!("CARGO_PKG_VERSION")),
            evidence_source: "compiled ken-runtime crate version embedded by Cargo".to_string(),
            lane: ObjectLinkerEvidenceLane::BuildArtifact,
        },
        native_backend: ObjectLinkerEvidenceFact::Available {
            value: object.backend_name.clone(),
            evidence_source: "Cranelift object emitter used for this exact object".to_string(),
            lane: ObjectLinkerEvidenceLane::BuildArtifact,
        },
        backend_verifier: ObjectLinkerEvidenceFact::Available {
            value: format!("Cranelift verifier passed: {}", object.verifier_passed),
            evidence_source: "Cranelift verifier ran before object emission".to_string(),
            lane: ObjectLinkerEvidenceLane::Tested,
        },
        object_emission: ObjectLinkerEvidenceFact::Available {
            value: format!("object hash {:016x}", object.object_hash),
            evidence_source: "object bytes emitted and hashed by NC23 packaging".to_string(),
            lane: ObjectLinkerEvidenceLane::BuildArtifact,
        },
        linker_or_finalizer: ObjectLinkerEvidenceFact::Available {
            value: linker_version.to_string(),
            evidence_source: "linker/finalizer --version from the exact packaging run".to_string(),
            lane: ObjectLinkerEvidenceLane::BuildArtifact,
        },
        host_platform: ObjectLinkerEvidenceFact::Available {
            value: support.header.platform_target.clone(),
            evidence_source: "NC21 starter platform runtime support report".to_string(),
            lane: ObjectLinkerEvidenceLane::Tested,
        },
        library_abi: unavailable("library ABI is outside NC23 executable packaging"),
        c_abi_interop: unavailable("C ABI interop is outside NC23 executable packaging"),
        rust_interop: unavailable("Rust interop is outside NC23 executable packaging"),
        cross_package_native_linking: unavailable(
            "cross-package native linking is outside NC23 executable packaging",
        ),
        whole_compiler_proof: unavailable(
            "linker success and smoke execution are not whole-compiler proof",
        ),
    }
}

fn unavailable(reason: &str) -> ObjectLinkerEvidenceFact {
    ObjectLinkerEvidenceFact::Unavailable {
        reason: reason.to_string(),
        lane: ObjectLinkerEvidenceLane::Unavailable,
    }
}

fn required_unavailable_lanes() -> BTreeSet<ObjectLinkerUnavailableLane> {
    BTreeSet::from([
        ObjectLinkerUnavailableLane::LibraryAbi,
        ObjectLinkerUnavailableLane::CAbiInterop,
        ObjectLinkerUnavailableLane::RustInterop,
        ObjectLinkerUnavailableLane::CrossPackageNativeLinking,
        ObjectLinkerUnavailableLane::DynamicLinkDependencySemantics,
        ObjectLinkerUnavailableLane::ForeignAbi,
        ObjectLinkerUnavailableLane::HostEffectOrFfiExecution,
        ObjectLinkerUnavailableLane::TranslationValidation,
        ObjectLinkerUnavailableLane::WholeCompilerProof,
    ])
}

fn runtime_ir_program_report_hash_from_run(run_report: &RuntimeIrRunReport) -> u64 {
    let mut out = String::new();
    push_field(&mut out, "evaluator", "direct_runtime_ir_evaluator_v1");
    push_field(&mut out, "target.example", &run_report.target.example);
    push_field(
        &mut out,
        "target.checked_core_shape",
        &run_report.target.checked_core_shape,
    );
    push_runtime_artifact(&mut out, "artifact", &run_report.artifact);
    push_runtime_artifact(
        &mut out,
        "observation.artifact",
        &run_report.observation.artifact,
    );
    push_field(
        &mut out,
        "observation.target.example",
        &run_report.observation.target.example,
    );
    push_field(
        &mut out,
        "observation.target.checked_core_shape",
        &run_report.observation.target.checked_core_shape,
    );
    push_runtime_observation(&mut out, &run_report.observation.observation);
    push_field(
        &mut out,
        "observation.evidence_source",
        &run_report.observation.evidence_source,
    );
    push_field(
        &mut out,
        "evidence.package_identity",
        &run_report.evidence.package_identity,
    );
    push_field(
        &mut out,
        "evidence.core_semantic_hash",
        &format!("{:016x}", run_report.evidence.core_semantic_hash),
    );
    push_field(
        &mut out,
        "evidence.runtime_artifact_hash",
        &format!("{:016x}", run_report.evidence.runtime_artifact_hash),
    );
    push_field(
        &mut out,
        "evidence.target_example",
        &run_report.evidence.target_example,
    );
    push_field(
        &mut out,
        "evidence.checked_core_shape",
        &run_report.evidence.checked_core_shape,
    );
    for (key, value) in &run_report.evidence.evidence_sources {
        push_field(&mut out, "evidence_source.key", key);
        push_field(&mut out, "evidence_source.value", value);
    }
    for unavailable in &run_report.evidence.unavailable {
        push_field(&mut out, "evidence.unavailable", unavailable);
    }
    fnv1a_64(&out.into_bytes())
}

fn validate_package_hash(
    package: &ObjectLinkerExecutablePackage,
) -> Result<(), ObjectLinkerPackagingError> {
    if package.header.package_hash != object_linker_executable_package_hash(package) {
        return Err(packaging_error(
            ObjectLinkerPackagingStage::Hash,
            "package_hash",
            "object/linker executable package hash is stale",
        ));
    }
    Ok(())
}

fn canonical_object_linker_package_bytes(package: &ObjectLinkerExecutablePackage) -> Vec<u8> {
    let mut out = String::new();
    push_field(&mut out, "kind", &package.header.package_kind);
    // ⭐ `C3` `D5` — the authorized profile is part of the package IDENTITY, not
    // only its metadata. ⛔ Recording it beside the identity would let two
    // packages with different authorized resource policy hash the same, and a
    // consumer checking identity could not tell them apart.
    //
    // ⭐ Emitted by walking the profile's own closed inventory rather than by
    // listing eight fields here: a resource added to `BoundaryResource::ALL`
    // joins the identity automatically, and ⛔ cannot be forgotten in this
    // function.
    push_field(
        &mut out,
        "runtime_invocation_epochs",
        &package
            .boundary_resource_profile
            .runtime
            .invocation_epochs
            .to_string(),
    );
    push_field(
        &mut out, "call_event_generations",
        &package.boundary_resource_profile.call_events.event_generations.to_string(),
    );
    push_field(
        &mut out, "call_live_pending_slots",
        &package.boundary_resource_profile.call_events.live_pending_slots.to_string(),
    );
    for scope in crate::boundary_resource_profile::BoundaryResourceScope::ALL {
        for resource in crate::boundary_resource_profile::BoundaryResource::ALL {
            push_field(
                &mut out,
                "boundary_resource_limit",
                &format!(
                    "{}/{}={}",
                    scope.name(),
                    resource.name(),
                    package.boundary_resource_profile.limit(scope, resource)
                ),
            );
        }
    }
    push_field(&mut out, "version", &package.header.version.to_string());
    push_field(&mut out, "producer", &package.header.producer);
    push_field(&mut out, "spec_ref", &package.header.spec_ref);
    push_field(
        &mut out,
        "starter_platform_target",
        &package.header.starter_platform_target,
    );
    push_field(&mut out, "target_symbol", &package.header.target_symbol);
    push_field(
        &mut out,
        "runtime_package_identity",
        &package.runtime_artifact.package_identity,
    );
    push_field(
        &mut out,
        "runtime_core_semantic_hash",
        &format!("{:016x}", package.runtime_artifact.core_semantic_hash),
    );
    push_field(
        &mut out,
        "runtime_artifact_hash",
        &format!("{:016x}", package.runtime_artifact.artifact_hash),
    );
    push_field(
        &mut out,
        "runtime_report_hash",
        &format!("{:016x}", package.runtime_report_hash),
    );
    push_field(
        &mut out,
        "entrypoint_package_hash",
        &format!("{:016x}", package.entrypoint_package_hash),
    );
    push_field(
        &mut out,
        "platform_runtime_support_hash",
        &format!("{:016x}", package.platform_runtime_support_hash),
    );
    push_artifact(&mut out, &package.object_artifact);
    push_artifact(&mut out, &package.executable_artifact);
    push_smoke(&mut out, &package.smoke);
    push_fact(&mut out, "ken_runtime", &package.toolchain.ken_runtime);
    push_fact(
        &mut out,
        "native_backend",
        &package.toolchain.native_backend,
    );
    push_fact(
        &mut out,
        "backend_verifier",
        &package.toolchain.backend_verifier,
    );
    push_fact(
        &mut out,
        "object_emission",
        &package.toolchain.object_emission,
    );
    push_fact(
        &mut out,
        "linker_or_finalizer",
        &package.toolchain.linker_or_finalizer,
    );
    push_fact(&mut out, "host_platform", &package.toolchain.host_platform);
    push_fact(&mut out, "library_abi", &package.toolchain.library_abi);
    push_fact(&mut out, "c_abi_interop", &package.toolchain.c_abi_interop);
    push_fact(&mut out, "rust_interop", &package.toolchain.rust_interop);
    push_fact(
        &mut out,
        "cross_package_native_linking",
        &package.toolchain.cross_package_native_linking,
    );
    push_fact(
        &mut out,
        "whole_compiler_proof",
        &package.toolchain.whole_compiler_proof,
    );
    for lane in &package.unavailable_lanes {
        push_field(&mut out, "unavailable_lane", unavailable_lane_tag(lane));
    }
    for lane in &package.unsupported_lanes {
        push_field(&mut out, "unsupported_lane", unsupported_lane_tag(lane));
    }
    out.into_bytes()
}

fn push_artifact(out: &mut String, artifact: &ObjectLinkerArtifactFile) {
    push_field(out, "artifact_kind", artifact_kind_tag(&artifact.kind));
    push_field(out, "artifact_relative_path", &artifact.relative_path);
    push_field(
        out,
        "artifact_hash",
        &format!("{:016x}", artifact.artifact_hash),
    );
    push_field(out, "artifact_byte_len", &artifact.byte_len.to_string());
    push_field(out, "artifact_evidence_source", &artifact.evidence_source);
}

fn push_smoke(out: &mut String, smoke: &ObjectLinkerSmokeReport) {
    push_field(out, "smoke_executable", &smoke.executable_relative_path);
    push_field(out, "smoke_expected_stdout", &smoke.expected_stdout);
    push_field(out, "smoke_stdout", &smoke.stdout);
    push_field(out, "smoke_exit_status", &smoke.exit_status.to_string());
    push_field(out, "smoke_passed", &smoke.passed.to_string());
    push_field(out, "smoke_evidence_source", &smoke.evidence_source);
}

fn push_runtime_artifact(out: &mut String, prefix: &str, artifact: &RuntimeArtifactIdentity) {
    push_field(
        out,
        &format!("{prefix}.package_identity"),
        &artifact.package_identity,
    );
    push_field(
        out,
        &format!("{prefix}.core_semantic_hash"),
        &format!("{:016x}", artifact.core_semantic_hash),
    );
    push_field(
        out,
        &format!("{prefix}.artifact_hash"),
        &format!("{:016x}", artifact.artifact_hash),
    );
}

fn push_runtime_observation(out: &mut String, observation: &RuntimeObservation) {
    match observation {
        RuntimeObservation::Returned(value) => {
            push_field(out, "observation.kind", "returned");
            push_ground_value(out, "observation.value", value);
        }
        RuntimeObservation::Trapped(trap) => {
            push_field(out, "observation.kind", "trapped");
            push_field(
                out,
                "observation.trap.code",
                runtime_trap_code_tag(&trap.code),
            );
            push_field(out, "observation.trap.message", &trap.message);
        }
    }
}

fn push_ground_value(out: &mut String, prefix: &str, value: &RuntimeGroundValue) {
    match value {
        RuntimeGroundValue::Bool(value) => {
            push_field(out, &format!("{prefix}.kind"), "bool");
            push_field(out, &format!("{prefix}.value"), &value.to_string());
        }
        RuntimeGroundValue::Int(value) => {
            push_field(out, &format!("{prefix}.kind"), "int");
            push_field(out, &format!("{prefix}.value"), &value.to_string());
        }
        RuntimeGroundValue::Bytes(bytes) => {
            push_field(out, &format!("{prefix}.kind"), "bytes");
            for byte in bytes {
                push_field(out, &format!("{prefix}.byte"), &byte.to_string());
            }
        }
        RuntimeGroundValue::String(value) => {
            push_field(out, &format!("{prefix}.kind"), "string");
            push_field(out, &format!("{prefix}.value"), value);
        }
        RuntimeGroundValue::Constructor { constructor, args } => {
            push_field(out, &format!("{prefix}.kind"), "constructor");
            push_field(out, &format!("{prefix}.constructor"), constructor);
            for arg in args {
                push_ground_value(out, &format!("{prefix}.arg"), arg);
            }
        }
        RuntimeGroundValue::Record { fields } => {
            push_field(out, &format!("{prefix}.kind"), "record");
            for (name, value) in fields {
                push_field(out, &format!("{prefix}.field.name"), name);
                push_ground_value(out, &format!("{prefix}.field.value"), value);
            }
        }
    }
}

fn push_fact(out: &mut String, name: &str, fact: &ObjectLinkerEvidenceFact) {
    match fact {
        ObjectLinkerEvidenceFact::Available {
            value,
            evidence_source,
            lane,
        } => {
            push_field(out, name, "available");
            push_field(out, &format!("{name}.value"), value);
            push_field(out, &format!("{name}.evidence_source"), evidence_source);
            push_field(out, &format!("{name}.lane"), evidence_lane_tag(lane));
        }
        ObjectLinkerEvidenceFact::Unavailable { reason, lane } => {
            push_field(out, name, "unavailable");
            push_field(out, &format!("{name}.reason"), reason);
            push_field(out, &format!("{name}.lane"), evidence_lane_tag(lane));
        }
    }
}

fn push_field(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push('=');
    out.push_str(&value.len().to_string());
    out.push(':');
    out.push_str(value);
    out.push('\n');
}

fn artifact_kind_tag(kind: &ObjectLinkerArtifactKind) -> &'static str {
    match kind {
        ObjectLinkerArtifactKind::CraneliftObject => "cranelift_object",
        ObjectLinkerArtifactKind::StarterExecutable => "starter_executable",
    }
}

fn evidence_lane_tag(lane: &ObjectLinkerEvidenceLane) -> &'static str {
    match lane {
        ObjectLinkerEvidenceLane::SemanticAuthority => "semantic_authority",
        ObjectLinkerEvidenceLane::Tested => "tested",
        ObjectLinkerEvidenceLane::BuildArtifact => "build_artifact",
        ObjectLinkerEvidenceLane::Unavailable => "unavailable",
        ObjectLinkerEvidenceLane::Unsupported => "unsupported",
    }
}

fn unavailable_lane_tag(lane: &ObjectLinkerUnavailableLane) -> &'static str {
    match lane {
        ObjectLinkerUnavailableLane::LibraryAbi => "library_abi",
        ObjectLinkerUnavailableLane::CAbiInterop => "c_abi_interop",
        ObjectLinkerUnavailableLane::RustInterop => "rust_interop",
        ObjectLinkerUnavailableLane::CrossPackageNativeLinking => "cross_package_native_linking",
        ObjectLinkerUnavailableLane::DynamicLinkDependencySemantics => {
            "dynamic_link_dependency_semantics"
        }
        ObjectLinkerUnavailableLane::ForeignAbi => "foreign_abi",
        ObjectLinkerUnavailableLane::HostEffectOrFfiExecution => "host_effect_or_ffi_execution",
        ObjectLinkerUnavailableLane::TranslationValidation => "translation_validation",
        ObjectLinkerUnavailableLane::WholeCompilerProof => "whole_compiler_proof",
    }
}

fn unsupported_lane_tag(lane: &ObjectLinkerUnsupportedLane) -> &'static str {
    match lane {
        ObjectLinkerUnsupportedLane::NonStarterPlatform => "non_starter_platform",
        ObjectLinkerUnsupportedLane::NonScalarSmokeObservation => "non_scalar_smoke_observation",
        ObjectLinkerUnsupportedLane::StaleArtifactIdentity => "stale_artifact_identity",
        ObjectLinkerUnsupportedLane::MissingToolchain => "missing_toolchain",
        ObjectLinkerUnsupportedLane::LinkerFailure => "linker_failure",
        ObjectLinkerUnsupportedLane::SmokeExecutionFailure => "smoke_execution_failure",
    }
}

fn runtime_trap_code_tag(code: &crate::RuntimeTrapCode) -> &'static str {
    match code {
        crate::RuntimeTrapCode::UnsupportedErasure => "unsupported_erasure",
        crate::RuntimeTrapCode::UnsupportedPrimitivePartiality => {
            "unsupported_primitive_partiality"
        }
        crate::RuntimeTrapCode::MissingRuntimeMetadata => "missing_runtime_metadata",
        crate::RuntimeTrapCode::PatternMatchFailure => "pattern_match_failure",
        crate::RuntimeTrapCode::ExplicitTrap => "explicit_trap",
    }
}

/// **`RT-FNSPLIT-C3-ACTIVATION` `D7` — the non-process starter stub, with every
/// duplicated layout removed.**
///
/// ⛔ **What is gone, and why each one had to go:**
///
/// | removed | why |
/// |---|---|
/// | `struct KenNativeBigEntryV1` · `struct KenNativeIntArenaV1` | ⛔ `§4`: a second copy of the native-`Int` layout in generated C |
/// | `ken_int_arena_destroy` | ⛔ C owned the arena's teardown; the Rust activation owns it now |
/// | `ken_print_exported_int` | ⛔⛔ a **second implementation** of `Int` rendering *and* of the export's canonicality checks |
/// | `KenNativeIntArenaV1 arena = {...}` in `main` | ⛔ C **constructed** the arena |
///
/// ⭐ **What replaces them is one opaque pointer and a status.** The stub asks
/// the owner for its frame, calls the entry, asks the owner to render the
/// result, and hands both handles back.
///
/// ⚠ **The profile numbers are substituted at packaging time** from the
/// deployment-authorized profile. ⭐ The stub *carries* already-authorized
/// numbers; ⛔ it is not their authority, and a package with no profile is
/// refused before this text is ever written.
fn starter_c_stub(
    profile: &crate::boundary_resource_profile::BoundaryResourceProfileV3,
    stack_bytes: usize,
) -> String {
    let stub = format!(
        r#"#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

struct KenBoundaryResourceProfileV3 {{
    uint64_t version, size;
    uint64_t runtime_invocation_epochs;
    uint64_t call_event_generations, call_live_pending_slots;
    uint64_t invocation_nodes, invocation_words, invocation_data_bytes, invocation_native_int_limbs;
    uint64_t persistent_nodes, persistent_words, persistent_data_bytes, persistent_native_int_limbs;
}};

extern long long ken_boundary_store_v1_open(const struct KenBoundaryResourceProfileV3 *profile, void **out_store, void **out_failure);
extern long long ken_boundary_store_v1_destroy(void *store);
extern long long ken_activation_v1_begin(void *store, void **out_activation, void **out_failure);
extern long long ken_activation_v1_write_starter_capacity_failure(void *failure);
extern long long ken_activation_v1_take_selected_call_failure(void *activation, void **out_failure);
extern long long ken_activation_v1_write_starter_selected_call_failure(void *failure);
extern long long ken_activation_v1_native_frame(const void *activation, const void **out_frame);
extern long long ken_activation_v1_services(const void *activation, const void **out_services);
extern long long ken_activation_v1_write_final_export(const void *activation, long long fallback, unsigned char *buffer, size_t capacity, size_t *out_len);
extern long long ken_activation_v1_finish(void *activation, void *store, uint64_t escaping, uint64_t *out_word);
extern long long ken_activation_v1_destroy(void *activation);
extern long long ken_nc23_entrypoint(const void *frame, const void *services);

static int ken_main(int argc, char **argv, char **envp) {{
    (void)argc; (void)argv; (void)envp;
    struct KenBoundaryResourceProfileV3 profile = {{
        .version = {version}, .size = sizeof(struct KenBoundaryResourceProfileV3),
        .runtime_invocation_epochs = {runtime_epochs},
        .call_event_generations = {call_generations}, .call_live_pending_slots = {call_slots},
        .invocation_nodes = {inv_nodes}, .invocation_words = {inv_words},
        .invocation_data_bytes = {inv_data}, .invocation_native_int_limbs = {inv_limbs},
        .persistent_nodes = {per_nodes}, .persistent_words = {per_words},
        .persistent_data_bytes = {per_data}, .persistent_native_int_limbs = {per_limbs}
    }};
    void *store = NULL;
    void *activation = NULL;
    void *capacity_failure = NULL;
    const void *frame = NULL;
    const void *services = NULL;
    long long open_status = ken_boundary_store_v1_open(&profile, &store, &capacity_failure);
    if (open_status != 0) {{
        if (open_status == -7 && capacity_failure != NULL)
            return ken_activation_v1_write_starter_capacity_failure(capacity_failure) == 0 ? 1 : 2;
        return 2;
    }}
    long long begin_status = ken_activation_v1_begin(store, &activation, &capacity_failure);
    if (begin_status != 0) {{
        if (begin_status == -7 && capacity_failure != NULL) {{
            long long terminal_status = ken_activation_v1_write_starter_capacity_failure(capacity_failure);
            ken_boundary_store_v1_destroy(store);
            return terminal_status == 0 ? 1 : 2;
        }}
        ken_boundary_store_v1_destroy(store);
        return 2;
    }}
    if (ken_activation_v1_native_frame(activation, &frame) != 0) {{
        ken_activation_v1_destroy(activation);
        ken_boundary_store_v1_destroy(store);
        return 1;
    }}
    if (ken_activation_v1_services(activation, &services) != 0) {{
        ken_activation_v1_destroy(activation);
        ken_boundary_store_v1_destroy(store);
        return 1;
    }}
    long long value = ken_nc23_entrypoint(frame, services);
    void *ticket_failure = NULL;
    long long ticket_status = ken_activation_v1_take_selected_call_failure(activation, &ticket_failure);
    if (ticket_status != 0) {{
        int valid = ticket_failure != NULL && ticket_status == value &&
            (ticket_status == -7 || ticket_status == -8);
        int terminal = valid ? ken_activation_v1_write_starter_selected_call_failure(ticket_failure) : -1;
        ken_activation_v1_destroy(activation);
        ken_boundary_store_v1_destroy(store);
        return terminal == 0 ? 1 : 2;
    }}
    unsigned char rendered[512];
    size_t rendered_len = 0;
    int status = 0;
    if (ken_activation_v1_write_final_export(activation, value, rendered, sizeof rendered, &rendered_len) != 0) {{
        status = 1;
    }} else {{
        fwrite(rendered, 1, rendered_len, stdout);
    }}
    uint64_t adopted = 0;
    ken_activation_v1_finish(activation, store, 0, &adopted);
    ken_activation_v1_destroy(activation);
    ken_boundary_store_v1_destroy(store);
    return status;
}}
"#,
        version = crate::boundary_resource_profile::BOUNDARY_RESOURCE_PROFILE_VERSION,
        runtime_epochs = profile.runtime.invocation_epochs,
        call_generations = profile.call_events.event_generations,
        call_slots = profile.call_events.live_pending_slots,
        inv_nodes = profile.invocation.nodes,
        inv_words = profile.invocation.words,
        inv_data = profile.invocation.data_bytes,
        inv_limbs = profile.invocation.native_int_limbs,
        per_nodes = profile.persistent.nodes,
        per_words = profile.persistent.words,
        per_data = profile.persistent.data_bytes,
        per_limbs = profile.persistent.native_int_limbs,
    );
    stub + &program_stack_main_c(stack_bytes)
}

/// What `main` does in both starters: run `ken_main` on a stack of the stated size.
///
/// It never comes back to the stack that the shell gave. An exported function of a
/// library has no such `main` and runs on its caller's stack.
fn program_stack_main_c(stack_bytes: usize) -> String {
    r#"
#include <errno.h>
#include <string.h>
#include <sys/mman.h>
#include <ucontext.h>

/* The program runs on a stack of a stated size. The end that it grows towards
   is a guard: touching it ends the process. A page of it costs memory only
   when the program uses it. */
#define KEN_STACK_BYTES ((size_t)__KEN_STACK_BYTES__ULL)
#define KEN_STACK_GUARD_BYTES ((size_t)1048576)

static ucontext_t ken_program_context;
static int ken_argc;
static char **ken_argv;
static char **ken_envp;

/* `exit` and no way back: a return to the first context would also bring back
   its signal mask. That does harm if a claim of the program is still held. */
static void ken_start(void) { exit(ken_main(ken_argc, ken_argv, ken_envp)); }

int main(int argc, char **argv, char **envp) {
    char *low = mmap(NULL, KEN_STACK_GUARD_BYTES + KEN_STACK_BYTES, PROT_NONE,
        MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_STACK, -1, 0);
    if (low != MAP_FAILED &&
        mprotect(low + KEN_STACK_GUARD_BYTES, KEN_STACK_BYTES, PROT_READ | PROT_WRITE) == 0 &&
        getcontext(&ken_program_context) == 0) {
        /* A huge page would cost 2 MiB for the first octet. A kernel without
           them refuses this, and then there is nothing to turn off. */
        (void)madvise(low + KEN_STACK_GUARD_BYTES, KEN_STACK_BYTES, MADV_NOHUGEPAGE);
        ken_argc = argc;
        ken_argv = argv;
        ken_envp = envp;
        ken_program_context.uc_stack.ss_sp = low + KEN_STACK_GUARD_BYTES;
        ken_program_context.uc_stack.ss_size = KEN_STACK_BYTES;
        ken_program_context.uc_link = NULL;
        makecontext(&ken_program_context, ken_start, 0);
        setcontext(&ken_program_context);
    }
    fprintf(stderr, "ken native: no room for the program's stack of %zu bytes: %s\n",
        KEN_STACK_BYTES, strerror(errno));
    return 1;
}
"#
    .replace("__KEN_STACK_BYTES__", &stack_bytes.to_string())
}

#[cfg(test)]
pub(crate) fn process_starter_c_stub(
    profile: &crate::boundary_resource_profile::BoundaryResourceProfileV3,
) -> String {
    process_starter_c_stub_for_authority(
        1,
        1,
        false,
        1,
        &ken_host::FsRootSpec::default(),
        ken_host::SymlinkPolicy::NoFollow,
        false,
        0,
        None,
        profile,
        PROGRAM_STACK_BYTES,
    )
}

fn starter_status_report_c() -> String {
    r#"static const char *ken_unavailable_operation_name(unsigned long long operation) {
    switch (operation) {
__KEN_UNAVAILABLE_OPERATION_NAMES__    default: return "unrecognized";
    }
}

static int ken_unavailable_operation(long long value, unsigned long long *operation) {
    switch (value) {
__KEN_UNAVAILABLE_OPERATION_STATUSES__    default: return 0;
    }
}

static void ken_report_process_status(long long value) {
    unsigned long long operation = 0;
    if (ken_unavailable_operation(value, &operation)) {
        fprintf(stderr, "ken native trap: host operation %s (0x%04llx) is unavailable to native code\n",
            ken_unavailable_operation_name(operation), operation);
    }
    else if (value == -1) fputs("ken native trap: malformed borrowed process input\n", stderr);
    else if (value == -2) fputs("ken native trap: entrypoint returned a malformed ExitCode\n", stderr);
    else if (value == -3) fputs("ken native trap: malformed ExitCode::Failure payload\n", stderr);
    else if (value == -4) fputs("ken native trap: explicit entry trap\n", stderr);
    else if (value == __KEN_DIVISION_BY_ZERO_STATUS__) fputs("ken native trap: division by zero\n", stderr);
    else if (value < 0 && ((0 - (uint64_t)value) & 0xffu) == 0xffu)
        fputs("ken native trap: planned runtime trap token\n", stderr);
    else if (value < 0) fputs("ken native trap: unclassified negative process status\n", stderr);
}
"#
    .replace(
        "__KEN_DIVISION_BY_ZERO_STATUS__",
        &ken_host::DIVISION_BY_ZERO_STATUS_V1.to_string(),
    )
    .replace(
        "__KEN_UNAVAILABLE_OPERATION_NAMES__",
        &ken_host::HostOpV1::ALL
            .iter()
            .map(|operation| format!("    case 0x{:04x}: return \"{operation:?}\";\n", *operation as u16))
            .collect::<String>(),
    )
    .replace(
        "__KEN_UNAVAILABLE_OPERATION_STATUSES__",
        &ken_host::HostOpV1::ALL
            .iter()
            .map(|operation| {
                format!(
                    "    case {}LL: *operation = 0x{:04x}; return 1;\n",
                    ken_host::operation_unavailable_status_v1(*operation),
                    *operation as u16,
                )
            })
            .collect::<String>(),
    )
}

fn process_starter_c_stub_for_authority(
    authority: u8,
    plan_hash: u64,
    allow_root_execution: bool,
    root_denied_exit_status: i32,
    fs_root_spec: &ken_host::FsRootSpec,
    symlink: ken_host::SymlinkPolicy,
    process_declared: bool,
    net_scope: u8,
    resolve_table: Option<&ken_host::FsRootSpec>,
    profile: &crate::boundary_resource_profile::BoundaryResourceProfileV3,
    stack_bytes: usize,
) -> String {
    let resolve_bytes = resolve_table.map_or(&[][..], ken_host::FsRootSpec::bytes);
    r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <unistd.h>

struct KenBorrowedValue {
    uint64_t kind;
    uint64_t tag;
    const void *data;
    size_t len;
};

enum { KEN_BYTES = 1, KEN_CONSTRUCTOR = 2 };
enum { KEN_PROCESS_INPUT = 1, KEN_NIL = 2, KEN_CONS = 3, KEN_PROD = 4 };

struct KenArena {
    struct KenBorrowedValue *values;
    size_t next;
    size_t capacity;
};

/* RT-FNSPLIT-C3-ACTIVATION D7: the native-Int big-entry and arena layouts, the
   invocation record and the arena teardown used to be declared and owned HERE.
   They are the Rust activation owner's now, and this stub holds only opaque
   pointers.

   The big-entry declaration outlived the first pass of this removal. It was
   dead -- nothing referenced it -- but a dead private copy of native-Int layout
   is still a private copy of native-Int layout, and neither the build nor the
   link discriminates it. */
struct KenBoundaryResourceProfileV3 {
    uint64_t version, size;
    uint64_t runtime_invocation_epochs;
    uint64_t call_event_generations, call_live_pending_slots;
    uint64_t invocation_nodes, invocation_words, invocation_data_bytes, invocation_native_int_limbs;
    uint64_t persistent_nodes, persistent_words, persistent_data_bytes, persistent_native_int_limbs;
};

struct KenHostInitResultV1 {
    void *context;
    uint64_t capability;
    uint64_t plan_hash;
};

extern long long ken_nc23_entrypoint(const void *frame, const void *services);
extern long long ken_boundary_store_v1_open(const struct KenBoundaryResourceProfileV3 *profile, void **out_store, void **out_failure);
extern long long ken_boundary_store_v1_destroy(void *store);
extern long long ken_activation_v1_begin(void *store, void **out_activation, void **out_failure);
extern long long ken_activation_v1_finish_capacity_failure(void *context, void *failure);
extern long long ken_activation_v1_record_region_end(const void *activation);
extern long long ken_activation_v1_take_selected_call_failure(void *activation, void **out_failure);
extern long long ken_activation_v1_finish_selected_call_failure(void *context, void *failure);
extern long long ken_activation_v1_services(const void *activation, const void **out_services);
extern long long ken_activation_v1_bind_process_frame(void *activation, const void *process_input, void *host_context, uint64_t capability, const void **out_frame);
extern long long ken_activation_v1_finish(void *activation, void *store, uint64_t escaping, uint64_t *out_word);
extern long long ken_activation_v1_destroy(void *activation);
extern long long ken_host_open_closed_standard_streams_v1(void);
extern long long ken_host_invocation_v1_init(
    const unsigned char *cwd,
    size_t len,
    uint64_t fs_root_tag,
    const unsigned char *fs_root,
    size_t fs_root_len,
    uint64_t follow_within_scope,
    uint64_t authority,
    uint64_t plan_hash,
    uint64_t allow_root_execution,
    uint64_t process_declared,
    uint64_t net_scope,
    uint64_t resolve_declared,
    uint64_t resolve_table_tag,
    const unsigned char *resolve_table,
    size_t resolve_table_len,
    long long root_denied_exit_status,
    const unsigned char *target_abi_hash,
    const unsigned char *host_effect_abi_hash,
    const unsigned char *observation_path,
    size_t observation_path_len,
    struct KenHostInitResultV1 *result
);
extern void ken_host_invocation_v1_destroy(void *context);
extern long long ken_host_invocation_v1_finish(void *context, long long terminal_value);

static const unsigned char KEN_TARGET_ABI_HASH[32] = { __KEN_TARGET_HASH__ };
static const unsigned char KEN_HOST_EFFECT_ABI_HASH[32] = { __KEN_EFFECT_HASH__ };
static const unsigned char KEN_FS_ROOT[__KEN_FS_ROOT_ARRAY_LEN__] = { __KEN_FS_ROOT_BYTES__ };
static const unsigned char KEN_RESOLVE_TABLE[__KEN_RESOLVE_TABLE_ARRAY_LEN__] = { __KEN_RESOLVE_TABLE_BYTES__ };
static const uint64_t KEN_ENTRYPOINT_PLAN_HASH = __KEN_PLAN_HASH__;

static int constructor(
    struct KenArena *arena,
    struct KenBorrowedValue *value,
    uint64_t tag,
    size_t arity
) {
    if (arity > arena->capacity - arena->next) return 0;
    value->kind = KEN_CONSTRUCTOR;
    value->tag = tag;
    value->data = &arena->values[arena->next];
    value->len = arity;
    arena->next += arity;
    return 1;
}

static void bytes(
    struct KenBorrowedValue *value,
    const unsigned char *data,
    size_t len
) {
    value->kind = KEN_BYTES;
    value->tag = 0;
    value->data = data;
    value->len = len;
}

static int arguments(
    struct KenArena *arena,
    struct KenBorrowedValue *value,
    size_t index,
    size_t count,
    char **argv
) {
    for (; index < count; ++index) {
        if (!constructor(arena, value, KEN_CONS, 2)) return 0;
        struct KenBorrowedValue *fields = (struct KenBorrowedValue *)value->data;
        bytes(&fields[0], (const unsigned char *)argv[index], strlen(argv[index]));
        value = &fields[1];
    }
    return constructor(arena, value, KEN_NIL, 0);
}

/* The first `=` of an entry that gives the program a pair, or NULL. An entry
   without `=` gives none, and the runtime keeps its own name back. `main`
   counts and `environment` lists by this one answer: the arena must be filled
   exactly. */
static char *pair_separator(char *entry) {
    char *separator = strchr(entry, '=');
    if (separator == NULL) return NULL;
    size_t key_len = (size_t)(separator - entry);
    if (key_len == sizeof("KEN_HOST_OBSERVATION_PATH") - 1 &&
        memcmp(entry, "KEN_HOST_OBSERVATION_PATH", key_len) == 0) {
        return NULL;
    }
    return separator;
}

static int environment(
    struct KenArena *arena,
    struct KenBorrowedValue *value,
    size_t index,
    size_t count,
    char **envp
) {
    for (; index < count; ++index) {
        char *separator = pair_separator(envp[index]);
        if (separator == NULL) continue;
        if (!constructor(arena, value, KEN_CONS, 2)) return 0;
        struct KenBorrowedValue *fields = (struct KenBorrowedValue *)value->data;
        if (!constructor(arena, &fields[0], KEN_PROD, 2)) return 0;
        struct KenBorrowedValue *pair = (struct KenBorrowedValue *)fields[0].data;
        bytes(&pair[0], (const unsigned char *)envp[index], (size_t)(separator - envp[index]));
        bytes(&pair[1], (const unsigned char *)(separator + 1), strlen(separator + 1));
        value = &fields[1];
    }
    return constructor(arena, value, KEN_NIL, 0);
}

__KEN_STATUS_REPORT__

/* The end of a program that its runtime stops with a typed failure. Every exit
   code can be the program's own answer, so the end is a signal. No core file: it
   would hold the whole region, and the failure is already named. */
static _Noreturn void ken_end_by_signal(void) {
    prctl(PR_SET_DUMPABLE, 0, 0, 0, 0);
    abort();
}

static int ken_main(int argc, char **argv, char **envp) {
    /* A file opened before this could take the number of a closed stream. */
    if (ken_host_open_closed_standard_streams_v1() != 0) return 1;
    size_t argument_count = argc < 0 ? 0 : (size_t)argc;
    /* argv[0] names the program; ProcessInput's arguments are the rest. */
    size_t first_argument = argument_count == 0 ? 0 : 1;
    size_t program_argument_count = argument_count - first_argument;
    size_t environment_count = 0;
    size_t process_environment_count = 0;
    while (envp[environment_count] != NULL) {
        if (pair_separator(envp[environment_count]) != NULL) ++process_environment_count;
        ++environment_count;
    }
    char *cwd = getcwd(NULL, 0);
    if (cwd == NULL) {
        fputs("ken native: working directory unavailable\n", stderr);
        return 1;
    }
    if (program_argument_count > (SIZE_MAX - 4) / 2 ||
        process_environment_count > (SIZE_MAX - 4 - 2 * program_argument_count) / 4) {
        free(cwd); return 1;
    }
    size_t capacity = 4 + 2 * program_argument_count + 4 * process_environment_count;
    struct KenBorrowedValue *pool = calloc(capacity, sizeof(*pool));
    if (pool == NULL) { free(cwd); return 1; }
    struct KenArena arena = { .values = pool, .next = 1, .capacity = capacity };
    struct KenBorrowedValue *root = &pool[0];
    if (!constructor(&arena, root, KEN_PROCESS_INPUT, 3)) return 1;
    struct KenBorrowedValue *fields = (struct KenBorrowedValue *)root->data;
    if (!arguments(&arena, &fields[0], first_argument, argument_count, argv) ||
        !environment(&arena, &fields[1], 0, environment_count, envp)) {
        free(pool); free(cwd); return 1;
    }
    bytes(&fields[2], (const unsigned char *)cwd, strlen(cwd));
    if (arena.next != arena.capacity) { free(pool); free(cwd); return 1; }
    const char *observation_path = getenv("KEN_HOST_OBSERVATION_PATH");
    size_t observation_path_len = observation_path == NULL ? 0 : strlen(observation_path);
    struct KenHostInitResultV1 host_init = {0};
    long long init_status = ken_host_invocation_v1_init(
        (const unsigned char *)cwd,
        strlen(cwd),
        __KEN_FS_ROOT_TAG__,
        KEN_FS_ROOT,
        __KEN_FS_ROOT_LEN__,
        __KEN_FOLLOW_WITHIN_SCOPE__,
        __KEN_AUTHORITY__,
        KEN_ENTRYPOINT_PLAN_HASH,
        __KEN_ALLOW_ROOT_EXECUTION__,
        __KEN_PROCESS_DECLARED__,
        __KEN_NET_SCOPE__,
        __KEN_RESOLVE_DECLARED__,
        __KEN_RESOLVE_TABLE_TAG__,
        KEN_RESOLVE_TABLE,
        __KEN_RESOLVE_TABLE_LEN__,
        __KEN_ROOT_DENIED_EXIT_STATUS__,
        KEN_TARGET_ABI_HASH,
        KEN_HOST_EFFECT_ABI_HASH,
        (const unsigned char *)observation_path,
        observation_path_len,
        &host_init
    );
    if (init_status == 1) {
        free(pool); free(cwd); return __KEN_ROOT_DENIED_EXIT_STATUS__;
    }
    if (init_status != 0 || host_init.context == NULL || host_init.capability == 0 ||
        host_init.plan_hash != KEN_ENTRYPOINT_PLAN_HASH) {
        free(pool); free(cwd); return 1;
    }
    struct KenBoundaryResourceProfileV3 profile = {
        .version = __KEN_PROFILE_VERSION__, .size = sizeof(struct KenBoundaryResourceProfileV3),
        .runtime_invocation_epochs = __KEN_PROFILE_RUNTIME_EPOCHS__,
        .call_event_generations = __KEN_PROFILE_CALL_GENERATIONS__, .call_live_pending_slots = __KEN_PROFILE_CALL_SLOTS__,
        .invocation_nodes = __KEN_PROFILE_INV_NODES__, .invocation_words = __KEN_PROFILE_INV_WORDS__,
        .invocation_data_bytes = __KEN_PROFILE_INV_DATA__, .invocation_native_int_limbs = __KEN_PROFILE_INV_LIMBS__,
        .persistent_nodes = __KEN_PROFILE_PER_NODES__, .persistent_words = __KEN_PROFILE_PER_WORDS__,
        .persistent_data_bytes = __KEN_PROFILE_PER_DATA__, .persistent_native_int_limbs = __KEN_PROFILE_PER_LIMBS__
    };
    void *store = NULL;
    void *activation = NULL;
    void *capacity_failure = NULL;
    const void *frame = NULL;
    const void *services = NULL;
    long long open_status = ken_boundary_store_v1_open(&profile, &store, &capacity_failure);
    if (open_status != 0) {
        if (open_status == -7 && capacity_failure != NULL) {
            ken_activation_v1_finish_capacity_failure(host_init.context, capacity_failure);
            ken_end_by_signal();
        }
        ken_host_invocation_v1_destroy(host_init.context);
        free(pool); free(cwd); return 1;
    }
    long long begin_status = ken_activation_v1_begin(store, &activation, &capacity_failure);
    if (begin_status != 0) {
        if (begin_status == -7 && capacity_failure != NULL) {
            ken_activation_v1_finish_capacity_failure(host_init.context, capacity_failure);
            ken_end_by_signal();
        }
        ken_host_invocation_v1_destroy(host_init.context);
        ken_boundary_store_v1_destroy(store); free(pool); free(cwd); return 1;
    }
    if (ken_activation_v1_bind_process_frame(activation, root, host_init.context, host_init.capability, &frame) != 0) {
        ken_activation_v1_destroy(activation); ken_boundary_store_v1_destroy(store);
        free(pool); free(cwd); return 1;
    }
    if (ken_activation_v1_services(activation, &services) != 0) {
        ken_activation_v1_destroy(activation); ken_boundary_store_v1_destroy(store);
        free(pool); free(cwd); return 1;
    }
    long long value = ken_nc23_entrypoint(frame, services);
    long long region_end_status = ken_activation_v1_record_region_end(activation);
    void *ticket_failure = NULL;
    long long ticket_status = ken_activation_v1_take_selected_call_failure(activation, &ticket_failure);
    /* The record decides and not `value`: between the failure and this place, a
       caller may have made another negative number of it. */
    if (ticket_status != 0) {
        if (ticket_failure != NULL)
            ken_activation_v1_finish_selected_call_failure(host_init.context, ticket_failure);
        else ken_host_invocation_v1_destroy(host_init.context);
        ken_end_by_signal();
    }
    long long finish_status = ken_host_invocation_v1_finish(host_init.context, value);
    uint64_t adopted = 0;
    ken_activation_v1_finish(activation, store, 0, &adopted);
    ken_activation_v1_destroy(activation);
    ken_boundary_store_v1_destroy(store);
    free(cwd);
    free(pool);
    if (finish_status != 0) return 1;
    if (region_end_status != 0) return 1;
    ken_report_process_status(value);
    if (value < 0) return 1;
    return (int)value;
}
"#
    .replace(
        "__KEN_PROFILE_VERSION__",
        &crate::boundary_resource_profile::BOUNDARY_RESOURCE_PROFILE_VERSION.to_string(),
    )
    .replace("__KEN_PROFILE_RUNTIME_EPOCHS__", &profile.runtime.invocation_epochs.to_string())
    .replace("__KEN_PROFILE_CALL_GENERATIONS__", &profile.call_events.event_generations.to_string())
    .replace("__KEN_PROFILE_CALL_SLOTS__", &profile.call_events.live_pending_slots.to_string())
    .replace("__KEN_PROFILE_INV_NODES__", &profile.invocation.nodes.to_string())
    .replace("__KEN_PROFILE_INV_WORDS__", &profile.invocation.words.to_string())
    .replace("__KEN_PROFILE_INV_DATA__", &profile.invocation.data_bytes.to_string())
    .replace("__KEN_PROFILE_INV_LIMBS__", &profile.invocation.native_int_limbs.to_string())
    .replace("__KEN_PROFILE_PER_NODES__", &profile.persistent.nodes.to_string())
    .replace("__KEN_PROFILE_PER_WORDS__", &profile.persistent.words.to_string())
    .replace("__KEN_PROFILE_PER_DATA__", &profile.persistent.data_bytes.to_string())
    .replace("__KEN_PROFILE_PER_LIMBS__", &profile.persistent.native_int_limbs.to_string())
    .replace("__KEN_AUTHORITY__", &authority.to_string())
    .replace("__KEN_PLAN_HASH__", &plan_hash.to_string())
    .replace("__KEN_FS_ROOT_TAG__", &fs_root_spec.tag_v1().to_string())
    .replace("__KEN_FOLLOW_WITHIN_SCOPE__", &follow_flag(symlink).to_string())
    .replace("__KEN_FS_ROOT_LEN__", &fs_root_spec.bytes().len().to_string())
    .replace(
        "__KEN_FS_ROOT_ARRAY_LEN__",
        &fs_root_spec.bytes().len().max(1).to_string(),
    )
    .replace(
        "__KEN_FS_ROOT_BYTES__",
        &if fs_root_spec.bytes().is_empty() {
            "0".to_string()
        } else {
            fs_root_spec
                .bytes()
                .iter()
                .map(|byte| byte.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        },
    )
    .replace(
        "__KEN_ALLOW_ROOT_EXECUTION__",
        &u8::from(allow_root_execution).to_string(),
    )
    .replace("__KEN_PROCESS_DECLARED__", &u8::from(process_declared).to_string())
    .replace("__KEN_NET_SCOPE__", &net_scope.to_string())
    .replace("__KEN_RESOLVE_DECLARED__", &u8::from(resolve_table.is_some()).to_string())
    .replace(
        "__KEN_RESOLVE_TABLE_TAG__",
        &resolve_table.map_or(0, ken_host::FsRootSpec::tag_v1).to_string(),
    )
    .replace("__KEN_RESOLVE_TABLE_LEN__", &resolve_bytes.len().to_string())
    .replace("__KEN_RESOLVE_TABLE_ARRAY_LEN__", &resolve_bytes.len().max(1).to_string())
    .replace(
        "__KEN_RESOLVE_TABLE_BYTES__",
        &if resolve_bytes.is_empty() {
            "0".to_string()
        } else {
            resolve_bytes.iter().map(|byte| byte.to_string()).collect::<Vec<_>>().join(", ")
        },
    )
    .replace("__KEN_STATUS_REPORT__", &starter_status_report_c())
    .replace(
        "__KEN_ROOT_DENIED_EXIT_STATUS__",
        &root_denied_exit_status.to_string(),
    )
    .replace(
        "__KEN_TARGET_HASH__",
        &ken_host::TARGET_ABI_MANIFEST_HASH
            .iter()
            .map(|byte| byte.to_string())
            .collect::<Vec<_>>()
            .join(", "),
    )
    .replace(
        "__KEN_EFFECT_HASH__",
        &ken_host::HOST_EFFECT_ABI_V1_HASH
            .iter()
            .map(|byte| byte.to_string())
            .collect::<Vec<_>>()
            .join(", "),
    ) + &program_stack_main_c(stack_bytes)
}

fn executable_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

fn native_platform_target_name() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

pub(crate) fn packaging_error(
    stage: ObjectLinkerPackagingStage,
    field: &'static str,
    reason: impl Into<String>,
) -> ObjectLinkerPackagingError {
    ObjectLinkerPackagingError {
        stage,
        field,
        reason: reason.into(),
        capacity_failure: None,
        selected_call_integrity: None,
        source_cause: None,
        refuses_the_program: false,
    }
}

pub(crate) fn packaging_error_with_cause(
    stage: ObjectLinkerPackagingStage,
    cause: LoweringCause,
    field: &'static str,
    reason: impl Into<String>,
) -> ObjectLinkerPackagingError {
    let mut error = packaging_error(stage, field, reason);
    error.source_cause = Some(cause);
    error
}

/// The failure to make an object.
pub(crate) fn emission_error(
    field: &'static str,
    error: &CraneliftBackendError,
) -> ObjectLinkerPackagingError {
    let stage = ObjectLinkerPackagingStage::ObjectEmission;
    let mut packaging = packaging_error_with_cause(stage, error.cause(), field, error.to_string());
    packaging.refuses_the_program = error.refuses_the_program();
    packaging
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ErasedExecutableCore, ExecutableArgumentPackaging, ExecutableArgumentShape,
        ExecutableDependencyClosure, ExecutableEntrypointPackageMetadata,
        ExecutableEntrypointTargetKind, ExecutableEntrypointVerdict, ExecutableReportContract,
        ExecutableResultObservation, ExecutableResultShape, ExecutableRuntimeSupport,
        ExecutableTrapContract, ExecutableTrapShape, RuntimeDeclaration, RuntimeDeclarationKind,
        RuntimeExpr, RuntimeIrProgramReport, RuntimeIrSeedEnvironment, RuntimeLowerabilityStatus,
        RuntimeMetadata, RuntimePartiality, RuntimePrimitive, RuntimeSymbolMetadata, RuntimeTrap,
        RuntimeTrapCode, RuntimeValue, evaluate_runtime_ir_example,
        executable_artifact_contract_for_runtime_report, executable_entrypoint_metadata_hash,
        executable_entrypoint_package_for_runtime_contract,
        platform_runtime_support_for_entrypoint, summarize_runtime_ir_program,
    };

    #[test]
    fn packaging_code_follows_stage_and_typed_resource_refusal_not_reason() {
        let admitted = packaging_error(
            ObjectLinkerPackagingStage::EntrypointPackage,
            "entry",
            "first wording",
        );
        assert_eq!(admitted.code().as_str(), "N0005");
        let mut backend = packaging_error(
            ObjectLinkerPackagingStage::LinkerOrFinalizer,
            "linker",
            "test-only rewording",
        );
        assert_eq!(backend.code().as_str(), "N0006");
        backend.capacity_failure = Some(ken_host::CapacityExhaustedV1 {
            scope: ken_host::CapacityScopeV1::Invocation,
            resource: ken_host::CapacityResourceV1::Words,
            limit: 1,
            requested: 2,
        });
        assert_eq!(backend.code().as_str(), "N0007");

        // The same comparison stage and identical reason have distinct
        // families. These cases pin the wrapper projection, not the reporter.
        for (cause, expected_code) in [
            (LoweringCause::Fragment, "N0001"),
            (LoweringCause::Capacity, "N0002"),
            (LoweringCause::PlannerInvariant, "N0003"),
            (LoweringCause::FinishedCode, "N0004"),
            (LoweringCause::Admission, "N0005"),
            (LoweringCause::Backend, "N0006"),
            (LoweringCause::ResourceEnforcement, "N0007"),
        ] {
            let comparison = packaging_error_with_cause(
                ObjectLinkerPackagingStage::NativeComparison,
                cause,
                "native_runtime_ir_comparison",
                "identical reason at every comparison family",
            );
            assert_eq!(comparison.code().as_str(), expected_code);
            assert!(comparison.capacity_failure.is_none());
            assert!(comparison.selected_call_integrity.is_none());
            let emission = packaging_error_with_cause(
                ObjectLinkerPackagingStage::ObjectEmission,
                cause,
                "checked_process_object",
                "identical reason at every emission family",
            );
            assert_eq!(emission.code().as_str(), expected_code);
        }
        assert_eq!(
            packaging_error(ObjectLinkerPackagingStage::ObjectEmission, "object_path", "I/O")
                .code()
                .as_str(),
            "N0006",
        );
        let uncategorized = packaging_error(
            ObjectLinkerPackagingStage::NativeComparison,
            "missing_cause",
            "reporter failed to provide a cause",
        );
        assert_eq!(uncategorized.code().as_str(), "N0003");
    }

    /// Promise class: normative compatibility vector for typed region faults.
    /// MEASURED: declared profile matching admits both store-open reservation
    /// failure and runtime counter exhaustion, and refuses forged limits.
    /// CLAIMED: a linked run may report its authorized bound, not another.
    /// THE GAP: the validator alone cannot establish fault ownership or trace.
    #[test]
    fn region_capacity_validator_accepts_runtime_shape_and_refuses_wrong_limit() {
        use ken_host::{CapacityResourceV1 as Resource, CapacityScopeV1 as Scope};
        let profile = crate::boundary_resource_profile::starter_smoke_profile();
        for (scope, resource, declared) in [
            (
                Scope::Invocation,
                Resource::Nodes,
                profile.invocation.nodes as u128,
            ),
            (
                Scope::Invocation,
                Resource::Words,
                profile.invocation.words as u128,
            ),
            (
                Scope::Persistent,
                Resource::Nodes,
                profile.persistent.nodes as u128,
            ),
            (
                Scope::Persistent,
                Resource::Words,
                profile.persistent.words as u128,
            ),
            (
                Scope::Persistent,
                Resource::DataBytes,
                profile.persistent.data_bytes as u128,
            ),
            (
                Scope::Persistent,
                Resource::NativeIntLimbs,
                profile.persistent.native_int_limbs as u128,
            ),
        ] {
            let runtime = ken_host::CapacityExhaustedV1 {
                scope,
                resource,
                limit: declared,
                requested: declared + 1,
            };
            assert!(
                capacity_failure_matches_profile(runtime, profile),
                "{scope:?}/{resource:?}"
            );
            assert!(
                !capacity_failure_matches_profile(
                    ken_host::CapacityExhaustedV1 {
                        limit: declared - 1,
                        ..runtime
                    },
                    profile
                ),
                "wrong effective limit on {scope:?}/{resource:?}"
            );
            assert!(
                !capacity_failure_matches_profile(
                    ken_host::CapacityExhaustedV1 {
                        requested: declared,
                        ..runtime
                    },
                    profile
                ),
                "no exhaustion on {scope:?}/{resource:?}"
            );
        }
        let physical = ken_host::CapacityExhaustedV1 {
            scope: Scope::Persistent,
            resource: Resource::Words,
            limit: 4,
            requested: profile.persistent.words as u128,
        };
        assert!(
            capacity_failure_matches_profile(physical, profile),
            "store-open physical reservation shape must remain admitted"
        );
    }

    /// Durable invariant. MEASURED: matching uses the physical word bound,
    /// strict exhaustion and invocation scope. CLAIMED: the shared validator
    /// admits the issuer's backing claim, not a declared grant. THE GAP: this
    /// does not exercise a linked carried edge or authenticate the issuer.
    #[test]
    fn control_stack_capacity_admission_checks_physical_backing() {
        use ken_host::{CapacityResourceV1 as Resource, CapacityScopeV1 as Scope};
        let profile = crate::boundary_resource_profile::starter_smoke_profile();
        let word_max = (isize::MAX as usize / std::mem::size_of::<u64>()) as u128;
        let valid = ken_host::CapacityExhaustedV1 {
            scope: Scope::Invocation,
            resource: Resource::ControlStackWords,
            limit: 4,
            requested: 7,
        };
        for (name, fault, admitted) in [
            ("invocation physical backing", valid, true),
            ("unrepresentable backing", ken_host::CapacityExhaustedV1 {
                limit: word_max + 1, requested: word_max + 2, ..valid
            }, false),
            ("not exhausted", ken_host::CapacityExhaustedV1 { requested: 4, ..valid }, false),
            ("not invocation", ken_host::CapacityExhaustedV1 { scope: Scope::Persistent, ..valid }, false),
        ] {
            assert_eq!(capacity_failure_matches_profile(fault, profile), admitted, "{name}");
        }
    }

    /// Durable invariant. A native/evaluator disagreement remains a backend
    /// comparison failure through the real packaging wrapper, not admission.
    /// MEASURED: code on the packaging result of a non-agreement comparison.
    /// CLAIMED: non-admission outcomes never collapse to N0005. THE GAP: this
    /// pins the mismatch arm; the typed reporter and wrapper have separate pins.
    #[test]
    fn native_comparison_mismatch_retains_backend_cause_through_packaging() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(42.into()));
        let program = starter_program(int_body(42), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let mut run_report = runtime_ir_run_report(&program);
        // Only the comparison's reported observation changes; the artifact,
        // target and native source remain the same admitted program.
        run_report.observation.observation =
            RuntimeObservation::Returned(RuntimeGroundValue::Int(43.into()));
        let support = platform_support(&program, &entrypoint, &run_report);
        let profile = crate::boundary_resource_profile::starter_smoke_profile();
        let env = NativeSeedEnvironment::empty(profile);
        let output = temp_output_dir("native-comparison-mismatch-cause");
        let err = package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
            &env,
            &output,
            "test native comparison mismatch cause",
            profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("different reported and native observations must disagree");
        assert_eq!(err.stage, ObjectLinkerPackagingStage::NativeComparison);
        assert_eq!(err.field, "native_runtime_ir_comparison");
        assert_eq!(err.source_cause, Some(LoweringCause::Backend));
        assert_eq!(err.code().as_str(), "N0006");
    }

    /// Durable invariant. An authentic typed capacity refusal during native
    /// comparison reaches packaging as resource enforcement, not admission.
    /// The isolated child avoids the process-global invocation-epoch ceiling.
    #[test]
    fn native_comparison_epoch_refusal_retains_resource_cause() {
        let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "object_linker_packaging::tests::native_comparison_epoch_refusal_child",
            ])
            .env("KEN_DIAG_COMPARISON_EPOCH_CHILD", "1")
            .output()
            .expect("spawn isolated resource-bound comparison");
        assert!(output.status.success(), "child failed: {output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed; 0 failed"));
    }

    #[test]
    fn native_comparison_epoch_refusal_child() {
        if std::env::var_os("KEN_DIAG_COMPARISON_EPOCH_CHILD").is_none() {
            return;
        }
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(42.into()));
        let program = starter_program(int_body(42), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let mut profile = crate::boundary_resource_profile::starter_smoke_profile();
        profile.runtime.invocation_epochs = 0;
        let env = NativeSeedEnvironment::empty(profile);
        let output = temp_output_dir("native-comparison-resource-cause");
        let err = package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
            &env,
            &output,
            "test native comparison capacity cause",
            profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("zero invocation epochs refuses the native comparison");
        assert_eq!(err.stage, ObjectLinkerPackagingStage::NativeComparison);
        assert_eq!(err.field, "native_runtime_ir_comparison");
        assert_eq!(err.source_cause, Some(LoweringCause::ResourceEnforcement));
        assert!(err.capacity_failure.is_none());
        assert!(err.selected_call_integrity.is_none());
        assert_eq!(err.code().as_str(), "N0007");
    }

    /// Promise class: durable invariant. MEASURED: the linked generated-C
    /// reporter identifies only registered unavailable statuses and reports
    /// planned tokens at both ends of the old overlapping range. CLAIMED:
    /// root trap tokens never masquerade as unavailable host operations.
    /// THE GAP: this runs the shipped diagnostic chain with a standalone
    /// entrypoint; the linked starter's status and trap catalog are guarded
    /// by their separate integration tests.
    #[cfg(target_os = "linux")]
    #[test]
    fn starter_status_report_distinguishes_registered_operations_from_trap_tokens() {
        let report = starter_status_report_c();
        let stub =
            process_starter_c_stub(&crate::boundary_resource_profile::starter_smoke_profile());
        assert_eq!(
            stub.matches(&report).count(),
            1,
            "product uses the tested reporter once"
        );
        assert_eq!(
            stub.matches("ken_report_process_status(value);").count(),
            1,
            "the process main calls the tested reporter once"
        );
        assert_eq!(
            stub.matches("ken native trap").count(),
            report.matches("ken native trap").count(),
            "every process diagnostic belongs to the tested reporter"
        );

        let dir = tempfile::tempdir().expect("temporary linked reporter directory");
        let source = dir.path().join("ken-status-report.c");
        let executable = dir.path().join("ken-status-report");
        let standalone = format!(
            "#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n\n{report}\n\
             int main(int argc, char **argv) {{\n\
                 if (argc != 2) return 2;\n\
                 ken_report_process_status(strtoll(argv[1], NULL, 10));\n\
                 return 0;\n\
             }}\n"
        );
        fs::write(&source, standalone).expect("write generated C reporter");
        let linked = Command::new(ObjectLinkerPackagingOptions::starter_host().linker_command)
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()
            .expect("run the starter host's C linker");
        assert!(
            linked.status.success(),
            "generated C link failed: {linked:?}"
        );

        let run = |value: i64, stderr: &str| {
            let output = Command::new(&executable)
                .arg(value.to_string())
                .output()
                .expect("run the generated C reporter");
            assert_eq!(output.status.code(), Some(0), "status {value}: {output:?}");
            assert!(output.stdout.is_empty(), "status {value}: {output:?}");
            assert_eq!(output.stderr, stderr.as_bytes(), "status {value}");
        };
        for identity in [256, 511] {
            let token = signed_root_token(identity);
            assert!(
                ken_host::HostOpV1::ALL
                    .into_iter()
                    .all(|operation| ken_host::operation_unavailable_status_v1(operation) != token),
                "a registered operation must not use planned token {token}"
            );
            run(token, "ken native trap: planned runtime trap token\n");
        }
        for operation in ken_host::HostOpV1::ALL {
            let status = ken_host::operation_unavailable_status_v1(operation);
            run(
                status,
                &format!(
                    "ken native trap: host operation {operation:?} (0x{:04x}) is unavailable to native code\n",
                    operation as u16
                ),
            );
        }
        for (value, message) in [
            (-1, "malformed borrowed process input"),
            (-2, "entrypoint returned a malformed ExitCode"),
            (-3, "malformed ExitCode::Failure payload"),
            (-4, "explicit entry trap"),
            (ken_host::DIVISION_BY_ZERO_STATUS_V1, "division by zero"),
        ] {
            run(value, &format!("ken native trap: {message}\n"));
        }
        run(0, "");
    }

    fn signed_root_token(identity: u64) -> i64 {
        let magnitude = (identity << crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_SHIFT)
            | crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG as u64;
        -i64::try_from(magnitude).expect("test trap token fits the process ABI")
    }

    /// Durable invariant. MEASURED: the linked-boundary decoder accepts each
    /// nonzero in-range identity and returns the exact catalog element together
    /// with that identity. CLAIMED: linked reporting preserves planner trap
    /// provenance rather than returning a scalar status. THE GAP: this pins the
    /// decoder and artifact catalog relation; the producer controls separately
    /// establish which signed token reached it.
    #[test]
    fn signed_root_trap_decoder_returns_exact_catalog_provenance() {
        let first = RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "first planned origin".to_string(),
        };
        let second = RuntimeTrap {
            code: RuntimeTrapCode::ExplicitTrap,
            message: "second planned origin".to_string(),
        };
        let catalog = vec![first.clone(), second.clone()];

        assert_eq!(
            decode_signed_root_trap(signed_root_token(1), &catalog).unwrap(),
            ken_host::RuntimeTrapProvenanceV1 {
                planned_identity: 1,
                trap: first,
            }
        );
        assert_eq!(
            decode_signed_root_trap(signed_root_token(2), &catalog).unwrap(),
            ken_host::RuntimeTrapProvenanceV1 {
                planned_identity: 2,
                trap: second,
            }
        );
    }

    /// Durable invariant. MEASURED: zero identity, unknown identity, an
    /// identity outside the planner's u32 domain, bare governed legacy values,
    /// and i64::MIN all return the exact refusal variant. CLAIMED: no malformed
    /// or out-of-range terminal value is admitted as a runtime trap. THE GAP:
    /// the process runner must call this decoder for every negative value, which
    /// is pinned by its typed-terminal integration tests.
    #[test]
    fn signed_root_trap_decoder_refuses_every_unbound_identity_class() {
        let catalog = vec![RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "only planned origin".to_string(),
        }];
        let values = [
            -crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG,
            signed_root_token(2),
            signed_root_token(u64::from(u32::MAX) + 1),
            -3, // the pre-fold dynamic-constructor residual
            -4, // the pre-fold root generated-unit collapse
            ken_host::CAPACITY_EXHAUSTED_STATUS_V1, // no owner-backed typed fault
            ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1, // no owner-backed gate fault
            i64::MIN,
        ];
        for terminal_value in values {
            assert!(matches!(
                decode_signed_root_trap(terminal_value, &catalog),
                Err(NativeEffectRunErrorV1::UnclassifiedRuntimeTrap {
                    terminal_value: refused,
                }) if refused == terminal_value
            ));
        }
    }

    fn starter_program(body: RuntimeExpr, observation: RuntimeObservation) -> RuntimeProgram {
        let symbol = "decl:fixture::Executable::main".to_string();
        let mut metadata = RuntimeMetadata::default();
        metadata
            .lowerability
            .insert(symbol.clone(), RuntimeLowerabilityStatus::Supported);
        RuntimeProgram {
            package_identity: "module:fixture::object-linker".to_string(),
            core_semantic_hash: 0x2301,
            artifact_hash: 0x2302,
            erased_core: ErasedExecutableCore {
                symbols: BTreeSet::from([symbol.clone()]),
                metadata,
            },
            declarations: vec![RuntimeDeclaration {
                symbol: symbol.clone(),
                kind: RuntimeDeclarationKind::Transparent { body },
                metadata: RuntimeSymbolMetadata {
                    lowerability: Some(RuntimeLowerabilityStatus::Supported),
                    ..RuntimeSymbolMetadata::empty()
                },
            }],
            examples: vec![crate::RuntimeExample {
                name: "object-linker-main".to_string(),
                checked_core_shape: "fixture main".to_string(),
                ir: RuntimeExpr::DeclarationRef { symbol },
                observation,
            }],
        }
    }

    fn int_body(value: i64) -> RuntimeExpr {
        RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "add_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![
                RuntimeExpr::Value(RuntimeValue::Int((value - 1).into())),
                RuntimeExpr::Value(RuntimeValue::Int((1).into())),
            ],
        }
    }

    fn packaged_entrypoint(
        program: &RuntimeProgram,
    ) -> (RuntimeIrProgramReport, RuntimeExecutableEntrypointPackage) {
        let report = summarize_runtime_ir_program(program);
        let target = program.declarations[0].symbol.clone();
        let contract = executable_artifact_contract_for_runtime_report(
            program,
            &report,
            target.clone(),
            "object linker unit test",
        )
        .expect("contract materializes");
        let mut entrypoint = ExecutableEntrypointPackageMetadata {
            package_identity: program.package_identity.clone(),
            package_core_semantic_hash: program.core_semantic_hash,
            package_artifact_hash: program.artifact_hash,
            target_symbol: target,
            target_kind: ExecutableEntrypointTargetKind::Executable,
            closure_identity: 0x2320,
            closure_semantic_hash: 0x2321,
            metadata_identity: 0,
            closed_entry: ExecutableEntrypointVerdict::ClosedKenOnly,
            dependency_closure: ExecutableDependencyClosure::ClosedKenOnly,
            required_runtime_support: BTreeSet::from([
                ExecutableRuntimeSupport::RuntimeValues,
                ExecutableRuntimeSupport::PrimitiveValues,
                ExecutableRuntimeSupport::PrimitiveOperations,
                ExecutableRuntimeSupport::TrapReporting,
            ]),
            argument_packaging: ExecutableArgumentPackaging {
                shape: ExecutableArgumentShape::ClosedNullary,
                evidence_source: "checked-core target body".to_string(),
            },
            result_observation: ExecutableResultObservation {
                shape: ExecutableResultShape::RuntimeValue,
                evidence_source: "runtime value result".to_string(),
            },
            trap_contract: ExecutableTrapContract {
                shape: ExecutableTrapShape::RuntimeTrapReport,
                blocking_lanes: Default::default(),
            },
            report_contract: ExecutableReportContract {
                target_closure_identity: 0x2320,
                target_closure_report_hash: 0x2322,
                evidence_source: "target closure report".to_string(),
            },
            unsupported_lanes: Default::default(),
        };
        entrypoint.metadata_identity = executable_entrypoint_metadata_hash(&entrypoint);
        let package = executable_entrypoint_package_for_runtime_contract(
            program,
            &report,
            &contract,
            entrypoint,
            "object linker unit test",
        )
        .expect("entrypoint package materializes");
        (report, package)
    }

    fn runtime_ir_run_report(program: &RuntimeProgram) -> RuntimeIrRunReport {
        evaluate_runtime_ir_example(
            program,
            &program.examples[0],
            &RuntimeIrSeedEnvironment::empty(),
        )
        .expect("runtime-IR evaluator produces an observation")
    }

    fn platform_support(
        program: &RuntimeProgram,
        entrypoint: &RuntimeExecutableEntrypointPackage,
        run_report: &RuntimeIrRunReport,
    ) -> PlatformRuntimeSupportReport {
        platform_runtime_support_for_entrypoint(
            program,
            entrypoint,
            run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes")
    }

    struct TempOutputDir(tempfile::TempDir);

    impl std::ops::Deref for TempOutputDir {
        type Target = std::path::Path;

        fn deref(&self) -> &Self::Target {
            self.0.path()
        }
    }

    impl AsRef<std::path::Path> for TempOutputDir {
        fn as_ref(&self) -> &std::path::Path {
            self.0.path()
        }
    }

    fn temp_output_dir(name: &str) -> TempOutputDir {
        let prefix = format!("ken-runtime-{name}-");
        TempOutputDir(tempfile::Builder::new().prefix(&prefix).tempdir().unwrap())
    }

    #[cfg(target_os = "linux")]
    fn native_int_service_symbols_resolved(path: &std::path::Path) -> Result<(), String> {
        let defined = Command::new("nm")
            .arg("--defined-only")
            .arg(path)
            .output()
            .map_err(|error| format!("nm could not inspect symbols: {error}"))?;
        if !defined.status.success() || defined.stdout.is_empty() {
            return Err(format!(
                "no readable static symbol table in {}: {}",
                path.display(),
                String::from_utf8_lossy(&defined.stderr)
            ));
        }
        let output = Command::new("nm")
            .arg("-u")
            .arg(path)
            .output()
            .map_err(|error| format!("nm -u could not inspect symbols: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "nm -u failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let undefined = String::from_utf8_lossy(&output.stdout);
        if undefined.contains("ken_runtime_native_int_") {
            return Err(format!(
                "native Int service remained undefined:\n{undefined}"
            ));
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn assert_no_undefined_native_int_service(path: &std::path::Path) {
        native_int_service_symbols_resolved(path).unwrap_or_else(|error| panic!("{error}"));
    }

    #[cfg(target_os = "linux")]
    fn unstripped_symbol_control(output_dir: &std::path::Path) -> std::path::PathBuf {
        let options = ObjectLinkerPackagingOptions::starter_host();
        let executable = output_dir.join("ken-unstripped-symbol-control");
        link_starter_executable_with_symbols(
            &options.linker_command,
            &output_dir.join(&options.object_relative_path),
            &output_dir.join(&options.stub_relative_path),
            &executable,
            &[ken_runtime_staticlib().expect("same runtime support archive")],
            true,
        )
        .expect("symbol control links the same object, stub and archive without stripping");
        executable
    }

    #[test]
    fn packages_and_smokes_scalar_starter_executable() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((42).into()));
        let program = starter_program(int_body(42), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");
        let output_dir = temp_output_dir("nc23-smoke");

        let package =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            &output_dir,
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect("object/linker package materializes");

        assert_eq!(
            package.runtime_artifact,
            RuntimeArtifactIdentity::from_program(&program)
        );
        assert_eq!(
            package.header.package_hash,
            object_linker_executable_package_hash(&package)
        );
        assert_eq!(package.smoke.stdout, "42\n");
        assert!(package.smoke.passed);
        assert!(package.object_artifact.byte_len > 0);
        assert!(package.executable_artifact.byte_len > 0);
        assert!(
            package
            .unavailable_lanes
                .contains(&ObjectLinkerUnavailableLane::WholeCompilerProof)
        );
        assert!(matches!(
            package.toolchain.whole_compiler_proof,
            ObjectLinkerEvidenceFact::Unavailable { .. }
        ));
    }

    /// Promise: durable product-path size bound. The fixture exercises the
    /// ordinary linker, not a test-only relink or a recorded package length.
    /// Removing section GC from the production link must exceed this bound.
    #[test]
    fn product_linked_starter_is_below_two_megabytes() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(42.into()));
        let program = starter_program(int_body(42), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let output_dir = temp_output_dir("compact-product-starter");
        let package = package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
            &NativeSeedEnvironment::empty(
                crate::boundary_resource_profile::starter_smoke_profile(),
            ),
            &output_dir,
            "product-link size control",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect("product link and execution succeed");
        let executable = output_dir.join(&package.executable_artifact.relative_path);
        let size = fs::metadata(executable)
            .expect("product executable exists on disk")
            .len();
        assert!(
            size < 2_000_000,
            "product executable is {size} bytes, not under 2 MB"
        );
        assert_eq!(package.smoke.stdout, "42\n");
        assert!(package.smoke.passed);
    }

    /// Promise: durable real-starter epoch resource boundary. Both runs use
    /// the same checked entry object and the ordinary C stub/linked smoke
    /// route. The zero-budget case must be typed, not a bare nonzero exit.
    #[test]
    fn nonprocess_starter_preserves_actual_one_past_epoch_fault() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(42.into()));
        let program = starter_program(int_body(42), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
        let mut profile = env.profile();
        profile.runtime.invocation_epochs = 1;
        let good = temp_output_dir("epoch-starter-room");
        let package = package_synthetic_starter_executable_artifact_with_profile(
            &program, &entrypoint, &support, &run_report, &env, &good,
            "real-starter epoch positive", profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        ).expect("epoch 1 under cap 1 must run the linked entry");
        assert_eq!(package.smoke.stdout, "42\n");
        assert_eq!(package.smoke.exit_status, 0);

        profile.runtime.invocation_epochs = 0;
        let bad = temp_output_dir("epoch-starter-exhausted");
        let refusal = package_synthetic_starter_executable_artifact_with_profile(
            &program, &entrypoint, &support, &run_report, &env, &bad,
            "real-starter epoch refusal", profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        ).expect_err("epoch 1 over cap 0 must be a typed packaging result");
        let expected = ken_host::CapacityExhaustedV1 {
            scope: ken_host::CapacityScopeV1::Runtime,
            resource: ken_host::CapacityResourceV1::InvocationEpochs,
            limit: 0,
            requested: 1,
        };
        assert_eq!(refusal.stage, ObjectLinkerPackagingStage::SmokeExecution);
        assert_eq!(refusal.field, "runtime.invocation_epochs");
        assert_eq!(refusal.capacity_failure, Some(expected));
        // Independently read the artifact that packaging just ran, rather
        // than deriving the terminal payload from the returned error.
        let linked_path = bad.join(ObjectLinkerPackagingOptions::starter_host_with_profile(profile).executable_relative_path);
        let linked = Command::new(linked_path)
            .output().expect("starter artifact survived typed refusal");
        assert_eq!(linked.status.code(), Some(1));
        assert!(linked.stdout.is_empty());
        let trace = ken_host::decode_linked_effect_trace(&linked.stderr).expect("typed starter wire");
        assert_eq!(trace.terminal_error, Some(ken_host::TerminalErrorV1::CapacityExhausted(expected)));
        assert!(trace.effect_trace.is_empty());
    }

    /// Real two-level selected worker: the inner worker captures the outer
    /// runtime input, then its own one-use checked target returns that capture.
    fn selected_worker_body_with(result: RuntimeExpr) -> RuntimeExpr {
        let worker = RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(0), RuntimeExpr::Value(RuntimeValue::Int(3.into()))],
            params: vec!["y".to_string()],
            body: Box::new(RuntimeExpr::Var(1)),
        };
        RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(), params: vec!["x".to_string()],
                body: Box::new(RuntimeExpr::Let {
                    value: Box::new(worker),
                    body: Box::new(RuntimeExpr::Call {
                        callee: Box::new(RuntimeExpr::Var(0)),
                        args: vec![RuntimeExpr::Value(RuntimeValue::Int(100.into()))],
                    }),
                }),
            }),
            args: vec![result],
        }
    }

    fn selected_worker_body() -> RuntimeExpr {
        selected_worker_body_with(RuntimeExpr::Value(RuntimeValue::Int(10.into())))
    }

    /// Linked negative for an unrepresentable named persistent grant. This
    /// uses the actual C open path, not a manufactured trace or a bare status.
    #[test]
    fn nonprocess_starter_preserves_named_persistent_reservation_fault() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(42.into()));
        let program = starter_program(int_body(42), observation);
        let (report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
        let mut profile = env.profile();
        profile.persistent.words = usize::MAX;
        let dir = temp_output_dir("region-open-typed");
        let refusal = package_synthetic_starter_executable_artifact_with_profile(
            &program, &entrypoint, &support, &run_report, &env, &dir,
            "real-starter named persistent refusal", profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        ).expect_err("unrepresentable persistent words must refuse at C open");
        assert_eq!(refusal.stage, ObjectLinkerPackagingStage::SmokeExecution);
        let fault = refusal.capacity_failure.expect("linked terminal must be typed");
        assert_eq!(fault.scope, ken_host::CapacityScopeV1::Persistent);
        assert_eq!(fault.resource, ken_host::CapacityResourceV1::Words);
        assert_eq!(fault.requested, usize::MAX as u128);
        assert_eq!(fault.limit, (isize::MAX as usize / 8) as u128);
        let linked_path = dir.join(ObjectLinkerPackagingOptions::starter_host_with_profile(profile).executable_relative_path);
        let linked = Command::new(linked_path).output().expect("linked starter ran");
        assert_eq!(linked.status.code(), Some(1));
        assert!(linked.stdout.is_empty());
        let trace = ken_host::decode_linked_effect_trace(&linked.stderr).expect("typed linked terminal");
        assert_eq!(trace.terminal_error, Some(ken_host::TerminalErrorV1::CapacityExhausted(fault)));
        assert!(trace.effect_trace.is_empty());
        let _ = report;
    }

    /// Real linked nonprocess path: generated issue declines zero generations,
    /// C takes the activation-owned in-flight fault, and the observer decodes
    /// the exact named terminal. No function body or effect executes.
    #[test]
    fn nonprocess_starter_preserves_in_flight_selected_generation_fault() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(10.into()));
        let program = starter_program(selected_worker_body(), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
        let mut profile = env.profile();
        profile.call_events.event_generations = 1;
        profile.call_events.live_pending_slots = 1;
        let good = temp_output_dir("inflight-generation-at-limit");
        let package = package_synthetic_starter_executable_artifact_with_profile(
            &program, &entrypoint, &support, &run_report, &env, &good,
            "selected call at-limit one generation", profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        ).expect("one selected event consumes the exact generation and slot limit");
        assert!(package.smoke.passed);
        assert_eq!(package.smoke.stdout, "10\n");
        profile.call_events.event_generations = 0;
        let dir = temp_output_dir("inflight-generation-typed");
        let refusal = package_synthetic_starter_executable_artifact_with_profile(
            &program, &entrypoint, &support, &run_report, &env, &dir,
            "real selected call in-flight exhaustion", profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        ).expect_err("selected call cannot issue generation one under zero ceiling");
        assert_eq!(refusal.stage, ObjectLinkerPackagingStage::SmokeExecution);
        assert_eq!(refusal.selected_call_integrity, None);
        assert_eq!(refusal.capacity_failure, Some(ken_host::CapacityExhaustedV1 {
            scope: ken_host::CapacityScopeV1::Invocation,
            resource: ken_host::CapacityResourceV1::EventGenerations,
            limit: 0, requested: 1,
        }));
        let linked_path = dir.join(ObjectLinkerPackagingOptions::starter_host_with_profile(profile).executable_relative_path);
        let linked = Command::new(linked_path).output().expect("linked starter ran");
        assert_eq!(linked.status.code(), Some(1));
        assert!(linked.stdout.is_empty(), "no selected callee result before issuance");
        let trace = ken_host::decode_linked_effect_trace(&linked.stderr).expect("typed terminal");
        assert_eq!(trace.terminal_error, refusal.capacity_failure.map(ken_host::TerminalErrorV1::CapacityExhausted));
        assert!(trace.effect_trace.is_empty());

        profile.call_events.event_generations = 1;
        profile.call_events.live_pending_slots = 0;
        let no_slots = temp_output_dir("inflight-slot-typed");
        let refusal = package_synthetic_starter_executable_artifact_with_profile(
            &program, &entrypoint, &support, &run_report, &env, &no_slots,
            "real selected call no live slot", profile,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        ).expect_err("zero live slots refuses at selected issue");
        let expected = ken_host::CapacityExhaustedV1 {
            scope: ken_host::CapacityScopeV1::Invocation,
            resource: ken_host::CapacityResourceV1::LivePendingSlots,
            limit: 0, requested: 1,
        };
        assert_eq!(refusal.stage, ObjectLinkerPackagingStage::SmokeExecution);
        assert_eq!(refusal.selected_call_integrity, None);
        assert_eq!(refusal.capacity_failure, Some(expected));
        let linked_path = no_slots.join(ObjectLinkerPackagingOptions::starter_host_with_profile(profile).executable_relative_path);
        let linked = Command::new(linked_path).output().expect("zero-slot linked starter ran");
        assert_eq!(linked.status.code(), Some(1));
        assert!(linked.stdout.is_empty());
        let trace = ken_host::decode_linked_effect_trace(&linked.stderr).expect("slot terminal decodes");
        assert_eq!(trace.terminal_error, Some(ken_host::TerminalErrorV1::CapacityExhausted(expected)));
        assert!(trace.effect_trace.is_empty());
    }

    /// A selected worker's compiled gate, not an issuer-only unit test,
    /// rejects both mutated inputs before its callee runs. The linked starter
    /// obtains the owner-recorded integrity terminal and encodes wire tag 4.
    #[test]
    fn nonprocess_starter_preserves_selected_call_integrity_from_real_gate() {
        use crate::cranelift_backend::{
            SelectedTicketGateMutation, with_selected_ticket_gate_mutation,
        };
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(10.into()));
        let program = starter_program(selected_worker_body(), observation);
        let run_report = runtime_ir_run_report(&program);
        let env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
        let mut profile = env.profile();
        profile.call_events.event_generations = 1;
        profile.call_events.live_pending_slots = 1;
        for (mutation, expected, dir_name) in [
            (SelectedTicketGateMutation::WrongTarget,
                ken_host::SelectedCallIntegrityFaultV1::WrongTarget, "linked-wrong-target"),
            (SelectedTicketGateMutation::DuplicateConsume,
                ken_host::SelectedCallIntegrityFaultV1::Spent, "linked-duplicate"),
        ] {
            let dir = temp_output_dir(dir_name);
            // Emit the same authenticated synthetic program directly to an
            // object: the package builder runs JIT comparison first and would
            // correctly refuse the deliberately mutated gate before linking.
            let (object, reached) = with_selected_ticket_gate_mutation(mutation, ||
                crate::cranelift_backend::emit_synthetic_runtime_ir_object_with_cranelift(
                    &program, &run_report, &env, STARTER_ENTRY_SYMBOL,
                    &crate::native_process_authority::synthetic_test_legacy_authority(),
                )
            );
            assert!(reached > 0, "the mutation never reached an emitted gate");
            let object = object.expect("mutated gate still emits an object");
            let options = ObjectLinkerPackagingOptions::starter_host_with_profile(profile);
            let object_path = dir.join(&options.object_relative_path);
            let stub_path = dir.join(&options.stub_relative_path);
            let linked_path = dir.join(&options.executable_relative_path);
            fs::write(&object_path, object.object_bytes).expect("compiled object written");
            fs::write(&stub_path, starter_c_stub(&profile, PROGRAM_STACK_BYTES)).expect("real starter stub written");
            link_starter_executable(&options.linker_command, &object_path, &stub_path,
                &linked_path, &[ken_runtime_staticlib().expect("runtime support archive")])
                .expect("real starter links with same activation ABI");
            let linked = Command::new(&linked_path).output().expect("linked gate runs");
            assert_eq!(linked.status.code(), Some(1));
            assert!(linked.stdout.is_empty());
            let trace = ken_host::decode_linked_effect_trace(&linked.stderr)
                .expect("authentic gate terminal decodes");
            assert_eq!(trace.terminal_value, ken_host::SELECTED_CALL_INTEGRITY_STATUS_V1);
            assert_eq!(trace.terminal_error, Some(ken_host::TerminalErrorV1::SelectedCallIntegrity(expected)));
            assert!(trace.effect_trace.is_empty());
            let classified = smoke_executable(&linked_path, &options.executable_relative_path,
                "10\n", profile).expect_err("packaging must preserve the real gate refusal");
            assert_eq!(classified.stage, ObjectLinkerPackagingStage::SmokeExecution);
            assert_eq!(classified.selected_call_integrity, Some(expected));
            assert_eq!(classified.capacity_failure, None);
        }
    }

    fn generic_big_int_program() -> RuntimeProgram {
        let big = |limbs: Vec<u64>| {
            RuntimeExpr::Value(RuntimeValue::Int(crate::RuntimeIntV1::Big {
                sign: crate::Sign::NonNegative,
                limbs,
            }))
        };
        let product = RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "mul_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![big(vec![0, 1]), big(vec![0, 1])],
        };
        let exact = RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "eq_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![product, big(vec![0, 0, 1])],
        };
        let body = RuntimeExpr::If {
            scrutinee: Box::new(exact),
            then_expr: Box::new(int_body(7)),
            else_expr: Box::new(int_body(9)),
        };
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into()));
        starter_program(body, observation)
    }

    #[test]
    fn generic_object_executes_the_same_exact_big_int_helper_graph() {
        let program = generic_big_int_program();
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let output_dir = temp_output_dir("px8i-generic-big-int");
        let package =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            &output_dir,
            "PX8-I generic object Big discriminator",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect("generic object executes the shared exact-Int graph");
        assert_eq!(package.smoke.stdout, "7\n");
        assert!(package.smoke.passed);
        #[cfg(target_os = "linux")]
        {
            assert_no_undefined_native_int_service(
                &output_dir.join(&package.object_artifact.relative_path),
            );
            let executable = output_dir.join(&package.executable_artifact.relative_path);
            assert!(
                native_int_service_symbols_resolved(&executable)
                    .expect_err("stripped product has no inspectable static symbol table")
                    .contains("no readable static symbol table")
            );
            assert_no_undefined_native_int_service(&unstripped_symbol_control(&output_dir));
        }
    }

    #[test]
    fn generic_object_decodes_terminal_big_before_destroying_its_arena() {
        let terminal = crate::RuntimeIntV1::Big {
            sign: crate::Sign::Negative,
            limbs: vec![7, 1],
        };
        let program = starter_program(
            RuntimeExpr::Value(RuntimeValue::Int(terminal.clone())),
            RuntimeObservation::Returned(RuntimeGroundValue::Int(terminal)),
        );
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let output_dir = temp_output_dir("px8i-generic-terminal-big-int");
        let package =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            &output_dir,
            "PX8-I generic terminal Big discriminator",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect("generic object decodes terminal Big while its arena is live");
        assert_eq!(package.smoke.stdout, "-0x10000000000000007\n");
        assert!(package.smoke.passed);
    }

    #[test]
    fn shared_helper_wrapping_mutation_turns_generic_object_discriminator_red() {
        let program = generic_big_int_program();
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        let output_dir = temp_output_dir("px8i-generic-big-int-wrapping-mutation");
        crate::cranelift_backend::NATIVE_INT_LOWERING_MUTATION.with(|mutation| {
            mutation.set(crate::cranelift_backend::NativeIntLoweringMutation::Wrapping)
        });
        let result = package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
            &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
            &output_dir,
            "PX8-I shared-helper mutation",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        );
        crate::cranelift_backend::NATIVE_INT_LOWERING_MUTATION.with(|mutation| {
            mutation.set(crate::cranelift_backend::NativeIntLoweringMutation::Exact)
        });
        assert!(
            result.is_err(),
            "wrapping helper mutation must break Big object evidence"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linked_process_executes_exact_big_int_support_without_host_dispatch() {
        let output_dir = temp_output_dir("px8i-linked-big-int");
        let big = |limbs: Vec<u64>| {
            RuntimeExpr::Value(RuntimeValue::Int(crate::RuntimeIntV1::Big {
                sign: crate::Sign::NonNegative,
                limbs,
            }))
        };
        let product = RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "mul_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![big(vec![0, 1]), big(vec![0, 1])],
        };
        let exact = RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "eq_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![product, big(vec![0, 0, 1])],
        };
        let entry = RuntimeExpr::Match {
            scrutinee: Box::new(exact),
            cases: vec![
                crate::RuntimeMatchCase {
                    constructor: "ctor:prelude::Bool::True".to_string(),
                    binders: 0,
                    body: RuntimeExpr::Construct {
                        constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                        args: Vec::new(),
                    },
                },
                crate::RuntimeMatchCase {
                    constructor: "ctor:prelude::Bool::False".to_string(),
                    binders: 0,
                    body: RuntimeExpr::Construct {
                        constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
                        args: vec![RuntimeExpr::Value(RuntimeValue::Int(1.into()))],
                    },
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "PX8-I exact comparison must return Bool".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let executable = build_process_starter_executable_artifact(&entry, &output_dir)
            .expect("PX8-I process starter links its private exact-Int support");
        assert_no_undefined_native_int_service(
            &output_dir.join(ObjectLinkerPackagingOptions::starter_host().object_relative_path),
        );
        assert!(
            native_int_service_symbols_resolved(&executable)
                .expect_err("stripped product has no inspectable static symbol table")
                .contains("no readable static symbol table")
        );
        assert_no_undefined_native_int_service(&unstripped_symbol_control(&output_dir));
        let status = Command::new(&executable)
            .status()
            .expect("PX8-I linked process executes");
        assert_eq!(status.code(), Some(0));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn same_process_artifact_observes_fresh_byte_exact_os_input() {
        use std::ffi::OsString;
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        use std::process::Command;

        let output_dir = temp_output_dir("px4-process-input");
        let cwd_one = output_dir.join(OsString::from_vec(vec![b'c', b'w', b'd', 0xfe]));
        let cwd_two = output_dir.join(OsString::from_vec(vec![b'c', b'w', b'd', 0xfd]));
        fs::create_dir_all(&cwd_one).expect("first cwd exists");
        fs::create_dir_all(&cwd_two).expect("second cwd exists");
        let option_none = "ctor:fixture::Option::None";
        let option_some = "ctor:fixture::Option::Some";
        let byte_at = |bytes: RuntimeExpr, index: i64| RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::PrimitiveCall {
                primitive: RuntimePrimitive {
                    symbol: "bytes_at".to_string(),
                    partiality: RuntimePartiality::SafeOption {
                        none: option_none.to_string(),
                        some: option_some.to_string(),
                        obligation: Some("obl:px4.bytes_at.bounds".to_string()),
                    },
                },
                args: vec![bytes, RuntimeExpr::Value(RuntimeValue::Int((index).into()))],
            }),
            cases: vec![
                crate::RuntimeMatchCase {
                    constructor: option_none.to_string(),
                    binders: 0,
                    body: RuntimeExpr::Value(RuntimeValue::Int((1).into())),
                },
                crate::RuntimeMatchCase {
                    constructor: option_some.to_string(),
                    binders: 1,
                    body: RuntimeExpr::Var(0),
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "invalid borrowed bytes_at result".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let argv_byte = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Var(0)),
            cases: vec![crate::RuntimeMatchCase {
                constructor: crate::LIST_CONS_CONSTRUCTOR.to_string(),
                binders: 2,
                body: byte_at(RuntimeExpr::Var(0), 0),
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "missing process argument".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let environment_byte = |field: u32| RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Var(1)),
            cases: vec![crate::RuntimeMatchCase {
                constructor: crate::LIST_CONS_CONSTRUCTOR.to_string(),
                binders: 2,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: crate::PROD_CONSTRUCTOR.to_string(),
                        binders: 2,
                        body: byte_at(RuntimeExpr::Var(field), 0),
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "environment head is not Prod".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "environment is empty".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let equals = |value: RuntimeExpr, expected: i64| RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "eq_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![
                value,
                RuntimeExpr::Value(RuntimeValue::Int((expected).into())),
            ],
        };
        let cwd_length = RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "bytes_length".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![RuntimeExpr::Var(2)],
        };
        let guarded = RuntimeExpr::If {
            scrutinee: Box::new(equals(argv_byte, 0xff)),
            then_expr: Box::new(RuntimeExpr::If {
                scrutinee: Box::new(equals(environment_byte(0), i64::from(b'K'))),
                then_expr: Box::new(RuntimeExpr::If {
                    scrutinee: Box::new(equals(
                        cwd_length,
                        cwd_one.as_os_str().as_bytes().len() as i64,
                    )),
                    then_expr: Box::new(RuntimeExpr::If {
                        scrutinee: Box::new(equals(
                            byte_at(
                                RuntimeExpr::Var(2),
                                cwd_one.as_os_str().as_bytes().len() as i64 - 1,
                            ),
                            i64::from(0xfe_u8),
                        )),
                        then_expr: Box::new(environment_byte(1)),
                        else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
                    }),
                    else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
                }),
                else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
            }),
            else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
        };
        let entry = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Var(0)),
            cases: vec![crate::RuntimeMatchCase {
                constructor: crate::PROCESS_INPUT_CONSTRUCTOR.to_string(),
                binders: 3,
                body: RuntimeExpr::Construct {
                    constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
                    args: vec![guarded],
                },
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "entry argument is not ProcessInput".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let executable = build_process_starter_executable_artifact(&entry, &output_dir)
            .expect("process starter links");
        assert!(
            !process_starter_c_stub(&crate::boundary_resource_profile::starter_smoke_profile())
                .contains("fnv")
        );
        assert!(
            !process_starter_c_stub(&crate::boundary_resource_profile::starter_smoke_profile())
                .contains("discriminator")
        );

        let argument_one = OsString::from_vec(vec![0xff, b'a', b'1']);
        let key_one = OsString::from_vec(vec![b'K', 0xfd]);
        let retired = |value: u8| {
            let input = crate::NativeProcessInput {
                arguments: vec![argument_one.as_os_str().as_bytes().to_vec()],
                environment: vec![(key_one.as_os_str().as_bytes().to_vec(), vec![value])],
                working_directory: cwd_one.as_os_str().as_bytes().to_vec(),
            };
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&(input.arguments.len() as u64).to_le_bytes());
            for argument in &input.arguments {
                bytes.extend_from_slice(&(argument.len() as u64).to_le_bytes());
                bytes.extend_from_slice(argument);
            }
            bytes.extend_from_slice(&(input.environment.len() as u64).to_le_bytes());
            for (key, value) in &input.environment {
                bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
                bytes.extend_from_slice(key);
                bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
                bytes.extend_from_slice(value);
            }
            bytes.extend_from_slice(&(input.working_directory.len() as u64).to_le_bytes());
            bytes.extend_from_slice(&input.working_directory);
            crate::fnv1a_64(&bytes) % 125 + 1
        };
        let (first_byte, second_byte) = (128u8..=255)
            .flat_map(|first| ((first + 1)..=255).map(move |second| (first, second)))
            .find(|(first, second)| retired(*first) == retired(*second))
            .expect("retired 125-value discriminator has a non-UTF-8 collision");
        let value_one = OsString::from_vec(vec![first_byte]);
        let output_one = Command::new(&executable)
            .arg(&argument_one)
            .env_clear()
            .env(&key_one, &value_one)
            .current_dir(&cwd_one)
            .output()
            .expect("first process invocation runs");
        let argument_two = argument_one.clone();
        let value_two = OsString::from_vec(vec![second_byte]);
        let output_two = Command::new(&executable)
            .arg(&argument_two)
            .env_clear()
            .env(&key_one, &value_two)
            .current_dir(&cwd_one)
            .output()
            .expect("second process invocation runs");
        let wrong_cwd = Command::new(&executable)
            .arg(&argument_one)
            .env_clear()
            .env(&key_one, &value_one)
            .current_dir(&cwd_two)
            .output()
            .expect("cwd discriminator invocation runs");
        let wrong_argument = Command::new(&executable)
            .arg("utf8")
            .env_clear()
            .env(&key_one, &value_one)
            .current_dir(&cwd_one)
            .output()
            .expect("argv discriminator invocation runs");
        let wrong_key = Command::new(&executable)
            .arg(&argument_one)
            .env_clear()
            .env("X", &value_one)
            .current_dir(&cwd_one)
            .output()
            .expect("environment-key discriminator invocation runs");
        assert_eq!(retired(first_byte), retired(second_byte));
        assert_eq!(output_one.status.code(), Some(i32::from(first_byte)));
        assert_eq!(output_two.status.code(), Some(i32::from(second_byte)));
        assert_eq!(wrong_cwd.status.code(), Some(1));
        assert_eq!(wrong_argument.status.code(), Some(1));
        assert_eq!(wrong_key.status.code(), Some(1));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn process_artifact_maps_exitcode_and_reports_terminal_traps() {
        let run = |name: &str, entry: RuntimeExpr| {
            let output_dir = temp_output_dir(name);
            let executable = build_process_starter_executable_artifact(&entry, &output_dir)
                .expect("process terminal fixture links");
            let output = Command::new(&executable)
                .env_clear()
                .output()
                .expect("process terminal fixture runs");
            output
        };
        let success = || RuntimeExpr::Construct {
            constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
            args: Vec::new(),
        };
        let failure = |code: RuntimeExpr| RuntimeExpr::Construct {
            constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
            args: vec![code],
        };

        assert_eq!(run("px4-success", success()).status.code(), Some(0));
        assert_eq!(
            run(
                "px4-failure-zero",
                failure(RuntimeExpr::Value(RuntimeValue::Int((0).into()))),
            )
            .status
            .code(),
            Some(1)
        );
        assert_eq!(
            run(
                "px4-failure-255",
                failure(RuntimeExpr::Value(RuntimeValue::Int((255).into()))),
            )
            .status
            .code(),
            Some(255)
        );

        let malformed = run(
            "px4-malformed-exitcode",
            RuntimeExpr::Value(RuntimeValue::Int((0).into())),
        );
        assert_eq!(malformed.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&malformed.stderr)
                .contains("entrypoint returned a malformed ExitCode")
        );

        let malformed_failure = run(
            "px4-malformed-failure",
            failure(RuntimeExpr::Value(RuntimeValue::Bool(true))),
        );
        assert_eq!(malformed_failure.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&malformed_failure.stderr)
                .contains("malformed ExitCode::Failure payload")
        );

        let trapped = run(
            "px4-explicit-trap",
            RuntimeExpr::Trap(RuntimeTrap {
                code: RuntimeTrapCode::ExplicitTrap,
                message: "process object trap fixture".to_string(),
            }),
        );
        assert_eq!(trapped.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&trapped.stderr).contains("planned runtime trap token"));

        // This producer Match is the retired monolithic-lane sibling. Its
        // runtime-reached default crosses the generated-unit TrapWord route and
        // therefore keeps its planner identity in the signed root token.
        let retained_root_trap = run(
            "px4-retained-root-trap",
            RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Call {
                    callee: Box::new(RuntimeExpr::LexicalClosure {
                        captures: Vec::new(),
                        params: Vec::new(),
                        body: Box::new(RuntimeExpr::Construct {
                            constructor: "ctor:fixture::RetainedProcessRoot::Miss".to_string(),
                            args: Vec::new(),
                        }),
                    }),
                    args: Vec::new(),
                }),
                cases: Vec::new(),
                default: RuntimeTrap {
                    code: RuntimeTrapCode::ExplicitTrap,
                    message: "retained process root trap".to_string(),
                },
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            },
        );
        assert_eq!(retained_root_trap.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&retained_root_trap.stderr)
                .contains("planned runtime trap token")
        );
    }

    #[cfg(target_os = "linux")]
    fn classified_carried_header_edges(
        provenance: &[crate::cranelift_backend::Px8trTrapProvenanceEvent],
    ) -> Vec<(Option<u64>, crate::cranelift_backend::CarriedComputationalLoopEdge, i64, i64)> {
        use crate::cranelift_backend::{
            CarriedComputationalLoopEdge as Edge, CarriedLoopEdgeClassification as Class,
            Px8trTrapProvenanceEvent as Event,
        };
        provenance.iter().filter_map(|event| match event {
            Event::CarriedLoopHeaderEdgeEmitted {
                checked_frame_id, edge, classification,
                authored_control_word, emitted_control_word,
            } => {
                match (edge, classification) {
                    (Edge::Initial, Class::Initial)
                    | (Edge::ActiveSelfResumption, Class::TailAdmitted | Class::Composed) => {}
                    _ => panic!("carried header edge lacks a proceeding classification: {event:?}"),
                }
                Some((*checked_frame_id, *edge, *authored_control_word, *emitted_control_word))
            }
            Event::CarriedLoopBinderFieldSealed { checked_frame_id, origin, field } => panic!(
                "this proceeding-route fixture reached a classified binder-field seal: \
                 frame {checked_frame_id:?}, origin {origin:?}, field {field}"
            ),
            _ => None,
        }).collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn nested_post_effect_checked_recursor_reaches_success_and_retains_exact_trap_provenance() {
        let run = |name: &str, disable_repair: bool| {
            let output_dir = temp_output_dir(name);
            let (executable, provenance) =
                build_px8tr_nested_post_effect_artifact(&output_dir, disable_repair)
                    .expect("PX8-TR checked post-effect fixture emits and links");
            let output = Command::new(&executable)
                .env_clear()
                .output()
                .expect("PX8-TR checked post-effect fixture runs");
            (output, provenance)
        };

        let (success, success_provenance) = run("px8tr-post-effect-success", false);
        let success_status = success.status.code();
        // ⭐⭐ `RT-DECL-CLOSURE-PORT` `D6a` — THE EVIDENCE RULE, APPLIED.
        //
        // This row used to assert `DeforestedAnswerResumed`. That event is
        // recorded while lowering the **specialized** branch, where the
        // scrutinee is a compile-time `Lowered::Constructor` and
        // `actual_constructor` can name it. On the activated functionized lane
        // the checked answer arrives as a **carried** word, and nothing at
        // compile time knows what a runtime word holds — so keeping that
        // assertion here would require a compile-time fact as proof of a
        // runtime one, which is exactly what the frame forbids.
        //
        // ⛔ The pair below is the ruled replacement, and neither half
        // substitutes for the other:
        //
        // - **runtime**: the exact `(Some(0), Some(1))` outcome relation
        //   below. The linked artifact ran, took the return case, and exited
        //   through the unique return-case-dependent success. Only that can
        //   testify to a runtime choice.
        // - **emission**: `CarriedAnswerRouteEmitted`, which claims only that
        //   the carried route was emitted into this frame's return case.
        //
        // ⚠ `DeforestedAnswerResumed` is NOT deleted — it remains the
        // specialized branch's evidence wherever that branch is the one lowered.
        assert!(success_provenance.iter().any(|event| matches!(
            event,
            crate::cranelift_backend::Px8trTrapProvenanceEvent::CarriedAnswerRouteEmitted {
                checked_frame_id: 7,
                return_constructor,
            } if return_constructor == "ctor:fixture::PX8TR::ITree::Ret"
        )));

        // Durable invariant. MEASURED: this non-degenerate carried loop emits
        // exactly the closed initial plus active-self-resumption predecessor
        // population, and each sends the carried word beside its exact explicit
        // control. CLAIMED: no unlabeled predecessor reaches the two-parameter
        // header. THE GAP: the fixture closes the shared emitter's edge enum;
        // review closes a future raw jump that bypasses the private emitter.
        let header_edges = classified_carried_header_edges(&success_provenance);
        assert_eq!(
            header_edges,
            vec![
                (
                    Some(7),
                    crate::cranelift_backend::CarriedComputationalLoopEdge::Initial,
                    1,
                    1,
                ),
                (
                    Some(7),
                    crate::cranelift_backend::CarriedComputationalLoopEdge::ActiveSelfResumption,
                    1,
                    1,
                ),
            ],
            "the carried loop header has exactly two labeled word-plus-control predecessors"
        );
        assert!(!success_provenance.iter().any(|event| matches!(
            event,
            crate::cranelift_backend::Px8trTrapProvenanceEvent::FinalProcessObjectTrap { .. }
        )));

        let (trapped, trapped_provenance) = run("px8tr-post-effect-route-disabled", true);
        let trapped_status = trapped.status.code();
        assert_eq!(
            (success_status, trapped_status),
            (Some(0), Some(1)),
            "the enabled checked route must return successfully while disabling that exact \
             route must select the planned checked-ITree default"
        );
        assert!(String::from_utf8_lossy(&trapped.stderr).contains("planned runtime trap token"));

        // ── ⭐⭐ `RT-DECL-CLOSURE-PORT` `D6a` — EXACT TRAP PROVENANCE ──
        //
        // The frame requires the disabled half to be proven through *"the
        // planner trap identity at the unit `TrapWord` and root propagation
        // seat"*, and says why in one clause: the generic signed-root-token
        // report alone is not exact provenance.
        //
        // That clause is doing real work, and the exit code plus the stderr
        // line above are exactly what it rules insufficient. The signed token
        // class and `planned runtime trap token` line are emitted identically for
        // every trap this fixture could reach. A row resting on them alone
        // passes whether the artifact took the checked-`ITree` default or any
        // other trap, including one reached by a defect.
        //
        // ⚠ MEASURED / CLAIMED / THE GAP.
        // **MEASURED:** with the repair disabled, the artifact emits the exact
        // planned `PX8-TR checked ITree recursor default` identity into a
        // generated unit's `TrapWord`; with the repair enabled the same fixture
        // never emits that trap at any seat.
        // **CLAIMED:** the trap the disabled artifact runs into is that exact
        // planned default, and it is the checked-answer fallback's absence that
        // puts it there.
        // **THE GAP:** the provenance is a compile-time emission record, so it
        // testifies that the identity was *planted*, not that the process
        // reached it. The exit status and the trap line close that half, and
        // neither substitutes for the other — the same pairing rule the
        // success half is held to above.
        let expected = RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "PX8-TR checked ITree recursor default".to_string(),
        };
        let planted = trapped_provenance
            .iter()
            .find_map(|event| match event {
                crate::cranelift_backend::Px8trTrapProvenanceEvent::PlannedTrapEmitted {
                    trap,
                    seat: crate::cranelift_backend::PlannedTrapSeat::UnitTrapWord,
                    planned_identity,
                    emitted_word,
                } if trap == &expected => Some((*planned_identity, *emitted_word)),
                _ => None,
            })
            .expect(
                "the disabled checked-answer route seals the exact planned checked-ITree \
                 default into a generated unit's TrapWord",
            );
        // ⭐ The pair, not the planned word alone. Asserting only that the
        // planner issued an identity would ask the planner whether it agrees
        // with itself; `TrapIdentityMutation::{Zero,Substitute}` perturbs the
        // *emitted* word and would leave such a check green.
        assert!(
            planted.0 > 0,
            "the checked-ITree default must hold a real planner-issued identity, not a placeholder"
        );
        assert_eq!(
            planted.1, planted.0,
            "the word stored in the unit TrapWord must be the planner-issued identity itself"
        );
        // ⭐ And the identity has to *discriminate*. This artifact emits a
        // second planned trap — the `Result` default — and if the plan issued
        // one identity for both, every assertion above would still pass while
        // naming nothing. ⛔ The relation is pinned, never the numbers: the
        // planner's numbering is free to change, and it is only their
        // distinctness that this row depends on.
        let sibling = trapped_provenance
            .iter()
            .find_map(|event| match event {
                crate::cranelift_backend::Px8trTrapProvenanceEvent::PlannedTrapEmitted {
                    trap,
                    seat: crate::cranelift_backend::PlannedTrapSeat::UnitTrapWord,
                    planned_identity,
                    ..
                } if trap != &expected => Some(*planned_identity),
                _ => None,
            })
            .expect(
                "the fixture also plans a distinct sibling default, so identity can discriminate",
            );
        assert_ne!(
            planted.0, sibling,
            "two different planned traps sharing one identity would make this row vacuous"
        );

        // ── the root propagation seat ──
        //
        // ⚠ This chain is **route-independent** — it is identical on the
        // success run — so it is provenance, not a discriminator, and it is
        // recorded as such. Its job is to make the signed root token above
        // legible: the identity survives every intermediate unit hop verbatim
        // and the root's process lane changes only its ABI envelope and sign.
        // No compile-time identity value is claimed at these seats because the
        // propagated word is a runtime `stack_load`.
        assert!(trapped_provenance.iter().any(|event| matches!(
            event,
            crate::cranelift_backend::Px8trTrapProvenanceEvent::UnitTrapWordPropagated {
                seat: crate::cranelift_backend::PlannedTrapSeat::UnitTrapWord,
                identity_preserved: true,
            }
        )));
        assert!(trapped_provenance.iter().any(|event| matches!(
            event,
            crate::cranelift_backend::Px8trTrapProvenanceEvent::UnitTrapWordPropagated {
                seat: crate::cranelift_backend::PlannedTrapSeat::RootProcessSentinel,
                identity_preserved: true,
            }
        )));

        // The two-parameter header deliberately emits both the checked and
        // fail-closed CFG successors. Therefore the exact default identity is
        // present in both artifacts; compile-time presence no longer claims the
        // runtime checked edge selected it. The discriminating pair is runtime:
        // exact control exits 0 above, while the disabled route exits 1 through
        // this exact default.
        assert!(success_provenance.iter().any(|event| matches!(
            event,
            crate::cranelift_backend::Px8trTrapProvenanceEvent::PlannedTrapEmitted { trap, .. }
                if trap == &expected
        )));
    }

    /// **Promise class: durable invariant.** One isolated test-support compile
    /// gives the closed Initial and ActiveSelfResumption predecessors different
    /// emitted control words. Swapping the two production call sites reverses
    /// the labeled sequence and must red this exact relation.
    #[cfg(all(target_os = "linux", feature = "px8-ds-test-support"))]
    #[test]
    fn carried_loop_header_edges_keep_their_distinct_control_words() {
        const CHILD: &str = "KEN_RT_CHECKED_SUCCESSOR_EDGE_PAIR_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let route = crate::cranelift_backend::emit_px8tr_nested_post_effect_object(
                "checked-successor-edge-pair-child",
                false,
            )
            .expect("the mixed checked fixture emits");
            let header_edges = classified_carried_header_edges(&route.provenance);
            assert_eq!(
                header_edges,
                vec![
                    (
                        Some(7),
                        crate::cranelift_backend::CarriedComputationalLoopEdge::Initial,
                        1,
                        0,
                    ),
                    (
                        Some(7),
                        crate::cranelift_backend::CarriedComputationalLoopEdge::ActiveSelfResumption,
                        1,
                        1,
                    ),
                ],
                "each call site must retain its own edge label and emitted control"
            );
            return;
        }

        let output = Command::new(std::env::current_exe().expect("unit-test binary"))
            .arg("--exact")
            .arg(
                "object_linker_packaging::tests::\
                 carried_loop_header_edges_keep_their_distinct_control_words",
            )
            .arg("--nocapture")
            .env(CHILD, "1")
            .env("KEN_RT_ITREE_D1_ROUTE_CONTROL", "initial-checked-to-direct")
            .env_remove("RUST_MIN_STACK")
            .output()
            .expect("spawn isolated edge-pair control child");
        assert!(
            output.status.success(),
            "edge-pair child failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("RT_CHECKED_SUCCESSOR_CONTROL_APPLIED mode=initial-checked-to-direct"),
            "the control-word mutation did not reach the Initial producer"
        );
    }

    /// **Promise class: durable invariant.** SOURCE: the closed route control of a carried
    /// loop header: a word that is not the authored one selects the planned default.
    /// MEASURED: the program of the row above, linked and run, with the authored control
    /// word on its first edge and with the other one: the exit code, and the trap that the
    /// final value of the run names in the artifact's own catalog. CLAIMED: a program with
    /// a wrong control word stops in the planned `ITree` trap and does not go on. THE GAP:
    /// one edge of one program, and one wrong word.
    ///
    /// The word is changed by an environment variable of the compiler, so each program is
    /// built and run in a process of its own.
    #[cfg(all(target_os = "linux", feature = "px8-ds-test-support"))]
    #[test]
    fn a_wrong_control_word_stops_the_program_in_the_planned_trap() {
        const CHILD: &str = "KEN_RT_CONTROL_WORD_RUN_CHILD";
        const CONTROL: &str = "KEN_RT_ITREE_D1_ROUTE_CONTROL";
        if let Some(word) = std::env::var_os(CHILD) {
            let route = crate::cranelift_backend::emit_px8tr_nested_post_effect_object(
                STARTER_ENTRY_SYMBOL,
                false,
            )
            .expect("the mixed checked fixture emits");
            let traps = route.artifact.trap_catalog.clone();
            let output_dir = temp_output_dir("control-word-run");
            let executable = link_process_starter_object_artifact(
                route.artifact,
                &output_dir,
                crate::boundary_resource_profile::starter_smoke_profile(),
            )
            .expect("the fixture links");
            let trace_path = output_dir.join("observation.trace");
            let output = Command::new(&executable)
                .env_clear()
                .env("KEN_HOST_OBSERVATION_PATH", &trace_path)
                .output()
                .expect("the program runs");
            let trace = ken_host::decode_linked_effect_trace(&fs::read(&trace_path).unwrap())
                .expect("its trace decodes");
            let trap = (trace.terminal_value < 0).then(|| {
                decode_signed_root_trap(trace.terminal_value, &traps)
                    .expect("the final value names a trap of this artifact")
                    .trap
            });
            let stopped = RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "PX8-TR checked ITree recursor default".to_string(),
            };
            let (code, expected) = if word == "authored" {
                (0, None)
            } else {
                (1, Some(stopped))
            };
            assert_eq!(output.status.code(), Some(code), "{output:?}");
            assert_eq!(trap, expected, "{output:?}");
            return;
        }

        for word in ["authored", "changed"] {
            let mut child = Command::new(std::env::current_exe().expect("unit-test binary"));
            child
                .arg("--exact")
                .arg(
                    "object_linker_packaging::tests::\
                     a_wrong_control_word_stops_the_program_in_the_planned_trap",
                )
                .arg("--nocapture")
                .env(CHILD, word)
                .env_remove(CONTROL)
                .env_remove("RUST_MIN_STACK");
            if word == "changed" {
                child.env(CONTROL, "initial-checked-to-direct");
            }
            let output = child.output().expect("spawn the isolated build");
            let (said, errors) = (
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            );
            assert!(output.status.success(), "{word}:\n{said}\n{errors}");
            assert!(said.contains("1 passed"), "{word}: the child ran no row:\n{said}");
            assert_eq!(
                errors.contains("RT_CHECKED_SUCCESSOR_CONTROL_APPLIED"),
                word == "changed",
                "{word}: whether the control word of the first edge was changed"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linked_transport_classifies_all_terminal_arms() {
        let run = |name: &str, entry: RuntimeExpr| {
            let output_dir = temp_output_dir(name);
            let executable = build_process_starter_executable_artifact(&entry, &output_dir)
                .expect("terminal fixture links");
            let trace_path = output_dir.join("observation.trace");
            let output = Command::new(&executable)
                .env_clear()
                .env("KEN_HOST_OBSERVATION_PATH", &trace_path)
                .output()
                .expect("terminal fixture runs");
            let trace = ken_host::decode_linked_effect_trace(&fs::read(&trace_path).unwrap())
                .expect("terminal trace decodes");
            (output, trace)
        };
        let success = RuntimeExpr::Construct {
            constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
            args: Vec::new(),
        };
        let failure = RuntimeExpr::Construct {
            constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
            args: vec![RuntimeExpr::Value(RuntimeValue::Int((7).into()))],
        };
        let trapped = RuntimeExpr::Trap(RuntimeTrap {
            code: RuntimeTrapCode::ExplicitTrap,
            message: "process trap fixture".to_string(),
        });

        let (success_output, success_trace) = run("px8x-success", success);
        assert_eq!(success_output.status.code(), Some(0));
        assert_eq!(
            success_trace.terminal_exit,
            ken_host::TerminalExitClass::NormalReturn
        );
        let (failure_output, failure_trace) = run("px8x-returned-error", failure);
        assert_eq!(failure_output.status.code(), Some(7));
        assert_eq!(
            failure_trace.terminal_exit,
            ken_host::TerminalExitClass::ReturnedError
        );
        let (trap_output, trap_trace) = run("px8x-controlled-trap", trapped);
        assert_eq!(trap_output.status.code(), Some(1));
        assert_eq!(
            trap_trace.terminal_exit,
            ken_host::TerminalExitClass::ControlledTrap
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linked_process_artifact_drives_real_resource_open_use_release() {
        let result_err = "ctor:prelude::Result::Err".to_string();
        let result_ok = "ctor:prelude::Result::Ok".to_string();
        let success = || RuntimeExpr::Construct {
            constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
            args: Vec::new(),
        };
        let failure = |code: i64| RuntimeExpr::Construct {
            constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
            args: vec![RuntimeExpr::Value(RuntimeValue::Int((code).into()))],
        };
        let stale_use = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Effect {
                bracket_acquire: None,
                family: "FS".to_string(),
                operation: ken_host::HostOpV1::FsHandleMetadata,
                capability: None,
                args: vec![RuntimeExpr::Var(2)],
            }),
            cases: vec![
                crate::RuntimeMatchCase {
                    constructor: result_err.clone(),
                    binders: 1,
                    body: success(),
                },
                crate::RuntimeMatchCase {
                    constructor: result_ok.clone(),
                    binders: 1,
                    body: failure(94),
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "resource stale-use result".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let release = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Effect {
                bracket_acquire: None,
                family: "Resource".to_string(),
                operation: ken_host::HostOpV1::ResourceRelease,
                capability: None,
                args: vec![RuntimeExpr::Var(1)],
            }),
            cases: vec![
                crate::RuntimeMatchCase {
                    constructor: result_err.clone(),
                    binders: 1,
                    body: failure(93),
                },
                crate::RuntimeMatchCase {
                    constructor: result_ok.clone(),
                    binders: 1,
                    body: stale_use,
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "resource release result".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let metadata = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Effect {
                bracket_acquire: None,
                family: "FS".to_string(),
                operation: ken_host::HostOpV1::FsHandleMetadata,
                capability: None,
                args: vec![RuntimeExpr::Var(0)],
            }),
            cases: vec![
                crate::RuntimeMatchCase {
                    constructor: result_err.clone(),
                    binders: 1,
                    body: failure(92),
                },
                crate::RuntimeMatchCase {
                    constructor: result_ok.clone(),
                    binders: 1,
                    body: release,
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "resource metadata result".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let entry = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Effect {
                bracket_acquire: None,
                family: "FS".to_string(),
                operation: ken_host::HostOpV1::FsOpen,
                capability: Some(crate::RuntimeCapabilityUse {
                    identity: "program_caps.fs".to_string(),
                    value: Box::new(RuntimeExpr::Var(1)),
                }),
                args: vec![
                    RuntimeExpr::Value(RuntimeValue::Bytes(b"held.bin".to_vec())),
                    RuntimeExpr::Construct {
                        constructor: "ctor:prelude::ResourceOpenMode::ResourceMetadata".to_string(),
                        args: Vec::new(),
                    },
                ],
            }),
            cases: vec![
                crate::RuntimeMatchCase {
                    constructor: result_err,
                    binders: 1,
                    body: failure(91),
                },
                crate::RuntimeMatchCase {
                    constructor: result_ok,
                    binders: 1,
                    body: metadata,
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "resource open result".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let output_dir = temp_output_dir("px7r-linked-resource");
        let executable = build_process_starter_executable_artifact(&entry, &output_dir)
            .expect("resource process fixture links");
        let cwd = output_dir.join("root");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("held.bin"), b"held-resource").unwrap();
        let semantic_root = output_dir.join("semantic-root");
        fs::create_dir_all(&semantic_root).unwrap();
        // Distinct root grants must observe the same inode and timestamps.
        fs::hard_link(cwd.join("held.bin"), semantic_root.join("held.bin")).unwrap();
        let trace_path = output_dir.join("resource.trace");
        let output = Command::new(&executable)
            .env_clear()
            .env("KEN_HOST_OBSERVATION_PATH", &trace_path)
            .current_dir(&cwd)
            .output()
            .expect("linked resource process runs");
        assert_eq!(output.status.code(), Some(0));
        let trace = ken_host::decode_linked_effect_trace(&fs::read(&trace_path).unwrap())
            .expect("resource trace decodes");

        struct SharedSemanticBackend;
        impl ken_host::HostEffectBackendV1 for SharedSemanticBackend {
            fn console_write(
                &mut self,
                _: ken_host::ConsoleStreamV1,
                _: &[u8],
            ) -> Result<(), ken_host::IoErrorIdentityV1> {
                unreachable!()
            }

            fn console_flush(
                &mut self,
                _: ken_host::ConsoleStreamV1,
            ) -> Result<(), ken_host::IoErrorIdentityV1> {
                unreachable!()
            }

            fn console_is_terminal(&mut self, _: ken_host::ConsoleStreamV1) -> bool {
                unreachable!()
            }

            fn fs_read_file(
                &mut self,
                _: &ken_host::CapabilityGrantV1,
                _: &[u8],
            ) -> Result<Vec<u8>, ken_host::FileErrorCauseV1> {
                unreachable!()
            }

            fn fs_write_file(
                &mut self,
                _: &ken_host::CapabilityGrantV1,
                _: &[u8],
                _: ken_host::CreatePolicyV1,
                _: &[u8],
            ) -> Result<(), ken_host::FileErrorCauseV1> {
                unreachable!()
            }

            fn fs_open_resource(
                &mut self,
                grant: &ken_host::CapabilityGrantV1,
                path: &[u8],
                _: ken_host::FsOpenModeV1,
            ) -> Result<ken_host::ResourceHandleV1, ken_host::FileErrorCauseV1> {
                let ken_host::FsHandle::Posix(root) = &grant.capability.scope().root else {
                    return Err(ken_host::FileErrorCauseV1::Capability(
                        ken_host::CapabilityDeniedV1::ScopeEscape,
                    ));
                };
                let leaf = ken_host::PathComponent::new(path).map_err(|error| {
                    ken_host::FileErrorCauseV1::Io(ken_host::io_error_identity_v1(
                        &error.into_io_error(),
                    ))
                })?;
                ken_host::open_resource_at_v1(root, &leaf, ken_host::OpenRequest::Read).map_err(
                    |error| {
                        ken_host::FileErrorCauseV1::Io(ken_host::io_error_identity_v1(
                            &error.into_io_error(),
                        ))
                    },
                )
            }
        }

        let root = ken_host::open_root(&ken_host::RootPath::new(&semantic_root).unwrap()).unwrap();
        let root_metadata = ken_host::metadata(&root).unwrap();
        let cap = ken_host::Cap::mint_scoped(
            ken_host::AUTH_FULL_ACCESS,
            "FS",
            ken_host::FsScope::root(
                ken_host::RightSet::METADATA,
                ken_host::FsHandle::Posix(root),
                ken_host::FsIdentity::Posix {
                    device: root_metadata.identity.device,
                    inode: root_metadata.identity.inode,
                },
                ken_host::SymlinkPolicy::NoFollow,
            ),
        );
        let mut revocation = ken_host::RevocationDomain::default();
        let mut capabilities = ken_host::CapabilityTableV1::default();
        let capability = capabilities.insert(ken_host::CapabilityGrantV1::mint_root(
            ken_host::program_caps_fs_trace_identity_v1(),
            cap,
            &mut revocation,
        ));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut backend = SharedSemanticBackend;
        let open_request = ken_host::CanonicalRequestV1::FsOpen {
            path: b"held.bin".to_vec(),
            mode: ken_host::FsOpenModeV1::Metadata,
        };
        let open = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::FsOpen,
            Some(capability),
            ken_host::ResourceInputsV1::None,
            &open_request,
        )
        .unwrap();
        let token = open.resource_token.expect("semantic lane mints a token");
        let mut semantic_events = Vec::new();
        ken_host::append_dispatch_events(
            &mut semantic_events,
            ken_host::HostOpV1::FsOpen,
            open_request,
            &open,
        );
        for (operation, request) in [
            (
                ken_host::HostOpV1::FsHandleMetadata,
                ken_host::CanonicalRequestV1::FsHandleMetadata,
            ),
            (
                ken_host::HostOpV1::ResourceRelease,
                ken_host::CanonicalRequestV1::ResourceRelease,
            ),
            (
                ken_host::HostOpV1::FsHandleMetadata,
                ken_host::CanonicalRequestV1::FsHandleMetadata,
            ),
        ] {
            let reply = ken_host::dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                operation,
                None,
                ken_host::ResourceInputsV1::Target(token),
                &request,
            )
            .unwrap();
            ken_host::append_dispatch_events(&mut semantic_events, operation, request, &reply);
        }
        assert_eq!(
            trace.effect_trace, semantic_events,
            "the shared host semantic dispatcher and linked native ABI must agree"
        );
        let semantic_trace = ken_host::LinkedEffectTrace {
            plan_hash: trace.plan_hash,
            target_abi_hash: trace.target_abi_hash,
            host_effect_abi_hash: trace.host_effect_abi_hash,
            terminal_value: trace.terminal_value,
            terminal_error: trace.terminal_error.clone(),
            effect_trace: semantic_events,
            terminal_exit: trace.terminal_exit,
            region_end: trace.region_end,
        };
        assert_eq!(
            ken_host::encode_linked_effect_trace(&trace).unwrap(),
            ken_host::encode_linked_effect_trace(&semantic_trace).unwrap(),
            "shared semantic and linked-native wire observations are byte-identical"
        );
        assert_eq!(
            trace
                .effect_trace
                .iter()
                .map(|event| event.operation)
                .collect::<Vec<_>>(),
            vec![
                ken_host::HostOpV1::FsOpen,
                ken_host::HostOpV1::FsHandleMetadata,
                ken_host::HostOpV1::ResourceRelease,
                ken_host::HostOpV1::FsHandleMetadata,
            ]
        );
        assert_eq!(
            trace
                .effect_trace
                .iter()
                .map(|event| event.resource_bindings.clone())
                .collect::<Vec<_>>(),
            vec![
                vec![(
                    ken_host::ResourceBindingRole::Target,
                    ken_host::ResourceTraceIdentityV1(1),
                )],
                vec![(
                    ken_host::ResourceBindingRole::Target,
                    ken_host::ResourceTraceIdentityV1(1),
                )],
                vec![(
                    ken_host::ResourceBindingRole::Target,
                    ken_host::ResourceTraceIdentityV1(1),
                )],
                Vec::new(),
            ]
        );
        assert!(matches!(
            trace.effect_trace[3].outcome,
            ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Resource(
                ken_host::ResourceErrorV1::Closed
            ))
        ));
        assert_eq!(fs::read(cwd.join("held.bin")).unwrap(), b"held-resource");
    }

    #[test]
    fn stale_platform_support_hash_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((7).into()));
        let program = starter_program(int_body(7), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");
        support.header.support_hash ^= 1;

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-stale-support"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("stale support report rejects");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::Hash);
        assert_eq!(err.field, "platform_runtime_support_hash");
    }

    #[test]
    fn stale_mutated_entrypoint_payload_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((11).into()));
        let program = starter_program(int_body(11), observation);
        let (_report, mut entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_support(&program, &entrypoint, &run_report);
        entrypoint.entrypoint.target_kind = ExecutableEntrypointTargetKind::Library;

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-stale-payload"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("stale mutated entrypoint payload rejects");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::Hash);
        assert_eq!(err.field, "entrypoint.metadata_identity");
    }

    #[test]
    fn forged_support_for_non_executable_payload_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((13).into()));
        let program = starter_program(int_body(13), observation);
        let (_report, mut entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_support(&program, &entrypoint, &run_report);

        entrypoint.entrypoint.target_kind = ExecutableEntrypointTargetKind::Library;
        entrypoint.entrypoint.metadata_identity =
            executable_entrypoint_metadata_hash(&entrypoint.entrypoint);
        entrypoint.header.package_hash = runtime_executable_entrypoint_package_hash(&entrypoint);
        support.entrypoint_package_hash = entrypoint.header.package_hash;
        support.entrypoint_metadata_identity = entrypoint.entrypoint.metadata_identity;
        support.header.support_hash = platform_runtime_support_report_hash(&support);

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-forged-support"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("forged support around non-executable payload rejects");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::EntrypointPackage);
        assert_eq!(err.field, "entrypoint.target_kind");
    }

    #[test]
    fn forged_entrypoint_package_kind_version_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((17).into()));
        let program = starter_program(int_body(17), observation);
        let (_report, mut entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_support(&program, &entrypoint, &run_report);

        entrypoint.header.package_kind = "ForgedEntrypointPackage".to_string();
        entrypoint.header.version = EXECUTABLE_ENTRYPOINT_PACKAGE_VERSION + 1;
        entrypoint.header.package_hash = runtime_executable_entrypoint_package_hash(&entrypoint);
        support.entrypoint_package_hash = entrypoint.header.package_hash;
        support.header.support_hash = platform_runtime_support_report_hash(&support);

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-forged-entrypoint-header"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("forged NC20 package header rejects");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::EntrypointPackage);
        assert_eq!(err.field, "package_kind");
    }

    #[test]
    fn forged_entrypoint_package_version_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((18).into()));
        let program = starter_program(int_body(18), observation);
        let (_report, mut entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_support(&program, &entrypoint, &run_report);

        entrypoint.header.version = EXECUTABLE_ENTRYPOINT_PACKAGE_VERSION + 1;
        entrypoint.header.package_hash = runtime_executable_entrypoint_package_hash(&entrypoint);
        support.entrypoint_package_hash = entrypoint.header.package_hash;
        support.header.support_hash = platform_runtime_support_report_hash(&support);

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-forged-entrypoint-version"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("forged NC20 package version rejects");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::EntrypointPackage);
        assert_eq!(err.field, "version");
    }

    #[test]
    fn forged_platform_support_kind_version_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((19).into()));
        let program = starter_program(int_body(19), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_support(&program, &entrypoint, &run_report);

        support.header.support_kind = "ForgedPlatformRuntimeSupport".to_string();
        support.header.version = PLATFORM_RUNTIME_SUPPORT_VERSION + 1;
        support.header.support_hash = platform_runtime_support_report_hash(&support);

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-forged-support-header"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("forged NC21 support header rejects");

        assert_eq!(
            err.stage,
            ObjectLinkerPackagingStage::PlatformRuntimeSupport
        );
        assert_eq!(err.field, "support_kind");
    }

    #[test]
    fn forged_platform_support_version_rejects_before_linking() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((20).into()));
        let program = starter_program(int_body(20), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_support(&program, &entrypoint, &run_report);

        support.header.version = PLATFORM_RUNTIME_SUPPORT_VERSION + 1;
        support.header.support_hash = platform_runtime_support_report_hash(&support);

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-forged-support-version"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("forged NC21 support version rejects");

        assert_eq!(
            err.stage,
            ObjectLinkerPackagingStage::PlatformRuntimeSupport
        );
        assert_eq!(err.field, "version");
    }

    #[test]
    fn unsupported_platform_target_rejects_before_object_emission() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((3).into()));
        let program = starter_program(int_body(3), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let mut support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");
        support.header.platform_target = "other-host".to_string();
        support.support_facts.starter_platform_target = PlatformRuntimeEvidenceFact::Available {
            value: "other-host".to_string(),
            evidence_source: "test mutation".to_string(),
            lane: PlatformRuntimeEvidenceLane::Tested,
        };
        support.header.support_hash = platform_runtime_support_report_hash(&support);

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-platform"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("non-host starter platform rejects");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::PlatformTarget);
        assert_eq!(err.field, "platform_target");
    }

    /// The authorized profile is in the package identity: all eight region
    /// limits, the process epoch, and both call-event bounds are separate inputs.
    ///
    /// ⚠ **Recording it as metadata alone would not do**, and that is the whole
    /// point: two packages built with **different authorized resource policy**
    /// would then share one identity, and a consumer checking identity could not
    /// tell them apart. ⇒ Two profiles, two packages.
    ///
    /// Each limit is perturbed separately, including epochs and call events,
    /// so identity cannot pass by encoding only the region limits. A single
    /// "change the profile" assertion would miss an omitted field.
    ///
    /// **MEASURED:** independently perturbing epoch, call event or region limit
    /// changes `object_linker_executable_package_hash` to a distinct identity.
    /// **CLAIMED:** the profile is part of the package identity.
    /// **THE GAP:** ⛔ that a consumer *checks* identity before trusting a
    /// package. That is the consumer's obligation and is not this node's.
    #[test]
    fn each_authorized_deployment_limit_is_part_of_the_package_identity() {
        use crate::boundary_resource_profile::{BoundaryResource, BoundaryResourceScope};

        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Bool(true));
        let program = starter_program(RuntimeExpr::Value(RuntimeValue::Bool(true)), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");
        let package =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("c3-d5-identity"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect("package materializes");

        let baseline = object_linker_executable_package_hash(&package);
        assert_eq!(
            baseline, package.header.package_hash,
            "non-vacuity: the recomputed identity must match the recorded one, \
             or the perturbations below are compared against the wrong number"
        );

        let mut identities = BTreeSet::new();
        identities.insert(baseline);
        let mut epoch_changed = package.clone();
        epoch_changed
            .boundary_resource_profile
            .runtime
            .invocation_epochs -= 1;
        let epoch_hash = object_linker_executable_package_hash(&epoch_changed);
        assert_ne!(
            epoch_hash, baseline,
            "the runtime epoch bound is not in package identity"
        );
        assert!(identities.insert(epoch_hash));
        for resource in [
            ken_host::CapacityResourceV1::EventGenerations,
            ken_host::CapacityResourceV1::LivePendingSlots,
        ] {
            let mut perturbed = package.clone();
            match resource {
                ken_host::CapacityResourceV1::EventGenerations =>
                    perturbed.boundary_resource_profile.call_events.event_generations -= 1,
                ken_host::CapacityResourceV1::LivePendingSlots =>
                    perturbed.boundary_resource_profile.call_events.live_pending_slots += 1,
                _ => unreachable!("the two explicit call-event resources are closed"),
            }
            let moved = object_linker_executable_package_hash(&perturbed);
            assert_ne!(moved, baseline, "the {resource:?} limit is absent from package identity");
            assert!(identities.insert(moved), "two named resources hashed the same policy");
        }
        for scope in BoundaryResourceScope::ALL {
            for resource in BoundaryResource::ALL {
                let mut perturbed = package.clone();
                let limits = match scope {
                    BoundaryResourceScope::Invocation => {
                        &mut perturbed.boundary_resource_profile.invocation
                    }
                    BoundaryResourceScope::Persistent => {
                        &mut perturbed.boundary_resource_profile.persistent
                    }
                };
                let slot = match resource {
                    BoundaryResource::Nodes => &mut limits.nodes,
                    BoundaryResource::Words => &mut limits.words,
                    BoundaryResource::DataBytes => &mut limits.data_bytes,
                    BoundaryResource::NativeIntLimbs => &mut limits.native_int_limbs,
                };
                *slot += 1;
                let moved = object_linker_executable_package_hash(&perturbed);
                assert_ne!(
                    moved, baseline,
                    "D5: raising the {scope} {resource} limit left the package \
                     identity unchanged, so that limit is not in the identity"
                );
                assert!(
                    identities.insert(moved),
                    "D5: two different limits produce the same identity, so the \
                     identity cannot distinguish which policy a package carries"
                );
            }
        }
        assert_eq!(
            identities.len(),
            4 + BoundaryResourceScope::ALL.len() * BoundaryResource::ALL.len(),
            "baseline, epoch, both call resources and every boundary region limit differ"
        );
    }

    /// ⭐⭐ **`AC-7` — absence of a profile is a refusal BEFORE packaging, and
    /// the control distinguishes refusal-to-package from refusal-at-run.**
    ///
    /// ⚠ `§6` is explicit that those are *"different observations and only one
    /// is permitted"*, so asserting merely that *"packaging failed"* would not
    /// discharge it: a starter that links, runs, and then declines to execute
    /// generated code also fails, later, and is the `§0` banned shape.
    ///
    /// **MEASURED:** with no profile the call returns `ResourceProfile` and
    /// ⭐ **writes no executable at all** — so there is nothing that could have
    /// run and declined. With a profile the same inputs package and the smoke
    /// run passes.
    /// **CLAIMED:** absence is caught at configuration time.
    /// **THE GAP:** ⛔ this observes the *object-linked* path. The JIT caller
    /// takes the same typed profile from its caller and refuses at activation,
    /// which is `§3c`'s permitted second stage — ⚠ a different observation, and
    /// not measured here.
    #[test]
    fn an_absent_profile_is_refused_before_packaging_not_at_run() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Bool(true));
        let program = starter_program(RuntimeExpr::Value(RuntimeValue::Bool(true)), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");

        let output_dir = temp_output_dir("c3-ac7-absent-profile");
        let options = ObjectLinkerPackagingOptions::starter_host();
        assert!(
            options.boundary_resource_profile.is_none(),
            "non-vacuity: `starter_host` must carry no profile, or this test \
             measures nothing"
        );
        let err =
            package_synthetic_starter_executable_artifact(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            &output_dir,
            "object linker unit test",
            &options,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("packaging without a profile must be refused");
        assert_eq!(err.stage, ObjectLinkerPackagingStage::ResourceProfile);
        assert_eq!(err.field, "boundary_resource_profile");

        // ⭐ The discriminator that separates the two observations: NOTHING was
        // produced, so nothing could have run and then declined.
        let executable = output_dir.join(&options.executable_relative_path);
        assert!(
            !executable.exists(),
            "AC-7: an executable was produced despite the refusal, so the \
             refusal is at run time and not before packaging"
        );

        // And the same inputs DO package once a profile is named — otherwise the
        // refusal above could be about anything.
        let package =
            package_synthetic_starter_executable_artifact(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("c3-ac7-named-profile"),
            "object linker unit test",
            &ObjectLinkerPackagingOptions::starter_host_with_profile(
                crate::boundary_resource_profile::starter_smoke_profile(),
            ),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect("packaging with a named profile succeeds");
        assert!(package.smoke.passed);
    }

    fn missing_linker_is_explicit_toolchain_failure() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Bool(true));
        let program = starter_program(RuntimeExpr::Value(RuntimeValue::Bool(true)), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");
        // ⭐ Otherwise-valid options: this test's subject is the MISSING LINKER,
        // so every other configuration input must be present or the refusal it
        // observes is a different one. ⚠ `starter_host()` deliberately carries
        // no profile, and `C3` made absence a packaging refusal — so a fixture
        // that omitted it would now be testing `AC-7` while claiming to test the
        // toolchain.
        let mut options = ObjectLinkerPackagingOptions::starter_host_with_profile(
            crate::boundary_resource_profile::starter_smoke_profile(),
        );
        options.linker_command = "definitely-missing-ken-linker".to_string();

        let err =
            package_synthetic_starter_executable_artifact(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-missing-linker"),
            "object linker unit test",
            &options,
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("missing linker fails in the toolchain lane");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::Toolchain);
        assert_eq!(err.field, "linker_command");
    }

    #[test]
    fn aggregate_observation_rejects_as_non_scalar_smoke_lane() {
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Record {
            fields: vec![("value".to_string(), RuntimeGroundValue::Int((1).into()))],
        });
        let program = starter_program(
            RuntimeExpr::Record {
                fields: vec![(
                    "value".to_string(),
                    RuntimeExpr::Value(RuntimeValue::Int((1).into())),
                )],
            },
            observation,
        );
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-aggregate"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("aggregate smoke is not packaged as an external ABI");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::SmokeExecution);
        assert_eq!(err.field, "runtime_observation");
    }

    #[test]
    fn trap_observation_rejects_without_promoting_runtime_error_to_build_success() {
        let trap = RuntimeTrap {
            code: RuntimeTrapCode::ExplicitTrap,
            message: "fixture trap".to_string(),
        };
        let observation = RuntimeObservation::Trapped(trap.clone());
        let program = starter_program(RuntimeExpr::Trap(trap), observation);
        let (_report, entrypoint) = packaged_entrypoint(&program);
        let run_report = runtime_ir_run_report(&program);
        let support = platform_runtime_support_for_entrypoint(
            &program,
            &entrypoint,
            &run_report,
            crate::PlatformRuntimeTarget::starter(native_platform_target_name()),
            "object linker unit test",
        )
        .expect("platform support materializes");

        let err =
            package_synthetic_starter_executable_artifact_with_profile(
            &program,
            &entrypoint,
            &support,
            &run_report,
                &NativeSeedEnvironment::empty(
                    crate::boundary_resource_profile::starter_smoke_profile(),
                ),
            temp_output_dir("nc23-trap"),
            "object linker unit test",
            crate::boundary_resource_profile::starter_smoke_profile(),
            &crate::native_process_authority::synthetic_test_legacy_authority(),
        )
        .expect_err("trap smoke is not reported as linker success");

        assert_eq!(err.stage, ObjectLinkerPackagingStage::SmokeExecution);
        assert_eq!(err.field, "runtime_observation");
    }

    #[test]
    fn stale_root_execution_marker_fails_the_bound_entrypoint_check() {
        let plan_hash = 41;
        let fs_root_spec = ken_host::FsRootSpec::default();
        let mut entrypoint = BoundProcessEntrypoint {
            target_symbol: "main".to_string(),
            program_caps_constructor: "MkProgramCaps".to_string(),
            authority: 2,
            fs_root_binding: fs_root_plan_binding_v1(plan_hash, &fs_root_spec, ken_host::SymlinkPolicy::NoFollow),
            resolve_table: None,
            resolve_table_binding: resolve_table_plan_binding_v1(plan_hash, None),
            fs_root_spec,
            symlink: ken_host::SymlinkPolicy::NoFollow,
            process_declared: false,
            net_scope: 0,
            plan_hash,
            allow_root_execution: false,
            root_execution_binding: root_execution_plan_binding_v1(plan_hash, false),
            ret_constructor: "Ret".to_string(),
            process_symbols: crate::NativeProcessSymbols::legacy_prelude(),
        };
        assert!(entrypoint.root_execution_binding_is_valid());
        entrypoint.allow_root_execution = true;
        assert!(!entrypoint.root_execution_binding_is_valid());
    }

    #[test]
    fn stale_filesystem_root_fails_the_bound_entrypoint_check() {
        let plan_hash = 43;
        let original = ken_host::FsRootSpec::ExecutionStartCwd(b"data".to_vec());
        let mut entrypoint = BoundProcessEntrypoint {
            target_symbol: "main".to_string(),
            program_caps_constructor: "MkProgramCaps".to_string(),
            authority: 2,
            fs_root_binding: fs_root_plan_binding_v1(plan_hash, &original, ken_host::SymlinkPolicy::NoFollow),
            resolve_table: None,
            resolve_table_binding: resolve_table_plan_binding_v1(plan_hash, None),
            fs_root_spec: original.clone(),
            symlink: ken_host::SymlinkPolicy::NoFollow,
            process_declared: false,
            net_scope: 0,
            plan_hash,
            allow_root_execution: false,
            root_execution_binding: root_execution_plan_binding_v1(plan_hash, false),
            ret_constructor: "Ret".to_string(),
            process_symbols: crate::NativeProcessSymbols::legacy_prelude(),
        };
        assert!(entrypoint.fs_root_binding_is_valid());
        entrypoint.fs_root_spec = ken_host::FsRootSpec::ExecutionStartCwd(b"other".to_vec());
        assert!(!entrypoint.fs_root_binding_is_valid());

        // A changed symlink policy cannot reuse the binding either.
        entrypoint.fs_root_spec = original;
        assert!(entrypoint.fs_root_binding_is_valid());
        entrypoint.symlink = ken_host::SymlinkPolicy::FollowWithinScope;
        assert!(!entrypoint.fs_root_binding_is_valid());
    }
}
