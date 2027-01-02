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

/// Promise class: transition sentinel. It retires when an argument behind a match on a
/// second vector goes into the arms of that match. MEASURED: the interpreter exits 0, and
/// the native build refuses with this code and cause and writes nothing. CLAIMED: no
/// function is made an answer of the inner match. The same function with its last argument
/// in front of both matches builds. THE GAP: one program.
#[test]
fn a_recursion_that_answers_a_function_behind_a_second_vector_is_refused() {
    assert_eq!(run_reference(ZIP_ADD), (0, Vec::new()));
    let (code, text) = native_refusal(ZIP_ADD);
    assert_eq!(code, "N0001", "{text}");
    assert!(
        text.contains("a closure cannot cross the boundary"),
        "{text}"
    );
}

/// Promise class: durable invariant (`spec/40-runtime/42-evaluation.md` section 2). A
/// recursive function that takes one or two arguments behind its match keeps
/// native/interpreter parity: as it stands, with the two exchanged in the recursive call,
/// and with what the recursive call answers bound in front of the last argument.
#[test]
fn a_recursive_function_with_arguments_behind_its_match_matches_the_interpreter() {
    matches_the_interpreter(&[
        ("addAll", ADD_ALL),
        ("addTwo", ADD_TWO),
        ("addSwap", ADD_SWAP),
        ("addAllV", ADD_ALL_VALUE),
    ]);
}

/// Promise class: durable invariant. A function that takes all its arguments in front of
/// its match keeps native/interpreter parity: one that isn't recursive, and one that is
/// and matches on three vectors in turn.
#[test]
fn a_function_with_its_arguments_in_front_of_its_match_matches_the_interpreter() {
    matches_the_interpreter(&[("bumpHead", BUMP_HEAD), ("zip3", ZIP_THREE)]);
}

fn matches_the_interpreter(programs: &[(&str, &str)]) {
    for (name, source) in programs {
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
