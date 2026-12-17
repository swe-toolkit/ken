//! A computational bind whose scrutinee is a non-recursive HostIO helper with a
//! data case split runs natively with interpreter parity when lowering reaches
//! that bind through host lowering (RT-NATIVE-TREE-MIRROR-PERFORMED-SCRUTINEE-
//! DIRECT, Architect `evt_74qnjf2dxtm4a`).
//!
//! The checked body view hands erasure the helper `step` already unfolded, so
//! the bind in `run` has a `match` in its scrutinee whose arms call another
//! performing member, `tickb`. Rule two consumes that shape in direct style;
//! before this WP only the body route consulted rule two, and the host route
//! let the bind fall to the data route, which the native backstop refuses with
//! `performed_call_scrutinee_not_direct`.
//!
//! Promise class, every row: durable invariant. The native terminal exit,
//! stdout and complete ordered effect trace equal the checked interpreter's
//! for the same program. Any extension that keeps native execution faithful
//! keeps these rows green; only a native divergence or refusal reddens them.
//!
//! - `split_scrutinee_calls_member_in_each_arm`: the discriminating row.
//!   MEASURED: native equals the interpreter on a bind whose unfolded
//!   scrutinee is a two-arm Nat match, each arm calling `tickb`. CLAIMED: host
//!   lowering admits a split bind scrutinee through the same rule-two gate as
//!   the body route. THE GAP: one split shape (data match, member call in
//!   every arm) and one owner; the trial pass's alias-resolved codomain head
//!   is witnessed only through the `Compose` alias these rows use.
//! - `direct_member_call_scrutinee`: control. The scrutinee is one direct
//!   member call with no split; rule one consumes it at the base too.
//! - `split_scrutinee_with_pure_and_static_vis_arms`: no-regression row. A
//!   pure arm and a static-Vis bind arm; it built at the base as well, so it
//!   does not discriminate this repair.
//!
//! The owner's own recursive invocation beneath a split stays refused; that
//! is pinned by the px10 V-MATCH2 / V-MATCH-MIXED rows.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

const PRELUDE: &str = r#"program capabilities FS APartial, RootExecution Allow

import Capability.Console.Text (print_line)

import Capability.Process.Exit (host_bind, host_console, host_program_then, host_pure)

const Compose (r : Type) : Type = HostIO APartial r

proc tickb (n : Nat) : Compose Bool visits [Console] =
  match n {
    Zero ↦ host_pure APartial Bool True;
    Suc m ↦
      host_bind APartial Unit Bool
        (host_console APartial Unit (print_line "tick"))
        (λ_. tickb m)
  }

"#;

const DRIVER: &str = r#"
proc run (n : Nat) : Compose Unit visits [Console] =
  match n {
    Zero ↦ host_pure APartial Unit MkUnit;
    Suc m ↦
      host_bind APartial Bool Unit
        (step m)
        (λp.
          match p {
            False ↦ host_pure APartial Unit MkUnit;
            True ↦ run m
          })
  }

proc main
      (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind APartial Unit ExitCode
    (run (Suc (Suc Zero)))
    (λ_. host_program_then APartial (print_line "end") ExitCode.Success)
"#;

fn program(step: &str) -> String {
    format!("{PRELUDE}{step}{DRIVER}")
}

fn roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn assert_native_parity(name: &'static str, source: String, stdout: &'static [u8]) {
    std::thread::Builder::new()
        .name(format!("split-bind-host-route-{name}"))
        // Provisioned baseline (stated-stacks act 2), measured on this
        // candidate's dev build in 16 KiB steps: all three rows overflow at
        // 1568 KiB and pass at 1584 KiB (an independent probe: overflow at
        // 1552, pass at 1600). 4096 KiB leaves 2512 KiB of headroom over the
        // passing bound, about 2.6x, and equals the px10 parity workers'
        // stated recursive baseline.
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            let root = tempfile::tempdir().expect("isolated parity root");
            let mut host = ken_interp::PosixHost::new_at(root.path());
            let reference = ken_cli::run_program_effect_observation(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots(),
                &[],
                &[],
                root.path().as_os_str().as_encoded_bytes(),
                &mut host,
            )
            .unwrap_or_else(|error| panic!("{name}: interpreter: {error:?}"));
            assert_eq!(reference.exit_status, 0, "{name}: {reference:?}");
            assert_eq!(reference.stdout, stdout, "{name}: witness output");
            let built = ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots(),
                name,
                root.path().join("native"),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
            .unwrap_or_else(|error| panic!("{name}: native build: {error:?}"));
            let native = ken_runtime::run_bound_process_effect_observation(
                &built.artifact,
                &ken_runtime::NativeEffectRunOptionsV1 {
                    arguments: Vec::new(),
                    environment: Vec::new(),
                    cwd: root.path().to_owned(),
                    plan_hash: built.plan_transport_hash,
                },
            )
            .unwrap_or_else(|error| panic!("{name}: native run: {error:?}"));
            assert_eq!(native.exit_status, reference.exit_status, "{name}: exit");
            assert_eq!(native.stdout, reference.stdout, "{name}: stdout");
            assert_eq!(native.terminal_exit, reference.terminal_exit);
            assert_eq!(native.terminal_error, reference.terminal_error);
            assert_eq!(
                native.effect_trace, reference.effect_trace,
                "{name}: effects"
            );
            assert!(!native.effect_trace.is_empty(), "{name}: an effect ran");
        })
        .expect("stated parity worker")
        .join()
        .expect("parity worker completed");
}

#[test]
fn split_scrutinee_calls_member_in_each_arm() {
    // run 2: step 1 takes the Suc arm (tickb 2), run 1: step 0 takes the Zero
    // arm (tickb 1), then run 0 returns.
    let source = program(
        r#"proc step (n : Nat) : Compose Bool visits [Console] =
  match n {
    Zero ↦ tickb (Suc Zero);
    Suc _ ↦ tickb (Suc (Suc Zero))
  }
"#,
    );
    assert_native_parity("split", source, b"tick\ntick\ntick\nend\n");
}

#[test]
fn direct_member_call_scrutinee() {
    let source = program(
        r#"proc step (n : Nat) : Compose Bool visits [Console] =
  tickb n
"#,
    );
    assert_native_parity("direct", source, b"tick\nend\n");
}

#[test]
fn split_scrutinee_with_pure_and_static_vis_arms() {
    let source = program(
        r#"proc step (n : Nat) : Compose Bool visits [Console] =
  match n {
    Zero ↦ host_pure APartial Bool True;
    Suc _ ↦
      host_bind APartial Unit Bool
        (host_console APartial Unit (print_line "w"))
        (λ_. tickb (Suc Zero))
  }
"#,
    );
    assert_native_parity("static_vis", source, b"w\ntick\nend\n");
}
