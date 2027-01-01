//! PX10-NATIVE-SITE-IDENTITY AC-2: how far the three px10 programs plan.
//!
//! The checked Process grant is now native-admitted. This module still
//! checks planning and emitted-object invariants; PX10's native/interpreter
//! execution parity lives in the named CLI smoke and F rows.
//!
//! LANG-NATIVE-NONTAIL-IH-RETURNING-CALL retires the non-tail carried-IH
//! refusal sentinels and restores the post-emission checks they precede.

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
        "program capabilities FS FullAccess, Process\n",
        "program capabilities FS FullAccess, Process, RootExecution Allow\n",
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

/// Durable invariant: these admitted Process inputs emit a linked starter.
/// This observes object, stub and executable emission, not whether the
/// binder-field trap executes on a particular input.
fn assert_binder_field_artifacts(name: &str, source: &str) {
    let root = tempfile::tempdir().expect("artifact output root");
    let built = emit_below_gate_into(name, source, root.path())
        .unwrap_or_else(|error| panic!("{name}: expected linked artifacts: {error:?}"));
    assert_eq!(built.artifact.executable_path, root.path().join("ken-starter"));
    for file in ["ken-entrypoint.o", "ken-entrypoint-main.c", "ken-starter"] {
        let meta = std::fs::metadata(root.path().join(file))
            .unwrap_or_else(|error| panic!("{name}: missing {file}: {error}"));
        assert!(meta.is_file() && meta.len() != 0, "{name}: empty {file}");
    }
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

const WILDCARD_ARM: &str =
    include_str!("../../../ken-cli/tests/fixtures/native_writing_arms/wildcard_arm.ken");
const EVERY_ARM: &str =
    include_str!("../../../ken-cli/tests/fixtures/native_writing_arms/every_arm.ken");

/// Promise class: durable invariant. MEASURED: two real plans issue one set
/// each, of three and of two members. A reader with no worker body resolves
/// each member's own transport, in the set's order, and refuses once one
/// transport is removed or carries an identity the set does not hold.
/// CLAIMED: an invocation that cannot name its worker body is answered by a
/// whole issued set or not at all, and no member stands in for another. THE
/// GAP: no source program is known to plan a partial or foreign population,
/// so these change the transports of a finished plan. The native rows in
/// `rt_native_writing_arms.rs` cannot see a wrong member, so this row alone
/// pins that.
#[test]
fn issued_set_transport_reader_mismatch_refuses_at_planning() {
    const DIFFERS: &str =
        "the result reader's expected member set differs from the issued producer alternative set";
    const LONE_MEMBER: &str =
        "an unrefined checked-IH invocation reaches one member of an issued producer alternative set";
    let two_arms = EVERY_ARM.replace("Ok _ ↦ say (t \"b\") failed", "Ok _ ↦ failed");
    assert_ne!(two_arms, EVERY_ARM, "the fixture's wildcard arm moved");
    for (name, source, members, dropped, foreign) in [
        ("three", WILDCARD_ARM.to_owned(), 3, DIFFERS, DIFFERS),
        ("two", two_arms, 2, LONE_MEMBER, DIFFERS),
    ] {
        in_census_thread("issued-set-transport-mismatch", move || {
            let (built, readers) =
                ken_runtime::with_producer_alternative_reader_negative_observations(|| {
                    let root = tempfile::tempdir().expect("census output root");
                    let preparation =
                        prepare_native_program_sources(name, vec![px10_native_source(&source)])
                            .expect("the program prepares");
                    emit_native_program_preparation(
                        preparation,
                        root.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                });
            // Read the observation first: lowering has its own check of the
            // member order, which would otherwise hide this one.
            let refused = built.err();
            let [reader] = readers.as_slice() else {
                panic!("{name}: expected one issued set: {readers:?}, {refused:?}");
            };
            assert_eq!(reader.issued_members, members, "{name}");
            let transports = reader
                .transports
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: the set has no transports: {reader:?}"));
            assert!(transports.exact_resolves_every_member, "{name}: {reader:?}");
            for (change, refusal, expected) in [
                ("dropped", &transports.dropped_transport_refusal, dropped),
                ("foreign", &transports.foreign_transport_refusal, foreign),
            ] {
                assert!(
                    refusal
                        .as_deref()
                        .is_some_and(|reason| reason.contains(expected)),
                    "{name}, {change}: {refusal:?}"
                );
            }
            assert!(refused.is_none(), "{name}: {refused:?}");
        });
    }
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
    const SOURCE: &str = r#"program capabilities FS ReadOnly, RootExecution Allow
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_program)
proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_program ReadOnly (print_line "unavailable-control")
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
fn px10_argv_alternative_writer_fixture_emits_binder_field_artifacts() {
    assert_exact_terminal_artifacts_in_census_thread("px10_answer_argv", ARGV_ENV_PIPE);
}

#[test]
fn px10_live_alternative_writer_returns_through_host_binder_fields() {
    // RT-FS-CHANGE-MODE-OF-THE-ENTRY: +1 planned node, the third operand of the
    // mode change in the FS dispatch ahead of the site (was 795/801).
    // RT-FS-TEXT-OF-A-LINK: +9, the arm of the two-operand `ReadLink` in the
    // same dispatch (was 796/802).
    // RT-HOST-FACTS-OF-THE-SYSTEM: +21 planned nodes, the arms of three more
    // operations in that dispatch (was 805/811).
    // RT-CONSOLE-STANDARD-INPUT-METADATA: +8, the arm of
    // `FsOpenStandardStream` in the same dispatch (was 826/832).
    // RT-FS-MAKE-A-LINK: +20, the arms of the three-operand
    // `CreateSymbolicLink` and `CreateHardLink` (was 834/840).
    // RT-FS-CREATE-PRIVATE-ENTRY: +1, the `private` operand of `CreateDirectory` in
    // the same dispatch (was 854/860).
    // RT-FS-SET-TIMES: +12, the arm of the five-operand `SetTimes` (was 855/861).
    // RT-HOST-ACCOUNT-NAMES: +28, the arms of `SystemUser` and `SystemGroup`, with
    // three operands each, and of `SystemUserGroups` with one (was 867/873).
    // RT-FS-CHANGE-OWNER: +12, the arm of the five-operand `ChangeOwner` (was
    // 895/901).
    // RT-HOST-NICENESS: +17, the arms of the niceness, without an operand, and of its
    // change, with three (was 907/913).
    // RT-FS-NAMES-FROM-AN-OPEN-FOLDER: +10, the arm of the three-operand
    // `PrivateFsEnterDirectory` (was 924/930).
    // RT-FS-TRANSFERS-IN-ORDER: +23, the arms of `PrivateFsReadNext` with four operands
    // and of `PrivateFsWriteNext` with five (was 934/940).
    assert_returning_binder_fields("px10_answer_live", LIVE_CHILD, 957, 963);
}

/// Transition sentinel for the BC host-route population: three emitted copies
/// of the checked field site must return, not seal. Revisit on a lawful
/// change to the specialization population. The match around the site is
/// lowered four times in one specialization. The fourth is over a `Ret` which
/// that function just built, so its `Vis` case, where the fourth copy stood,
/// is never lowered. The recorder observes successful
/// lowering through the resume site, not execution of the generated edge.
/// It observes every attempt of the build. A child's body that chooses between
/// waiting and a pure answer performs that choice, whose answer does not fit a
/// scalar join, so such a build is attempted again with a carried one. The
/// copies are therefore three for each attempt that the build reports.
fn assert_returning_binder_fields(
    name: &'static str, source: &'static str, match_origin: u32, construct_origin: u32,
) {
    in_census_thread(name, move || {
        let (((), observed), builds) = ken_runtime::with_scalar_join_feedback_attempts(|| {
            ken_runtime::with_carried_binder_field_observation(|| {
                with_exact_terminal_members(name, || assert_binder_field_artifacts(name, source));
            })
        });
        let attempts: usize = builds.iter().map(|build| build.attempts).sum();
        assert!(attempts > 0, "{name}: the build reports no attempt");
        assert!(observed.seals.is_empty(), "{name}: {observed:?}");
        assert_eq!(observed.returns, vec![ken_runtime::CarriedBinderFieldSite {
            match_origin, construct_origin, field: 1,
        }; 3 * attempts], "{name}: {attempts} attempts");
    });
}

fn forced_px10_live_refusal(mode: ken_runtime::ForcedResponseInfeasibility) -> NativeProgramBuildError {
    let result = ken_runtime::with_forced_response_infeasibility(mode, || {
        emit_below_gate("px10_answer_live", LIVE_CHILD)
    });
    let Err(error) = result else {
        panic!("forced response infeasibility unexpectedly emitted a starter");
    };
    eprintln!("error[{}]: {error}", error.code());
    error
}

/// Durable invariant. A repeatable stored refusal takes precedence over the
/// slot-store invariant caused by a skipped response-context union. This
/// forces a refusal on a real demand; it is not an organic failing program.
#[test]
fn px10_live_reports_rederived_response_refusal_before_planner_invariant() {
    in_census_thread("px10-response-infeasibility", || {
        let error = forced_px10_live_refusal(ken_runtime::ForcedResponseInfeasibility::Reproducible);
        assert_eq!(error.code().to_string(), "N0001", "{error}");
        let diagnostic = error.to_string();
        let (origin, reason) = diagnostic
            .strip_prefix(concat!(
                "ObjectEmission/checked_process_object: Cranelift backend failure: ",
                "module operation failed: ",
                "compile-time response specialization is infeasible at StaticOriginId(",
            ))
            .and_then(|tail| tail.split_once("): "))
            .unwrap_or_else(|| panic!("unexpected refusal: {diagnostic}"));
        // Require the canonical ordinal spelling, not a particular allocation.
        assert_eq!(origin, origin.parse::<u32>().unwrap().to_string());
        assert_eq!(reason, "forced response-plane infeasibility (test support)");
    });
}

/// Durable invariant. A phase-A-only forced refusal is stale at re-derivation
/// and must not mask the original planning error.
#[test]
fn px10_live_declines_stale_response_refusal_precedence() {
    in_census_thread("px10-response-infeasibility-phase-a-only", || {
        let error = forced_px10_live_refusal(ken_runtime::ForcedResponseInfeasibility::PhaseAOnly);
        assert_eq!(error.code().to_string(), "N0003", "{error}");
        assert_eq!(
            error.to_string(),
            concat!(
                "ObjectEmission/checked_process_object: Cranelift backend failure: ",
                "native static transition planner invariant failed; please report this compiler bug: ",
                "a checked-IH slot store has no original specialization schema",
            ),
        );
    });
}

/// Durable invariant: even when an infeasibility re-derives, it cannot
/// replace an unrelated error. The resource error is injected only at the
/// existing finish-error exit; this is not an organic resource failure.
#[test]
fn px10_live_preserves_non_invariant_post_store_error() {
    in_census_thread("px10-response-infeasibility-resource-error", || {
        let error = forced_px10_live_refusal(
            ken_runtime::ForcedResponseInfeasibility::WithPostStoreResourceError,
        );
        assert_eq!(error.code().to_string(), "N0007", "{error}");
        assert_eq!(
            error.to_string(),
            concat!(
                "ObjectEmission/checked_process_object: Cranelift backend failure: ",
                "module operation failed: forced post-store resource error (test support)",
            ),
        );
    });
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
    assert_artifacts_in_census_thread("px10_answer_argv", ARGV_ENV_PIPE);
}

fn assert_artifacts_in_census_thread(name: &'static str, source: &'static str) {
    in_census_thread(name, move || assert_binder_field_artifacts(name, source));
}

fn assert_exact_terminal_artifacts_in_census_thread(name: &'static str, source: &'static str) {
    in_census_thread(name, move || {
        with_exact_terminal_members(name, || assert_binder_field_artifacts(name, source))
    });
}

/// Runs `operation` under the terminal-only grafted-spine observation (no
/// mutation), then checks the CAPACITY item-5 member law on what it recorded.
fn with_exact_terminal_members<T>(name: &str, operation: impl FnOnce() -> T) -> T {
    let (result, observations, applications) = ken_runtime::with_grafted_spine_validation_mutation(
        ken_runtime::GraftedSpineValidationMutation::TerminalsOnly,
        operation,
    );
    assert_eq!(applications, 0, "Exact applies no mutation");
    assert_each_terminal_member_at_one_effect(name, &observations);
    result
}

/// CAPACITY item 5, AC-4 (revised): the item-5 member filter, observed.
/// A terminal's `body` is the effect origin it was lowered at, and its
/// member is a response row's Vis. Each row is keyed at one effect, so a
/// member observed at two effects means some body offered a row at an
/// effect the row is not keyed at.
///
/// Promise class: durable invariant. MEASURED: on the five item-5 rows each
/// observed member sits at exactly one effect (Architect evt_5g9c3sbtxddf4,
/// step 1); dropping the body-row effect filter makes the owner row's Vis
/// appear at a second effect. CLAIMED: no body offers a specialized row at
/// an effect the row is not keyed at. THE GAP: only the terminals of these
/// compilations are observed, and a member offered at a second effect that
/// no terminal records would not be seen.
fn assert_each_terminal_member_at_one_effect(
    name: &str,
    observations: &[ken_runtime::GraftedSpineActualLoweringObservation],
) {
    assert!(
        !observations.is_empty(),
        "{name}: no grafted-spine graph was observed"
    );
    for observation in observations {
        assert!(
            !observation.terminals.is_empty(),
            "{name}: no grafted-spine terminal was observed"
        );
        let mut effects = std::collections::BTreeMap::<u32, std::collections::BTreeSet<u32>>::new();
        for terminal in &observation.terminals {
            effects
                .entry(terminal.member)
                .or_default()
                .insert(terminal.body);
        }
        let split = effects
            .iter()
            .filter(|(_, bodies)| bodies.len() > 1)
            .collect::<Vec<_>>();
        assert!(
            split.is_empty(),
            "{name}: a terminal member is observed at more than one effect: {split:?}"
        );
    }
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
            // RT-FS-CHANGE-MODE-OF-THE-ENTRY: +1 planned node, as above (was
            // 991/1026). RT-FS-TEXT-OF-A-LINK: +9, as above (was 992/1027).
            // RT-HOST-FACTS-OF-THE-SYSTEM: +21, as above (was
            // 1001/1036). RT-CONSOLE-STANDARD-INPUT-METADATA: +8, as above
            // (was 1022/1057). RT-FS-MAKE-A-LINK: +20, as above (was
            // 1030/1065). RT-FS-CREATE-PRIVATE-ENTRY: +1, as above (was
            // 1050/1085). LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED: the path
            // `bytes_encode "/bin/true"`, a field of the spawn plan, gets one
            // `let` in front and one name behind the exit (was 1051/1086).
            // RT-FS-SET-TIMES: +12, as above (was 1052/1088).
            // RT-HOST-ACCOUNT-NAMES: +28, as above (was 1064/1100).
            // RT-FS-CHANGE-OWNER: +12, as above (was 1092/1128).
            // RT-HOST-NICENESS: +17, as above (was 1104/1140).
            // RT-FS-NAMES-FROM-AN-OPEN-FOLDER: +10, as above (was 1121/1157).
            // RT-FS-TRANSFERS-IN-ORDER: +23, as above (was 1131/1167).
            &[(ReturnFold, 1154, 12), (ReturnedVisSettlement, 1154, 1190)],
        );
        let _built = built.expect("smoke emits an artifact with Process authority");
    });
}

#[test]
fn px10_argv_below_process_gate_emits_binder_field_artifacts() {
    let name = "px10_census_argv_env_pipe";
    in_census_thread(name, move || {
        let ((), diagnostics) = ken_runtime::with_static_response_feasibility_diagnostics(|| {
            assert_binder_field_artifacts(name, ARGV_ENV_PIPE);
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
fn px10_g_erasure_argv_returns_through_host_binder_fields() {
    // RT-FS-CHANGE-MODE-OF-THE-ENTRY: +2 planned nodes. This plan has the FS
    // dispatch twice ahead of the site, and the mode change in each has a third
    // operand (was 1688/1694). RT-FS-TEXT-OF-A-LINK: +18, the arm of the
    // two-operand `ReadLink` in each (was 1690/1696).
    // RT-HOST-FACTS-OF-THE-SYSTEM: +42, the arms of three more operations in
    // each of the two (was 1708/1714). RT-CONSOLE-STANDARD-INPUT-METADATA:
    // +16, the arm of `FsOpenStandardStream` in each (was 1750/1756).
    // RT-FS-MAKE-A-LINK: +40, the arms of the two operations that make a
    // link in each (was 1766/1772). RT-FS-CREATE-PRIVATE-ENTRY: +2, the `private`
    // operand of `CreateDirectory` in each (was 1806/1812). RT-FS-SET-TIMES: +24, the
    // arm of `SetTimes` in each (was 1808/1814).
    // RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND: the plan has the dispatch once now,
    // since a choice between plain steps is performed where it stands and what
    // follows it is there once (was 1832/1838). A change of the dispatch counts
    // once from here on. RT-HOST-ACCOUNT-NAMES: +28, the arms of the three account
    // look-ups (was 991/997).
    // RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET: +2, for the length of the one span
    // that `spanBytes` takes: the sum in its tail call, and the 0 that it starts from
    // (was 1019/1025).
    // RT-FS-CHANGE-OWNER: +12, the arm of `ChangeOwner` (was 1021/1027).
    // RT-HOST-NICENESS: +17, the arms of the two operations (was 1033/1039).
    // RT-FS-NAMES-FROM-AN-OPEN-FOLDER: +10, the arm of `PrivateFsEnterDirectory` (was
    // 1050/1056).
    // RT-FS-TRANSFERS-IN-ORDER: +23, the arms of the two transfers (was 1060/1066).
    assert_returning_binder_fields("px10_g_erasure_argv", ARGV_ENV_PIPE, 1083, 1089);
}

#[test]
fn px10_g_erasure_live_emits_binder_field_artifacts() {
    assert_artifacts_in_census_thread("px10_g_erasure_live", LIVE_CHILD);
}

#[test]
fn px10_g_erasure_null_emits_binder_field_artifacts() {
    let null = null_stdout_source();
    in_census_thread("px10_g_erasure_null", move || {
        with_exact_terminal_members("px10_g_erasure_null", || {
            assert_binder_field_artifacts("px10_g_erasure_null", &null)
        })
    });
}

#[test]
fn px10_relay_argv_fixture_emits_binder_field_artifacts() {
    assert_exact_terminal_artifacts_in_census_thread(
        "px10_census_relay_argv_env_pipe",
        ARGV_ENV_PIPE,
    );
}

#[test]
fn px10_live_child_return_clause_fixture_emits_binder_field_artifacts() {
    assert_artifacts_in_census_thread("px10_return_clause_live_child", LIVE_CHILD);
}

#[test]
fn px10_null_stdout_return_clause_fixture_emits_binder_field_artifacts() {
    assert_null_stdout_artifacts("px10_return_clause_null_stdout");
}

fn assert_null_stdout_artifacts(name: &'static str) {
    let null = null_stdout_source();
    in_census_thread(name, move || assert_binder_field_artifacts(name, &null));
}

fn null_stdout_source() -> String {
    let body = ARGV_ENV_PIPE.replacen("        ChildPipe)", "        ChildNull)", 1);
    assert_ne!(body, ARGV_ENV_PIPE, "the stdout disposition moved");
    body.replacen(
        "import Capability.Process.Child (ChildPipe,",
        "import Capability.Process.Child (ChildNull,",
        1,
    )
}
