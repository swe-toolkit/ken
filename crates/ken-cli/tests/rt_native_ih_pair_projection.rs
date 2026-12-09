//! Reconstructed AC-1 rows for RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL.
//! The inputs reproduce the original interpreter results and the pre-fix E0074
//! at `find`. Here we pin linked process parity, not the compiler's IR shape.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::Command;

fn assert_process_parity(fixture: &str, exit: i32) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_ih_pair_projection")
        .join(fixture);
    let scratch = tempfile::tempdir().expect("private native output directory");
    let output = scratch.path().join("artifacts");
    let profile = scratch.path().join("profile.json");
    std::fs::write(
        &profile,
        include_bytes!("fixtures/rt_native_ih_pair_projection/profile.json"),
    )
    .expect("write the starter smoke profile");
    let ken = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.env_remove("RUST_MIN_STACK");
        command.current_dir(scratch.path());
        command
    };
    let interpreted = ken().arg("run").arg(&source).output().expect("ken run");
    assert_eq!(
        interpreted.status.code(),
        Some(exit),
        "{fixture}: {interpreted:?}"
    );
    let built = ken()
        .arg("native-build")
        .arg(&source)
        .arg(&output)
        .arg(&profile)
        .output()
        .expect("ken native-build");
    assert!(
        built.status.success(),
        "{fixture}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let native = Command::new(output.join("ken-starter"))
        .current_dir(scratch.path())
        .output()
        .expect("execute the linked starter");
    assert_eq!(
        native.status.code(),
        interpreted.status.code(),
        "{fixture}: {native:?}"
    );
    assert_eq!(native.stdout, interpreted.stdout, "{fixture}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{fixture}: stderr");
}

#[test]
fn l1_inline_pair_projections_match_interpreter() {
    assert_process_parity("l1.ken", 12);
}

#[test]
fn l2_first_pair_projection_matches_interpreter() {
    assert_process_parity("l2.ken", 12);
}

#[test]
fn l3_second_pair_projection_matches_interpreter() {
    assert_process_parity("l3.ken", 10);
}
