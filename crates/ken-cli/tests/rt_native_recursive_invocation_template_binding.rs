//! Spec 45 §4: native execution agrees with the reference interpreter. These
//! rows hold a match whose scrutinee and branches both call members of one
//! recursion group, the shape tree_mirror's `walk_complete_batches` has.
//!
//! `ping_pong_host_bind_matches_interpreter`. Promise class: durable
//! invariant. MEASURED: two HostIO procs in one SCC with equal arity, where the
//! action of `host_bind` calls `pong` and its continuation calls `ping`. Native
//! build succeeds, and native stdout, stderr and exit status equal `ken run`.
//! CLAIMED: the checked recursive-invocation templates are numbered in the
//! order native erasure lowers occurrences (scrutinee before branches), so
//! each call binds the template of its own callee. THE GAP: a swapped pair
//! with the same callee and arity passes the callee/group/SCC/arity check
//! whatever the order, so these rows do not witness the template's telescope
//! and result interface. That case is carried outside this WP.
//!
//! `even_odd_pure_match_matches_interpreter`. Promise class: durable
//! invariant, a parity control. MEASURED: the pure twin, a `Bool` match whose
//! scrutinee calls `odd m` and whose branch calls `even m`, with native output
//! equal to `ken run`. THE GAP: pure functions lower without native plans, so
//! no recursive-invocation template is consumed for them. This row stays green
//! with the old numbering and does not discriminate the repair; the ping/pong
//! row does.

use std::path::Path;
use std::process::{Command, Output};

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64},"persistent":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64}}"#;

fn invoke(command: &str, input: &Path, extra: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg(command)
        .arg(input)
        .args(extra)
        .output()
        .expect("invoke the Ken CLI")
}

fn assert_native_matches_run(name: &str, source: &str, reference: &[u8]) {
    // Isolated sources find their catalog root by ancestor discovery, so the
    // fixture lives under this checkout's target directory.
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&scratch).expect("create fixture scratch directory");
    let dir = tempfile::tempdir_in(&scratch).expect("isolated native fixture");
    let source_path = dir.path().join("program.ken");
    std::fs::write(&source_path, source).expect("write Ken fixture");
    let run = invoke("run", &source_path, &[]);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{name}: ken run rejected: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, reference, "{name}: reference bytes");

    let artifact = dir.path().join("artifact");
    let profile = dir.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).expect("write native profile");
    let build = invoke("native-build", &source_path, &[&artifact, &profile]);
    assert_eq!(
        build.status.code(),
        Some(0),
        "{name}: native-build rejected: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let executable = String::from_utf8(build.stdout).expect("native artifact path");
    let executed = Command::new(executable.trim())
        .output()
        .expect("run the native artifact");
    assert_eq!(
        executed.status.code(),
        run.status.code(),
        "{name}: native exit: {}",
        String::from_utf8_lossy(&executed.stderr)
    );
    assert_eq!(
        executed.stdout, run.stdout,
        "{name}: native stdout must equal ken run stdout"
    );
    assert_eq!(
        executed.stderr, run.stderr,
        "{name}: native stderr must equal ken run stderr"
    );
}

#[test]
fn ping_pong_host_bind_matches_interpreter() {
    // ping 3 binds pong 2 (which is ping 1, one "pong" line) and then
    // continues with ping 2 (pong 1, which is ping 0, then ping 1 again).
    let source = r#"program capabilities FS APartial
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program, host_pure)
proc ping (n : Nat) : HostIO APartial Unit visits [Console] =
  match n {
    Zero ↦ host_pure APartial Unit MkUnit ;
    Suc m ↦ host_bind APartial Unit Unit (pong m) (\done. ping m)
  }
proc pong (n : Nat) : HostIO APartial Unit visits [Console] =
  match n {
    Zero ↦ host_console APartial Unit (print_line "pong") ;
    Suc m ↦ ping m
  }
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  host_bind APartial Unit ExitCode (ping (Suc (Suc (Suc Zero))))
    (\done. host_program APartial (print_line "b"))
"#;
    assert_native_matches_run("ping/pong host_bind", source, b"pong\npong\nb\n");
}

#[test]
fn even_odd_pure_match_matches_interpreter() {
    // The argument count keeps `even` from normalizing away in main, so both
    // functions are lowered. With no arguments the parity of 3 is odd. The
    // argv projection is spelled locally because CI's language lane keeps only
    // the catalog modules in `scripts/ci-language-layer.txt`.
    let source = r#"program capabilities FS APartial
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_program)
fn even (n : Nat) : Bool =
  match n {
    Zero ↦ True ;
    Suc m ↦ match odd m {
      True ↦ True ;
      False ↦ match even m { True ↦ False ; False ↦ True }
    }
  }
fn odd (n : Nat) : Bool =
  match n {
    Zero ↦ False ;
    Suc m ↦ even m
  }
fn arguments (input : ProcessInput) : List Bytes =
  match input {
    MkProcessInput argv environment working_directory ↦ argv
  }
fn count (xs : List Bytes) : Nat =
  match xs {
    Nil ↦ Zero ;
    Cons x rest ↦ Suc (count rest)
  }
proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  match even (Suc (Suc (Suc (count (arguments input))))) {
    True ↦ host_program APartial (print_line "even") ;
    False ↦ host_program APartial (print_line "odd")
  }
"#;
    assert_native_matches_run("even/odd pure match", source, b"odd\n");
}
