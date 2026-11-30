#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const LAUNCHES: [(&[&str], &[u8]); 2] = [(&["a", "b"], b"2\na\nb\n"), (&[], b"0\n")];

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/process_input_argv_shape.ken")
}

fn assert_arguments(lane: &str, output: Output, expected: &[u8]) {
    assert!(output.status.success(), "{lane}: {output:?}");
    assert!(output.stderr.is_empty(), "{lane}: {output:?}");
    assert_eq!(
        output.stdout,
        expected,
        "{lane} argument list: {:?}",
        String::from_utf8_lossy(&output.stdout),
    );
}

// SPEC-PROCESS-INPUT-ARGV-SHAPE AC-2, Spec 33 entrypoint.
// Promise class: durable invariant. MEASURED: exact stdout from one checked
// fixture on the CLI interpreter and the linked artifact. CLAIMED: both lanes
// pass the user arguments in order without the program name. THE GAP: these
// launches cover zero and two arguments, not every launch vector.
#[test]
fn interpreted_main_observes_only_the_launch_arguments() {
    for (args, expected) in LAUNCHES {
        let mut command = Command::new(KEN);
        command.arg("run").arg(source());
        if !args.is_empty() {
            command.arg("--").args(args);
        }
        assert_arguments("ken run", command.output().unwrap(), expected);
    }
}

#[test]
fn native_main_observes_only_the_launch_arguments() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    std::fs::write(
        &profile,
        include_bytes!("fixtures/rt_native_result_join_phase/profile.json"),
    )
    .unwrap();
    let build = root.path().join("build");
    let output = Command::new(KEN)
        .arg("native-build")
        .arg(source())
        .arg(&build)
        .arg(profile)
        .output()
        .unwrap();
    assert!(output.status.success(), "native-build: {output:?}");
    for (args, expected) in LAUNCHES {
        let output = Command::new(build.join("ken-starter"))
            .args(args)
            .output()
            .unwrap();
        assert_arguments("native", output, expected);
    }
}
