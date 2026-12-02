//! Native/reference parity for checked polymorphic calls (spec 45 §4).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn assert_native_parity(fixture: &str, expected: i32) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_poly_inductive")
        .join(fixture);
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let ken = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK");
        command
    };
    let interpreted = ken().arg("run").arg(&source).output().unwrap();
    assert_eq!(
        interpreted.status.code(),
        Some(expected),
        "{fixture}: {interpreted:?}"
    );
    assert!(
        interpreted.stdout.is_empty() && interpreted.stderr.is_empty(),
        "{fixture}: {interpreted:?}"
    );
    let built = ken()
        .arg("native-build")
        .arg(&source)
        .arg(build.path())
        .arg(profile)
        .output()
        .unwrap();
    assert_eq!(
        built.status.code(),
        Some(0),
        "{fixture}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let executable = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(
        executable.starts_with(build.path()) && executable.is_file(),
        "{fixture}: {executable:?}"
    );
    let native = Command::new(executable)
        .current_dir(root.path())
        .output()
        .unwrap();
    assert_eq!(
        native.status.code(),
        interpreted.status.code(),
        "{fixture}: {native:?}"
    );
    assert_eq!(native.stdout, interpreted.stdout, "{fixture}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{fixture}: stderr");
}

// Durable invariants: the literals are these fixtures' branch oracles, not
// ABI exit codes. MEASURED: the same source builds and exec agrees with run.
// CLAIMED: these catalog calls retain their computational behavior at type
// arguments that previously refused. GAP: exit parity is not a body-view
// oracle for the variable-headed classifier arm; the elaborator pin is.
#[test]
fn catalog_nth_at_color() {
    assert_native_parity("a1_nth_color.ken", 5);
}

#[test]
fn catalog_list_append_at_color() {
    assert_native_parity("a2_append_color.ken", 6);
}

#[test]
fn catalog_nth_at_color_and_shape_in_one_program() {
    assert_native_parity("a3_two_types.ken", 7);
}

#[test]
fn catalog_nth_at_int() {
    assert_native_parity("x6_nth_int.ken", 6);
}

#[test]
fn monomorphic_color_count_still_builds() {
    assert_native_parity("m0_mono.ken", 0);
}
