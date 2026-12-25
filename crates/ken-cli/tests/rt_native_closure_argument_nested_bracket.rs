//! A recursive function with a static function parameter opens one resource
//! inside another, and the program still builds natively.
//!
//! Such a function is specialized per closure it receives, and a closure in it
//! that uses the parameter is lifted into a worker, which receives the
//! parameter's captured words. The inner bracket's continuation call is planned
//! in that worker and emitted in the copy of its body that the outer bracket
//! enters. Every matching row compares the artifact with the interpreter.
//!
//! Two places read the captured words out of a transported environment: the
//! checked-IH application and the composed return. **Both are emitted here and
//! neither is executed**, by these programs or by any found while this was
//! written, with or without a function parameter. A matching exit status is
//! therefore no evidence for the order of those words. The order is pinned at
//! compile time, by the refusals in `a_misplaced_captured_word_fails_the_build`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use ken_runtime::{
    CheckedIhDirectApplicationMutation, StaticRunWordMutation as Mutation,
    StaticRunWordObservations, StaticRunWordSite as Site,
};
use std::path::{Path, PathBuf};

/// The file every program opens, and what it holds.
const PAYLOAD: (&str, &[u8]) = ("payload", b"payload");

fn catalog_roots() -> [PathBuf; 1] {
    [Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_closure_argument_nested_bracket")
        .join(name)
}

fn directory_with_payload() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("isolated directory");
    std::fs::write(dir.path().join(PAYLOAD.0), PAYLOAD.1).expect("write the payload");
    dir
}

fn build(name: &str, output: &Path) -> Result<PathBuf, String> {
    let source = std::fs::read_to_string(fixture(name)).expect("read the program");
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    profile.invocation.nodes = 4096;
    ken_cli::build_native_program_with_roots(
        &source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        output,
        profile,
    )
    .map(|built| built.artifact.executable_path)
    .map_err(|error| error.to_string())
}

fn exit_status(mut command: std::process::Command, argument: Option<&str>) -> i32 {
    let dir = directory_with_payload();
    let run = command
        .args(argument)
        .current_dir(dir.path())
        .output()
        .expect("the program runs");
    assert!(run.stdout.is_empty() && run.stderr.is_empty(), "{run:?}");
    run.status.code().expect("exit status")
}

fn reference(name: &str, argument: Option<&str>) -> i32 {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(fixture(name)).arg("--");
    exit_status(command, argument)
}

/// Each `(argument, status)` holds in the interpreter and in the artifact.
/// Returns what the readers of captured words did during the build.
fn assert_matches(name: &str, runs: &[(Option<&str>, i32)]) -> StaticRunWordObservations {
    let output = tempfile::tempdir().expect("isolated artifact directory");
    let (built, observed) =
        ken_runtime::with_static_run_word_mutation(Mutation::Exact, || build(name, output.path()));
    let executable = built.expect("the program builds");
    for &(argument, status) in runs {
        assert_eq!(
            reference(name, argument),
            status,
            "interpreter, {argument:?}"
        );
        let command = std::process::Command::new(&executable);
        assert_eq!(
            exit_status(command, argument),
            status,
            "native, {argument:?}"
        );
    }
    observed
}

/// The build reads captured words at `site` and nowhere else.
fn assert_reads_only_at(observed: &StaticRunWordObservations, site: Site) {
    assert!(!observed.reads.is_empty(), "no captured word was read");
    assert!(
        observed
            .reads
            .iter()
            .all(|(read, words)| *read == site && *words > 0),
        "{observed:?}"
    );
}

/// Promise class: durable invariant, with the emitted site as a transition
/// sentinel for the two routes the module comment names. MEASURED: the artifact
/// exits as the interpreter does, and the build assembles the parameter's
/// captured words at a composed return. CLAIMED: the inner bracket's answer
/// reaches the copy of the worker that the outer bracket enters. THE GAP: the
/// composed return is emitted and not executed.
#[test]
fn the_answer_of_an_inner_bracket_returns_to_the_outer_one() {
    let observed = assert_matches("answer_from_read.ken", &[(None, 16)]);
    assert_reads_only_at(&observed, Site::ComposedReturn);
}

/// Promise class: durable invariant. MEASURED: as in the first row, but the
/// outer bracket is settled in an inner bind and the recursive call is in an
/// outer one. CLAIMED: the nest keeps its placement when erasure moves the
/// outer step into the inner bind (RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET).
/// Without either repair the build is refused. THE GAP: one shape, with the
/// left-nested bind around the nest and not inside it.
#[test]
fn a_nest_settled_in_an_inner_bind_reaches_the_outer_step() {
    assert_matches("settled_in_an_inner_bind.ken", &[(None, 16)]);
}

/// As above, for an inner body that performs a second read before it answers.
#[test]
fn an_inner_body_that_reads_twice_returns_to_the_outer_bracket() {
    let observed = assert_matches("second_read.ken", &[(None, 16)]);
    assert_reads_only_at(&observed, Site::ComposedReturn);
}

/// Promise class: durable invariant. MEASURED: one program passes two different
/// closures, chosen by its arguments, and each choice exits with its own
/// closure's answer. CLAIMED: each specialization's inner bracket has the outer
/// bracket of the same specialization as its parent. THE GAP: two closures of
/// one type.
#[test]
fn two_closures_each_keep_their_own_nest() {
    let observed = assert_matches("two_functions.ken", &[(Some("x"), 16), (None, 9)]);
    assert_reads_only_at(&observed, Site::ComposedReturn);
}

/// Promise class: durable invariant. MEASURED: the function captured two
/// numbers and is applied both inside the inner bracket and after it, once when
/// the inner bracket succeeds and once when it cannot be opened. CLAIMED: the
/// parameter is available on both sides of the inner bracket. THE GAP: the two
/// numbers exchanged would give other answers, but these runs read them from
/// the worker's own frame, not from the transported environment.
#[test]
fn the_parameter_is_applied_after_the_inner_bracket() {
    let observed = assert_matches("two_captured_words.ken", &[(None, 72)]);
    assert_reads_only_at(&observed, Site::ComposedReturn);
    assert_matches("inner_bracket_cannot_open.ken", &[(None, 87)]);
}

/// Promise class: durable invariant, with the emitted site as a transition
/// sentinel. MEASURED: a source file, a sink file and a buffer are nested, the
/// body reads and then writes, and the artifact exits as the interpreter does.
/// The build assembles the captured words at a checked-IH application. CLAIMED:
/// a response in the nest calls the functions of its own specialization. THE
/// GAP: the application is emitted and not executed.
#[test]
fn a_copy_through_a_buffer_in_two_open_files_builds() {
    let observed = assert_matches("copy_through_buffer.ken", &[(None, 98)]);
    assert_reads_only_at(&observed, Site::Application);
}

/// Promise class: durable invariant. MEASURED: the nest sits in a closure that
/// is itself passed to a recursive function. CLAIMED: a worker is the one owner
/// of its bracket's response stage. THE GAP: no program found gives one stage
/// two workers of one specialization, which is refused by name.
#[test]
fn a_nest_inside_a_passed_closure_builds() {
    assert_matches("nest_in_closure.ken", &[(None, 13)]);
}

/// Promise class: durable invariant. MEASURED: a recursive function opens one
/// buffer after another, with one closure and with two, and each run exits as
/// the interpreter does. CLAIMED: the first buffer's answer resumes the code
/// that opens the second one with the words of its own specialization. With two
/// closures the two relays of that answer meet at one seat and need different
/// entry inputs. THE GAP: two relays at a seat, each with its own worker.
#[test]
fn two_buffers_in_sequence_resume_in_their_own_specialization() {
    assert_matches("two_buffers_in_sequence.ken", &[(None, 22)]);
    assert_matches(
        "two_buffers_two_functions.ken",
        &[(Some("abcd"), 22), (None, 9)],
    );
    assert_matches(
        "two_buffers_two_functions_capture.ken",
        &[(Some("abcd"), 27), (None, 9)],
    );
}

/// Promise class: durable invariant. MEASURED: the nest sits in a closure that
/// is itself passed on, under two different closures, and each run exits as
/// the interpreter does. CLAIMED: a response of one specialization is admitted
/// and performed by that specialization, although both share its place in the
/// source. THE GAP: two closures of one type.
#[test]
fn a_nest_inside_a_passed_closure_builds_for_two_functions() {
    assert_matches(
        "nest_in_closure_two_functions.ken",
        &[(Some("x"), 13), (None, 9)],
    );
}

fn refused_under(name: &str, mutation: Mutation) -> String {
    let output = tempfile::tempdir().expect("isolated artifact directory");
    let (built, observed) =
        ken_runtime::with_static_run_word_mutation(mutation, || build(name, output.path()));
    assert!(observed.applied > 0, "{mutation:?} changed nothing");
    built.expect_err("a misplaced word must fail the build")
}

/// Promise class: durable invariant. MEASURED: at each reader, exchanging the
/// identities of two captured words fails the build; so does moving a word's
/// entry slot in the destination to its neighbour of the same kind, to a slot
/// of another kind, or past the frame. CLAIMED: each word is read from the
/// position the environment holds it at. THE GAP: the mutations act on the
/// planned position, not on the emitted load.
#[test]
fn a_misplaced_captured_word_fails_the_build() {
    let words = "two_captured_words.ken";
    let copy = "copy_through_buffer.ken";
    const POSITION: &str =
        "a static argument run word disagrees with its captured environment's position";
    const SLOT: &str = "a transported static run word's entry slot is not that word's slot in \
                        the destination's worker frame";
    for (source, mutation, text) in [
        (words, Mutation::SwapAt(Site::ComposedReturn), POSITION),
        (copy, Mutation::SwapAt(Site::Application), POSITION),
        (words, Mutation::MoveTransportSlot(1), SLOT),
        (words, Mutation::MoveTransportSlot(-7), SLOT),
        (words, Mutation::MoveTransportSlot(1000), SLOT),
    ] {
        let refusal = refused_under(source, mutation);
        assert!(refusal.contains(text), "{mutation:?}: {refusal}");
    }
}

/// Promise class: durable invariant. MEASURED: the application's existing
/// control, which exchanges two operands after they were read, is refused with
/// captured words present. CLAIMED: the whole capture run is compared with the
/// environment record, captured words included. THE GAP: the first two operands.
#[test]
fn exchanged_operands_of_an_application_fail_the_build() {
    let output = tempfile::tempdir().expect("isolated artifact directory");
    let (built, _, applications) = ken_runtime::with_checked_ih_direct_application_mutation(
        CheckedIhDirectApplicationMutation::PermuteCaptures,
        || build("copy_through_buffer.ken", output.path()),
    );
    assert!(applications > 0, "the control reached no application");
    let refusal = built.expect_err("exchanged operands must fail the build");
    assert!(
        refusal.contains("independently assembled WorkerCapture suffix is"),
        "{refusal}"
    );
}
