//! Scope of native checked-core admission for function-valued Vec motives.

const ADD_ALL: &str = include_str!("fixtures/rt_convoy_motive_gate/add_all.ken");
const ADD_TWO: &str = include_str!("fixtures/rt_convoy_motive_gate/add_two.ken");
const ADD_SWAP: &str = include_str!("fixtures/rt_convoy_motive_gate/add_swap.ken");
const ADD_ALL_VALUE: &str = include_str!("fixtures/rt_convoy_motive_gate/add_all_value.ken");
const ZIP_ADD: &str = include_str!("fixtures/rt_convoy_motive_gate/zip_add.ken");
const ZIP_THREE: &str = include_str!("fixtures/rt_convoy_motive_gate/zip_three.ken");
const BUMP_HEAD: &str = include_str!("fixtures/rt_convoy_motive_gate/bump_head.ken");

fn catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn run_reference(source: &str) -> (i32, Vec<u8>) {
    let dir = tempfile::tempdir().expect("isolated interpreter directory");
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let outcome = ken_cli::run_program(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        &[],
        &[],
        dir.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("reference interpreter runs the same checked source");
    (outcome.exit_status, host.stdout().to_vec())
}

fn native_refusal(source: &str) -> String {
    let dir = tempfile::tempdir().expect("isolated artifact directory");
    let err = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .err()
    .expect("the native build refuses");
    assert_eq!(err.code().as_str(), "E0075", "{err}");
    err.to_string()
}

/// Promise class: transition sentinel. Retire it when the convoy lane lowers
/// an ordinary argument or a second sibling.
/// MEASURED: each native build refuses E0075; every interpreter run except
/// zipAdd exits 0. CLAIMED: the tested recursive function-valued motives outside
/// the equation/one-sibling/free-result shape never reach native emission.
/// THE GAP: the interpreter's open-hole result on zipAdd (F1 in the AC-0
/// ruling) is outside this gate and is not asserted here.
#[test]
fn recursive_function_valued_motives_outside_the_convoy_refuse_at_admission() {
    for (name, source) in [
        ("addAll", ADD_ALL),
        ("addTwo", ADD_TWO),
        ("addSwap", ADD_SWAP),
        ("addAllV", ADD_ALL_VALUE),
        ("zipAdd", ZIP_ADD),
        ("zip3", ZIP_THREE),
    ] {
        if name != "zipAdd" {
            assert_eq!(run_reference(source), (0, Vec::new()), "{name}");
        }
        let refusal = native_refusal(source);
        assert!(
            refusal.contains("unsupported_dependent_motive"),
            "{refusal}"
        );
        assert!(
            refusal.contains(&format!("decl:native-program::{name} ")),
            "{refusal}"
        );
    }
}

/// Promise class: durable invariant. The non-recursive Vec producer keeps
/// native/interpreter parity even though the recursive motive gate narrows.
#[test]
fn non_recursive_function_valued_motive_matches_interpreter() {
    let reference = run_reference(BUMP_HEAD);
    assert_eq!(reference, (0, Vec::new()));
    let dir = tempfile::tempdir().expect("isolated artifact directory");
    let built = ken_cli::build_native_program_with_roots(
        BUMP_HEAD,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap_or_else(|err| panic!("native build failed [{}]: {err}", err.code().as_str()));
    let native = std::process::Command::new(&built.artifact.executable_path)
        .current_dir(dir.path())
        .output()
        .expect("native executable runs");
    assert_eq!(native.status.code(), Some(reference.0), "{native:?}");
    assert_eq!(native.stdout, reference.1, "{native:?}");
    assert!(native.stderr.is_empty(), "{native:?}");
}
