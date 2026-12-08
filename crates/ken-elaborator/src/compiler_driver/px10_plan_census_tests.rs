//! PX10-NATIVE-SITE-IDENTITY AC-2: how far the three px10 programs plan.
//!
//! The checked Process grant is now native-admitted. This module still
//! checks planning and emitted-object invariants; PX10's native/interpreter
//! execution parity lives in the named CLI smoke and F rows.
//!
//! The non-tail carried-IH refusal rows retain their historical selectors.
//! LANG-NATIVE-NONTAIL-IH-RETURNING-CALL retires those transition sentinels
//! and restores the post-emission checks that the refusal now precedes.

use super::*;

const SMOKE: &str = include_str!("../../../ken-cli/tests/fixtures/px10_child_wait_smoke.ken");
const ARGV_ENV_PIPE: &str = include_str!("../../../ken-cli/tests/fixtures/px10_argv_env_pipe.ken");
const LIVE_CHILD: &str = include_str!("../../../ken-cli/tests/fixtures/px10_live_child.ken");

fn px10_native_source(source: &str) -> CompilerSource {
    CompilerSource::new("src/main.ken", source)
        .with_roots(vec![
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
        ])
}

/// The z3 adapter job runs this module as effective root: its container is
/// created with no `--user` and its image sets no `USER`. Startup admission
/// refuses root unless the program declares the allowance (ADR 0019 §2), so
/// the two native-executing rows declare it in their own source.
fn root_allowed_smoke() -> String {
    let source = SMOKE.replacen(
        "program capabilities FS AFull, Process\n",
        "program capabilities FS AFull, Process, RootExecution Allow\n",
        1,
    );
    assert_ne!(source, SMOKE, "the smoke fixture header moved");
    source
}

/// Measured on every runner: an effective-root runner admits this plan.
fn assert_admitted_as_root(plan: &NativeEntrypointPlanV1) {
    assert!(
        ken_host::admit_root_execution(
            ken_host::EffectiveUidSnapshotV1::scripted(0),
            plan.allows_root_execution(),
        )
        .is_ok(),
        "an effective-root runner would refuse this row before its first effect"
    );
}

fn emit_below_gate(
    name: &str,
    source: &str,
) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
    let root = tempfile::tempdir().expect("census output root");
    emit_below_gate_into(name, source, root.path())
}

fn emit_below_gate_into(
    name: &str,
    source: &str,
    output: &std::path::Path,
) -> Result<NativeProgramBuildOutput, NativeProgramBuildError> {
    let preparation = prepare_native_program_sources(name, vec![px10_native_source(source)])
        .expect("the px10 program prepares");
    assert!(
        preparation.plan.process_declared,
        "the census must retain the program's declared Process authority"
    );
    emit_native_program_preparation(
        preparation,
        output,
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
}

/// Promise class: transition sentinel until a non-tail carried IH can return.
/// MEASURED: exact object-emission refusal and an empty output directory.
/// CLAIMED: these shapes fail closed rather than jumping past a live suffix.
/// THE GAP: this observes the emitted diagnostic and published artifacts, not
/// instruction order or whether the same refusal arose at the same origin.
fn assert_carried_ih_refusal(name: &str, source: &str) {
    let root = tempfile::tempdir().expect("refusal output root");
    let error = emit_below_gate_into(name, source, root.path())
        .expect_err("a non-tail carried IH must not build a native artifact");
    let NativeProgramBuildError::Packaging(error) = error else {
        panic!("{name}: expected an object-emission refusal, got {error:?}");
    };
    assert_eq!(
        error,
        ken_runtime::ObjectLinkerPackagingError {
            stage: ken_runtime::ObjectLinkerPackagingStage::ObjectEmission,
            field: "checked_process_object",
            reason: concat!(
                "unsupported runtime-IR lowering: CarriedSelfResumption: ",
                "a carried induction hypothesis is used in non-tail position ",
                "(pending ConstructArgument); a jump to the active header would discard ",
                "that work, and no callable recursor target exists",
            )
            .to_owned(),
            capacity_failure: None,
            selected_call_integrity: None,
            source_cause: Some(ken_runtime::cranelift_backend::LoweringCause::Fragment),
        },
        "{name}: exact C refusal"
    );
    let entries = std::fs::read_dir(root.path())
        .expect("read refusal output directory")
        .collect::<Result<Vec<_>, _>>()
        .expect("list refusal output directory");
    assert!(
        entries.is_empty(),
        "{name}: refusal must leave no object, stub, or starter: {entries:?}"
    );
}

/// Promise class: durable invariant. MEASURED: a real smoke
/// planner issues two-member sets, builds with declared Process authority, and
/// rejects readers that add one foreign same-result identity or drop a
/// member. CLAIMED: a reader cannot interpret an issued labelled word with
/// a different member set. THE GAP: these two probes do not enumerate every
/// possible foreign identity; they pin both cardinality directions at the
/// actual issued-set resolver.
#[test]
fn px10_issued_set_reader_mismatch_refuses_at_planning() {
    in_census_thread("px10-reader-member-mismatch", || {
        let (built, readers) =
            ken_runtime::with_producer_alternative_reader_negative_observations(|| {
                emit_below_gate("px10_reader_member_mismatch", SMOKE)
            });
        built.expect("the unchanged smoke fixture builds with Process authority");
        assert_eq!(readers.len(), 3, "smoke must issue three reader sets");
        for reader in readers {
            assert_eq!(
                reader.issued_members, 2,
                "smoke reader set at {}",
                reader.result
            );
            assert!(
                reader
                    .extra_member_refusal
                    .as_deref()
                    .is_some_and(|reason| reason.contains(
                        "the result reader's expected member set differs from the issued producer alternative set"
                    )),
                "foreign reader at {}: {reader:?}", reader.result
            );
            assert!(
                reader
                    .dropped_member_refusal
                    .as_deref()
                    .is_some_and(|reason| reason.contains(
                        "a single-producer result reader names a result with an issued producer alternative set"
                    )),
                "singleton reader at {}: {reader:?}", reader.result
            );
        }
    });
}

/// Promise class: transition sentinel from the pre-B2 unavailable Process
/// diagnostic. MEASURED: the root-admitted smoke emits a native artifact and
/// completes ProcessPlanOpen and wait with no terminal error. CLAIMED: native
/// Process admission is executable, not an availability label alone. THE GAP:
/// exact engine parity and ordered settlements are pinned by the CLI B2 rows.
/// The unavailable-operation census predates the checked write_pipe source
/// home and the native ResourceStreamWrite parity rows. This Process smoke
/// checks successful spawn/wait, not pipe-write availability; the dedicated
/// write/error differential and its label-revert control pin that promotion.
#[test]
fn native_process_smoke_runs_from_emitted_artifact() {
    in_census_thread("px10-native-process-smoke", || {
        let preparation = prepare_native_program_sources(
            "px10_native_process_smoke",
            vec![px10_native_source(&root_allowed_smoke())],
        )
        .expect("px10 smoke prepares");
        assert!(preparation.plan.process_declared);
        assert_admitted_as_root(&preparation.plan);
        let root = tempfile::tempdir().expect("census output root");
        let output = emit_native_program_preparation(
            preparation,
            root.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
        .expect("native Process smoke emits");
        let observed = ken_runtime::run_bound_process_effect_observation(
            &output.artifact,
            &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: Vec::new(),
                environment: Vec::new(),
                cwd: root.path().to_owned(),
                plan_hash: output.plan_transport_hash,
            },
        )
        .expect("emitted Process smoke executes");
        assert_eq!(observed.exit_status, 0);
        assert_eq!(observed.terminal_error, None);
        assert!(observed.effect_trace.iter().any(|event|
            event.operation == ken_host::HostOpV1::ProcessPlanOpen));
        assert!(observed.effect_trace.iter().any(|event|
            event.operation == ken_host::HostOpV1::ProcessWait));
    });
}

/// Promise class: regression. A NativeTested ConsoleWrite still completes and
/// yields its one unchanged event independently of the Process promotion.
#[test]
fn native_tested_console_write_retains_its_single_event() {
    const SOURCE: &str = r#"program capabilities FS APartial, RootExecution Allow
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_program)
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  host_program APartial (print_line "unavailable-control")
"#;
    in_census_thread("native-tested-unavailable-control", || {
        let preparation = prepare_native_program_sources(
            "native_tested_unavailable_control",
            vec![px10_native_source(SOURCE)],
        )
        .expect("NativeTested Console program prepares");
        assert!(
            !preparation.plan.process_declared,
            "Console does not require a Process grant"
        );
        assert_admitted_as_root(&preparation.plan);
        let root = tempfile::tempdir().expect("control output root");
        let output = emit_native_program_preparation(
            preparation,
            root.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
        .expect("NativeTested Console program emits");
        let observed = ken_runtime::run_bound_process_effect_observation(
            &output.artifact,
            &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: Vec::new(),
                environment: Vec::new(),
                cwd: root.path().to_owned(),
                plan_hash: output.plan_transport_hash,
            },
        )
        .expect("NativeTested Console program runs");
        assert_eq!(observed.exit_status, 0);
        assert_eq!(observed.stdout, b"unavailable-control\n");
        assert_eq!(
            observed.effect_trace,
            vec![ken_runtime::EffectEvent {
                sequence: 0,
                operation: ken_host::HostOpV1::ConsoleWrite,
                capability: None,
                resource_bindings: Vec::new(),
                request: ken_runtime::CanonicalRequestV1::ConsoleWrite {
                    stream: ken_runtime::ConsoleStreamV1::Stdout,
                    bytes: b"unavailable-control\n".to_vec(),
                },
                outcome: ken_runtime::CanonicalOutcomeV1::Success(
                    ken_runtime::CanonicalReplyV1::Unit,
                ),
            }]
        );
    });
}

#[test]
fn px10_argv_alternative_writer_keeps_foreign_members_raw() {
    assert_refusal_in_census_thread("px10_answer_argv", ARGV_ENV_PIPE);
}

#[test]
fn px10_live_alternative_writer_keeps_foreign_members_raw() {
    assert_refusal_in_census_thread("px10_answer_live", LIVE_CHILD);
}

/// Promise class: durable invariant over these committed source fixtures.
/// MEASURED: the admitted smoke's issued-set seats return the same carried
/// SSA words without adding IR instructions. The argv subbuild refuses before
/// that check can complete (the former live subbuild was not reached).
/// CLAIMED: the smoke seats do not assert a private labelled-record schema.
/// THE GAP: instructions outside those seats are not in the measured window.
#[test]
fn px10_alternative_seats_pass_carried_words_without_assertion() {
    use ken_runtime::ProducerAlternativeAnswerObservation as Answer;
    let name = "px10_answer_smoke";
    in_census_thread(name, move || {
        let (built, observed) =
            ken_runtime::with_producer_alternative_answer_observations(|| {
                emit_below_gate(name, SMOKE)
            });
        built.expect("the committed fixture emits beneath its Process gate");
        let seats: Vec<_> = observed
            .iter()
            .filter_map(|row| match row {
                Answer::Seat {
                    owner,
                    result,
                    members,
                    carried,
                    same_word,
                    instructions_emitted,
                } => Some((
                    owner,
                    result,
                    members,
                    carried,
                    same_word,
                    instructions_emitted,
                )),
                Answer::Writer { .. } => None,
            })
            .collect();
        assert_eq!(
            seats.len(),
            3,
            "{name}: all three issued-set seats must lower: {seats:?}"
        );
        for seat in seats {
            assert_eq!(*seat.2, 2, "{name}: {seat:?}");
            assert!(*seat.3 && *seat.4 && *seat.5 == 0,
                "{name}: issued-set seat must return its carried word with no schema assertion: {seat:?}");
        }
    });
    assert_refusal_in_census_thread("px10_answer_argv", ARGV_ENV_PIPE);
}

fn assert_refusal_in_census_thread(name: &'static str, source: &'static str) {
    in_census_thread(name, move || assert_carried_ih_refusal(name, source));
}

fn in_census_thread(name: &str, run: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .name(name.to_owned())
        // The px10 native-build suites measured 3292 KiB resident stack for
        // these programs; 16 MiB is the stack they state.
        .stack_size(16 * 1024 * 1024)
        .spawn(run)
        .expect("spawn census thread")
        .join()
        .expect("census thread");
}

/// Each static region exit (a region's settlement Vis) has exactly one owner
/// per plane, and the planes name exactly `expected`.
fn assert_region_exit_owners(
    name: &str,
    observed: &[ken_runtime::RegionExitOwnerObservation],
    expected: &[(ken_runtime::RegionExitPlane, u32, u32)],
) {
    let mut owners = std::collections::BTreeMap::<_, Vec<u32>>::new();
    for row in observed {
        owners
            .entry((row.plane, row.exit))
            .or_default()
            .push(row.owner);
    }
    for ((plane, exit), found) in &owners {
        assert_eq!(
            found.len(),
            1,
            "{name}: exit {exit} has {found:?} as {plane:?} owners"
        );
    }
    let observed: Vec<_> = observed
        .iter()
        .map(|row| (row.plane, row.exit, row.owner))
        .collect();
    assert_eq!(observed, expected, "{name}: region exit owners");
}

/// Promise class: transition sentinel, retired by
/// PX10-NATIVE-BRANCH-ALTERNATIVES. MEASURED: the smoke plan completes,
/// recording one feasibility diagnostic with no returned-Vis protocol error,
/// and builds an artifact beneath the separate Process admission gate. Its
/// current settlement 723 resumes through fold 12 and is returned by Vis 758.
/// MEASURED (B1a D0-7, D0-1-to-D0-7-attribution.txt): region-0 acquire
/// 710→686, body-entry Construct 682→658, outcome merge 641→617, and
/// settlement Construct 647→623 preserved producer and order before I2.
/// The new ChildSignal prelude shifts those smoke identities by nine, without
/// changing producer roles. The ReturnFold producer remains computational
/// match 12; the ReturnedVisSettlement producer is the same region-0
/// body-entry Construct, not the fold. PX11's checked Net prelude shifts
/// the smoke exit and returned owner origins by 66. Retiring the checked
/// `create_directory` operand then shifts both origins back by one.
/// The ABI-S2 FS dispatch adds eight nodes before the settlement and
/// returned owner. DESCRIPTOR's checked FS dispatch change adds another 17
/// before both; fold 12 is unchanged. PX11-DATAGRAM-SOCKETS's four FSOp
/// constructors and their response arms add 41 before both,
/// PX11-SOCKET-OPTION-FAMILIES's three add 28 before both, and
/// PX11-INJECTED-RESOLVER's one adds 10 before both.
/// PX12-READINESS-WAIT's readiness dispatch adds 38 before both, and
/// PX12-NONBLOCKING Inc A's five nonblocking FSOp constructors and their
/// response arms add 55 before both; fold 12 is unchanged. BufferThaw's
/// constructor and response arm move the exit and settlement owner by ten;
/// the fold owner is still 12.
/// CLAIMED: the return fold and returned bracket settlement retain their
/// checked owners. THE GAP: the artifact is not run; this proves no parity.
#[test]
fn px10_smoke_plans_past_return_fold_and_returned_settlement() {
    use ken_runtime::RegionExitPlane::{ReturnFold, ReturnedVisSettlement};
    in_census_thread("px10-census-smoke", || {
        let ((built, owners), diagnostics) =
            ken_runtime::with_static_response_feasibility_diagnostics(|| {
                ken_runtime::with_region_exit_owner_observations(|| {
                    emit_below_gate("px10_census_smoke", SMOKE)
                })
            });
        assert_eq!(
            diagnostics.len(),
            1,
            "the smoke plan completes exactly once"
        );
        for protocol in &diagnostics[0].returned_vis_protocols {
            assert!(
                protocol.error.is_none(),
                "returned-Vis protocol refused: {protocol:?}"
            );
        }
        assert_region_exit_owners(
            "smoke",
            &owners,
            &[(ReturnFold, 987, 12), (ReturnedVisSettlement, 987, 1022)],
        );
        let _built = built.expect("smoke emits an artifact with Process authority");
    });
}

#[test]
fn px10_argv_and_live_emit_below_process_gate() {
    let name = "px10_census_argv_env_pipe";
    in_census_thread(name, move || {
        let ((), diagnostics) = ken_runtime::with_static_response_feasibility_diagnostics(|| {
            assert_carried_ih_refusal(name, ARGV_ENV_PIPE);
        });
        let contracts = diagnostics
            .iter()
            .flat_map(|diagnostic| &diagnostic.generated_context_result_contracts)
            .filter(|(context, _)| *context == 4)
            .collect::<Vec<_>>();
        assert!(!contracts.is_empty(), "the argv K context must be queried");
        assert!(
            contracts.iter().all(|(_, contract)| contract.is_none()),
            "an ordinary successor Vis is not a completed K Ret: {contracts:?}"
        );
    });
}

#[test]
fn px10_g_erasure_argv_has_unowned_self_transports_and_routed_relays() {
    assert_refusal_in_census_thread("px10_g_erasure_argv", ARGV_ENV_PIPE);
}

#[test]
fn px10_g_erasure_live_has_unowned_self_transports_and_routed_relays() {
    assert_refusal_in_census_thread("px10_g_erasure_live", LIVE_CHILD);
}

#[test]
fn px10_g_erasure_null_has_unowned_self_transports_and_routed_relays() {
    assert_null_stdout_refusal("px10_g_erasure_null");
}

#[test]
fn px10_relays_are_numbered_protocol_members() {
    assert_refusal_in_census_thread("px10_census_relay_argv_env_pipe", ARGV_ENV_PIPE);
}

#[test]
fn live_child_has_no_carried_return_clause_drop_under_b1a() {
    assert_refusal_in_census_thread("px10_return_clause_live_child", LIVE_CHILD);
}

#[test]
fn null_stdout_has_no_carried_return_clause_drop_under_b1a() {
    assert_null_stdout_refusal("px10_return_clause_null_stdout");
}

fn assert_null_stdout_refusal(name: &'static str) {
    let body = ARGV_ENV_PIPE.replacen("        ChildPipe)", "        ChildNull)", 1);
    assert_ne!(body, ARGV_ENV_PIPE, "the stdout disposition moved");
    let null = body.replacen(
        "import Capability.Process.Child (ChildPipe,",
        "import Capability.Process.Child (ChildNull,",
        1,
    );
    in_census_thread(name, move || assert_carried_ih_refusal(name, &null));
}
