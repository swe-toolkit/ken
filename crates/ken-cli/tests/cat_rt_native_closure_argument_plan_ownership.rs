//! RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP slice 1 and
//! RT-NATIVE-CLOSURE-ARGUMENT-RESPONSE-FAMILY-OWNERSHIP (slice 2).
//!
//! The continuation and response families of a declaration replaced by
//! closure-argument specializations are issued once per specialization.
//! Both sentinels, line_service and supervisor, still refuse with the LSCA
//! text; these rows observe WHICH plan family refuses, which the text cannot
//! show, the capture-run projection of the static formal their continuations
//! carry, and the response and bracket rows each specialization is issued.
//! RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT moves both past the static
//! closure response family. RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING
//! moves line_service past native continuation lowering and supervisor past
//! the producer alternative sets. C4 moves supervisor and the one-specialization
//! bracket fixture past the worker disposition refusal. Only the bracket fixture
//! reaches a closure-argument unit body (Architect evt_4hvek1mkz8mft).
//! RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP admits a selected
//! pending call once per emission owner (Architect evt_107hv7m9hgg21,
//! evt_1pjp65wb03zc4), which moves line_service and the two-specialization
//! fixture past pending-call admission. The two-specialization fixtures then
//! pass C4 and stop at the value-position refusal; line_service passes C4 once
//! its coverage admits a capturing-closure specialization's templates under
//! the enclosing declaration copy (Architect evt_1ex0p5wjccphz), and stops at
//! the checked recursive template ledger, as supervisor does.
//! RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER moves both past the ledger's open
//! (Architect evt_4ypsry4skvbt1). RT-NATIVE-RECURSIVE-MARKER-TRANSPLANT keys a
//! pending checked recursive marker on its own call's reference (Architect
//! evt_76enpz9bcrwwg), which moves both past the transplant refusal; both then
//! stopped at the missing `int_to_uint16_raw` primitive while unit bodies are
//! defined. RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES adds the fixed-width
//! conversions, and both then stop at the value-position refusal in the same
//! unit body, which RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD owns.
//! RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY moves them past it to the
//! bracket settlement, the present first boundary of its narrowed AC-1
//! (Steward evt_6a4qwn2ta0epj): line_service and supervisor stop at the
//! placement refusal (brackets.rs:478), which
//! RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY owns. It defines a capturing
//! closure worker's Function only once an emitted instruction of a finished
//! Function references it (Architect route ruling, demand-driven definition),
//! so the copy with no emitted caller is never lowered and both pass the
//! placement refusal. Each then stopped at a wall that already stood behind it
//! (Architect evt_1cvh5z46h86vk, Steward evt_7xj9j5ejt5a5q): line_service at
//! the unstaged-worker realization refusal, and supervisor at the duplicate
//! Deferred response row.
//! RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION grounds a call
//! of a worker whose own body realizes its Result, and plans the checked calls
//! of every generated context (Architect evt_6mkqnbqm56qra,
//! evt_75ktfes0txjte); line_service now builds to close.
//! RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS records one Deferred row per
//! source Vis (Architect evt_2a3hj30zf8j78), which moves supervisor to the
//! pending-Vis worker capsule refusal. RT-NATIVE-PENDING-VIS-WORKER-CAPSULE
//! replaces that refusal with a check of the worker and its words (Architect
//! evt_6qdnv3nkv5z22) and retires supervisor's row here: supervisor builds, and
//! `cat_linux_abi_exit_supervisor` runs it beside the interpreter.
//! RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE transfers each bracket fixture's
//! K through its row's own context (Architect evt_730zj5tw27tme), and the
//! fixtures then stopped at the checked-IH capture refusal (aggregates.rs:5448).
//! RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE admits a static
//! argument run word in a checked-IH captured environment by the plan's ruled
//! run (Architect evt_p1cy4m6xeqyn), and both bracket fixtures now build to
//! close. The selected-pending fixture builds and runs natively.

#![cfg(target_os = "linux")]

use std::os::unix::{ffi::OsStrExt, process::CommandExt};
use std::path::{Path, PathBuf};

#[path = "support/native_frames.rs"]
mod native_frames;
use native_frames::{assert_frames_are_bounded, assert_no_call_kept_on_a_cycle};

use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use ken_runtime::{
    AggregateOwnershipMeetRefusalObservation, BoundaryEnvironmentOwnerRefusalObservation,
    CapturingWorkerDefinitionObservation, ClosureArgumentResponseRowObservation,
    LabelledDispatchObservation,
    SelectedPendingCallAdmissionObservation, SelectedPendingCallOutcomeObservation,
    FrameSlotObservation, SelfTailCallObservation, StaticFormalRunObservation,
    TailCallCycleObservation,
    TemplateOnlyOverrideObservation,
};

const LSCA_REFUSAL: &str = concat!(
    "an occurrence in decl:native-program::run_actions has a plan owned per ",
    "declaration, which a closure-argument specialization does not own"
);

/// The family a static response argument refuses in when its free variable is
/// a static closure value whose run words do not bind to owner-frame inputs
/// (Architect evt_3hd1fep6a14a5). RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT
/// substitutes the run words, so neither sentinel refuses in it.
const STATIC_CLOSURE_RESPONSE_FAMILY: &str = "responses.static_closure_response_arguments";

/// The family the two-specialization fixture and line_service refuse in
/// first: native lowering of a closure-argument specialization's
/// continuations.
const CONTINUATION_LOWERING_FAMILY: &str = "lowering.closure_argument_continuations";

/// The family supervisor refused in first once its static response
/// arguments were substituted, before the alternative sets were re-keyed.
const PRODUCER_ALTERNATIVE_FAMILY: &str = "aggregates.producer_alternative_sets";

/// The identifying fragment of the planning-side refusal, shared by the
/// original C4 text and the retained refusal for an uncovered template.
const WORKER_TEMPLATE_REFUSAL: &str = "closure argument, and its worker body is template-only";

/// The emitted text of every `ClosureArgument` lowering refusal before its
/// reason.
const CLOSURE_ARGUMENT_REFUSAL_PREFIX: &str =
    "ObjectEmission/checked_process_object: unsupported runtime-IR lowering: ClosureArgument: ";

/// The two families RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING closes.
/// Neither may refuse on any build in this file once they are closed.
const CLOSED_FAMILIES: [&str; 2] = [CONTINUATION_LOWERING_FAMILY, PRODUCER_ALTERNATIVE_FAMILY];

/// The families slice 1 re-issues, plus proof authorization, which reads
/// them. Without the re-issue one of these refuses first.
/// The response families slice 2 issues per specialization. Neither may
/// refuse a plan once they are.
const RESPONSE_FAMILY: &str = "responses.static_response_continuations";
const BRACKET_FAMILY: &str = "responses.bracket_rows";

const CONTINUATION_FAMILIES: [&str; 6] = [
    "continuations.specializations",
    "continuations.calls",
    "continuations.contexts",
    "continuations.result_proof_authorization",
    "continuations.call_selector",
    CONTINUATION_LOWERING_FAMILY,
];

/// The planner families among them: those the re-issue issues per
/// specialization. Native lowering of the issued continuations is the wall
/// after them, not one of them.
const REISSUED_FAMILIES: [&str; 5] = [
    CONTINUATION_FAMILIES[0],
    CONTINUATION_FAMILIES[1],
    CONTINUATION_FAMILIES[2],
    CONTINUATION_FAMILIES[3],
    CONTINUATION_FAMILIES[4],
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The sentinel rows' profile, spelled as the struct the CLI parses it into.
fn profile() -> BoundaryResourceProfileV3 {
    let region = BoundaryRegionLimitsV1 {
        nodes: 65536,
        words: 262144,
        data_bytes: 1048576,
        native_int_limbs: 65536,
    };
    BoundaryResourceProfileV3 {
        runtime: RuntimeResourceLimitsV2 { invocation_epochs: u64::MAX },
        call_events: InvocationCallLimitsV3 {
            event_generations: u64::MAX,
            live_pending_slots: 256,
        },
        invocation: region,
        persistent: region,
    }
}

struct Observed {
    /// Whether the native build completed, which it does only after every
    /// close pass of lowering has run. `refusal` and `code` are empty then.
    built: bool,
    refusal: String,
    /// The refusal's diagnostic code, which its text does not carry.
    code: String,
    families: Vec<&'static str>,
    runs: Vec<StaticFormalRunObservation>,
    rows: Vec<ClosureArgumentResponseRowObservation>,
    /// The meet guard's refusals; observed only under `meet_companion`.
    meet_refusals: Vec<AggregateOwnershipMeetRefusalObservation>,
    /// Boundary closure environment reads refused for a replaced declaration.
    environment_refusals: Vec<BoundaryEnvironmentOwnerRefusalObservation>,
    template_only_overrides: Vec<TemplateOnlyOverrideObservation>,
    /// Every selected pending-call admission the planner issued.
    admissions: Vec<SelectedPendingCallAdmissionObservation>,
    /// How often the build was attempted. It starts over when lowering refuses
    /// a join, and each attempt makes its own plan.
    attempts: usize,
    /// Per compilation, every capturing worker lowering could define: live
    /// (with its first emitting caller and instruction kind) or dead.
    worker_definitions: Vec<Vec<CapturingWorkerDefinitionObservation>>,
    /// Every cycle of tail calls that lowering defined as a loop.
    tail_call_cycles: Vec<TailCallCycleObservation>,
    /// Every dispatch over a saved continuation's labels, as emitted.
    labelled_dispatches: Vec<LabelledDispatchObservation>,
    /// The named stack slots of every Function that was defined.
    frame_slots: Vec<FrameSlotObservation>,
}

/// Build `example` in process, as `ken native-build` does for an isolated
/// source, and return the build's outcome (its refusal, if any) with the
/// families, static formal runs and response rows observed while planning it.
fn build(example: &str, suppress_reissue: bool) -> Observed {
    let path = repository().join(format!("examples/{example}/{example}.ken"));
    build_source(example, &std::fs::read_to_string(&path).unwrap(), suppress_reissue)
}

fn build_source(example: &str, source: &str, suppress_reissue: bool) -> Observed {
    build_source_with(example, source, suppress_reissue, None)
}

/// As `build_source`; `Some(opposite)` runs the build inside the aggregate
/// ownership meet guard's root companion window, on the build's own thread,
/// and observes the guard's refusals.
fn build_source_with(
    example: &str,
    source: &str,
    suppress_reissue: bool,
    meet_companion: Option<bool>,
) -> Observed {
    build_source_observed(example, source, suppress_reissue, meet_companion, false)
}

/// As `build_source_with`; `drop_capturing_workers` runs the build with the
/// template-only decision ignoring the capturing-worker class of its census,
/// on the build's own thread.
fn build_source_observed(
    example: &str,
    source: &str,
    suppress_reissue: bool,
    meet_companion: Option<bool>,
    drop_capturing_workers: bool,
) -> Observed {
    let roots = [repository().join("catalog/packages")];
    let artifacts = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        // The CLI runs native-build on its 256 MiB elaboration worker; this
        // calls the library directly, so it supplies the same stack.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                let run = || {
                    ken_runtime::with_selected_pending_call_admissions(|| {
                    ken_runtime::with_boundary_environment_owner_refusal_observations(|| {
                        ken_runtime::with_static_formal_run_observations(|| {
                            ken_runtime::with_closure_argument_response_row_observations(|| {
                                ken_runtime::with_closure_argument_owner_refusal_families(|| {
                                    let build = || ken_cli::build_native_program_with_roots(
                                        source,
                                        ken_cli::SourceFormat::Ken,
                                        &roots,
                                        "native-program",
                                        artifacts.path(),
                                        profile(),
                                    );
                                    if drop_capturing_workers {
                                        ken_runtime::with_template_only_capturing_worker_consumers_ignored(build)
                                    } else {
                                        build()
                                    }
                                })
                            })
                        })
                    })
                    })
                };
                let windowed = || {
                    if let Some(opposite) = meet_companion {
                        ken_runtime::with_aggregate_ownership_meet_refusal_observations(|| {
                            ken_runtime::with_aggregate_ownership_meet_root_companion(opposite, run)
                        })
                    } else {
                        (run(), Vec::new())
                    }
                };
                let definitions = || {
                    ken_runtime::with_capturing_worker_definition_observations(|| {
                        ken_runtime::with_template_only_override_observations(|| {
                            if suppress_reissue {
                                ken_runtime::with_suppressed_closure_argument_continuation_reissue(windowed)
                            } else {
                                windowed()
                            }
                        })
                    })
                };
                let cycles = || ken_runtime::with_tail_call_cycle_observations(definitions);
                let dispatches = || ken_runtime::with_labelled_dispatch_observations(cycles);
                let ((observed, frame_slots), attempts) =
                    ken_runtime::with_scalar_join_feedback_attempts(|| {
                        ken_runtime::with_frame_slot_observations(dispatches)
                    });
                let (observed, labelled_dispatches) = observed;
                let (((observed, template_only_overrides), worker_definitions), tail_call_cycles) =
                    observed;
                let ((((((built, families), rows), runs), environment_refusals), admissions), meet_refusals) =
                    observed;
                let (built, refusal, code) = match built {
                    Ok(_) => (true, String::new(), String::new()),
                    Err(error) => {
                        assert_eq!(
                            std::fs::read_dir(artifacts.path()).unwrap().count(),
                            0,
                            "{example}: a refused build leaves no artifact"
                        );
                        (false, error.to_string(), error.code().as_str().to_owned())
                    }
                };
                Observed {
                    built,
                    refusal,
                    code,
                    families,
                    runs,
                    rows,
                    meet_refusals,
                    environment_refusals,
                    template_only_overrides,
                    admissions,
                    attempts: attempts.iter().map(|build| build.attempts).sum(),
                    worker_definitions,
                    tail_call_cycles,
                    labelled_dispatches,
                    frame_slots,
                }
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

/// The capture-run law of evt_4am0xtzw1as1j, derived here from the
/// specialization's raw argument list rather than from the planner's
/// offset helper: the run of the argument at `formal` starts after the
/// entry parameters, the first run ordinal, and every run stored before it.
/// A capturing closure's worker keys its static arguments by capture
/// ordinal, which is the formal's entry position less the source's
/// parameters (evt_43ap16xv8serv); a declaration's keys them by position.
fn expected_run(run: &StaticFormalRunObservation) -> Vec<u32> {
    let key = if run.capturing_scope {
        run.formal
            .checked_sub(run.source_parameters)
            .expect("a capturing closure's static formal is one of its captures")
    } else {
        run.formal
    };
    let index = run
        .arguments
        .iter()
        .position(|&(position, _)| position == key)
        .expect("the formal is one of the specialization's static arguments");
    assert_eq!(
        run.arguments.iter().filter(|&&(position, _)| position == key).count(),
        1,
        "exactly one static argument at the formal"
    );
    let preceding: u32 = run.arguments[..index].iter().map(|&(_, captures)| captures).sum();
    let start = run.entry_parameters + run.first_run_ordinal + preceding;
    (start..start + run.arguments[index].1).collect()
}

fn assert_specialized_template_carriage(label: &str, records: &[TemplateOnlyOverrideObservation]) {
    eprintln!("{label}: {} template-only overrides: {records:?}", records.len());
    for row in records {
        assert!(
            row.installed_is_specialized && !row.installed_is_raw && row.specialized_differs_from_raw,
            "{label}: the function-local map must carry the specialized template, not the raw one: {row:?}"
        );
    }
}

/// Build `example` with and without the continuation re-issue. The re-issued
/// build passes the bracket placement refusal and every closure-argument
/// family, and `boundary` names the refusal it stops at instead.
fn assert_moves_past_placement(example: &str, boundary: fn(&str, &Observed)) -> Observed {
    let reissued = build(example, false);
    assert!(
        reissued.families.iter().all(|family| *family != STATIC_CLOSURE_RESPONSE_FAMILY),
        "{example}: a static response argument refused as a static closure value: {:?}",
        reissued.families
    );
    assert!(
        reissued
            .families
            .iter()
            .all(|family| !CLOSED_FAMILIES.contains(family)),
        "{example}: a family this slice closes refused: {:?}; {}",
        reissued.families,
        reissued.refusal
    );
    // Evidence for the per-worker table: every capturing worker, live or
    // dead, and for a live one the first Function whose emitted instruction
    // referenced it. Printed before the build assertion so a refusal keeps it.
    for (compilation, table) in reissued.worker_definitions.iter().enumerate() {
        for worker in table {
            eprintln!("{example}: compilation {compilation}: capturing worker {worker:?}");
        }
    }
    assert_ne!(
        reissued.refusal, BRACKET_PLACEMENT_REFUSAL,
        "{example}: the dead copy's bracket settlement still refuses its placement"
    );
    assert!(
        !reissued.refusal.contains(WORKER_TEMPLATE_REFUSAL),
        "{example}: regressed to the C4 refusal: {}",
        reissued.refusal
    );
    boundary(example, &reissued);
    assert_specialized_template_carriage(example, &reissued.template_only_overrides);
    assert!(
        reissued.families.is_empty(),
        "{example}: a closure-argument family refused: {:?}",
        reissued.families
    );
    assert!(
        reissued.families.iter().all(|family| !REISSUED_FAMILIES.contains(family)),
        "{example}: a re-issued continuation family refused: {:?}",
        reissued.families
    );
    assert!(
        reissued.families.iter().all(|family| *family != RESPONSE_FAMILY && *family != BRACKET_FAMILY),
        "{example}: a response family refused: {:?}",
        reissued.families
    );
    // No response or bracket row is left owned by the replaced declaration,
    // and the owner law admits every row it was issued.
    for row in &reissued.rows {
        assert!(!row.root_is_replaced_declaration, "{example}: {row:?}");
        assert_eq!(row.owner_refusal, None, "{example}: {row:?}");
    }

    // The static formal the continuations hold across a suspension crosses
    // as its capture run, in the specialization's own entry coordinates.
    assert!(!reissued.runs.is_empty(), "{example}: no static formal was projected");
    for run in &reissued.runs {
        assert_eq!(run.argument_captures as usize, run.positions.len(), "{example}: {run:?}");
        assert_eq!(run.positions, expected_run(run), "{example}: {run:?}");
        assert!(
            run.positions.iter().all(|&position| {
                position >= run.entry_parameters
                    && position < run.entry_parameters + run.entry_captures
            }),
            "{example}: the run lies inside the entry captures: {run:?}"
        );
    }

    let reverted = build(example, true);
    assert!(reverted.refusal.contains(LSCA_REFUSAL), "{example}: {}", reverted.refusal);
    let first = *reverted.families.first().unwrap_or_else(|| {
        panic!("{example}: no family refused without the re-issue: {}", reverted.refusal)
    });
    assert!(
        REISSUED_FAMILIES.contains(&first),
        "{example}: without the re-issue the first refusing family is {first}; all {:?}",
        reverted.families
    );
    reissued
}

/// The closure-argument specialization an admission's emission owner names,
/// read off its `Debug` text; `None` for any other owner.
fn closure_argument_owner(owner: &str) -> Option<u32> {
    owner
        .strip_prefix("ClosureArgument(ClosureArgumentSpecializationId(")?
        .strip_suffix("))")?
        .parse()
        .ok()
}

/// The bracket settlement's placement refusal (brackets.rs:478), which
/// line_service and supervisor stopped at before
/// RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY: every region filed at the
/// marked S is placed at a continuation specialization, and the dead
/// closure-argument copy lowering S matches none of them.
const BRACKET_PLACEMENT_REFUSAL: &str = concat!(
    "ObjectEmission/checked_process_object: Cranelift backend failure: native static ",
    "transition planner invariant failed; please report this compiler bug: a marked ",
    "bracket settlement is lowered outside its K call's emission placement"
);

/// The fixture or example builds to close. The build moves past pending-call
/// admission, the C4 worker disposition refusal, the value-position refusal,
/// the bracket settlement (its K transfers through the row's own context) and
/// the checked-IH captured environment, whose static argument run words are
/// admitted by the plan's ruled run
/// (RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE), and completes, so
/// every close pass of lowering has run.
fn assert_builds_to_close(label: &str, observed: &Observed) {
    assert!(
        observed.built,
        "{label}: the native build refused before close: {} {}",
        observed.code, observed.refusal
    );
}

/// Every pending-call admission the build issued, plan by plan: the producers
/// admitted under closure-argument owners, with their copies.
///
/// Durable invariant (Architect evt_1pjp65wb03zc4, AC-1). MEASURED: the
/// planner's issued admissions, keyed by (emission owner, producer).
/// CLAIMED: a producer some closure-argument copy lowers is admitted once per
/// copy under its own `ClosureArgument(S)` owner, and never under a raw
/// `Predeclared` owner: the replaced declaration's unit never executes. Every
/// other producer keeps exactly one admission, under its one raw owner. THE
/// GAP: which outcome each copy reaches is the caller's assertion.
///
/// Each attempt of the build has one plan, and each plan is judged alone.
fn assert_admitted_per_specialization(label: &str, observed: &Observed) -> Vec<CopiesByProducer> {
    eprintln!("{label}: {} pending-call admissions: {:?}", observed.admissions.len(), observed.admissions);
    let mut plans = std::collections::BTreeMap::<usize, Vec<&SelectedPendingCallAdmissionObservation>>::new();
    for admission in &observed.admissions {
        plans.entry(admission.plan).or_default().push(admission);
    }
    assert!(
        plans.keys().copied().eq(0..observed.attempts),
        "{label}: {} attempts, and admissions in the plans {:?}",
        observed.attempts,
        plans.keys()
    );
    plans.values().map(|admissions| admitted_in_one_plan(label, admissions)).collect()
}

/// For each producer that closure-argument copies lower, the outcome under each.
type CopiesByProducer =
    std::collections::BTreeMap<u32, Vec<(u32, SelectedPendingCallOutcomeObservation)>>;

fn admitted_in_one_plan(
    label: &str,
    admissions: &[&SelectedPendingCallAdmissionObservation],
) -> CopiesByProducer {
    let mut by_producer = std::collections::BTreeMap::<u32, Vec<&SelectedPendingCallAdmissionObservation>>::new();
    for &admission in admissions {
        by_producer.entry(admission.producer).or_default().push(admission);
    }
    let mut copied = std::collections::BTreeMap::new();
    for (producer, admissions) in by_producer {
        if admissions.iter().any(|admission| closure_argument_owner(&admission.emission_owner).is_some()) {
            let copies = admissions
                .iter()
                .map(|admission| {
                    let id = closure_argument_owner(&admission.emission_owner).unwrap_or_else(|| {
                        panic!("{label}: producer {producer} admitted under a raw owner beside its copies: {admissions:?}")
                    });
                    (id, admission.outcome.clone())
                })
                .collect::<Vec<_>>();
            let ids = copies.iter().map(|(id, _)| *id).collect::<std::collections::BTreeSet<_>>();
            assert_eq!(ids.len(), copies.len(), "{label}: producer {producer} admitted twice under one copy: {copies:?}");
            copied.insert(producer, copies);
        } else {
            assert_eq!(admissions.len(), 1, "{label}: producer {producer} without copies has one admission: {admissions:?}");
            assert!(
                admissions[0].emission_owner.starts_with("Predeclared("),
                "{label}: producer {producer}: {admissions:?}"
            );
        }
    }
    assert!(!copied.is_empty(), "{label}: no producer is admitted under a closure-argument owner");
    copied
}

/// As `assert_admitted_per_specialization`, for a fixture whose copied
/// producers are all admitted `NotApplicable`: one copy per closure-argument
/// specialization whose response rows the build issues, so each copy reached
/// its own unit and context (without its own context, a copy is refused
/// `MissingDeclaredMembers` instead).
fn assert_not_applicable_per_specialization(label: &str, observed: &Observed) {
    for (plan, admitted) in assert_admitted_per_specialization(label, observed).iter().enumerate() {
        let rooted = observed
            .rows
            .iter()
            .filter(|row| row.plan == plan)
            .filter_map(|row| row.root_specialization)
            .collect::<std::collections::BTreeSet<_>>();
        let mut compared = 0;
        for (producer, copies) in admitted {
            let ids = copies.iter().map(|(id, _)| *id).collect::<std::collections::BTreeSet<_>>();
            // A library function that takes a closure has copies of its own.
            if ids.is_disjoint(&rooted) {
                continue;
            }
            compared += 1;
            assert_eq!(
                ids, rooted,
                "{label}, plan {plan}: producer {producer} is admitted once per specialization its response rows are issued for"
            );
            for (id, outcome) in copies {
                assert_eq!(
                    *outcome,
                    SelectedPendingCallOutcomeObservation::NotApplicable,
                    "{label}, plan {plan}: producer {producer} under ClosureArgument({id})"
                );
            }
        }
        assert!(compared > 0, "{label}, plan {plan}: no producer is admitted for an issued specialization");
    }
}

// line_service refuses nowhere now: it builds to close. The name is the one
// CI's recorded timings look up.
//
// Durable invariant. MEASURED: the build outcome, the absence of the placement
// and C4 refusals, and the plan families recorded while line_service builds,
// with and without the continuation re-issue; the entry positions each static
// formal `next` projects to; the pending-call admissions; and the per-worker
// definition table. CLAIMED: the continuation, response and aggregate families
// are issued per specialization, static closure response arguments are
// substituted, closure-argument units are lowered under their own
// `ClosureArgument(S)` owner, pending-call admission is issued once per copy,
// and a capturing closure worker's Function is lowered only once an emitted
// instruction of a finished Function references it (Architect route ruling,
// demand-driven definition): a copy with no emitted caller is never lowered,
// while every lowered worker has a first emitting caller. A generated context
// that returns such a worker's Result, and the checked calls every generated
// context emits, pass the closes that range over them. THE GAP: the artifact
// is not run here; cat_linux_abi_exit_network_service compares it with the
// interpreter. The table shows which workers were lowered, not that the dead
// ones are unreachable at run time.
#[test]
fn line_service_refusal_moves_past_closure_argument_continuation_lowering() {
    let observed = assert_moves_past_placement("line_service", assert_builds_to_close);
    assert_not_applicable_per_specialization("line_service", &observed);
    assert_dispatches_only_reachable_labels("line_service", &observed);
    assert!(
        !observed.worker_definitions.is_empty(),
        "line_service: no worker definition table"
    );
    for table in &observed.worker_definitions {
        assert!(
            table.iter().any(|worker| worker.live) && table.iter().any(|worker| !worker.live),
            "line_service: the table has a live and a dead capturing worker: {table:?}"
        );
        for worker in table {
            assert_eq!(
                worker.live,
                worker.first_caller.is_some(),
                "line_service: a worker is lowered exactly when an emitted caller demands it: {worker:?}"
            );
        }
    }
    assert_no_call_kept_on_a_cycle("line_service", &observed.tail_call_cycles);
    assert_frames_are_bounded("line_service", &observed.frame_slots);
}

/// One declaration, `run_actions`, takes a static closure argument `next` and
/// is called with two different closures, so two closure-argument
/// specializations replace it. Its body performs a bracketed effect whose
/// response continuation it owns, which gives each specialization both a
/// response row and a marked bracket row.
const TWO_SPECIALIZATION_BRACKET: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    withBuffer)

proc run_actions
      (actions : List Unit) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      host_bind
        AFull
        (Result ResourceError (ResourceBracketResult Unit Unit))
        ExitCode
        (withBuffer
          AFull
          Unit
          Unit
          (16 : Int)
          (λbuffer.
            host_bind
              AFull
              (Result ResourceError BufferSpan)
              (ResourceBodyResult Unit Unit)
              (thaw AFull buffer (2 : Int) (bytes_encode "hello"))
              (λanswer.
                match answer {
                  Ok _ ↦ host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
                  Err _ ↦
                    host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
                })))
        (λ_. run_actions rest next)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦
          run_actions
            (Cons Unit MkUnit (Nil Unit))
            (λ_. host_pure AFull ExitCode ExitCode.Success);
        Cons _ _ ↦
          run_actions
            (Cons Unit MkUnit (Nil Unit))
            (λ_. host_pure AFull ExitCode (ExitCode.Failure (1 : UInt8)))
      }
  }
"#;

/// `TWO_SPECIALIZATION_BRACKET` with a write in the bracket instead of `thaw`.
/// `thaw` checks its operands first, so it is a choice between a step and an
/// answer, which is performed where it stands and issues no response row. The
/// write has nothing to choose, so each copy is issued a row for it.
fn two_specialization_bracket_with_a_write() -> String {
    let mut source = TWO_SPECIALIZATION_BRACKET.to_owned();
    for (old, new) in [
        ("import Capability.Process.Exit (host_bind, host_pure)", "import Capability.Console.Text (write)\n\nimport Capability.Process.Exit (host_bind, host_console, host_pure)"),
        ("\n\nimport Capability.System.Buffer (BufferHandle, thaw)", ""),
        ("(Result ResourceError BufferSpan)", "(Result IOError Unit)"),
        ("(thaw AFull buffer (2 : Int) (bytes_encode \"hello\"))", "(host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"hello\")))"),
        ("λbuffer.", "λ_."),
    ] {
        assert_eq!(source.matches(old).count(), 1, "{old}");
        source = source.replacen(old, new, 1);
    }
    source.replace("visits [FS] =", "visits [FS, Console] =")
}

/// `TWO_SPECIALIZATION_BRACKET` called with one closure, so exactly one
/// declaration specialization replaces `run_actions`, with the same recursive,
/// bracketed body and re-issued response and bracket continuations.
const ONE_SPECIALIZATION_BRACKET: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    withBuffer)

proc run_actions
      (actions : List Unit) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      host_bind
        AFull
        (Result ResourceError (ResourceBracketResult Unit Unit))
        ExitCode
        (withBuffer
          AFull
          Unit
          Unit
          (16 : Int)
          (λbuffer.
            host_bind
              AFull
              (Result ResourceError BufferSpan)
              (ResourceBodyResult Unit Unit)
              (thaw AFull buffer (2 : Int) (bytes_encode "hello"))
              (λanswer.
                match answer {
                  Ok _ ↦ host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
                  Err _ ↦
                    host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
                })))
        (λ_. run_actions rest next)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  run_actions
    (Cons Unit MkUnit (Nil Unit))
    (λ_. host_pure AFull ExitCode ExitCode.Success)
"#;

/// `ONE_SPECIALIZATION_BRACKET`'s `run_actions`, run once per program
/// argument: a self tail call from a bracket's continuation. `units` turns
/// each argument into a unit; its own recursion is not a tail call.
const BRACKET_PER_ARGUMENT: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    withBuffer)

proc run_actions
      (actions : List Unit) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      host_bind
        AFull
        (Result ResourceError (ResourceBracketResult Unit Unit))
        ExitCode
        (withBuffer
          AFull
          Unit
          Unit
          (16 : Int)
          (λbuffer.
            host_bind
              AFull
              (Result ResourceError BufferSpan)
              (ResourceBodyResult Unit Unit)
              (thaw AFull buffer (2 : Int) (bytes_encode "hello"))
              (λanswer.
                match answer {
                  Ok _ ↦ host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
                  Err _ ↦
                    host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
                })))
        (λ_. run_actions rest next)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      run_actions
        (units arguments)
        (λ_. host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)))
  }

fn units (xs : List Bytes) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons _ rest ↦ Cons Unit MkUnit (units rest) }
"#;

/// A self tail call with no bracket, once per program argument. It walks the
/// argument list itself, so nothing else in the program recurses.
const LOOP_PER_ARGUMENT: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

proc run_actions
      (actions : List Bytes) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      host_bind AFull Unit ExitCode (host_pure AFull Unit MkUnit) (λ_. run_actions rest next)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      run_actions arguments (λ_. host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)))
  }
"#;

/// A selected pending call inside a declaration that two closure-argument
/// specializations replace. `delayed` recurses, so it is not inlined, and
/// takes the static closure `done`, called with two different closures. Its
/// recursive arm binds the result of `selected_body`, whose source Match
/// constructs that result in both arms with differing bodies. Two arms share the
/// constructor `MkFileError`, so one stops at the inner choice and the bind stays
/// data: the shape a selected pending call validates by its response owner.
const TWO_SPECIALIZATION_NESTED_PENDING: &str = r#"program capabilities FS APartial
import Capability.Console.Text (flush, print_line)
import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
proc selected_body (read : Result FileError Bytes) (message : String)
  : Unit -> HostIO APartial Unit visits [Console] =
  \_. match read {
    Err (MkFileError _ (Some _) _) |-> host_console APartial Unit (print_line message) ;
    Err (MkFileError _ None _) |-> host_pure APartial Unit MkUnit ;
    Ok _ |-> host_bind APartial (Result IOError Unit) Unit
      (host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure APartial Unit MkUnit)
  }

proc delayed (actions : List Unit) (read : Result FileError Bytes) (done : Unit -> HostIO APartial ExitCode)
  : HostIO APartial ExitCode visits [Console] =
  match actions {
    Nil |-> done MkUnit ;
    Cons _ rest |-> host_bind APartial Unit ExitCode
      (selected_body read "captured" MkUnit)
      (\_. delayed rest read done)
  }

proc main (_input : ProcessInput) (caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind APartial (Result FileError Bytes) ExitCode
        (host_fs APartial (Result FileError Bytes)
          (readFile APartial cap (bytes_encode "missing.bin")))
        (\read. match read {
          Err _ |-> delayed (Cons Unit MkUnit (Nil Unit)) read (\_. host_pure APartial ExitCode ExitCode.Success) ;
          Ok _ |-> delayed (Cons Unit MkUnit (Nil Unit)) read (\_. host_pure APartial ExitCode (ExitCode.Failure (1 : UInt8)))
        })
  }
"#;

/// The same without a nested pattern. The choice is performed where it stands.
const TWO_SPECIALIZATION_SELECTED_PENDING: &str = r#"program capabilities FS APartial
import Capability.Console.Text (flush, is_terminal, print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc selected_body (terminal : Bool) (message : String)
  : Unit -> HostIO APartial Unit visits [Console] =
  \_. match terminal {
    False |-> host_console APartial Unit (print_line message) ;
    True |-> host_bind APartial (Result IOError Unit) Unit
      (host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure APartial Unit MkUnit)
  }

proc delayed (actions : List Unit) (terminal : Bool) (done : Unit -> HostIO APartial ExitCode)
  : HostIO APartial ExitCode visits [Console] =
  match actions {
    Nil |-> done MkUnit ;
    Cons _ rest |-> host_bind APartial Unit ExitCode
      (selected_body terminal "captured" MkUnit)
      (\_. delayed rest terminal done)
  }

proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  host_bind APartial Bool ExitCode
    (host_console APartial Bool (is_terminal ConsoleStream.Stdout))
    (\terminal. match terminal {
      False |-> delayed (Cons Unit MkUnit (Nil Unit)) terminal (\_. host_pure APartial ExitCode ExitCode.Success) ;
      True |-> delayed (Cons Unit MkUnit (Nil Unit)) terminal (\_. host_pure APartial ExitCode (ExitCode.Failure (1 : UInt8)))
    })
"#;

// Durable invariant (Architect evt_107hv7m9hgg21 AC-1, evt_1pjp65wb03zc4).
// MEASURED: the pending-call admissions issued for TWO_SPECIALIZATION_NESTED_PENDING,
// the closure-argument families recorded, that the native build succeeds, and
// the artifact's exit status, stdout and stderr against the interpreter's run
// of the same source (CAPACITY AC-1d, Steward evt_6a4qwn2ta0epj). CLAIMED: the
// selected pending call in `delayed` is admitted ValidatedResponseOwner once
// per closure-argument copy, under its own `ClosureArgument(S)` owner and
// never under the replaced declaration's raw owner: each copy finds its own
// recursive unit and its own generated context, validates both source arms by
// a static response owner of its own, never one another copy uses, and the
// copies agree on the owner-free route, its source provenance and the
// (arm, body) of every leaf. The owner validator
// admits each witness, so no closure-argument family refuses. Two copies,
// because the source passes two different closures. Both copies then lower
// and run, and the program's observable result is the interpreter's. THE
// GAP: the row does not observe bracket settlement multi-id entries. "0
// multi-id settlements" is not claimed here: it transfers to
// RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE (Steward evt_4pcj1qrcyhqwd). The
// file is missing in both lanes, so both take the same arm of `main`; the other
// arm is not run. The program without a nested pattern is compared with the
// interpreter only: its console streams are non-terminal in both lanes.
#[test]
fn selected_pending_call_is_validated_once_per_closure_argument_specialization() {
    let label = "two-specialization selected pending";
    let performed = build_and_run_source(label, TWO_SPECIALIZATION_SELECTED_PENDING);
    assert_native_matches_interpreter(label, &performed);
    let run = build_and_run_source(label, TWO_SPECIALIZATION_NESTED_PENDING);
    assert_native_matches_interpreter(label, &run);
    let observed = &run.observed;
    assert!(
        observed.families.is_empty(),
        "{label}: a closure-argument owner family refused: {:?}",
        observed.families
    );
    for copied in assert_admitted_per_specialization(label, observed) {
        let [(producer, copies)] = copied.iter().collect::<Vec<_>>()[..] else {
            panic!("{label}: expected one copied producer: {copied:?}")
        };
        assert_eq!(copies.len(), 2, "{label}: producer {producer}: one admission per closure: {copies:?}");
        let mut routes = std::collections::BTreeSet::new();
        let mut leaves = std::collections::BTreeSet::new();
        let mut response_owners = Vec::new();
        for (id, outcome) in copies {
            let SelectedPendingCallOutcomeObservation::ValidatedResponseOwner {
                candidates,
                defining_function,
                visited,
                traversed_families,
                gates,
                gate_binder_pairs,
            } = outcome
            else {
                panic!("{label}: producer {producer} under ClosureArgument({id}) is not owner-validated: {outcome:?}")
            };
            routes.insert(format!("{defining_function:?} {visited:?} {traversed_families:?} {gates:?} {gate_binder_pairs:?}"));
            leaves.insert(candidates.iter().map(|candidate| (candidate.arm, candidate.body)).collect::<Vec<_>>());
            response_owners.push(
                candidates
                    .iter()
                    .map(|candidate| match candidate.callee {
                        ken_runtime::SelectedPendingCalleeObservation::StaticResponseOwner(owner) => owner,
                        ken_runtime::SelectedPendingCalleeObservation::OrdinarySpecialization(_) => {
                            panic!("{label}: a leaf under ClosureArgument({id}) is not validated by a response owner: {candidates:?}")
                        }
                    })
                    .collect::<std::collections::BTreeSet<_>>(),
            );
            assert_eq!(
                candidates.iter().map(|candidate| candidate.arm).collect::<Vec<_>>(),
                vec![0, 1],
                "{label}: both source arms are admitted under ClosureArgument({id})"
            );
        }
        assert_eq!(routes.len(), 1, "{label}: the copies agree on the owner-free route: {routes:?}");
        assert_eq!(leaves.len(), 1, "{label}: the copies admit the same source leaves: {leaves:?}");
        for (index, owners) in response_owners.iter().enumerate() {
            for other in &response_owners[index + 1..] {
                assert!(
                    owners.is_disjoint(other),
                    "{label}: two copies are validated by one response owner: {response_owners:?}"
                );
            }
        }
    }
}

/// A source that builds natively: the admissions and refused families
/// observed while building it, its artifact's run, and the interpreter's run
/// of the same source.
struct NativeRun {
    observed: Observed,
    /// The finished Functions that called themselves as emitted.
    self_tail_calls: Vec<SelfTailCallObservation>,
    native_status: Option<i32>,
    native_stdout: Vec<u8>,
    native_stderr: Vec<u8>,
    interpreted: ken_runtime::EffectObservation,
}

/// The native stack every artifact here runs on: Linux's default soft limit,
/// stated so that no row depends on the shell or runner it starts from
/// (`agent/playbooks/tools/stated-stacks.md`). The constant-stack rows' claim
/// is about this bound: without their loop, each needs more than it.
const NATIVE_STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

/// Build `example` in process as `build_source` does, but require the build
/// to succeed; then run the artifact, and the interpreter on the same source.
fn build_and_run_source(example: &str, source: &str) -> NativeRun {
    build_and_run_source_with(example, source, &[b"native-program".to_vec()])
}

/// [`build_and_run_source`] with the program's arguments.
fn build_and_run_source_with(example: &str, source: &str, arguments: &[Vec<u8>]) -> NativeRun {
    let roots = [repository().join("catalog/packages")];
    let artifacts = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        // The same 256 MiB stack `build_source_observed` supplies.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                let ((((built, families), admissions), self_tail_calls), attempts) =
                    ken_runtime::with_scalar_join_feedback_attempts(|| {
                        ken_runtime::with_self_tail_call_observations(|| {
                            ken_runtime::with_selected_pending_call_admissions(|| {
                                ken_runtime::with_closure_argument_owner_refusal_families(|| {
                                    ken_cli::build_native_program_with_roots(
                                        source,
                                        ken_cli::SourceFormat::Ken,
                                        &roots,
                                        "native-program",
                                        artifacts.path(),
                                        profile(),
                                    )
                                })
                            })
                        })
                    });
                let compiled = built
                    .unwrap_or_else(|error| panic!("{example}: the native build refused: {error}"));
                let mut command = std::process::Command::new(&compiled.artifact.executable_path);
                command
                    .env_remove("RUST_MIN_STACK")
                    .args(arguments.iter().map(|argument| std::ffi::OsStr::from_bytes(argument)))
                    .current_dir(artifacts.path());
                // SAFETY: `setrlimit` is async-signal-safe, and the closure
                // reads only a constant.
                unsafe {
                    command.pre_exec(|| {
                        let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                        if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) != 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        limit.rlim_cur = NATIVE_STACK_BYTES;
                        if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        Ok(())
                    });
                }
                let process = command
                    .output()
                    .unwrap_or_else(|error| panic!("{example}: native run: {error:?}"));
                let mut host = ken_interp::CaptureHost::new(Vec::new());
                let interpreted = ken_cli::run_program_effect_observation(
                    source,
                    ken_cli::SourceFormat::Ken,
                    &roots,
                    arguments,
                    &[],
                    artifacts.path().as_os_str().as_encoded_bytes(),
                    &mut host,
                )
                .unwrap_or_else(|error| panic!("{example}: interpreter run: {error:?}"));
                NativeRun {
                    observed: Observed {
                        built: true,
                        refusal: String::new(),
                        code: String::new(),
                        families,
                        runs: Vec::new(),
                        rows: Vec::new(),
                        meet_refusals: Vec::new(),
                        environment_refusals: Vec::new(),
                        template_only_overrides: Vec::new(),
                        admissions,
                        attempts: attempts.iter().map(|build| build.attempts).sum(),
                        worker_definitions: Vec::new(),
                        tail_call_cycles: Vec::new(),
                        labelled_dispatches: Vec::new(),
                        frame_slots: Vec::new(),
                    },
                    self_tail_calls,
                    native_status: process.status.code(),
                    native_stdout: process.stdout,
                    native_stderr: process.stderr,
                    interpreted,
                }
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

/// The artifact's observable result is the interpreter's.
fn assert_native_matches_interpreter(label: &str, run: &NativeRun) {
    assert_eq!(run.interpreted.terminal_error, None, "{label}: interpreter terminal error");
    assert_eq!(run.native_status, Some(run.interpreted.exit_status), "{label}: exit status");
    assert_eq!(
        String::from_utf8_lossy(&run.native_stdout),
        String::from_utf8_lossy(&run.interpreted.stdout),
        "{label}: stdout"
    );
    assert_eq!(
        String::from_utf8_lossy(&run.native_stderr),
        String::from_utf8_lossy(&run.interpreted.stderr),
        "{label}: stderr"
    );
}

/// `count` program arguments, each one byte.
fn arguments(count: usize) -> Vec<Vec<u8>> {
    vec![b"x".to_vec(); count]
}

/// The self calls of the one finished Function that implements `declaration`:
/// as emitted, and as defined. A choice whose answer has no scalar join makes the
/// build start over once, with a carried join, so there is one row for each
/// attempt; the last is the Function that is linked.
fn self_calls_of(label: &str, run: &NativeRun, declaration: &str) -> (usize, usize) {
    let symbol = format!("decl:native-program::{declaration}");
    let rows = run
        .self_tail_calls
        .iter()
        .filter(|row| row.declaration.as_deref() == Some(&symbol))
        .collect::<Vec<_>>();
    let functions = rows.iter().map(|row| row.function).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        functions.len(),
        1,
        "{label}: one Function of {declaration} calls itself: {:?}",
        run.self_tail_calls
    );
    let row = rows.last().expect("one row at least");
    (row.emitted, row.remaining)
}

// Durable invariant (RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK AC-1 and
// AC-3). MEASURED: the artifact of BRACKET_PER_ARGUMENT run with 2000
// arguments on an 8 MiB stack against the interpreter's run of the same
// source; and the calls to itself in the finished Function of each recursive
// declaration, before and after the loop rewrite. CLAIMED: a self tail call
// made from a bracket's continuation runs in constant native stack. A call per
// iteration needs 5,904 bytes of it here, so without the rewrite the artifact
// dies of SIGSEGV at 1413 arguments. `units` recurses in a constructor field,
// so its calls are not tail calls and every one must stay. THE GAP: the count
// is what the interpreter runs in reasonable time.
// `rt_native_loop_node_release` runs the same loop natively for 20,000.
#[test]
fn bracketed_self_tail_call_runs_in_constant_native_stack() {
    let label = "bracket per argument";
    let run = build_and_run_source_with(label, BRACKET_PER_ARGUMENT, &arguments(2000));
    assert_native_matches_interpreter(label, &run);
    assert_eq!(run.native_status, Some(7), "{label}: the program ran to its own exit");
    let (emitted, remaining) = self_calls_of(label, &run, "run_actions");
    assert!(emitted > 0, "{label}: lowering emits run_actions's self tail calls");
    assert_eq!(remaining, 0, "{label}: run_actions still calls itself");
    let (emitted, remaining) = self_calls_of(label, &run, "units");
    assert!(emitted > 0, "{label}: lowering emits units's self calls");
    assert_eq!(remaining, emitted, "{label}: a call of units that is not a tail call is gone");
}

// Durable invariant (RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK AC-2).
// MEASURED: the artifact of LOOP_PER_ARGUMENT run with 60000 arguments on an
// 8 MiB stack against the interpreter's run. CLAIMED: a self tail call with no
// bracket runs in constant native stack too. A call per iteration needs about
// 700 bytes of it here, so without the rewrite the artifact dies of SIGSEGV at
// 12,004 arguments. THE GAP: one shape of loop.
#[test]
fn bracket_free_self_tail_call_runs_in_constant_native_stack() {
    let label = "loop per argument";
    let run = build_and_run_source_with(label, LOOP_PER_ARGUMENT, &arguments(60_000));
    assert_native_matches_interpreter(label, &run);
    assert_eq!(run.native_status, Some(7), "{label}: the program ran to its own exit");
}

fn rows_of<'o>(observed: &'o Observed, family: &str) -> Vec<&'o ClosureArgumentResponseRowObservation> {
    observed.rows.iter().filter(|row| row.family == family).collect()
}

// Durable invariant (Architect evt_6d2vh7xze0kbp). MEASURED: for every
// dispatch over a saved continuation's labels, how many labels its slot has,
// how many arms were emitted, the label compared before each arm, and the label
// of that arm's own residual. CLAIMED: a copy of a function with a static
// closure argument emits no arm for the labels only its sibling copies can
// store; every dispatch keeps an arm; and an arm answers to its own label, not
// to its place among the arms that are left. THE GAP: the arms are read here and
// not run, and no program is known to enter one. ken-runtime's
// `a_labelled_switch_runs_the_arm_of_its_label` runs the switch.
fn assert_dispatches_only_reachable_labels(label: &str, observed: &Observed) {
    let rows = &observed.labelled_dispatches;
    let sum = |count: fn(&LabelledDispatchObservation) -> usize| rows.iter().map(count).sum::<usize>();
    let (labels, arms) = (sum(|row| row.labels), sum(|row| row.arms));
    eprintln!(
        "{label}: {} labelled dispatches, {labels} labels, {arms} arms ({} for a transport, {} for another slot)",
        rows.len(),
        sum(|row| row.kept_for_transport),
        sum(|row| row.kept_for_other_slot),
    );
    assert!(arms < labels, "{label}: every label of a sibling copy has an arm: {rows:?}");
    for row in rows {
        assert!(row.arms > 0, "{label}: a dispatch has no arm: {row:?}");
        for (compared, own) in &row.arm_labels {
            assert_eq!(*compared, own.map(i64::from), "{label}: an arm answers to another label: {row:?}");
        }
    }
    let moved = rows.iter().filter(|row| {
        row.arm_labels.iter().zip(0u32..).any(|((_, own), place)| *own != Some(place))
    });
    assert!(moved.count() > 0, "{label}: every label stands at its own place: {rows:?}");
}

fn assert_issued_per_specialization(family: &str) {
    let label = "two-specialization bracket";
    let issued = build_source(label, &two_specialization_bracket_with_a_write(), false);
    // Durable invariant. MEASURED: the build outcome and the families recorded
    // on the two-specialization fixture. CLAIMED: the boundary environment
    // issuer and the result-proof builder admit a closure-argument
    // specialization's capture words per (owner, seat), closure-argument units
    // are lowered under their own owner, pending-call admission is issued per
    // copy, C4 admits the covered template-only overrides, and the checked-IH
    // captured environment admits its static argument run words, so no
    // closure-argument family refuses and the build reaches close. THE GAP: the
    // artifact is not run here, so native parity is not claimed.
    assert_builds_to_close(label, &issued);
    assert!(
        issued.families.is_empty(),
        "{label}: a closure-argument owner family refused first: {:?}",
        issued.families
    );
    assert_not_applicable_per_specialization(label, &issued);
    assert!(
        issued.families.iter().all(|refused| *refused != RESPONSE_FAMILY && *refused != BRACKET_FAMILY),
        "{label}: a response family refused: {:?}",
        issued.families
    );
    assert_dispatches_only_reachable_labels(label, &issued);
    // Its second copy, whose arms do not stand at the places of their labels.
    assert!(
        issued
            .labelled_dispatches
            .iter()
            .any(|row| matches!(row.arm_labels[..], [(_, Some(1)), (_, Some(2))])),
        "{label}: no dispatch keeps only labels 1 and 2: {:?}",
        issued.labelled_dispatches
    );
    let rows = rows_of(&issued, family);
    let roots = rows
        .iter()
        .map(|row| row.root_specialization.unwrap_or_else(|| panic!("{label}: a row not rooted at a specialization: {row:?}")))
        .collect::<std::collections::BTreeSet<_>>();
    assert!(roots.len() >= 2, "{label}: {family} needs two specializations of one owner: {rows:?}");
    assert_eq!(roots.len(), rows.len(), "{label}: one {family} row per specialization: {rows:?}");
    let ids = rows.iter().map(|row| row.id).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), rows.len(), "{label}: {family} identities are per specialization: {rows:?}");
    let replaced = rows[0].root_replaced_owner.expect("a specialization replaces an owner");
    // The function that makes the operation. For the release of a bracket it need
    // not be the replaced one, but every copy names the same.
    let operation_source = rows[0].operation_source_owner;
    for row in &rows {
        // The root is the specialization; the replaced owner is provenance.
        assert_eq!(row.root_replaced_owner, Some(replaced), "{label}: {row:?}");
        assert!(!row.root_is_replaced_declaration, "{label}: {row:?}");
        assert_eq!((row.effect_source_owner, row.operation_source_owner), (replaced, operation_source), "{label}: {row:?}");
        assert_eq!(row.owner_refusal, None, "{label}: the owner law admits {row:?}");
    }

    // Revert control: without the per-specialization issue, the same family
    // holds one row owned by the replaced declaration, which the owner law
    // refuses for that declaration.
    let reverted = build_source(label, &two_specialization_bracket_with_a_write(), true);
    let rows = rows_of(&reverted, family);
    assert!(!rows.is_empty(), "{label}: no {family} row without the re-issue");
    for row in &rows {
        assert!(row.root_is_replaced_declaration, "{label}: {row:?}");
        assert_eq!(row.root_specialization, None, "{label}: {row:?}");
        assert_eq!(row.owner_refusal, Some(replaced), "{label}: {row:?}");
    }
}

// Durable invariant (slice 2, AC-1a). MEASURED: the static response rows
// response phase B installs for a declaration two closure-argument
// specializations replace, each derived from its own specialization's
// demand, and the owner law's verdict on each. CLAIMED: every such row is
// rooted at its own specialization with its own identity, the replaced
// declaration is provenance only, and the owner validator admits it. THE
// GAP: the rows are observed at installation; the emitted artifact is built
// but not run.
#[test]
fn response_rows_are_issued_once_per_closure_argument_specialization() {
    assert_issued_per_specialization(RESPONSE_FAMILY);
}

// Durable invariant (slice 2, AC-1a), as above for the marked bracket rows:
// each specialization binds its own bracket region.
#[test]
fn bracket_rows_are_issued_once_per_closure_argument_specialization() {
    assert_issued_per_specialization(BRACKET_FAMILY);
}

// Durable invariant. MEASURED: the artifact of TWO_SPECIALIZATION_BRACKET,
// whose `main` picks the copy of `run_actions` by its arguments, run into each
// copy, against the interpreter's run. CLAIMED: both copies end in their own
// closure's answer. THE GAP: these runs enter no labelled dispatch, so they
// say nothing about which label an arm answers to;
// `assert_dispatches_only_reachable_labels` reads that.
#[test]
fn each_copy_ends_in_its_own_answer() {
    let source = TWO_SPECIALIZATION_BRACKET.replace("(1 : UInt8)", "(7 : UInt8)");
    for (count, status) in [(0, 0), (1, 7)] {
        let label = format!("two-specialization bracket, {count} arguments");
        let run = build_and_run_source_with(&label, &source, &arguments(count));
        assert_native_matches_interpreter(&label, &run);
        assert_eq!(run.native_status, Some(status), "{label}: the program ran to its own exit");
    }
}

/// The aggregate ownership meet guard's family (Architect evt_1xjke9za39d5p).
const AGGREGATE_OWNERSHIP_MEET_FAMILY: &str = "aggregates.aggregate_ownership_meet";

// Durable invariant (guard control, Architect evt_1xjke9za39d5p). MEASURED:
// the first refusing family on the two-specialization fixture when, at each
// site the aggregate ownership meet guard groups, every emitting owner that
// is not its own emission root gains a companion verdict owned by that root
// with the opposite arena answer. On this fixture that is the continuation
// specialization under each closure-argument root at parent 1011. CLAIMED:
// the guard gives one verdict per exact emitting owner, so two owners under
// one root that disagree refuse by name under
// aggregates.aggregate_ownership_meet; a guard keyed by emission root folds
// the pair into one verdict and the build refuses later, at the worker
// validator, with no family. The refusing group is observed, and must hold the pair itself:
// two exact owners under one root whose verdicts differ. THE GAP: the
// disagreeing pair is supplied by test support; no program yet puts two
// owners with differing verdicts under one root.
#[test]
fn aggregate_ownership_meet_guard_compares_exact_owners_under_one_root() {
    let label = "two-specialization bracket";
    let paired = build_source_with(label, &two_specialization_bracket_with_a_write(), false, Some(true));
    assert!(paired.refusal.contains(LSCA_REFUSAL), "{label}: {}", paired.refusal);
    let first = *paired.families.first().unwrap_or_else(|| {
        panic!("{label}: no family refused under the root companion: {}", paired.refusal)
    });
    assert_eq!(
        first, AGGREGATE_OWNERSHIP_MEET_FAMILY,
        "{label}: first refusing family {first}; all {:?}",
        paired.families
    );
    // The meet refusal is fail-fast, so exactly one group refused, and the
    // refusal was raised by the same-root pair, not by some other group.
    let [refused] = paired.meet_refusals.as_slice() else {
        panic!("{label}: expected one meet guard refusal: {:?}", paired.meet_refusals)
    };
    let same_root_disagreement = refused.inputs.iter().any(|(owner, root, arena)| {
        refused.inputs.iter().any(|(other, other_root, other_arena)| {
            owner != other && root == other_root && arena != other_arena
        })
    });
    assert!(
        same_root_disagreement,
        "{label}: the refusing group holds no two owners under one root with differing verdicts: {refused:?}"
    );
}

// Durable invariant (guard control, Architect evt_1xjke9za39d5p), the
// agreeing cell of the row above. MEASURED: the first refusing family and the
// meet guard's refusals on the two-specialization fixture when each emitting
// owner that is not its own emission root gains a companion verdict owned by
// that root with the same arena answer. CLAIMED: the guard refuses only when
// per-owner verdicts disagree; two owners under one root that agree fold as
// before, so no meet refusal is raised, no family refuses, and the build
// reaches close. A guard that refused on any same-root pair would refuse
// here. THE GAP: the agreeing pair is supplied by test support, at the
// same guarded sites where the opposite-answer row shows the companion
// reaches the guard.
#[test]
fn aggregate_ownership_meet_guard_folds_agreeing_owners_under_one_root() {
    let label = "two-specialization bracket";
    let agreeing = build_source_with(label, &two_specialization_bracket_with_a_write(), false, Some(false));
    assert!(
        agreeing.meet_refusals.is_empty(),
        "{label}: agreeing owners under one root raised a meet refusal: {:?}",
        agreeing.meet_refusals
    );
    assert!(
        agreeing.families.is_empty(),
        "{label}: a closure-argument owner family refused under the agreeing companion: {:?}",
        agreeing.families
    );
    assert_builds_to_close(label, &agreeing);
}

// Durable invariant. MEASURED: the build outcome, and no refused owner family
// or boundary environment read. CLAIMED: the single-copy fixture moves past
// owner validation, C4, the value-position refusal, the bracket settlement (its
// K transfers through the row's own context,
// RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE) and the checked-IH captured
// environment, whose static argument run words the plan's ruled run admits
// (RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE), and reaches close.
// THE GAP: the artifact is not run, so native parity is not claimed, and this
// fixture is outside the 21-region 7e D0 census, so its region placement is
// unmeasured.
// The template-only override count is 0: that is the CAPACITY 7d consumer
// census outcome, which keeps both bodies executable (Architect
// evt_7wj1gq3jm7v0n items 1 and 2; Steward evt_2cxjmfq2399xy). The earlier
// count of 2 predates 7d. A fallback of the worker disposition to template-only
// gives 2 again, so the count separates the 7d arm from that regression.
// RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE owns any change to it, and records 0
// as its starting value. With no override, no template carriage is observed
// here.
#[test]
fn one_specialization_bracket_moves_past_worker_disposition() {
    let label = "one-specialization bracket";
    let observed = build_source(label, ONE_SPECIALIZATION_BRACKET, false);
    assert_builds_to_close(label, &observed);
    assert!(
        observed.families.is_empty(),
        "{label}: a closure-argument owner family refused first: {:?}",
        observed.families
    );
    assert!(
        observed.environment_refusals.is_empty(),
        "{label}: a boundary environment read refused first: {:?}",
        observed.environment_refusals
    );
    assert_eq!(
        observed.template_only_overrides.len(),
        0,
        "{label}: the 7d census keeps both bodies executable, so none is a template-only override: {:?}",
        observed.template_only_overrides
    );
}

/// `run_actions` takes a static closure argument `next`, is called with two
/// different closures, and builds two capturing closures, both passed to the
/// recursive `after`: `λ_. next MkUnit`, and a closure whose body performs a
/// bracketed effect and recurses in its continuation. Each capturing closure
/// is specialized once per declaration copy, so each copy has two sibling
/// capturing specializations with the same scope context. The bracket body and
/// its continuation are template-only worker bodies the declaration copy
/// overrides, selected only by continuations emitted under the bracketing
/// sibling's own `ClosureArgument` root.
const SAME_SCOPE_SIBLING_TEMPLATE: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    withBuffer)

proc after
      (xs : List Unit) (k : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match xs {
    Nil ↦ k MkUnit;
    Cons _ r ↦ after r k
  }

proc run_actions
      (actions : List Unit) (flag : Bool) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      match flag {
        True ↦
          after
            rest
            (λ_.
              host_bind
                AFull
                (Result ResourceError (ResourceBracketResult Unit Unit))
                ExitCode
                (withBuffer
                  AFull
                  Unit
                  Unit
                  (16 : Int)
                  (λbuffer.
                    host_bind
                      AFull
                      (Result ResourceError BufferSpan)
                      (ResourceBodyResult Unit Unit)
                      (thaw AFull buffer (2 : Int) (bytes_encode "hello"))
                      (λanswer.
                        match answer {
                          Ok _ ↦ host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
                          Err _ ↦
                            host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
                        })))
                (λ_. run_actions rest flag next));
        False ↦ after rest (λ_. next MkUnit)
      }
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦
          run_actions
            (Cons Unit MkUnit (Nil Unit))
            True
            (λ_. host_pure AFull ExitCode ExitCode.Success);
        Cons _ _ ↦
          run_actions
            (Cons Unit MkUnit (Nil Unit))
            False
            (λ_. host_pure AFull ExitCode (ExitCode.Failure (1 : UInt8)))
      }
  }
"#;

/// The C4 refusal for a template-only override no selecting continuation of
/// the emission covers (Architect evt_1ex0p5wjccphz).
const UNCOVERED_TEMPLATE_REFUSAL: &str = concat!(
    "a capturing closure in decl:native-program::run_actions is specialized for a ",
    "closure argument, and its worker body is template-only, and no continuation ",
    "specialization this emission owns selects it; a closure-argument worker does not ",
    "compose with that yet"
);

// Durable invariant (the C4 coverage relation, Architect evt_1ex0p5wjccphz,
// retargeted under evt_7wj1gq3jm7v0n), observed through refusals; it changes
// only with those rulings. MEASURED: the code, refusal and refused families of
// the SAME_SCOPE_SIBLING_TEMPLATE build when the template-only decision
// ignores the capturing-worker class of the worker-body census, and the
// refusal of the unmutated build. CLAIMED: the sibling template body is run by
// a capturing closure worker, so the census keeps it executable; a plan that
// nonetheless treats it as template-only disagrees with that census and
// refuses at planning time by name, with no owner family refused, before the
// C4 coverage validator or override setup can run. Unmutated, the build
// raises neither the C4 coverage refusal nor the agreement refusal. The C4
// validator (closure_argument_worker_disposition_refusal) and the coverage
// relation stay in place as backstops. THE GAP: C4 is unreachable while class
// (iv) is never superseded.
#[test]
fn template_selected_under_a_capturing_sibling_covers_neither_its_scope_nor_a_sibling() {
    let label = "same-scope sibling template";
    let mutated = build_source_observed(label, SAME_SCOPE_SIBLING_TEMPLATE, false, None, true);
    assert_eq!(mutated.code, "N0003", "{label}: {}", mutated.refusal);
    assert_eq!(mutated.refusal, TEMPLATE_ONLY_CENSUS_DISAGREEMENT, "{label}");
    assert!(
        mutated.families.is_empty(),
        "{label}: a closure-argument owner family refused first: {:?}",
        mutated.families
    );
    let observed = build_source(label, SAME_SCOPE_SIBLING_TEMPLATE, false);
    assert_ne!(
        observed.refusal,
        format!("{CLOSURE_ARGUMENT_REFUSAL_PREFIX}{UNCOVERED_TEMPLATE_REFUSAL}"),
        "{label}: the C4 coverage refusal fired, so the census classified the sibling body template-only"
    );
    assert_ne!(
        observed.refusal, TEMPLATE_ONLY_CENSUS_DISAGREEMENT,
        "{label}: the census disagreement refusal fired without the mutation"
    );
}

/// The CAPACITY step 7d planning-time agreement refusal, as rendered at
/// object emission.
const TEMPLATE_ONLY_CENSUS_DISAGREEMENT: &str = concat!(
    "ObjectEmission/checked_process_object: Cranelift backend failure: native static ",
    "transition planner invariant failed; please report this compiler bug: ",
    "a template-only worker body has a consumer no generated context supersedes"
);

/// Build `source` on the CLI's 256 MiB elaboration stack and return the
/// refusal's code and text, or `None` when the build completes. With
/// `drop_capturing_workers`, the template-only decision ignores the
/// capturing-worker class of its census on this thread.
fn census_refusal(source: &str, drop_capturing_workers: bool) -> Option<(String, String)> {
    let roots = [repository().join("catalog/packages")];
    let artifacts = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                let build = || {
                    ken_cli::build_native_program_with_roots(
                        source,
                        ken_cli::SourceFormat::Ken,
                        &roots,
                        "native-program",
                        artifacts.path(),
                        profile(),
                    )
                };
                let built = if drop_capturing_workers {
                    ken_runtime::with_template_only_capturing_worker_consumers_ignored(build)
                } else {
                    build()
                };
                built.err().map(|error| (error.code().as_str().to_owned(), error.to_string()))
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

// Durable invariant (guard control, CAPACITY step 7d). MEASURED: the refusal
// of the two-specialization bracket fixture when the template-only decision
// ignores the capturing-worker class of the worker-body census, and the
// refusal without that mutation. CLAIMED: a worker body that a capturing
// closure worker runs has a consumer no generated context supersedes, so a
// plan that treats it as template-only disagrees with its census and refuses
// at planning time by name; the unmutated plan keeps the body executable and
// never raises that refusal. THE GAP: the disagreeing classification is
// supplied by test support; no unmutated plan disagrees with its census,
// because the census decides the classification.
#[test]
fn template_only_worker_body_disagreeing_with_its_census_refuses_at_planning() {
    let label = "two-specialization bracket";
    let (code, refusal) = census_refusal(TWO_SPECIALIZATION_BRACKET, true)
        .unwrap_or_else(|| panic!("{label}: the mutated build was expected to refuse"));
    assert_eq!(code, "N0003", "{label}: {refusal}");
    assert_eq!(refusal, TEMPLATE_ONLY_CENSUS_DISAGREEMENT, "{label}");
    let unmutated = census_refusal(TWO_SPECIALIZATION_BRACKET, false);
    assert!(
        unmutated.as_ref().is_none_or(|(_, refusal)| refusal != TEMPLATE_ONLY_CENSUS_DISAGREEMENT),
        "{label}: the census disagreement refusal fired without the mutation: {unmutated:?}"
    );
}
