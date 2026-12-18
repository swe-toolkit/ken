//! Native value-path parity for sub-patterns with later constructor fields.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn assert_value_parity(name: &str, inputs: &[(&str, i32)]) {
    let inputs: Vec<_> = inputs
        .iter()
        .map(|&(input, exit)| (vec![input], exit, ""))
        .collect();
    assert_parity(name, &inputs);
}

/// Each input is the program's arguments, its exit code and its stdout.
fn assert_parity(name: &str, inputs: &[(Vec<&str>, i32, &str)]) {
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
    for (input, expected, stdout) in inputs {
        let run = Command::new(ken)
            .current_dir(root.path())
            .arg("run")
            .arg(&source)
            .arg("--")
            .args(input)
            .output()
            .unwrap();
        let exec = Command::new(&artifact)
            .current_dir(root.path())
            .args(input)
            .output()
            .unwrap();
        assert_eq!(
            run.status.code(),
            Some(*expected),
            "{name} {input:?}: {run:?}"
        );
        assert_eq!(run.stdout, stdout.as_bytes(), "{name} {input:?}: {run:?}");
        assert!(run.stderr.is_empty(), "{run:?}");
        assert_eq!(
            (exec.status, &exec.stdout, &exec.stderr),
            (run.status, &run.stdout, &run.stderr),
            "{name} {input:?}"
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

/// Source: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1 and Architect
/// ruling `evt_1k3jsx3kxh7xs` (erasure defers the remaining fields by runtime
/// slot and the IHs as erased binders). Spec 34 §3.1 (nested patterns compile
/// to nested eliminators) and 45 §4 (the interpreter is the oracle the native
/// artifact agrees with). Durable invariant. MEASURED: native and interpreter
/// agree on a recursive function that splits its list's head in the pattern,
/// and on one that splits the tail three deep. CLAIMED: the fields a recursive
/// constructor's method defers reach the right runtime slots. THE GAP: every
/// binder has its own weight in the result, but the inputs are a finite sample.
#[test]
fn recursive_constructor_subpatterns_bind_head_fields_and_tail() {
    assert_parity(
        "recursive_cons_value.ken",
        &[
            (vec![], 21, ""),
            (vec!["a"], 43, ""),
            (vec!["a", "bb"], 95, ""),
            (vec!["ccc", "bb"], 111, ""),
            (vec!["a", "bb", "ccc"], 180, ""),
            (vec!["x", "yyyyyy", "z"], 192, ""),
        ],
    );
}

/// Source: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1 and Architect
/// ruling `evt_1k3jsx3kxh7xs`. Spec 34 §3.1, 42 §6.4 (effects run in order) and
/// 45 §4 (native agrees with the interpreter). Durable invariant. MEASURED: a
/// performing recursive member that splits its list's head writes the same
/// bytes, in order, natively and interpreted. CLAIMED: the deferred tail drives
/// the recursion and each head its effects. THE GAP: a bound computation whose
/// nested arm performs is not run here; its preparation is pinned in
/// ken-elaborator's lang_nested_pattern_ih_census.
#[test]
fn performing_member_with_a_nested_head_pattern_keeps_its_effects() {
    assert_parity(
        "recursive_cons_performed.ken",
        &[
            (vec![], 10, ""),
            (vec!["a"], 11, "a;"),
            (vec!["a", "bb", "ccc", "dd", "e"], 15, "a;bb;ccc;dd;e;"),
        ],
    );
}
