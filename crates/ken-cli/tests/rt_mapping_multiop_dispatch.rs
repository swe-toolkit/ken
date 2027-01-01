//! RT-MAPPING-MULTIOP-DISPATCH: older-family repeated-stage witness.
//!
//! Promise class: durable behavioral invariant. The same statically bounded
//! response owner that executes Mapping access chains must execute two and three
//! repeated `FsHandleMetadata` effects and preserve interpreter parity.

#![cfg(target_os = "linux")]

use std::os::unix::ffi::OsStrExt;

use ken_elaborator::{ElabEnv, ElabError};

const SOURCE_TEMPLATE: &str = r#"program capabilities FS FullAccess
const body_ok_io : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit)
    (ResourceBodyOk Unit Unit MkUnit)

proc metadata_chain (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS] =
__CHAIN__

fn finish (outcome : Result FileError (ResourceBracketResult Unit Unit))
  : HostIO FullAccess ExitCode =
  match outcome {
    Err error |-> host_pure FullAccess ExitCode (ExitCode.Failure 91);
    Ok bracket |-> match bracket {
      ResourceBracketOk value |-> host_pure FullAccess ExitCode ExitCode.Success;
      ResourceBracketBodyError error |-> host_pure FullAccess ExitCode (ExitCode.Failure 92);
      ResourceBracketReleaseError error |-> host_pure FullAccess ExitCode (ExitCode.Failure 93);
      ResourceBracketBodyAndReleaseError body_error release_error |->
        host_pure FullAccess ExitCode (ExitCode.Failure 94)
    }
  }

proc stage (cap : Cap FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Unit Unit)) ExitCode
    (withResource FullAccess Unit Unit cap (bytes_encode "held.bin")
      ResourceOpenMode.ResourceMetadata metadata_chain)
    (\outcome. finish outcome)

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |-> stage cap
  }
"#;

const RESOURCE_IMPORT: &str = "import Capability.System.Resource\n\
      (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult,\n\
       ResourceBracketOk, ResourceBracketBodyError, ResourceBracketReleaseError,\n\
       ResourceBracketBodyAndReleaseError, withResource, resourceMetadata)\n";
const WRAPPERS_IMPORT: &str = "import Capability.Process.Exit (host_pure, host_bind)\n";

const TWO_CHAIN: &str = r#"  host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Unit)
    (resourceMetadata FullAccess file)
    (\first. host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Unit)
      (resourceMetadata FullAccess file)
      (\second. body_ok_io))"#;

const THREE_CHAIN: &str = r#"  host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Unit)
    (resourceMetadata FullAccess file)
    (\first. host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Unit)
      (resourceMetadata FullAccess file)
      (\second. host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Unit)
        (resourceMetadata FullAccess file)
        (\third. body_ok_io)))"#;

// Baseline provisioning, not a depth claim. Both programs built twice at
// 16 MiB during D0 without a stack failure; the named 16 MiB headroom makes the
// local Builder stack, rather than the ambient test-harness default, operative.
const FS_REPEAT_STACK_MEASURED_PEAK_BYTES: usize = 16 * 1024 * 1024;
const FS_REPEAT_STACK_HEADROOM_BYTES: usize = 16 * 1024 * 1024;
const FS_REPEAT_STACK_BYTES: usize =
    FS_REPEAT_STACK_MEASURED_PEAK_BYTES + FS_REPEAT_STACK_HEADROOM_BYTES;

fn repeated_metadata_profile() -> ken_runtime::boundary_resource_profile::BoundaryResourceProfileV3
{
    // Explicit deployment policy, not a change to the starter: this fixture
    // tests repeated dispatch, not arena exhaustion. Each `FileMetadata` reply
    // is retained, and RT-FS-METADATA-OWNER-BLOCKS-KIND gave it six more
    // fields. Three reads then need 71 Persistent Nodes (70 traps requesting
    // 71) against the starter's 64. Round that need up to the next multiple of
    // 16. Every other limit stays at starter.
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    profile.persistent.nodes = 80;
    profile
}

fn run_case(case: &str, chain: &str, repeats: usize) {
    let bare = SOURCE_TEMPLATE.replace("__CHAIN__", chain);
    let body = bare
        .strip_prefix("program capabilities FS FullAccess\n")
        .expect("header");
    let source = format!("program capabilities FS FullAccess\n{RESOURCE_IMPORT}{WRAPPERS_IMPORT}{body}");
    let root = tempfile::Builder::new()
        .prefix(&format!("ken-rt-multiop-{case}-"))
        .tempdir()
        .expect("creates repeated-metadata root");
    std::fs::write(root.path().join("held.bin"), b"held resource")
        .expect("writes repeated-metadata source");

    let output = ken_cli::build_native_program_with_roots(
        &source,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &format!("rt_multiop_{}", case.replace('-', "_")),
        root.path(),
        repeated_metadata_profile(),
    )
    .expect("the repeated-metadata program builds natively");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: root.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("the repeated-metadata native artifact executes");

    let mut host = ken_interp::PosixHost::new_at(root.path());
    let interpreted = ken_cli::run_program_effect_observation(
        &source,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[],
        &[],
        root.path().as_os_str().as_bytes(),
        &mut host,
    )
    .expect("the repeated-metadata program executes in the interpreter");

    assert_eq!((native.exit_status, interpreted.exit_status), (0, 0));
    assert_eq!(native.terminal_error, None);
    assert_eq!(interpreted.terminal_error, None);
    assert_eq!(native.terminal_exit, interpreted.terminal_exit);
    assert_eq!(native.effect_trace, interpreted.effect_trace);

    let operations = native
        .effect_trace
        .iter()
        .map(|event| event.operation)
        .collect::<Vec<_>>();
    let mut expected = vec![ken_runtime::HostOpV1::FsOpen];
    expected.extend(std::iter::repeat_n(
        ken_runtime::HostOpV1::FsHandleMetadata,
        repeats,
    ));
    expected.push(ken_runtime::HostOpV1::ResourceRelease);
    assert_eq!(operations, expected);
    for event in native
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_runtime::HostOpV1::FsHandleMetadata)
    {
        let ken_runtime::CanonicalOutcomeV1::Success(ken_runtime::CanonicalReplyV1::FileMetadata(
            metadata,
        )) = &event.outcome
        else {
            panic!("metadata operation returned the wrong outcome: {event:?}");
        };
        assert_eq!(metadata.size, 13);
        assert_eq!(format!("{:?}", metadata.kind), "File");
    }
}

/// Promise class: durable invariant. MEASURED: both generated sources
/// elaborate under Strict with their explicit package imports, and each
/// refuses the first HostIO wrapper without that import. CLAIMED: the R
/// template rewrite removes internal FSOp/ambient_response source needs
/// without narrowing the two- or three-stage input population. THE GAP:
/// interpreter/native parity is still the existing test below.
#[test]
fn strict_rechecks_both_generated_metadata_chains_with_explicit_imports() {
    let catalog = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/packages")
        .canonicalize()
        .expect("catalog root");
    for (label, chain) in [("two", TWO_CHAIN), ("three", THREE_CHAIN)] {
        let source = SOURCE_TEMPLATE.replace("__CHAIN__", chain);
        let body = source
            .strip_prefix("program capabilities FS FullAccess\n")
            .expect("generated source header");
        let imported =
            format!("program capabilities FS FullAccess\n{RESOURCE_IMPORT}{WRAPPERS_IMPORT}{body}");
        let mut selected = ElabEnv::new().expect("prelude");
        selected
            .elaborate_isolated_file_strict_v1(&[catalog.clone()], &imported)
            .unwrap_or_else(|error| panic!("{label} stage: {error:?}"));
        let no_wrappers = format!("program capabilities FS FullAccess\n{RESOURCE_IMPORT}{body}");
        assert_ne!(
            no_wrappers, imported,
            "negative must differ from imported source"
        );
        assert!(
            !no_wrappers
                .lines()
                .any(|line| line.starts_with("import Capability.Process.Exit")),
            "{label}: negative source must not import HostIO wrappers: {no_wrappers}"
        );
        let mut negative = ElabEnv::new().expect("prelude");
        match negative.elaborate_isolated_file_strict_v1(&[catalog.clone()], &no_wrappers) {
            Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "host_pure"),
            Err(error) => panic!("{label}: wrong missing-import refusal {error:?}"),
            Ok(_) => panic!("{label}: internal wrapper was ambient"),
        }
    }
}

/// MEASURED: exact two- and three-effect older-FS programs execute in both
/// engines with identical results, exits, ordered traces, and terminal release.
/// CLAIMED: bounded repeated-stage dispatch is a general response-owner
/// capability rather than Mapping-only wiring. THE GAP: heterogeneous Mapping
/// planner agreement is independently exercised by the Mapping matrix.
#[test]
fn repeated_fs_metadata_effects_match_the_interpreter() {
    std::thread::Builder::new()
        .name("rt-multiop-fs-repeat".to_string())
        .stack_size(FS_REPEAT_STACK_BYTES)
        .spawn(|| {
            run_case("two-fs-metadata", TWO_CHAIN, 2);
            run_case("three-fs-metadata", THREE_CHAIN, 3);
        })
        .expect("starts repeated-metadata worker")
        .join()
        .expect("repeated-metadata worker completes");
}
