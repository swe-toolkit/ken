//! AC-1 parity rows promoted from the Architect's archived program probes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ken_host::{ResourceKindV1, ResourceTraceIdentityV1};
use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use ken_runtime::{
    CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1, EffectEvent, ResourceErrorV1,
    SemanticErrorV1,
};

use super::ordered_stream;

// Keep the resource limits of the archived AC-1 observer, not the smaller
// profile of the standalone I/T pins.
const REGION: BoundaryRegionLimitsV1 = BoundaryRegionLimitsV1 {
    nodes: 65_536,
    words: 262_144,
    data_bytes: 1_048_576,
    native_int_limbs: 65_536,
};
const PROFILE: BoundaryResourceProfileV3 = BoundaryResourceProfileV3 {
    runtime: RuntimeResourceLimitsV2 {
        invocation_epochs: u64::MAX,
    },
    call_events: InvocationCallLimitsV3 {
        event_generations: u64::MAX,
        live_pending_slots: 256,
    },
    invocation: REGION,
    persistent: REGION,
};

// The archived worker inherited this 256 MiB reservation from the D0 test
// observer. Preserve it for these exact rows; this is not a stack limit pin.
const WORKER_STACK_BYTES: usize = 256 * 1024 * 1024;

fn seed_tree(parent: &Path, name: &str) -> PathBuf {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let lane = parent.join(name);
    let root = lane.join("root");
    std::fs::create_dir_all(root.join("src/sub")).expect("create source tree");
    std::fs::write(lane.join("outside.txt"), b"outside\n").expect("write outside file");
    for (path, bytes, mode) in [
        ("src/a.txt", b"hello tree".as_slice(), 0o644),
        ("src/sub/b.txt", b"mapped bytes".as_slice(), 0o600),
    ] {
        let path = root.join(path);
        std::fs::write(&path, bytes).expect("write source file");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
            .expect("set source mode");
    }
    symlink("src/a.txt", root.join("link")).expect("link source file");
    symlink("src", root.join("linkdir")).expect("link source directory");
    symlink("../../outside.txt", root.join("src/escape")).expect("link outside file");
    root
}

/// The archived directory fixture prints one `batch ` line per RawDir batch.
/// Only token order within a batch is unspecified. Preserve multiplicity,
/// kind, spacing, line order, and the `batch end` and `batch err` lines.
fn canonical_dir_batch(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if let Some(body) = line
            .strip_prefix(b"batch ")
            .and_then(|body| body.strip_suffix(b" \n"))
        {
            let mut tokens: Vec<_> = body.split(|&byte| byte == b' ').collect();
            if tokens.iter().all(|token| {
                token
                    .iter()
                    .rposition(|&byte| byte == b':')
                    .is_some_and(|colon| colon > 0 && colon + 1 < token.len())
            }) {
                tokens.sort_unstable();
                out.extend_from_slice(b"batch ");
                for token in tokens {
                    out.extend_from_slice(token);
                    out.push(b' ');
                }
                out.push(b'\n');
                continue;
            }
        }
        out.extend_from_slice(line);
    }
    out
}

/// Preserve every event and its order, modulo acquisition identity by ordinal
/// and the entry order within each RawDir batch.
fn normalized_trace(events: &[EffectEvent]) -> Vec<EffectEvent> {
    let mut acquisitions = BTreeMap::new();
    for event in events {
        if let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
            identity, ..
        }) = &event.outcome
        {
            let ordinal = ResourceTraceIdentityV1(
                u64::try_from(acquisitions.len()).expect("ordinal fits u64") + 1,
            );
            assert!(
                acquisitions.insert(identity.clone(), ordinal).is_none(),
                "resource acquired twice with identity {identity:?}"
            );
        }
    }
    let normalize = |identity: &mut ResourceTraceIdentityV1| {
        *identity = acquisitions
            .get(identity)
            .unwrap_or_else(|| panic!("resource {identity:?} has no acquisition"))
            .clone();
    };
    let mut trace = events.to_vec();
    for event in &mut trace {
        for (_, identity) in &mut event.resource_bindings {
            normalize(identity);
        }
        if let CanonicalRequestV1::ConsoleWrite { bytes, .. } = &mut event.request {
            *bytes = canonical_dir_batch(bytes);
        }
        match &mut event.outcome {
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                identity, ..
            })
            | CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
                ResourceErrorV1::ReleaseFailed { identity, .. },
            )) => normalize(identity),
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(settlement)) => {
                normalize(&mut settlement.identity);
            }
            CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEntries(entries)) => {
                entries.sort_by(|a, b| a.name.cmp(&b.name));
            }
            _ => {}
        }
    }
    trace
}

// MEASURED: pinned interpreter stdout and release/write chronology; native
// parity on those bytes, exit, stderr, and the full normalized ordered trace.
// CLAIMED: each named N/T/control/whole-program row preserves that behavior.
// GAP: these are only the selected paths, not a lowering-route population.
fn check_row(
    source: &'static str,
    stdout: &'static [u8],
    releases: &'static [(ResourceKindV1, &'static [u8])],
    expected: &'static [u8],
) {
    std::thread::Builder::new()
        .name("nested-outcome-archived".to_owned())
        .stack_size(WORKER_STACK_BYTES)
        .spawn(move || {
            let scratch = tempfile::tempdir().expect("AC-1 scratch root");
            let interpreter_root = seed_tree(scratch.path(), "interpreter");
            let native_root = seed_tree(scratch.path(), "native");
            let artifacts = scratch.path().join("artifacts");
            std::fs::create_dir(&artifacts).expect("artifact directory");
            let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
            let reference = ken_cli::run_program_effect_observation(
                source,
                ken_cli::SourceFormat::Ken,
                &roots,
                &[],
                &[],
                interpreter_root.as_os_str().as_encoded_bytes(),
                &mut ken_interp::PosixHost::new_at(&interpreter_root),
            )
            .expect("interpreter observation");
            assert_eq!(reference.exit_status, 0, "interpreter exit status");
            assert_eq!(reference.terminal_error, None, "interpreter terminal error");
            let reference_stdout = canonical_dir_batch(&reference.stdout);
            assert_eq!(
                reference_stdout,
                canonical_dir_batch(stdout),
                "interpreter stdout"
            );
            let reference_stream = canonical_dir_batch(&ordered_stream(&reference, releases));
            let expected_stream = canonical_dir_batch(expected);
            assert_eq!(
                reference_stream,
                expected_stream,
                "interpreter chronology: observed {:?}, expected {:?}",
                String::from_utf8_lossy(&reference_stream),
                String::from_utf8_lossy(&expected_stream),
            );

            let artifact = ken_cli::build_native_program_with_roots(
                source,
                ken_cli::SourceFormat::Ken,
                &roots,
                "nested-outcome-ac1",
                &artifacts,
                PROFILE,
            )
            .expect("native build");
            let native = ken_runtime::run_bound_process_effect_observation(
                &artifact.artifact,
                &ken_runtime::NativeEffectRunOptionsV1 {
                    arguments: vec![],
                    environment: vec![],
                    cwd: native_root,
                    plan_hash: artifact.plan_transport_hash,
                },
            )
            .expect("native observation");
            assert_eq!(
                native.exit_status, reference.exit_status,
                "native exit status"
            );
            assert_eq!(
                canonical_dir_batch(&native.stdout),
                reference_stdout,
                "native stdout"
            );
            assert_eq!(native.stderr, reference.stderr, "native stderr");
            assert_eq!(native.terminal_error, reference.terminal_error);
            assert_eq!(native.terminal_exit, reference.terminal_exit);
            let native_stream = canonical_dir_batch(&ordered_stream(&native, releases));
            assert_eq!(
                native_stream,
                reference_stream,
                "release/continuation chronology: native {:?}, interpreter {:?}",
                String::from_utf8_lossy(&native_stream),
                String::from_utf8_lossy(&reference_stream),
            );
            assert_eq!(
                normalized_trace(&native.effect_trace),
                normalized_trace(&reference.effect_trace),
                "ordered trace parity",
            );
        })
        .expect("spawn AC-1 worker")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

const DIRECTORY: &[(ResourceKindV1, &[u8])] = &[(ResourceKindV1::FsHandle, b"directory")];
const READ: &[(ResourceKindV1, &[u8])] = &[(ResourceKindV1::FsHandle, b"resource")];
const BUFFER: &[(ResourceKindV1, &[u8])] = &[(ResourceKindV1::Buffer, b"buffer")];
const MAPPING: &[(ResourceKindV1, &[u8])] = &[(ResourceKindV1::Mapping, b"mapping")];
const SOCKET: &[(ResourceKindV1, &[u8])] = &[(ResourceKindV1::SocketListener, b"sock")];
// The successful spawn consumes the plan and settles it before child release.
const PROCESS: &[(ResourceKindV1, &[u8])] = &[
    (ResourceKindV1::SpawnPlan, b"plan"),
    (ResourceKindV1::ChildProcess, b"child"),
];

macro_rules! row {
    ($name:ident, $file:literal, $stdout:literal, $releases:ident, $ordered:literal) => {
        #[test]
        fn $name() {
            check_row(
                include_str!(concat!("../fixtures/nested_outcome_archived/", $file)),
                $stdout,
                $releases,
                $ordered,
            );
        }
    };
}

row!(
    directory_ok_n,
    "vnest.ken",
    b"directory ok\n",
    DIRECTORY,
    b"release directory\ndirectory ok\n"
);
row!(
    directory_err_n,
    "vdirerr.ken",
    b"directory body-err\ndone\n",
    DIRECTORY,
    b"release directory\ndirectory body-err\ndone\n"
);
row!(
    directory_ok_t,
    "vexitsay.ken",
    b"directory ok\n",
    DIRECTORY,
    b"release directory\ndirectory ok\n"
);
row!(
    resource_read_n,
    "vres.ken",
    b"resource ok\ndone\n",
    READ,
    b"release resource\nresource ok\ndone\n"
);
// main's outer exit bind makes vtailres an extra N witness, not a T row.
row!(
    resource_read_extra_n,
    "vtailres.ken",
    b"resource ok\n",
    READ,
    b"release resource\nresource ok\n"
);
row!(
    buffer_n,
    "vbuf.ken",
    b"buffer bracket ok\ndone\n",
    BUFFER,
    b"release buffer\nbuffer bracket ok\ndone\n"
);
row!(
    anonymous_mapping_n,
    "vmap.ken",
    b"mapping bracket ok\ndone\n",
    MAPPING,
    b"release mapping\nmapping bracket ok\ndone\n"
);
row!(
    socket_n,
    "vsock.ken",
    b"sock bracket ok\n",
    SOCKET,
    b"release sock\nsock bracket ok\n"
);
row!(
    socket_t,
    "vsocksay.ken",
    b"sock bracket ok\n",
    SOCKET,
    b"release sock\nsock bracket ok\n"
);
row!(
    process_n,
    "vproc.ken",
    b"proc bracket ok\n",
    PROCESS,
    b"release plan\nrelease child\nproc bracket ok\n"
);
row!(
    process_t,
    "vprocsay.ken",
    b"proc bracket ok\n",
    PROCESS,
    b"release plan\nrelease child\nproc bracket ok\n"
);
row!(
    p_bare,
    "P-bare.ken",
    b"directory ok\ndone\n",
    DIRECTORY,
    b"release directory\ndirectory ok\ndone\n"
);
row!(p_dir, "P-dir.ken", b"batch a.txt:file sub:dir escape:symlink \nbatch end\ndirectory src ok\ndone\n", DIRECTORY, b"batch a.txt:file sub:dir escape:symlink \nbatch end\nrelease directory\ndirectory src ok\ndone\n");
