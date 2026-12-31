//! RT-NATIVE-AGGREGATE-DATA-NOT-CODE AC-2: run-time-selected host results
//! transferred through out-of-line transfer helpers keep their behavior.
//!
//! The root is `fixtures/rt_escape_buffer_then_readat.ken`, a verbatim copy of
//! `ESCAPE_BUFFER_THEN_READAT` in `rt_escape_second_resource_native.rs`. Its
//! resource-bracket outcomes are HostResult transfers, which the native build
//! emits through helpers. The root is built once, under the transfer-helper
//! observation, and the linked process and the interpreter each run it twice
//! on the same source and arguments. The runs differ only in the host state:
//! with `held.bin` present the bracket returns `Ok` and the root exits 0; with
//! it absent `FsOpen` fails with a `FileError` whose cause is
//! `Io(NotFound)`, and the root exits 81.
//!
//! **Promise classes.** That native and interpreter agree on each outcome
//! (exit status, terminal error and effect trace), and that the two outcomes
//! give different exit codes, is a durable invariant. The codes 0 and 81 are
//! the fixture's own arms. That the build defines at least one transfer
//! helper is the reach witness: forcing the inline path (AC-3) leaves the
//! behavior unchanged and makes that assertion fail.
//!
//! RT-NATIVE-IDENTICAL-TRANSFER-HELPERS AC-1: `BRACKETS`, five resource
//! brackets one after another, requests the same helper code many times.
//! **MEASURED:** each requested helper's finished body as text, with the
//! Functions it calls. **CLAIMED:** the program holds each transfer helper once.
//! **GAP:** Cranelift gets equal code from equal bodies, so this row does not
//! read the machine code. Durable invariant: it pins no count.

#![cfg(target_os = "linux")]

use ken_runtime::boundary_resource_profile::{
    starter_smoke_profile, BoundaryRegionLimitsV1, BoundaryResourceProfileV3,
};

const ROOT: &str = include_str!("fixtures/rt_escape_buffer_then_readat.ken");

/// What opens before the brackets of `BRACKETS`; `brackets` adds them.
const BRACKETS: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_pure, host_console)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBracketResult,
    withBuffer)

const Body : Type = ResourceBodyResult Int Int

const Out : Type = Result ResourceError (ResourceBracketResult Int Int)

const Written : Type = Result IOError Unit

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps _ ↦ "#;

/// `count` brackets one after another, then `end` on stdout and exit code 7.
fn brackets(count: usize) -> String {
    let end = "(host_bind FullAccess Written ExitCode (host_console FullAccess Written \
               (write ConsoleStream.Stdout (bytes_encode \"end\\n\"))) \
               (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (7 : Int)))))";
    let main = (1..=count).rev().fold(end.to_owned(), |rest, index| {
        format!(
            "(host_bind FullAccess Out ExitCode (withBuffer FullAccess Int Int (8 : Int) \
             (λ_. host_pure FullAccess Body (ResourceBodyOk Int Int (1 : Int)))) (λo{index}. {rest}))"
        )
    });
    format!("{BRACKETS}{main} }}\n")
}

/// The native build and both executors run on this thread. Measured on this
/// test at the candidate: it passes at a stated 2 MiB stack. The 8 MiB
/// provision applies 6 MiB of headroom. `Builder::stack_size` keeps the
/// provision local rather than ambient.
const ROW_STACK_MEASURED_PEAK_BYTES: usize = 2 * 1024 * 1024;
const ROW_STACK_HEADROOM_BYTES: usize = 6 * 1024 * 1024;
const ROW_STACK_BYTES: usize = ROW_STACK_MEASURED_PEAK_BYTES + ROW_STACK_HEADROOM_BYTES;

fn roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

struct Paired {
    native: ken_runtime::EffectObservation,
    interpreted: ken_runtime::EffectObservation,
}

fn run_paired(
    source: &str,
    compiled: &ken_elaborator::compiler_driver::NativeProgramBuildOutput,
    held: bool,
) -> Paired {
    let root = tempfile::tempdir().unwrap();
    if held {
        std::fs::write(root.path().join("held.bin"), b"held resource").unwrap();
    }
    let native = ken_runtime::run_bound_process_effect_observation(
        &compiled.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: root.path().to_owned(),
            plan_hash: compiled.plan_transport_hash,
        },
    )
    .expect("the linked artifact runs");
    let mut host = ken_interp::PosixHost::new_at(root.path());
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &roots(),
        &[b"native-program".to_vec()],
        &[],
        root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("the root runs in the interpreter");
    Paired {
        native,
        interpreted,
    }
}

fn assert_lanes_agree(label: &str, paired: &Paired, status: i32) {
    assert_eq!(paired.native.exit_status, status, "{label}: native status");
    assert_eq!(paired.interpreted.exit_status, status, "{label}: interpreter status");
    assert_eq!(paired.native.terminal_error, None, "{label}: native terminal error");
    assert_eq!(paired.interpreted.terminal_error, None, "{label}: interpreter terminal error");
    assert_eq!(
        paired.native.effect_trace, paired.interpreted.effect_trace,
        "{label}: effect traces"
    );
}

/// Builds `source` into `directory`. Also returns a row for each transfer helper
/// that the build requested.
fn build(
    source: &str,
    directory: &std::path::Path,
    profile: BoundaryResourceProfileV3,
) -> (
    ken_elaborator::compiler_driver::NativeProgramBuildOutput,
    Vec<ken_runtime::TransferHelperObservation>,
) {
    let (compiled, helpers) = ken_runtime::with_transfer_helper_observations(|| {
        ken_cli::build_native_program_with_roots(
            source,
            ken_cli::SourceFormat::Ken,
            &roots(),
            "native-program",
            directory,
            profile,
        )
    });
    let compiled = compiled.unwrap_or_else(|error| panic!("native build: {error:?}"));
    (compiled, helpers)
}

#[test]
fn run_time_selected_host_results_cross_transfer_helpers_in_both_outcomes() {
    std::thread::Builder::new()
        .name("rt-transfer-helper-row".to_string())
        .stack_size(ROW_STACK_BYTES)
        .spawn(|| {
            let build = tempfile::tempdir().unwrap();
            let (compiled, helpers) = self::build(ROOT, build.path(), starter_smoke_profile());
            assert!(
                helpers.iter().any(|helper| helper.template && !helper.shared),
                "the bracket outcomes must reach an out-of-line transfer helper"
            );

            let ok = run_paired(ROOT, &compiled, true);
            assert_lanes_agree("Ok outcome", &ok, 0);
            let err = run_paired(ROOT, &compiled, false);
            assert_lanes_agree("Err outcome", &err, 81);
            let [event] = err.native.effect_trace.as_slice() else {
                panic!("the Err outcome performs exactly the failed FsOpen: {:?}", err.native.effect_trace);
            };
            assert_eq!(event.operation, ken_runtime::HostOpV1::FsOpen);
            assert!(
                matches!(
                    &event.outcome,
                    ken_runtime::CanonicalOutcomeV1::Error(ken_runtime::SemanticErrorV1::File(
                        ken_host::FileErrorIdentityV1 {
                            operation: ken_runtime::HostOpV1::FsOpen,
                            cause: ken_host::FileErrorCauseV1::Io(ken_runtime::IoErrorIdentityV1::NotFound),
                            ..
                        }
                    ))
                ),
                "the FsOpen failure carries the IOError alternative NotFound: {:?}",
                event.outcome
            );
        })
        .expect("spawn stated-stack row")
        .join()
        .expect("row thread");
}

/// RT-NATIVE-IDENTICAL-TRANSFER-HELPERS AC-1.
#[test]
fn a_program_defines_each_transfer_helper_once() {
    std::thread::Builder::new()
        .name("rt-identical-helper-row".to_string())
        .stack_size(ROW_STACK_BYTES)
        .spawn(|| {
            let directory = tempfile::tempdir().unwrap();
            let source = brackets(5);
            // Five outcomes need more nodes than the smoke profile holds.
            let profile = BoundaryResourceProfileV3 {
                invocation: BoundaryRegionLimitsV1 {
                    nodes: 4096,
                    words: 16384,
                    data_bytes: 16384,
                    native_int_limbs: 4096,
                },
                ..starter_smoke_profile()
            };
            let (compiled, helpers) = build(&source, directory.path(), profile);
            for template in [true, false] {
                let kind = if template { "template" } else { "residual decode" };
                assert!(
                    helpers.iter().any(|helper| helper.template == template),
                    "the program requests no {kind} helper"
                );
            }
            let mut defined = std::collections::BTreeMap::new();
            for (index, helper) in helpers.iter().enumerate() {
                let first = *defined.entry(&helper.body).or_insert(index);
                assert_eq!(
                    helper.shared,
                    first != index,
                    "request {index} from {} has the body of request {first}",
                    helper.seat
                );
            }
            assert!(
                defined.len() < helpers.len(),
                "{} helpers are defined for {} requests",
                defined.len(),
                helpers.len()
            );
            assert_lanes_agree("five brackets", &run_paired(&source, &compiled, false), 7);
        })
        .expect("spawn stated-stack row")
        .join()
        .expect("row thread");
}
