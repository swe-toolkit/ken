//! Recursive declaration calls with planner-known lexical arguments.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Files a fixture opens at run time, staged into its working directory by
/// file name: (fixture, path under `tests/fixtures`).
const FIXTURE_INPUTS: &[(&str, &str)] = &[
    (
        "r25_flow_bracket_read_continuation.ken",
        "native_recursive_marker_two_arm/px11-payload.bin",
    ),
    (
        "r36_flow_bracket_chosen_read_continuation.ken",
        "native_recursive_marker_two_arm/px11-payload.bin",
    ),
    (
        "r33_flow_member_from_an_outer_scope_reads.ken",
        "native_recursive_marker_two_arm/px11-payload.bin",
    ),
];

fn stage_inputs(fixture: &str, root: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for (_, input) in FIXTURE_INPUTS.iter().filter(|(name, _)| *name == fixture) {
        let input = fixtures.join(input);
        fs::copy(&input, root.join(input.file_name().unwrap())).unwrap();
    }
}

fn check_row(fixture: &str, expected: i32, refusal: Option<&str>) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_static_closure")
        .join(fixture);
    check_source(&source, fixture, expected, refusal);
}

fn check_source(source: &Path, fixture: &str, expected: i32, refusal: Option<&str>) {
    check_source_with(source, fixture, &[(&["abc"], expected)], refusal);
}

/// One build of `source`, run once for each list of arguments with the exit
/// status `ken run` gives for the same list.
fn check_source_with(
    source: &Path,
    fixture: &str,
    runs: &[(&[&str], i32)],
    refusal: Option<&str>,
) {
    let root = tempfile::tempdir().unwrap();
    stage_inputs(fixture, root.path());
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let ken = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
        cmd.current_dir(root.path()).env_remove("RUST_MIN_STACK");
        cmd
    };
    let assert_reference = |interpreted: &Output, expected: i32| {
        assert_eq!(
            interpreted.status.code(),
            Some(expected),
            "{fixture}: {interpreted:?}"
        );
        assert!(
            interpreted.stdout.is_empty() && interpreted.stderr.is_empty(),
            "{fixture}: {interpreted:?}"
        );
    };
    let references = runs
        .iter()
        .map(|&(arguments, expected)| {
            let interpreted = ken()
                .arg("run")
                .arg(source)
                .arg("--")
                .args(arguments)
                .output()
                .unwrap();
            assert_reference(&interpreted, expected);
            (arguments, interpreted)
        })
        .collect::<Vec<_>>();
    let built = ken()
        .arg("native-build")
        .arg(source)
        .arg(build.path())
        .arg(profile)
        .output()
        .unwrap();
    let stderr = String::from_utf8(built.stderr).unwrap();
    if let Some(refusal) = refusal {
        assert_eq!(built.status.code(), Some(1), "{fixture}: {stderr}");
        // The first native error line. A test-support build of the planner
        // prints a diagnostic record before a refusal raised in lowering.
        assert_eq!(
            stderr
                .lines()
                .find(|line| line.starts_with("error["))
                .and_then(|line| line.split_once("unsupported runtime-IR lowering: ")),
            Some((
                "error[N0001]: ken native-build: ObjectEmission/checked_process_object: ",
                refusal
            )),
            "{fixture}: {stderr}"
        );
        assert!(
            built.stdout.is_empty(),
            "{fixture}: unexpected artifact path"
        );
        assert_eq!(
            fs::read_dir(build.path()).unwrap().count(),
            0,
            "{fixture}: output directory is not empty"
        );
        return;
    }
    assert_eq!(built.status.code(), Some(0), "{fixture}: {stderr}");
    let executable = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(
        executable.starts_with(build.path()) && executable.is_file(),
        "{fixture}: {executable:?}"
    );
    for (arguments, interpreted) in references {
        let native = Command::new(&executable)
            .current_dir(root.path())
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            native.status.code(),
            interpreted.status.code(),
            "{fixture} {arguments:?}: {native:?}"
        );
        assert_eq!(native.stdout, interpreted.stdout, "{fixture} {arguments:?}: stdout");
        assert_eq!(native.stderr, interpreted.stderr, "{fixture} {arguments:?}: stderr");
    }
}

/// Build `fixture` with the test-support arm marker and run it. Each executed
/// arm of a closure-argument flow select writes `<depth><arm>` to stderr,
/// where depth counts the lexical closures between the application and its
/// declaration and arm is the member's label. Returns (depth, arm) in
/// execution order. The exit status must still be `expected`.
fn flow_arm_trace(fixture: &str, expected: i32) -> Vec<(u8, u8)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_static_closure")
        .join(fixture);
    let root = tempfile::tempdir().unwrap();
    stage_inputs(fixture, root.path());
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root.path())
        .env_remove("RUST_MIN_STACK")
        .env("KEN_SPENT_FLOW_ARM_MARKER", "1")
        .arg("native-build")
        .arg(&source)
        .arg(build.path())
        .arg(&profile)
        .output()
        .unwrap();
    assert_eq!(built.status.code(), Some(0), "{fixture}: {built:?}");
    let executable = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    let native = Command::new(executable)
        .current_dir(root.path())
        .arg("abc")
        .output()
        .unwrap();
    assert_eq!(
        native.status.code(),
        Some(expected),
        "{fixture}: {native:?}"
    );
    assert!(native.stdout.is_empty(), "{fixture}: {native:?}");
    String::from_utf8(native.stderr)
        .unwrap()
        .lines()
        .map(|line| match line.as_bytes() {
            [depth @ b'0'..=b'9', arm @ b'a'..=b'z'] => (depth - b'0', arm - b'a'),
            _ => panic!("{fixture}: unexpected marker line {line:?}"),
        })
        .collect()
}

/// The chained member's arm runs on every step but the last, and the arrival
/// member's arm runs exactly once, last: the arrival is the one member that
/// does not apply the flow formal again.
fn assert_chain_then_arrival(fixture: &str, trace: &[(u8, u8)]) {
    let (last, chained) = trace.split_last().expect("at least one arm ran");
    let chained_label = chained.first().expect("a chained arm ran").1;
    assert!(
        chained.iter().all(|&(_, arm)| arm == chained_label) && last.1 != chained_label,
        "{fixture}: arms {trace:?}"
    );
}

// Durable parity: status and both output streams agree on the same input.
// The exit literals discriminate the fixture branches, not ABI constants.
#[test]
fn c8_let_bound_closure_survives_self_forwarding() {
    check_row("c8_pure.ken", 4, None);
}

#[test]
fn c9_nonrecursive_closure_still_builds() {
    check_row("c9_pure_nonrec.ken", 5, None);
}

#[test]
fn r10_closure_keeps_its_captured_argument() {
    check_row("r10_capture.ken", 5, None);
}

#[test]
fn r11_distinct_lambda_sites_keep_distinct_bodies() {
    check_row("r11_twosites.ken", 9, None);
}

#[test]
fn r12_mutual_recursion_through_a_carried_capture() {
    check_row("r12_mutual.ken", 5, None);
}

// Durable parity. K (formal 2) is replaced at the self-call by a closure that
// captures K and applies it: a closed two-member flow. The direct application
// `k n` and the depth-1 capture application `k (add_int m 1)` both dispatch
// through the labelled select; the chained arm runs twice, the arrival once.
#[test]
fn r13_replaced_self_argument_flows_through_the_labelled_select() {
    check_row("r13_nonstatic.ken", 6, None);
    let trace = flow_arm_trace("r13_nonstatic.ken", 6);
    assert_eq!(
        trace.iter().map(|&(depth, _)| depth).collect::<Vec<_>>(),
        [0, 1, 1],
        "r13: {trace:?}"
    );
    assert_chain_then_arrival("r13", &trace);
}

// Durable parity. The flow member is the closure that makes the inner
// self-call itself, passing K unchanged through its capture slot: the member
// shape of readRange's `spent`. Every application is the direct `k n`.
#[test]
fn r20_flow_inner_self_call_matches_interpreter() {
    check_row("r20_flow_inner_self_call.ken", 7, None);
    let trace = flow_arm_trace("r20_flow_inner_self_call.ken", 7);
    assert_eq!(
        trace.iter().map(|&(depth, _)| depth).collect::<Vec<_>>(),
        [0, 0, 0, 0],
        "r20: {trace:?}"
    );
    assert_chain_then_arrival("r20", &trace);
}

// Durable refusal. A changed callee formal with another use, here a value
// argument to a recursive declaration, is out of the flow class and keeps
// the original refusal byte for byte. K is zero-based formal position 2.
#[test]
fn r21_flow_formal_with_a_value_use_refuses() {
    check_row(
        "r21_flow_formal_value_use.ken",
        6,
        Some(
            "ClosureArgument: parameter 2 of decl:native-program::go is not passed unchanged at a recursive call",
        ),
    );
}

// Durable negative row. With the chained member's environment pairing
// dropped (test-support mutation), the build refuses before any flow word is
// written, and leaves no artifact.
/// A program whose `go` formal 2 has a flow of exactly `members` lexical
/// closures: one replacement at the recursive call and `members - 1`
/// external arguments, each its own call site. Every call returns 6.
fn flow_of(members: usize) -> String {
    let mut entry =
        String::from("go (Suc (Suc Zero)) (bytes_length argv0) (\\m. add_int m (1 : Int))");
    for _ in 2..members {
        entry = format!("go Zero ({entry}) (\\m. m)");
    }
    format!(
        "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
fn go (fuel : Nat) (n : Int) (k : Int → Int) : Int =
  match fuel {{
    Zero |-> k n;
    Suc smaller |-> go smaller n (\\m. k (add_int m (1 : Int)))
  }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _environment _cwd |-> match arguments {{
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons argv0 _rest |-> host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw
        ({entry})))
    }}
  }}
"
    )
}

/// Build and run the generated flow of `members` closures. Sources are
/// written under the workspace target directory, where the prelude resolves.
fn check_flow_of(members: usize, refusal: Option<&str>) {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    fs::create_dir_all(&parent).unwrap();
    let directory = tempfile::tempdir_in(parent).unwrap();
    let source = directory.path().join(format!("flow_of_{members}.ken"));
    fs::write(&source, flow_of(members)).unwrap();
    check_source(&source, &format!("flow_of({members})"), 6, refusal);
}

// Boundary pair for the flow member bound (Architect `evt_33f3z0fvm7xtb`,
// class condition (d)): 64 members are in class and match the interpreter;
// 65 are out of class and keep the original refusal byte for byte.
// Normative bound, not a derived count: moving the bound either way reddens
// exactly one of the two rows.
#[test]
fn r22_flow_at_the_member_bound_matches_interpreter() {
    check_flow_of(64, None);
}

#[test]
fn r22_flow_past_the_member_bound_refuses() {
    check_flow_of(
        65,
        Some(
            "ClosureArgument: parameter 2 of decl:native-program::go is not passed unchanged at a recursive call",
        ),
    );
}

// Durable parity row. A flow application as the first half of a `host_bind`
// performs at the call, so the bind runs it in place and the call dispatches
// through the labelled select. Before LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL
// the bind took the computational producer route, which has no such select, and
// refused.
#[test]
fn r23_flow_application_as_a_producer_matches_interpreter() {
    check_row("r23_flow_producer_call.ken", 5, None);
}

// Durable parity row. A flow of HostIO continuations in a proc dispatches
// through the labelled select on the direct descent.
#[test]
fn r24_hostio_continuation_flow_matches_interpreter() {
    check_row("r24_flow_hostio_continuation.ken", 5, None);
    let trace = flow_arm_trace("r24_flow_hostio_continuation.ken", 5);
    assert_eq!(
        trace.iter().map(|(depth, _)| *depth).collect::<Vec<_>>(),
        [0, 1, 1],
        "r24: {trace:?}"
    );
    assert_chain_then_arrival("r24", &trace);
}

// Durable parity row, the readRange shape: a recursive proc inside a
// resource bracket re-enters itself from a performed `readAt` continuation
// with a replaced continuation argument, and the arrival member runs after
// the bracket's reads.
#[test]
fn r25_flow_through_a_bracketed_read_continuation_matches_interpreter() {
    check_row("r25_flow_bracket_read_continuation.ken", 41, None);
    let trace = flow_arm_trace("r25_flow_bracket_read_continuation.ken", 41);
    assert_eq!(
        trace.iter().map(|(depth, _)| *depth).collect::<Vec<_>>(),
        [0, 1, 1, 1],
        "r25: {trace:?}"
    );
    assert_chain_then_arrival("r25", &trace);
}

// Durable parity row. As r25, but the read is chosen by a nested pattern, so the
// choice stays data. Several emissions then reach the member bodies, each through
// one identical retained-body target, and the duplicate-claim gate admits them.
#[test]
fn r36_flow_through_a_chosen_read_matches_interpreter() {
    check_row(CHOSEN_READ, 41, None);
}

const CHOSEN_READ: &str = "r36_flow_bracket_chosen_read_continuation.ken";

// Durable refusal on a real graph. The program of the row above, whose graph
// claims name one body more than once through an identical target. Injecting a
// claim for that body with a different target (the existing
// DuplicateTargetClaim control) must still be refused: admitting identical
// targets does not admit a choice between distinct ones.
#[test]
fn r36_conflicting_retained_body_target_refuses() {
    let source = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/native_static_closure")
            .join(CHOSEN_READ),
    )
    .unwrap();
    let build = tempfile::tempdir().unwrap();
    let result = ken_runtime::with_retained_unit_call_target_mutation(
        ken_runtime::RetainedUnitCallTargetMutation::DuplicateTargetClaim,
        || {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                "r36_conflicting_retained_body_target",
                build.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        },
    );
    assert!(ken_runtime::retained_unit_call_target_mutation_is_exact());
    let error = format!(
        "{:?}",
        result.expect_err("a conflicting retained-body target was accepted")
    );
    assert!(
        error.contains("has more than one graph-derived call target"),
        "{error}"
    );
}

#[test]
fn r13_unpaired_chained_member_refuses() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_static_closure/r13_nonstatic.ken");
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root.path())
        .env_remove("RUST_MIN_STACK")
        .env("KEN_SPENT_FLOW_DROP_CHAINED_PAIRING", "1")
        .arg("native-build")
        .arg(&source)
        .arg(build.path())
        .arg(&profile)
        .output()
        .unwrap();
    let stderr = String::from_utf8(built.stderr).unwrap();
    assert_eq!(built.status.code(), Some(1), "{stderr}");
    assert!(
        stderr
            .lines()
            .find(|line| line.starts_with("error["))
            .is_some_and(|line| line.ends_with(
                "a closure-argument flow member has no exactly paired environment record"
            )),
        "{stderr}"
    );
    assert_eq!(fs::read_dir(build.path()).unwrap().count(), 0, "{stderr}");
}

// Durable parity. A closure capturing a static formal is emitted as one worker
// per specialization; its self-call forwards the formal unchanged, and the
// closure is itself the static argument of another declaration.
#[test]
fn r14_nested_static_capture_matches_interpreter() {
    check_row("r14_nested.ken", 6, None);
}

// Durable parity. Two nesting levels of capturing closures, each also
// capturing a dynamic word, under two specializations whose static argument
// carries a nonempty capture run in one and a literal in the other.
#[test]
fn r17_nested_capture_runs_match_interpreter() {
    check_row("r17_nested_capture_run.ken", 27, None);
}

// Durable parity. A static argument that is a curried lambda is applied to
// both of its arguments; the first application returns the inner closure.
#[test]
fn r18_curried_static_argument_matches_interpreter() {
    check_row("r18_curried.ken", 15, None);
}

// Durable parity. A captured static formal that is also used as a value, here in
// a list, is never demoted to a dynamic closure: the program is built with its
// stored functions as data.
#[test]
fn r15_captured_static_formal_used_as_value_matches_interpreter() {
    check_row("r15_captured_value.ken", 8, None);
}

// Durable refusal: the same formal is not demoted either where its type cannot be
// stored. The list has one more function here, which uses one of its own type. When
// such a type can be stored too, the row needs another one that cannot.
#[test]
fn r15_captured_static_formal_of_a_type_that_is_not_stored_refuses() {
    check_row(
        "r15_captured_value_not_stored.ken",
        8,
        Some(
            "ClosureArgument: parameter 2 of decl:native-program::go is captured by a closure and also used as a value",
        ),
    );
}

// Durable parity. The replacement `\x. k x` sits inside `\m.`, a closure
// passed to `run`: `k x` is a depth-2 capture application, the shape of
// readRange 1989 and tree_mirror 2238. It dispatches through the select on
// both deeper steps.
#[test]
fn r16_replacement_inside_capturing_closure_flows_through_the_labelled_select() {
    check_row("r16_captured_replaced.ken", 6, None);
    let trace = flow_arm_trace("r16_captured_replaced.ken", 6);
    assert_eq!(
        trace.iter().map(|&(depth, _)| depth).collect::<Vec<_>>(),
        [0, 2, 2],
        "r16: {trace:?}"
    );
    assert_chain_then_arrival("r16", &trace);
}

// Durable parity. A capturing closure over a static formal built in value
// position, here the inner closure of a curried static argument, is built by
// one emission and called by another: the outer closure's specialized worker
// returns it, and `run`'s emission applies it. The value names its capturing
// worker and carries the static formal's run across the boundary, so the
// receiving emission calls that worker without an override of its own.
// MEASURED: native status and both streams equal the interpreter's (exit 25).
// CLAIMED: the closure crosses the unit boundary as the worker's environment,
// static run included, and the receiver dispatches to that worker. THE GAP:
// status equality cannot by itself tell which worker ran; the AC-2 mutations
// (splice reverted, worker forced to None, run order reversed) are what tie
// the result to the run and the worker identity.
#[test]
fn r19_value_position_capture_matches_interpreter() {
    check_row("r19_value_position_capture.ken", 25, None);
}

// The rows below are durable parity rows for a flow member that captures a
// static closure formal (Architect `evt_64mpznwm6h6y6`). Such a member runs as
// a capturing worker, one per specialization of the scope that constructs it,
// so a select arm is a (member, worker) pair and the label names that pair.
// MEASURED: native status and both streams equal the interpreter's.
// CLAIMED: each construction is dispatched to the worker of its own scope, with
// that scope's static run in its declared order. THE GAP: an arm that no value
// can reach is emitted but not observed; status equality sees only taken arms.

// The replacement `\m. k (f m)` calls both the flow formal and the static
// formal `f`. The chained arm is a capturing worker, the arrival a raw body.
#[test]
fn r26_flow_member_capturing_a_static_formal_matches_interpreter() {
    check_row("r26_flow_member_captures_static_formal.ken", 6, None);
    assert_chain_then_arrival(
        "r26",
        &flow_arm_trace("r26_flow_member_captures_static_formal.ken", 6),
    );
}

// The replacement never mentions `f`. A native closure captures its whole
// scope, so the member is a capturing worker all the same.
#[test]
fn r27_flow_member_ignoring_the_static_formal_matches_interpreter() {
    check_row("r27_flow_member_ignores_static_formal.ken", 13, None);
}

// Two specializations of one declaration, so one member has two workers and a
// label naming the member alone names no single arm. Each select holds the
// workers of both, but receives only its own scope's: the rows from an outer
// scope below are the ones that need the arm's own worker.
#[test]
fn r28_flow_member_with_two_workers_matches_interpreter() {
    check_row("r28_flow_member_two_specializations.ken", 16, None);
}

// The static closure captures two run-time numbers and uses them differently,
// `m + a * 10 - b`, so the run the member carries has several words and
// exchanging those two gives another exit status. `scaled` recurses, which
// keeps them words of the run rather than inlined arguments.
#[test]
fn r29_flow_member_with_a_multi_word_static_run_matches_interpreter() {
    check_row("r29_flow_member_two_run_words.ken", 62, None);
}

// The member is built in `outer`, which takes the static formal, and flows into
// `go`, which takes none. The select runs outside every scope that owns a worker
// of the member, so it reaches the workers without a static-body call edge.
// Two specializations of `outer`, then one, then one whose member never
// mentions the static formal.
#[test]
fn r30_flow_member_from_two_outer_scopes_matches_interpreter() {
    check_row("r30_flow_member_from_two_outer_scopes.ken", 22, None);
}

#[test]
fn r31_flow_member_from_an_outer_scope_matches_interpreter() {
    check_row("r31_flow_member_from_an_outer_scope.ken", 14, None);
}

#[test]
fn r32_flow_member_from_an_outer_scope_ignoring_the_formal_matches_interpreter() {
    check_row(
        "r32_flow_member_from_an_outer_scope_ignores_formal.ken",
        12,
        None,
    );
}

// The same crossing in HostIO: the worker of another scope performs a read
// after the select and continues the enclosing recursion from its response.
#[test]
fn r33_flow_member_from_an_outer_scope_performs_a_read() {
    check_row("r33_flow_member_from_an_outer_scope_reads.ken", 16, None);
}

// SOURCE: spec/40-runtime/42-evaluation.md §3.3 (an arm receives a result for
// each recursive argument, a nested one included) and
// docs/program/issues/RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS.md, AC-1.
// Promise class: durable invariant. MEASURED: two programs whose fold names a
// function past a result that a list of children gives build, and end as
// `ken run` does with no argument, one and two. CLAIMED: planning finds the
// function a case names, whichever results the case binds before it. THE GAP:
// no run enters the arm that names it. Native code cannot yet compute such a
// result, so a program that enters the arm is refused for that reason.
fn check_named_past_a_containers_result(fixture: &str, expected: [i32; 3]) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_static_closure")
        .join(fixture);
    let runs: [(&[&str], i32); 3] =
        [(&[], expected[0]), (&["a"], expected[1]), (&["a", "b"], expected[2])];
    check_source_with(&source, fixture, &runs, None);
}

#[test]
fn r34_function_named_past_a_containers_result_matches_interpreter() {
    check_named_past_a_containers_result("r34_named_past_a_containers_result.ken", [1, 1, 2]);
}

#[test]
fn r35_function_named_past_a_containers_result_in_a_loop_matches_interpreter() {
    check_named_past_a_containers_result(
        "r35_named_past_a_containers_result_in_a_loop.ken",
        [2, 2, 8],
    );
}
