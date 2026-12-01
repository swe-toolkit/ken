//! Native/reference parity for encoding a carried String and literal controls.

fn assert_parity(source: &str) {
    let roots =
        [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let cwd = tempfile::tempdir().expect("isolated interpreter directory");
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let reference = ken_cli::run_program(
        source,
        ken_cli::SourceFormat::Ken,
        &roots,
        &[],
        &[],
        cwd.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("reference interpreter runs the same checked source");
    assert_eq!((reference.exit_status, host.stdout()), (0, &b"seven\n"[..]));

    let dir = tempfile::tempdir().expect("isolated artifact directory");
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &roots,
        "native-program",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap_or_else(|err| panic!("native build failed [{}]: {err}", err.code().as_str()));
    let native = std::process::Command::new(&built.artifact.executable_path)
        .current_dir(dir.path())
        .output()
        .expect("native executable runs");
    assert_eq!(
        native.status.code(),
        Some(reference.exit_status),
        "{native:?}"
    );
    assert_eq!(native.stdout, host.stdout(), "{native:?}");
    assert!(native.stderr.is_empty(), "{native:?}");
}

/// Promise class: durable invariant. The head selected from a recursive
/// result is encoded to the same bytes on both lanes.
#[test]
fn carried_string_head_matches_interpreter() {
    assert_parity(include_str!("fixtures/rt_carried_bytes/x4.ken"));
}

/// Promise class: durable invariant. A recursive tail does not change the
/// literal head's bytes; this is a control, not a carried String witness.
#[test]
fn literal_head_over_recursive_tail_matches_interpreter() {
    assert_parity(include_str!("fixtures/rt_carried_bytes/x1.ken"));
}

/// Promise class: durable invariant. The literal fold agrees with the
/// interpreter independently of recursive calls.
#[test]
fn literal_list_matches_interpreter() {
    assert_parity(include_str!("fixtures/rt_carried_bytes/x2.ken"));
}
