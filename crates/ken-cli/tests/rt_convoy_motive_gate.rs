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

fn native_refusal(source: &str) -> (String, String) {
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
    let written = std::fs::read_dir(dir.path()).expect("read the directory");
    assert_eq!(
        written.count(),
        0,
        "a refused build writes no program: {err}"
    );
    (err.code().as_str().to_string(), err.to_string())
}

/// Promise class: transition sentinel. It retires with
/// `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION`.
/// MEASURED: each native build refuses with the listed code and cause, and writes
/// nothing; every interpreter run except zipAdd exits 0. CLAIMED: a recursive
/// function that takes an argument after its match is never called with more
/// arguments than its native form has. The motives are no reason to refuse it.
/// THE GAP: the interpreter's open-hole result on zipAdd (F1 in the AC-0
/// ruling) is outside this gate and is not asserted here.
#[test]
fn recursive_functions_that_answer_a_function_are_refused() {
    let fewer = ("N0003", "closure expects 2 args");
    for (name, source, (code, cause)) in [
        ("addAll", ADD_ALL, fewer),
        ("addTwo", ADD_TWO, fewer),
        ("addSwap", ADD_SWAP, fewer),
        ("addAllV", ADD_ALL_VALUE, fewer),
        ("zipAdd", ZIP_ADD, ("N0001", "callee is not a closure")),
    ] {
        if name != "zipAdd" {
            assert_eq!(run_reference(source), (0, Vec::new()), "{name}");
        }
        let refusal = native_refusal(source);
        assert_eq!(refusal.0, code, "{name}: {}", refusal.1);
        assert!(refusal.1.contains(cause), "{name}: {}", refusal.1);
    }
}

/// Promise class: durable invariant. A function that takes all its arguments in front of
/// its match keeps native/interpreter parity: one that isn't recursive, and one that is
/// and matches on three vectors in turn.
#[test]
fn a_function_with_its_arguments_in_front_of_its_match_matches_the_interpreter() {
    for (name, source) in [("bumpHead", BUMP_HEAD), ("zip3", ZIP_THREE)] {
        let reference = run_reference(source);
        assert_eq!(reference, (0, Vec::new()));
        let dir = tempfile::tempdir().expect("isolated artifact directory");
        let built = ken_cli::build_native_program_with_roots(
            source,
            ken_cli::SourceFormat::Ken,
            &catalog_roots(),
            "native-program",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
        .unwrap_or_else(|err| {
            panic!(
                "{name}: native build failed [{}]: {err}",
                err.code().as_str()
            )
        });
        let native = std::process::Command::new(&built.artifact.executable_path)
            .current_dir(dir.path())
            .output()
            .expect("native executable runs");
        assert_eq!(
            native.status.code(),
            Some(reference.0),
            "{name}: {native:?}"
        );
        assert_eq!(native.stdout, reference.1, "{name}: {native:?}");
        assert!(native.stderr.is_empty(), "{name}: {native:?}");
    }
}
