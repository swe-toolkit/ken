//! RT-NATIVE-READ-RANGE-RECURSIVE-TEMPLATE-ENDPOINTS AC-1: a recursive call's
//! result endpoint is encoded relative to its owner's parameters, and the
//! final frame every call to one callee shares is bound once.
//!
//! Two rows are durable invariants. Each pins one fail-closed refusal on a
//! program authored to reach it. Both programs keep the function that they
//! choose in a constructor of an indexed family. A function that is chosen by a
//! `match` and applied at once, or taken out of a constructor of a family
//! without an index, is given its arguments in each arm before erasure, so such
//! a program does not reach these refusals
//! (RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD,
//! LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER). If a match on an
//! indexed family is taken apart too, these rows need another form that is kept.
//! The third row has both programs written without an index, and the second one
//! without a constructor.
//!
//! MEASURED: the first native-build refusal of two programs, and the output and
//! exit code of three others against `ken run`.
//! CLAIMED: a framed callee's call-local result, and two unequal results for
//! one framed callee, each refuse with their own reason. Without a frame, two
//! unequal results do not conflict.
//! THE GAP: that `read_range_doubling`'s two self-calls, two binders apart,
//! agree on one shared endpoint is not observed here. A plain `readRange`
//! program builds and runs in `cat_system_io_read_range`, which it could not if
//! they disagreed.

use ken_elaborator::checked_core::StableSymbol;
use ken_elaborator::compiler_driver::NativeProgramBuildError;
use ken_elaborator::erasure::ErasureError;
use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// A provisioned baseline (stated-stacks act 2) for the native build worker,
/// stated here so the rows do not depend on libtest's 2 MiB default thread
/// stack or on `RUST_MIN_STACK`, which an explicit `stack_size` overrides.
///
/// Measured peak: bisected with 56 KiB resolution on the worker thread, using
/// the debug test profile and `RUST_MIN_STACK` unset. Each row ran in its own
/// process, because an overflow aborts the process.
///
/// | row | overflows at | passes at |
/// |---|---|---|
/// | `call_local_result_at_a_framed_callee_refuses` | 1576 KiB | 1632 KiB |
/// | `disagreeing_results_at_one_framed_callee_refuse` | 1576 KiB | 1632 KiB |
///
/// Both need about 1.6 MiB, close to the 2 MiB libtest default. 32 MiB is 20x
/// that peak; the margin covers a different compiler or codegen on CI.
const NATIVE_BUILD_STACK: usize = 32 * 1024 * 1024;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEADER: &str = r#"program capabilities FS ReadOnly
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program, host_pure)
"#;

/// `keep` owns an oriented frame (the function in `f` binds its variable `h`).
/// The function in `g` calls `keep` under its own type binder `t`, so that
/// call's result `HostIO ReadOnly t` mentions a call-local binder.
const CALL_LOCAL: &str = r#"data Step (s : Type) : Bool → Type where { MkStep : (HostIO ReadOnly s → HostIO ReadOnly s) → Step s True }
data Any : Bool → Type 1 where { MkAny : ((t : Type) → t → HostIO ReadOnly t) → Any True }

proc keep (s : Type) (x : s) (n : Nat) : HostIO ReadOnly s visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly s x ;
    Suc m ↦ let f : Step s True = match m {
        Zero ↦ MkStep s (\h. host_bind ReadOnly s s h (\y. host_pure ReadOnly s y)) ;
        Suc k ↦ MkStep s (\h. h)
      } in let g : Any True = match m {
        Zero ↦ MkAny (\t. \y. keep t y m) ;
        Suc k ↦ MkAny (\t. \y. keep t y k)
      } in match f { MkStep step ↦ match g { MkAny any ↦ step (any s x) } }
  }

proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode (keep Unit MkUnit (Suc (Suc Zero)))
    (\done. host_program ReadOnly (print_line "b"))
"#;

/// `twice` owns an oriented frame and calls itself at `Bool` and at its own
/// `s`: two owner-relative results that differ, for one shared endpoint.
const DISAGREEING: &str = r#"data Step (s : Type) : Bool → Type where { MkStep : (HostIO ReadOnly Bool → HostIO ReadOnly s) → Step s True }

proc twice (s : Type) (x : s) (n : Nat) : HostIO ReadOnly s visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly s x ;
    Suc m ↦ let f : Step s True = match m {
        Zero ↦ MkStep s (\h. host_bind ReadOnly Bool s h (\b. twice s x m)) ;
        Suc k ↦ MkStep s (\h. twice s x k)
      } in match f { MkStep step ↦ step (twice Bool True m) }
  }

proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode (twice Unit MkUnit (Suc (Suc Zero)))
    (\done. host_program ReadOnly (print_line "b"))
"#;

/// `program` with families that have no index. Each call prints where it ends, and starts one
/// deeper, so that both arms of each choice run.
fn without_an_index(program: &str) -> String {
    program
        .replace(": Bool → Type", ": Type")
        .replace("Step s True", "Step s")
        .replace("Any True", "Any")
        .replace(
            "Zero ↦ host_pure ReadOnly s x ;",
            "Zero ↦ host_bind ReadOnly Unit s (host_console ReadOnly Unit (print_line \"z\"))
      (\\u. host_pure ReadOnly s x) ;",
        )
        .replace("(Suc (Suc Zero))", "(Suc (Suc (Suc Zero)))")
}

/// The same calls, with `f` applied where it is chosen: `twice` owns no frame.
/// Its `Zero` arm prints, so a lost or repeated call changes the output.
const DISAGREEING_WITHOUT_A_FRAME: &str = r#"proc twice (s : Type) (x : s) (n : Nat) : HostIO ReadOnly s visits [Console] =
  match n {
    Zero ↦ host_bind ReadOnly Unit s (host_console ReadOnly Unit (print_line "z"))
      (\u. host_pure ReadOnly s x) ;
    Suc m ↦ let f : HostIO ReadOnly Bool → HostIO ReadOnly s = match m {
        Zero ↦ \h. host_bind ReadOnly Bool s h (\b. twice s x m) ;
        Suc k ↦ \h. twice s x k
      } in f (twice Bool True m)
  }

proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode (twice Unit MkUnit (Suc (Suc (Suc Zero))))
    (\done. host_program ReadOnly (print_line "b"))
"#;

fn catalog_roots() -> [PathBuf; 1] {
    [Path::new(REPO).join("catalog/packages")]
}

fn native_build(source: String) -> Result<(), NativeProgramBuildError> {
    let region = BoundaryRegionLimitsV1 {
        nodes: 65_536,
        words: 262_144,
        data_bytes: 1_048_576,
        native_int_limbs: 65_536,
    };
    let profile = BoundaryResourceProfileV3 {
        runtime: RuntimeResourceLimitsV2 {
            invocation_epochs: u64::MAX,
        },
        call_events: InvocationCallLimitsV3 {
            event_generations: u64::MAX,
            live_pending_slots: 256,
        },
        invocation: region,
        persistent: region,
    };
    std::thread::Builder::new()
        .name("recursive-result-endpoint".into())
        .stack_size(NATIVE_BUILD_STACK)
        .spawn(move || {
            let output = tempfile::tempdir().expect("isolated native build output");
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &catalog_roots(),
                "native-program",
                output.path(),
                profile,
            )
            .map(|_| ())
        })
        .expect("spawn native build worker")
        .join()
        .expect("native build worker completed")
}

fn oriented_refusal(error: &NativeProgramBuildError) -> Option<(&StableSymbol, &str)> {
    match error {
        NativeProgramBuildError::Erasure(ErasureError::ExpressionLowering {
            symbol,
            lane: "checked_oriented_marker_location",
            reason,
        }) => Some((symbol, reason.as_str())),
        _ => None,
    }
}

/// The refusal names the callee whose shared endpoint is in conflict.
fn program_symbol(name: &str) -> StableSymbol {
    StableSymbol::declaration("native-program", &[], name)
}

#[test]
fn call_local_result_at_a_framed_callee_refuses() {
    let error = native_build(format!("{HEADER}{CALL_LOCAL}"))
        .expect_err("a call-local result at a framed callee has no shared endpoint");
    let callee = program_symbol("keep");
    assert_eq!(
        oriented_refusal(&error),
        Some((
            &callee,
            "recursive call result depends on a call-local binder"
        )),
        "{error:?}"
    );
}

#[test]
fn disagreeing_results_at_one_framed_callee_refuse() {
    let error = native_build(format!("{HEADER}{DISAGREEING}"))
        .expect_err("two unequal results cannot share one callee endpoint");
    let callee = program_symbol("twice");
    assert_eq!(
        oriented_refusal(&error),
        Some((
            &callee,
            "recursive call templates disagree on the callee endpoint"
        )),
        "{error:?}"
    );
}

#[test]
fn disagreeing_results_without_a_frame_run_as_in_ken_run() {
    runs_as_in_ken_run(DISAGREEING_WITHOUT_A_FRAME, "z\nz\nb\n");
    runs_as_in_ken_run(&without_an_index(DISAGREEING), "z\nz\nb\n");
    runs_as_in_ken_run(&without_an_index(CALL_LOCAL), "z\nb\n");
}

#[track_caller]
fn runs_as_in_ken_run(program: &str, output: &str) {
    // An isolated source finds the catalog by searching its ancestors, so the
    // program lies under this checkout's target directory.
    let scratch = Path::new(REPO).join("target/tmp");
    std::fs::create_dir_all(&scratch).expect("create the scratch directory");
    let scratch = tempfile::tempdir_in(&scratch).expect("isolated native fixture");
    let path = |name: &str| scratch.path().join(name);
    let (source, profile, artifact) = (path("main.ken"), path("profile.json"), path("native"));
    std::fs::write(&source, format!("{HEADER}{program}")).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    let ken = |command: &str, arguments: &[&Path]| {
        let mut ken = Command::new("timeout");
        ken.args(["300s", env!("CARGO_BIN_EXE_ken"), command])
            .args(arguments);
        ken.output().expect("run ken")
    };
    let build = ken("native-build", &[&source, &artifact, &profile]);
    let errors = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(0), "native-build: {errors}");
    let native = Command::new("timeout")
        .arg("60s")
        .arg(artifact.join("ken-starter"))
        .output()
        .expect("run the native program");
    let interpreted = ken("run", &[&source]);
    for (route, run) in [("ken run", interpreted), ("native", native)] {
        assert_eq!(run.status.code(), Some(0), "{route}: {run:?}");
        assert_eq!(String::from_utf8_lossy(&run.stdout), output, "{route}");
    }
}
