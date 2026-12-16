//! Native admission and parity for dependent motives with erased fields.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const DECISION_MIN: &str =
    include_str!("fixtures/rt_native_dependent_motive_rows/decision_min.ken");
const P1: &str = include_str!("fixtures/rt_native_dependent_motive_rows/p1.ken");
const P3: &str = include_str!("fixtures/rt_native_dependent_motive_rows/p3.ken");
const P4: &str = include_str!("fixtures/rt_native_dependent_motive_rows/p4.ken");
const SMALL_PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"#,
    r#""invocation":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64},"#,
    r#""persistent":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64}}"#,
);
// Resource budget from the measured p3 fixture, which keeps at least 1024
// Tag values live before traversing the list. Not an oracle for collection.
const LARGE_PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"#,
    r#""invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"#,
    r#""persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#,
);

/// A scratch directory with this checkout's catalog beside the sources in it.
/// `ken` finds the catalog only by walking up from the source file, so a
/// temporary directory outside the checkout has none without this link.
fn scratch_with_catalog() -> tempfile::TempDir {
    let scratch = tempfile::tempdir().expect("scratch directory");
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let link = scratch.path().join("catalog/packages");
    fs::create_dir_all(link.parent().unwrap()).expect("create the catalog directory");
    symlink(packages, link).expect("link the checkout's packages");
    scratch
}

fn run(root: &Path, program: &str, args: &[&str]) -> Output {
    Command::new("timeout")
        .args(["--kill-after=5s", "120s", program])
        .args(args)
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .env_remove("KEN_CLI_DEBUG_WORKER_STACK_KIB")
        .output()
        .unwrap_or_else(|error| panic!("run {program} {args:?}: {error}"))
}

fn native_build(root: &Path, source: &str, profile: &str) -> Output {
    fs::write(root.join("main.ken"), source).expect("write Ken fixture");
    fs::write(root.join("profile.json"), profile).expect("write resource profile");
    fs::create_dir(root.join("native")).expect("create native output directory");
    run(
        root,
        KEN,
        &["native-build", "main.ken", "native", "profile.json"],
    )
}

// Promise class: durable invariant (evaluation §5 and runtime IR §5).
// Measure: the emitted starter and `ken run` agree on the observed exit and
// streams; an expected exit independently rules out a shared error. Claim:
// erasure preserves the ground result on these dependent matches. The arm
// reversions, not parity alone, identify the enabling compiler paths.
fn assert_parity(name: &str, source: &str, profile: &str, cases: &[(&[&str], i32)]) {
    let scratch = scratch_with_catalog();
    let root = scratch.path();
    let build = native_build(root, source, profile);
    assert!(
        build.status.success(),
        "{name}: native-build must succeed ({:?}): {}",
        build.status,
        String::from_utf8_lossy(&build.stderr)
    );
    for &(args, expected) in cases {
        let mut reference_args = vec!["run", "main.ken", "--"];
        reference_args.extend_from_slice(args);
        let reference = run(root, KEN, &reference_args);
        let native = run(root, "./native/ken-starter", args);
        assert_eq!(
            reference.status.code(),
            Some(expected),
            "{name} ken run {args:?}: {reference:?}"
        );
        assert_eq!(
            native.status, reference.status,
            "{name} native {args:?}: {native:?}"
        );
        assert_eq!(native.stdout, reference.stdout, "{name} stdout {args:?}");
        assert_eq!(native.stderr, reference.stderr, "{name} stderr {args:?}");
    }
}

#[test]
fn decision_min_matches_ken_run() {
    assert_parity("decision_min", DECISION_MIN, LARGE_PROFILE, &[(&[], 12)]);
}

#[test]
fn p1_omega_only_dependency_matches_ken_run() {
    assert_parity("p1", P1, SMALL_PROFILE, &[(&[], 27), (&["one"], 23)]);
}

#[test]
fn p3_erased_constructor_fields_match_ken_run() {
    assert_parity("p3", P3, LARGE_PROFILE, &[(&[], 24), (&["one"], 22)]);
}

// Transition sentinel for the current motive-admission boundary. A future
// extension admitting Type-sorted parameter-dependent fields must replace
// this refusal with a parity row. The pin is for this Wrap field, not for
// rejection of every possible motive with a relevant dependency.
#[test]
fn p4_type_sorted_dependency_refuses_native_build() {
    let scratch = scratch_with_catalog();
    let output = native_build(scratch.path(), P4, SMALL_PROFILE);
    let stderr = std::str::from_utf8(&output.stderr).expect("UTF-8 diagnostic");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stderr.lines().any(|line| {
            line.starts_with("error[E0075]:")
                && line.contains("in lane unsupported_dependent_motive:")
        }),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
    assert!(
        fs::read_dir(scratch.path().join("native"))
            .unwrap()
            .next()
            .is_none()
    );
}
