//! Under `ken run` and natively, a name in an arm that covers the rest stands
//! for what is written, whatever the pattern of another arm splits.
//! Spec: `spec/30-surface/34-data-match.md §3.1`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The functions of the program in the order of its lines, each with its
/// answers for no, one, two and three arguments.
const ANSWERS: [(&str, [&str; 4]); 17] = [
    ("constructor", ["s1", "s0", "s1", "s1"]),
    ("deeper", ["s2", "s1", "s0", "s1"]),
    ("other_type", ["s1", "s0", "s1", "s1"]),
    ("own_name", ["0", "s0", "2", "3+"]),
    ("local_name", ["v", "s1", "v", "v"]),
    ("field_beside", ["s", "s0", "s", "s"]),
    ("literal", ["s1", "s0", "s1", "s1"]),
    ("two_literals", ["s2", "s2", "s1", "s2"]),
    ("in_record, the record alone", ["s0", "s1", "s1", "s1"]),
    ("in_record, before a field", ["s0", "s1", "s1", "s1"]),
    ("in_pair", ["s0", "s0", "s1", "s1"]),
    ("whole_pair", ["s0", "1", "2", "3+"]),
    ("either", ["s1", "s1", "s0", "s1"]),
    ("either_name, Ok", ["s1", "s1", "s0", "s1"]),
    ("either_name, Err", ["s2", "s1", "s1", "s1"]),
    ("with_as", ["s1", "s0", "s1", "s1"]),
    ("with_guard", ["s1", "s0", "s1", "s2"]),
];

fn program() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_names_after_a_nested_pattern/names.ken")
}

/// Run `command` with no to three arguments and compare each line.
fn answers_as_written(mut command: impl FnMut() -> Command) {
    for count in 0..4 {
        let output: Output = command().args(&["a", "b", "c"][..count]).output().unwrap();
        assert!(output.status.success(), "{count}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let mut lines = text.lines();
        for (function, answers) in ANSWERS {
            assert_eq!(
                lines.next(),
                Some(answers[count]),
                "{function} with {count}"
            );
        }
        assert_eq!(lines.next(), None);
    }
}

/// Durable invariant. MEASURED: seventeen matches, each with an arm for the
/// rest beside a deeper pattern, answer the name that stands in the arm. They
/// split constructors, literals, pairs and records, and write the rest as `_`,
/// a name, an `as` name, an or-pattern and a guarded arm. CLAIMED: the kind of
/// column moves no name. THE GAP: one shape for each kind; ken-elaborator's
/// `lang_names_after_a_nested_pattern` varies depth and number of names.
#[test]
fn the_interpreter_reads_the_written_name() {
    answers_as_written(|| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(program()).arg("--");
        command
    });
}

/// Durable invariant. The same program and answers, built natively. The
/// argument count is known only at run time, so no match is decided early.
#[test]
fn the_native_program_reads_the_written_name() {
    let root = tempfile::tempdir().unwrap();
    let out = root.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(program())
        .arg(&out)
        .arg(&profile)
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(artifact.starts_with(&out) && artifact.is_file());
    answers_as_written(|| Command::new(&artifact));
}
