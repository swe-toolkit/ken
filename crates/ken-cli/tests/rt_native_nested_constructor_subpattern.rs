//! Native value-path parity for sub-patterns with later constructor fields.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn assert_value_parity(name: &str, inputs: &[(&str, i32)]) {
    let root = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_nested_constructor_subpattern")
        .join(name);
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let built = Command::new(ken)
        .current_dir(root.path())
        .args(["native-build"])
        .arg(&source)
        .arg(out.path())
        .arg(profile)
        .output()
        .unwrap();
    assert!(built.status.success(), "{name}: {built:?}");
    let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(artifact.starts_with(out.path()) && artifact.is_file());
    for &(input, expected) in inputs {
        let run = Command::new(ken)
            .current_dir(root.path())
            .arg("run")
            .arg(&source)
            .args(["--", input])
            .output()
            .unwrap();
        let exec = Command::new(&artifact)
            .current_dir(root.path())
            .arg(input)
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(expected), "{name} {input}: {run:?}");
        assert!(run.stdout.is_empty() && run.stderr.is_empty(), "{run:?}");
        assert_eq!(
            (exec.status, &exec.stdout, &exec.stderr),
            (run.status, &run.stdout, &run.stderr),
            "{name} {input}"
        );
    }
}

/// Durable invariant. The matching branch needs both an outer field and the
/// payload from the deferred tail. Argv selects a runtime scrutinee, not a
/// literal-constructor shortcut; this observes the resulting value only.
#[test]
fn runtime_constructor_subpattern_binds_outer_field_and_some_payload() {
    assert_value_parity("n1_value.ken", &[("abc", 6), ("ab", 4)]);
}

/// Durable invariant. A nullary Whole branch defers its tail to separate
/// Some and None outcomes. Part is a distinct control on the outer split.
#[test]
fn nullary_split_preserves_tail_for_later_some_and_none_cases() {
    assert_value_parity("r18_nulloptail.ken", &[("abc", 8), ("ab", 5), ("abcd", 7)]);
}
