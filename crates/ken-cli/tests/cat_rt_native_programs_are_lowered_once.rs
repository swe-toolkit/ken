//! RT-NATIVE-MOST-PROGRAMS-ARE-LOWERED-TWICE: `ken native-build` lowers an ordinary
//! program once.
//!
//! Lowering refuses scalar lanes to a join that returns no number, and the program is
//! then lowered again with a word for that join. The planner foresees the refusals whose
//! kind the source shows.

#![cfg(target_os = "linux")]

use std::path::Path;

/// One build: how often the program was lowered, and its object.
fn build(program: &'static str) -> (usize, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read_to_string(root.join(program)).unwrap();
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = directory.path().join("artifact");
    let (built, builds) = ken_runtime::with_scalar_join_feedback_attempts(|| {
        ken_cli::build_native_program_with_roots(
            &source,
            ken_cli::SourceFormat::LiterateKen,
            &[root.join("catalog/packages")],
            "lowered-once",
            &artifact,
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    built.unwrap_or_else(|error| panic!("{program} builds: {error}"));
    assert_eq!(builds.len(), 1, "{program}: one build");
    (
        builds[0].attempts,
        std::fs::read(artifact.join("ken-entrypoint.o")).unwrap(),
    )
}

/// Runs `row` on the CLI worker's stated stack of 256 MiB, as `ken native-build` does.
fn on_compiler_stack<T: Send + 'static>(row: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(row)
        .expect("compiler thread")
        .join()
        .expect("the build ends")
}

/// Durable invariant. SOURCE: docs/program/issues/RT-NATIVE-MOST-PROGRAMS-ARE-LOWERED-TWICE.md,
/// AC-1 and AC-2; no spec section states a compiler's cost. MEASURED: the attempts and the
/// object of one build with foresight and of one without. CLAIMED: the planner foresees
/// every refusal of the program and no join that lowering would take as it is. A word too
/// few costs an attempt, a word too many gives another object. THE GAP: three programs;
/// a shape that none of them has can still differ.
///
/// The number without foresight is not the claim. It says that the program needs it.
fn assert_lowered_once_to_the_same_object(program: &'static str) {
    let (attempts, object) = on_compiler_stack(move || build(program));
    assert_eq!(attempts, 1, "{program} is lowered once");
    let (attempts, without) =
        on_compiler_stack(move || ken_runtime::without_join_foresight(|| build(program)));
    assert!(attempts > 1, "{program} has no refusal to foresee");
    assert!(
        object == without,
        "{program}: foresight gives another object"
    );
}

/// Its choices return octets, lists and constructors.
#[test]
fn echo_is_lowered_once() {
    assert_lowered_once_to_the_same_object("examples/echo/echo.ken.md");
}

/// Transition sentinel. BOUNDARY: a refusal that the planner does not foresee. `closing` of
/// `cut` has an arm that appends one chosen list to another, and with that arm the program is
/// lowered a second time. MEASURED: two attempts, and the object of a build without foresight.
/// CLAIMED: the second attempt costs time and nothing else. THE GAP: why this join is not
/// foreseen is not known; the same arm was foreseen while the function stood inside a loop.
/// RETIRES when the planner foresees it: then this row is red, and `cut` belongs to the rows
/// that are lowered once.
#[test]
fn cut_needs_a_second_lowering() {
    let program = "examples/cut/cut.ken.md";
    let (attempts, object) = on_compiler_stack(move || build(program));
    assert_eq!(attempts, 2, "{program} is lowered a second time");
    let (_, without) =
        on_compiler_stack(move || ken_runtime::without_join_foresight(|| build(program)));
    assert!(
        object == without,
        "{program}: foresight gives another object"
    );
}

/// Some of its choices choose a scrutinee, one behind the other, and lowering refuses them
/// for the lanes of the outermost match.
#[test]
fn tr_is_lowered_once() {
    assert_lowered_once_to_the_same_object("examples/tr/tr.ken.md");
}

/// The largest of them: without foresight it is lowered three times. THE GAP: its object
/// is not compared here, because the second build costs minutes.
#[test]
fn head_is_lowered_once() {
    let (attempts, _) = on_compiler_stack(|| build("examples/head/head.ken.md"));
    assert_eq!(attempts, 1, "head is lowered once");
}
