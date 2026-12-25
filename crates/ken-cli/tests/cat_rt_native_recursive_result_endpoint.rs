//! RT-NATIVE-READ-RANGE-RECURSIVE-TEMPLATE-ENDPOINTS AC-1: a recursive call's
//! result endpoint is encoded relative to its owner's parameters, and the
//! final frame every call to one callee shares is bound once.
//!
//! Promise classes, per row:
//! - `plain_read_range_builds_past_the_recursive_endpoint_refusals`:
//!   transition sentinel. It pins the next first refusal of a plain
//!   `readRange` program, and is retired or retargeted when that refusal is
//!   closed. Since RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT Step 1
//!   admits `spent` (parameter 10) as a closure-argument flow,
//!   RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY runs a flow member that
//!   captures another static closure argument, and
//!   RT-NATIVE-RUNTIME-STRING-FROM-CHARS lowers the fixture's own `decimal`,
//!   that refusal was `spent`'s curried application. Since
//!   RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION applies `spent` to
//!   all its arguments at once, it was a call of a carried recursive
//!   hypothesis with an argument. Now erasure refuses first: `readRange`'s bind
//!   on `step` is lowered as data, where the call would run as it is built.
//! - `call_local_result_at_a_framed_callee_refuses` and
//!   `disagreeing_results_at_one_framed_callee_refuse`: durable invariants.
//!   Each pins one fail-closed refusal on a program authored to reach it.
//!
//! MEASURED: the first native-build refusal of three programs.
//! CLAIMED: `read_range_doubling`'s two self-calls, two binders apart, now
//! agree on one shared endpoint (not observed while erasure refuses the
//! `readRange` program before it closes the plan); a framed callee's
//! call-local result, and two unequal results for one framed callee, each
//! refuse with their own reason.
//! THE GAP: the readRange row observes that neither endpoint refusal fires,
//! not that the endpoint bytes are equal; equality is what lets the build
//! pass `finish`, whose disagreement refusal is pinned separately below.

use ken_elaborator::checked_core::StableSymbol;
use ken_elaborator::compiler_driver::NativeProgramBuildError;
use ken_elaborator::erasure::ErasureError;
use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use std::path::{Path, PathBuf};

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
/// | `plain_read_range_builds_past_the_recursive_endpoint_refusals` | 2256 KiB | 2312 KiB |
/// | `call_local_result_at_a_framed_callee_refuses` | 1528 KiB | 1584 KiB |
/// | `disagreeing_results_at_one_framed_callee_refuse` | 1528 KiB | 1584 KiB |
///
/// The deepest row needs about 2.3 MiB, more than the 2 MiB libtest default,
/// so the override is required rather than incidental. 32 MiB is 14x that
/// peak and 20x the other two; the margin covers a different compiler or
/// codegen on CI.
const NATIVE_BUILD_STACK: usize = 32 * 1024 * 1024;

const HEADER: &str = r#"program capabilities FS APartial
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program, host_pure)
"#;

/// `keep` owns an oriented frame (the stuck `f` binds its variable `h`). The
/// stuck `g` calls `keep` under its own type binder `t`, so that call's
/// result `HostIO APartial t` mentions a call-local binder.
const CALL_LOCAL: &str = r#"proc keep (s : Type) (x : s) (n : Nat) : HostIO APartial s visits [Console] =
  match n {
    Zero ↦ host_pure APartial s x ;
    Suc m ↦ let f : HostIO APartial s → HostIO APartial s = match m {
        Zero ↦ \h. host_bind APartial s s h (\y. host_pure APartial s y) ;
        Suc k ↦ \h. h
      } in let g : (t : Type) → t → HostIO APartial t = match m {
        Zero ↦ \t. \y. keep t y m ;
        Suc k ↦ \t. \y. keep t y k
      } in f (g s x)
  }

proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  host_bind APartial Unit ExitCode (keep Unit MkUnit (Suc (Suc Zero)))
    (\done. host_program APartial (print_line "b"))
"#;

/// `twice` owns an oriented frame and calls itself at `Bool` and at its own
/// `s`: two owner-relative results that differ, for one shared endpoint.
const DISAGREEING: &str = r#"proc twice (s : Type) (x : s) (n : Nat) : HostIO APartial s visits [Console] =
  match n {
    Zero ↦ host_pure APartial s x ;
    Suc m ↦ let f : HostIO APartial Bool → HostIO APartial s = match m {
        Zero ↦ \h. host_bind APartial Bool s h (\b. twice s x m) ;
        Suc k ↦ \h. twice s x k
      } in f (twice Bool True m)
  }

proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  host_bind APartial Unit ExitCode (twice Unit MkUnit (Suc (Suc Zero)))
    (\done. host_program APartial (print_line "b"))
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
fn plain_read_range_builds_past_the_recursive_endpoint_refusals() {
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read_range_window.ken"),
    )
    .expect("read the plain readRange program");
    let error = native_build(source).expect_err(
        "a plain readRange program now native-builds; retire this sentinel into parity rows",
    );
    assert_eq!(
        oriented_refusal(&error),
        None,
        "no oriented-plan refusal may remain: {error:?}"
    );
    // LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL is the package that moves this
    // refusal next.
    assert!(
        matches!(
            &error,
            NativeProgramBuildError::Erasure(ErasureError::ExpressionLowering {
                lane: "host_computation_as_data",
                ..
            })
        ),
        "first native build refusal changed: {error:?}"
    );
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
