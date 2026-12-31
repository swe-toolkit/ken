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
//! checked-IH application and the composed return. A program reaches them only
//! if the step inside the nest is not performed where it stands: here, a read
//! beside a bracket in one choice, or a bracket after a checked step. **Both are emitted here and neither is
//! executed**, by these programs or by any found while this was written, with
//! or without a function parameter. A matching exit status is
//! therefore no evidence for the order of those words. The order is pinned at
//! compile time, by the refusals in `a_misplaced_captured_word_fails_the_build`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use ken_runtime::{
    CheckedIhDirectApplicationMutation, ResultContractLayerMutation,
    StaticRunWordMutation as Mutation, StaticRunWordObservations, StaticRunWordSite as Site,
};
use std::path::{Path, PathBuf};

/// The file every program opens, and what it holds.
const PAYLOAD: (&str, &[u8]) = ("payload", b"payload");

fn catalog_roots() -> [PathBuf; 1] {
    [Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

/// The source text of a program.
fn program(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_closure_argument_nested_bracket")
        .join(name);
    std::fs::read_to_string(path).expect("read the program")
}

/// The program with each read at an offset that is known only at run time, and
/// is zero. `readAt` checks such an offset first, so the read is a choice
/// between a step and an answer, and is performed where it stands.
fn at_a_run_time_offset(name: &str) -> String {
    let literal = program(name);
    let offset = "(sub_int (uint8_to_int acc) (uint8_to_int acc))";
    let computed = literal
        .replace("(0 : Int) b", &format!("{offset} b"))
        .replace("(0 : Int)\n", &format!("{offset}\n"));
    assert_ne!(computed, literal, "{name} reads at a literal offset");
    computed
}

/// The program with each read in one arm of a choice whose other arm, which no
/// run takes, opens a buffer. A choice with a bracket in it is not performed
/// where it stands. The answer goes through the function's workers, and the
/// build reads captured words there.
fn beside_a_bracket(name: &str) -> String {
    let mut computed = at_a_run_time_offset(name);
    let read = "(readAt FullAccess file (sub_int (uint8_to_int acc) (uint8_to_int acc)) buffer \
                (MkBufferWindow (0 : Int) (5 : Int)))";
    for buffer in ["buffer", "b1"] {
        let read = read.replace("buffer (Mk", &format!("{buffer} (Mk"));
        computed = computed.replace(
            &read,
            &format!(
                "(match leq_int (uint8_to_int acc) (200 : Int) {{
                      True ↦ {read};
                      False ↦
                        host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit UInt8)) RP
                          (withBuffer FullAccess Unit UInt8 (8 : Int)
                            (λ_. host_pure FullAccess B (ok (1 : UInt8))))
                          (λ_. host_pure FullAccess RP
                            (Ok ResourceError ReadProgress ReadProgress.ReadEof))
                    }})"
            ),
        );
    }
    assert!(computed.contains("leq_int"), "{name} reads into its buffer");
    computed
}

fn directory_with_payload() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("isolated directory");
    std::fs::write(dir.path().join(PAYLOAD.0), PAYLOAD.1).expect("write the payload");
    dir
}

fn build(source: &str, output: &Path) -> Result<PathBuf, String> {
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    profile.invocation.nodes = 4096;
    ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        output,
        profile,
    )
    .map(|built| built.artifact.executable_path)
    .map_err(|error| error.to_string())
}

/// The exit status of a run that must print `stdout`.
fn exit_status(mut command: std::process::Command, argument: Option<&str>, stdout: &str) -> i32 {
    let dir = directory_with_payload();
    let run = command
        .args(argument)
        .current_dir(dir.path())
        .output()
        .expect("the program runs");
    assert!(
        run.stdout == stdout.as_bytes() && run.stderr.is_empty(),
        "{run:?}"
    );
    run.status.code().expect("exit status")
}

fn reference(source: &str, argument: Option<&str>, stdout: &str) -> i32 {
    // Inside the package, so that the interpreter finds the catalog.
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("source directory");
    let path = dir.path().join("program.ken");
    std::fs::write(&path, source).expect("write the program");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(path).arg("--");
    exit_status(command, argument, stdout)
}

/// Each `(argument, status)` holds in the interpreter and in the artifact.
/// Returns what the readers of captured words did during the build.
fn assert_matches(source: &str, runs: &[(Option<&str>, i32)]) -> StaticRunWordObservations {
    assert_matches_printing(source, "", runs)
}

/// As `assert_matches`, for a program that prints `stdout` in each run.
fn assert_matches_printing(
    source: &str,
    stdout: &str,
    runs: &[(Option<&str>, i32)],
) -> StaticRunWordObservations {
    let output = tempfile::tempdir().expect("isolated artifact directory");
    let (built, observed) = ken_runtime::with_static_run_word_mutation(Mutation::Exact, || {
        build(source, output.path())
    });
    let executable = built.expect("the program builds");
    for &(argument, status) in runs {
        assert_eq!(
            reference(source, argument, stdout),
            status,
            "interpreter, {argument:?}"
        );
        let command = std::process::Command::new(&executable);
        assert_eq!(
            exit_status(command, argument, stdout),
            status,
            "native, {argument:?}"
        );
    }
    observed
}

/// Compares the program as it stands, at a run-time offset, and with the read
/// beside a bracket. In the last form the build reads captured words. Returns
/// where: at a composed return or at an application, which also depends on what
/// else the compiler inlines.
fn assert_matches_at_each_route(
    name: &str,
    runs: &[(Option<&str>, i32)],
) -> StaticRunWordObservations {
    assert_matches(&program(name), runs);
    assert_matches(&at_a_run_time_offset(name), runs);
    let observed = assert_matches(&beside_a_bracket(name), runs);
    assert!(
        !observed.reads.is_empty(),
        "{name}: no captured word was read"
    );
    assert!(
        observed.reads.iter().all(|(_, words)| *words > 0),
        "{name}: {observed:?}"
    );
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
/// exits as the interpreter does, with the read at a literal offset, at a
/// run-time one, and beside a bracket. In the last form the build assembles the
/// parameter's captured words at a composed return. CLAIMED: the inner bracket's answer
/// reaches the copy of the worker that the outer bracket enters. THE GAP: the
/// composed return is emitted and not executed.
#[test]
fn the_answer_of_an_inner_bracket_returns_to_the_outer_one() {
    let observed = assert_matches_at_each_route("answer_from_read.ken", &[(None, 16)]);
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
    assert_matches(&program("settled_in_an_inner_bind.ken"), &[(None, 16)]);
}

/// As the first row, for an inner body that performs a second read before it
/// answers.
#[test]
fn an_inner_body_that_reads_twice_returns_to_the_outer_bracket() {
    assert_matches_at_each_route("second_read.ken", &[(None, 16)]);
}

/// Promise class: durable invariant. MEASURED: one program passes two different
/// closures, chosen by its arguments, and each choice exits with its own
/// closure's answer. CLAIMED: each specialization's inner bracket has the outer
/// bracket of the same specialization as its parent. THE GAP: two closures of
/// one type.
#[test]
fn two_closures_each_keep_their_own_nest() {
    assert_matches_at_each_route("two_functions.ken", &[(Some("x"), 16), (None, 9)]);
}

/// Promise class: durable invariant. MEASURED: the function captured two
/// numbers and is applied both inside the inner bracket and after it, once when
/// the inner bracket succeeds and once when it cannot be opened. CLAIMED: the
/// parameter is available on both sides of the inner bracket. THE GAP: the two
/// numbers exchanged would give other answers, but these runs read them from
/// the worker's own frame, not from the transported environment.
#[test]
fn the_parameter_is_applied_after_the_inner_bracket() {
    let observed = assert_matches_at_each_route("two_captured_words.ken", &[(None, 72)]);
    assert_reads_only_at(&observed, Site::ComposedReturn);
    assert_matches(&program("inner_bracket_cannot_open.ken"), &[(None, 87)]);
}

/// The inner bracket opens after a step whose answer is checked, so it is not
/// performed where it stands.
const AFTER_A_CHECKED_STEP: &str = "inner_bracket_after_a_checked_step.ken";

/// Promise class: durable invariant, with the emitted site as a transition
/// sentinel. MEASURED: the artifact exits as the interpreter does, and the build
/// assembles the captured words at a checked-IH application. CLAIMED: the inner
/// bracket's answer calls the functions of its own specialization. THE GAP: the
/// application is emitted and not executed.
#[test]
fn an_inner_bracket_after_a_checked_step_returns_to_the_outer_one() {
    let observed = assert_matches(&program(AFTER_A_CHECKED_STEP), &[(None, 72)]);
    assert_reads_only_at(&observed, Site::Application);
}

/// Promise class: durable invariant. MEASURED: a source file, a sink file and a
/// buffer are nested, the body reads and then writes, and the artifact exits as
/// the interpreter does. CLAIMED: a response in the nest calls the functions of
/// its own specialization. THE GAP: both steps are performed where they stand,
/// so no captured word is read at an application here.
#[test]
fn a_copy_through_a_buffer_in_two_open_files_builds() {
    assert_matches(&program("copy_through_buffer.ken"), &[(None, 98)]);
}

/// Promise class: durable invariant. MEASURED: the nest sits in a closure that
/// is itself passed to a recursive function. CLAIMED: a worker is the one owner
/// of its bracket's response stage. THE GAP: no program found gives one stage
/// two workers of one specialization, which is refused by name.
#[test]
fn a_nest_inside_a_passed_closure_builds() {
    assert_matches(&program("nest_in_closure.ken"), &[(None, 13)]);
}

/// Promise class: durable invariant. MEASURED: a recursive function opens one
/// buffer after another, with one closure and with two, and each run exits as
/// the interpreter does. CLAIMED: the first buffer's answer resumes the code
/// that opens the second one with the words of its own specialization. With two
/// closures the two relays of that answer meet at one seat and need different
/// entry inputs. THE GAP: two relays at a seat, each with its own worker.
#[test]
fn two_buffers_in_sequence_resume_in_their_own_specialization() {
    assert_matches(&program("two_buffers_in_sequence.ken"), &[(None, 22)]);
    assert_matches(
        &program("two_buffers_two_functions.ken"),
        &[(Some("abcd"), 22), (None, 9)],
    );
    assert_matches(
        &program("two_buffers_two_functions_capture.ken"),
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
        &program("nest_in_closure_two_functions.ken"),
        &[(Some("x"), 13), (None, 9)],
    );
}

/// Promise class: durable invariant. MEASURED: the inner body makes one host
/// call directly, with no choice around it, and answers: a console write, a
/// clock read, and a write under two different closures. Each artifact prints
/// and exits as the interpreter does. CLAIMED: the code after that call is
/// compiled as a worker of the function's specialization, and the context that
/// calls the worker returns the constructor that the worker proves. THE GAP: a
/// worker that takes its answer from another call proves none.
#[test]
fn an_inner_body_with_one_direct_host_call_answers_the_outer_bracket() {
    assert_matches_printing(&program("direct_console_write.ken"), "xx", &[(None, 16)]);
    assert_matches(&program("direct_clock_read.ken"), &[(None, 16)]);
    assert_matches_printing(
        &program("direct_console_write_two_functions.ken"),
        "xx",
        &[(Some("x"), 16), (None, 10)],
    );
}

/// Promise class: durable invariant. MEASURED: with the constructors that
/// workers prove hidden from the closing check of the generated-Result proof
/// graph, the programs of the row above are refused, and the refusal names the
/// worker. CLAIMED: the check refuses a Result whose certificate is missing,
/// and takes nothing on trust from the plan. THE GAP: the certificate is
/// hidden, not wrong; the unit rows beside the check decide when a worker
/// proves a constructor.
#[test]
fn a_result_without_its_workers_constructor_is_refused() {
    for name in [
        "direct_console_write.ken",
        "direct_clock_read.ken",
        "direct_console_write_two_functions.ken",
    ] {
        let output = tempfile::tempdir().expect("isolated artifact directory");
        let (built, hidden) = ken_runtime::with_result_contract_layer_mutation(
            ResultContractLayerMutation::ForgetWorkerConstructor,
            || build(&program(name), output.path()),
        );
        assert!(hidden > 0, "{name}: no worker's constructor was read");
        let refusal = built.expect_err("a missing certificate must fail the build");
        for text in [
            "the finished generated-Result proof graph is not closed",
            "called capturing workers=[(",
        ] {
            assert!(refusal.contains(text), "{name}: {refusal}");
        }
    }
}

fn refused_under(source: &str, mutation: Mutation) -> String {
    let output = tempfile::tempdir().expect("isolated artifact directory");
    let (built, observed) =
        ken_runtime::with_static_run_word_mutation(mutation, || build(source, output.path()));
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
    let words = &beside_a_bracket("two_captured_words.ken");
    let checked = &program(AFTER_A_CHECKED_STEP);
    const POSITION: &str =
        "a static argument run word disagrees with its captured environment's position";
    const SLOT: &str = "a transported static run word's entry slot is not that word's slot in \
                        the destination's worker frame";
    for (source, mutation, text) in [
        (words, Mutation::SwapAt(Site::ComposedReturn), POSITION),
        (checked, Mutation::SwapAt(Site::Application), POSITION),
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
        || build(&program(AFTER_A_CHECKED_STEP), output.path()),
    );
    assert!(applications > 0, "the control reached no application");
    let refusal = built.expect_err("exchanged operands must fail the build");
    assert!(
        refusal.contains("independently assembled WorkerCapture suffix is"),
        "{refusal}"
    );
}
