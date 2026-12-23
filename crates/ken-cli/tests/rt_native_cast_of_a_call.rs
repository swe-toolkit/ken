//! KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE AC-2: a program that applies a
//! function transported to another result type builds natively and prints the
//! value the kernel computes.
//!
//! Promise class: durable invariant. MEASURED: the fixture builds, and the
//! artifact prints one `tick`, which is its `answer : Nat` of `Suc Zero`, and
//! then `end`. CLAIMED: native lowering receives a cast that the kernel has
//! computed through. THE GAP: one program and one cast. `ken run` is not
//! compared: the interpreter does not evaluate this function-type cast yet.
//!
//! **Control.** When the kernel leaves the cast stuck, the native build fails
//! with `E0075`, "unsupported body term cast".

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn a_program_that_applies_a_transported_function_runs() {
    let artifact = tempfile::tempdir().unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture("rt_native_cast_of_a_call.ken"))
        .arg(artifact.path())
        .arg(fixture("rt_native_result_join_phase/profile.json"))
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "native build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(artifact.path().join("ken-starter"))
        .output()
        .unwrap();
    assert_eq!(
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stdout).as_ref(),
            String::from_utf8_lossy(&run.stderr).as_ref(),
        ),
        (Some(0), "tick\nend\n", "")
    );
}
