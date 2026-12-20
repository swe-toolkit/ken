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
//! RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY owns.
//! RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE transfers each bracket fixture's
//! K through its row's own context (Architect evt_730zj5tw27tme), and the
//! fixtures then stop at the checked-IH capture refusal (aggregates.rs:5448),
//! which RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE owns. The
//! selected-pending fixture now builds and runs natively.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};

use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use ken_runtime::{
    AggregateOwnershipMeetRefusalObservation, BoundaryEnvironmentOwnerRefusalObservation,
    ClosureArgumentResponseRowObservation, SelectedPendingCallAdmissionObservation,
    SelectedPendingCallOutcomeObservation, StaticFormalRunObservation,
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

/// How a sentinel's build refuses once it moves past the closed families.
enum Next {
    /// The closure-argument owner refusal, raised first by this family.
    Family(&'static str),
    /// A refusal no closure-argument family raises, with exactly this code and
    /// emitted text.
    Exact { code: &'static str, refusal: String },
}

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
}

/// Build `example` in process, as `ken native-build` does for an isolated
/// source, and return the build's refusal with the families, static formal
/// runs and response rows observed while planning it.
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
                let (observed, template_only_overrides) =
                    ken_runtime::with_template_only_override_observations(|| {
                        if suppress_reissue {
                            ken_runtime::with_suppressed_closure_argument_continuation_reissue(windowed)
                        } else {
                            windowed()
                        }
                    });
                let ((((((built, families), rows), runs), environment_refusals), admissions), meet_refusals) =
                    observed;
                let (refusal, code) = match built {
                    Ok(_) => panic!("{example}: the native build was expected to refuse"),
                    Err(error) => (error.to_string(), error.code().as_str().to_owned()),
                };
                assert_eq!(
                    std::fs::read_dir(artifacts.path()).unwrap().count(),
                    0,
                    "{example}: a refused build leaves no artifact"
                );
                Observed {
                    refusal,
                    code,
                    families,
                    runs,
                    rows,
                    meet_refusals,
                    environment_refusals,
                    template_only_overrides,
                    admissions,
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

fn assert_moved(example: &str, next: Next) -> Observed {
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
    match next {
        Next::Family(next) => {
            assert!(
                reissued.refusal.contains(LSCA_REFUSAL),
                "{example}: {}",
                reissued.refusal
            );
            let first = *reissued
                .families
                .first()
                .unwrap_or_else(|| panic!("{example}: no family refused: {}", reissued.refusal));
            assert_eq!(
                first, next,
                "{example}: first refusing family {first}; all {:?}",
                reissued.families
            );
        }
        Next::Exact { code, refusal } => {
            assert!(
                !reissued.refusal.contains(WORKER_TEMPLATE_REFUSAL),
                "{example}: regressed to the C4 refusal: {}", reissued.refusal
            );
            assert_eq!(reissued.code, code, "{example}: {}", reissued.refusal);
            assert_eq!(reissued.refusal, refusal, "{example}");
            assert_specialized_template_carriage(example, &reissued.template_only_overrides);
            assert!(
                reissued.families.is_empty(),
                "{example}: a closure-argument family refused before {refusal:?}: {:?}",
                reissued.families
            );
        }
    }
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

/// The bracket settlement's placement refusal (brackets.rs:478), the present
/// first boundary of line_service and supervisor under CAPACITY's narrowed
/// AC-1 (Steward evt_6a4qwn2ta0epj). Every region filed at the marked S is
/// placed at a continuation specialization, and the closure-argument
/// emission lowering S matches none of them.
/// RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY owns the next move.
const BRACKET_PLACEMENT_REFUSAL: &str = concat!(
    "ObjectEmission/checked_process_object: Cranelift backend failure: native static ",
    "transition planner invariant failed; please report this compiler bug: a marked ",
    "bracket settlement is lowered outside its K call's emission placement"
);

/// The checked-IH capture refusal (aggregates.rs:5448), the present first
/// boundary of the bracket fixtures once their K transfers through the row's
/// own context (RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE, Architect
/// evt_730zj5tw27tme): a checked-IH capture child carries no source
/// occurrence. RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE owns
/// the next move.
const CHECKED_IH_CAPTURE_REFUSAL: &str = concat!(
    "ObjectEmission/checked_process_object: Cranelift backend failure: native static ",
    "transition planner invariant failed; please report this compiler bug: a checked-IH ",
    "capture child carries no source occurrence, so there is nothing to reconcile the ",
    "emitter's operand against"
);

/// line_service's and supervisor's transition boundary.
fn bracket_settlement_placement_refusal() -> Next {
    Next::Exact { code: "N0003", refusal: BRACKET_PLACEMENT_REFUSAL.to_string() }
}

/// Transition pin; RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE
/// owns the next move. The build moves past pending-call admission, the C4
/// worker disposition refusal, the value-position refusal and the bracket
/// settlement (its K transfers through the row's own context), and stops at
/// the checked-IH capture refusal.
fn assert_checked_ih_capture_refusal(label: &str, observed: &Observed) {
    assert!(
        !observed.refusal.contains(WORKER_TEMPLATE_REFUSAL),
        "{label}: regressed to the C4 refusal: {}",
        observed.refusal
    );
    assert_eq!(observed.code, "N0003", "{label}: {}", observed.refusal);
    assert_eq!(observed.refusal, CHECKED_IH_CAPTURE_REFUSAL, "{label}");
}

/// Every pending-call admission the build issued, grouped by producer, split
/// into producers admitted under closure-argument owners and the rest.
///
/// Durable invariant (Architect evt_1pjp65wb03zc4, AC-1). MEASURED: the
/// planner's issued admissions, keyed by (emission owner, producer).
/// CLAIMED: a producer some closure-argument copy lowers is admitted once per
/// copy under its own `ClosureArgument(S)` owner, and never under a raw
/// `Predeclared` owner: the replaced declaration's unit never executes. Every
/// other producer keeps exactly one admission, under its one raw owner. THE
/// GAP: which outcome each copy reaches is the caller's assertion.
fn assert_admitted_per_specialization(
    label: &str,
    observed: &Observed,
) -> std::collections::BTreeMap<u32, Vec<(u32, SelectedPendingCallOutcomeObservation)>> {
    eprintln!("{label}: {} pending-call admissions: {:?}", observed.admissions.len(), observed.admissions);
    let mut by_producer = std::collections::BTreeMap::<u32, Vec<&SelectedPendingCallAdmissionObservation>>::new();
    for admission in &observed.admissions {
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
    let rooted = observed
        .rows
        .iter()
        .filter_map(|row| row.root_specialization)
        .collect::<std::collections::BTreeSet<_>>();
    for (producer, copies) in assert_admitted_per_specialization(label, observed) {
        let ids = copies.iter().map(|(id, _)| *id).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            ids, rooted,
            "{label}: producer {producer} is admitted once per specialization its response rows are issued for"
        );
        for (id, outcome) in &copies {
            assert_eq!(
                *outcome,
                SelectedPendingCallOutcomeObservation::NotApplicable,
                "{label}: producer {producer} under ClosureArgument({id})"
            );
        }
    }
}

// Transition sentinel, retired by RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY,
// the WP that owns the bracket settlement's placement refusal, as on
// supervisor. MEASURED: the refusal, its code, the absence of the C4 refusal and the plan families recorded while
// line_service builds, with and without the continuation re-issue, the entry
// positions each static formal `next` projects to, and the pending-call
// admissions. CLAIMED: the continuation, response and aggregate families are
// issued per specialization, static closure response arguments are
// substituted, closure-argument units are lowered under their own
// `ClosureArgument(S)` owner, pending-call admission is issued once per copy
// (RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP), and C4 covers each
// capturing-closure specialization's template-only overrides under its
// enclosing declaration copy (Architect evt_1ex0p5wjccphz), so no
// closure-argument family refuses, and the checked recursive template ledger
// opens with templates 32 and 33 of template-only body 4001 represented once
// per generated context (RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER), and each
// `serve_loop` marker is consumed by its own call, not a nested argument call
// (RT-NATIVE-RECURSIVE-MARKER-TRANSPLANT), the fixed-width conversions
// lower natively (RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES), and the
// value-position refusal no longer fires
// (RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY). The static formal crosses
// as its capture run. The admission assertions are a durable invariant,
// labelled at `assert_admitted_per_specialization`. THE GAP: the refusal
// fires at the bracket settlement, before close, so the row witnesses neither
// the close, AC-2b/c/d, nor native parity; and the refusal alone cannot tell
// a marker consumed by its own call from one that was never pending.
#[test]
fn line_service_refusal_moves_past_closure_argument_continuation_lowering() {
    let observed = assert_moved("line_service", bracket_settlement_placement_refusal());
    assert_not_applicable_per_specialization("line_service", &observed);
}

// Transition sentinel, retired by RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY,
// the WP that owns the bracket settlement's placement refusal. MEASURED: no
// prior family or C4 refusal; exact N0003 placement refusal. CLAIMED: the producer
// alternative sets and the covered template-only overrides pass planning, the
// checked recursive template ledger opens with template 24 of template-only
// body 3237 represented once per generated context
// (RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER), the `run_actions` template 23
// marker is consumed by its own call, not the nested `list_append` argument
// call (RT-NATIVE-RECURSIVE-MARKER-TRANSPLANT), and the fixed-width
// conversions lower natively (RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES),
// and the value-position refusal no longer fires
// (RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY). THE GAP: the refusal
// fires at the bracket settlement, before close, so the row witnesses
// neither the close, AC-2b/c/d, nor native parity; it does not prove which
// worker template a lowering consumer would read, and the refusal alone
// cannot tell a marker consumed by its own call from one that was never
// pending.
#[test]
fn supervisor_refusal_moves_past_producer_alternative_sets() {
    assert_moved("supervisor", bracket_settlement_placement_refusal());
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

/// A selected pending call inside a declaration that two closure-argument
/// specializations replace. `delayed` recurses, so it is not inlined, and
/// takes the static closure `done`, called with two different closures. Its
/// recursive arm binds the result of `selected_body`, whose source Match
/// constructs that result in both arms with differing bodies: the shape a
/// selected pending call validates by its response owner.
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
// MEASURED: the pending-call admissions issued for TWO_SPECIALIZATION_SELECTED_PENDING,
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
// interpreter's console
// streams are non-terminal, as the artifact's piped streams are, so both take
// the same arm of `main`; the other arm is not run.
#[test]
fn selected_pending_call_is_validated_once_per_closure_argument_specialization() {
    let label = "two-specialization selected pending";
    let run = build_and_run_source(label, TWO_SPECIALIZATION_SELECTED_PENDING);
    assert_native_matches_interpreter(label, &run);
    let observed = &run.observed;
    assert!(
        observed.families.is_empty(),
        "{label}: a closure-argument owner family refused: {:?}",
        observed.families
    );
    let copied = assert_admitted_per_specialization(label, &observed);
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

/// A source that builds natively: the admissions and refused families
/// observed while building it, its artifact's run, and the interpreter's run
/// of the same source.
struct NativeRun {
    observed: Observed,
    native_status: Option<i32>,
    native_stdout: Vec<u8>,
    native_stderr: Vec<u8>,
    interpreted: ken_runtime::EffectObservation,
}

/// Build `example` in process as `build_source` does, but require the build
/// to succeed; then run the artifact, and the interpreter on the same source.
fn build_and_run_source(example: &str, source: &str) -> NativeRun {
    let roots = [repository().join("catalog/packages")];
    let artifacts = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        // The same 256 MiB stack `build_source_observed` supplies.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                let ((built, families), admissions) =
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
                    });
                let compiled = built
                    .unwrap_or_else(|error| panic!("{example}: the native build refused: {error}"));
                let process = std::process::Command::new(&compiled.artifact.executable_path)
                    .arg("native-program")
                    .current_dir(artifacts.path())
                    .output()
                    .unwrap_or_else(|error| panic!("{example}: native run: {error:?}"));
                let mut host = ken_interp::CaptureHost::new(Vec::new());
                let interpreted = ken_cli::run_program_effect_observation(
                    source,
                    ken_cli::SourceFormat::Ken,
                    &roots,
                    &[b"native-program".to_vec()],
                    &[],
                    artifacts.path().as_os_str().as_encoded_bytes(),
                    &mut host,
                )
                .unwrap_or_else(|error| panic!("{example}: interpreter run: {error:?}"));
                NativeRun {
                    observed: Observed {
                        refusal: String::new(),
                        code: String::new(),
                        families,
                        runs: Vec::new(),
                        rows: Vec::new(),
                        meet_refusals: Vec::new(),
                        environment_refusals: Vec::new(),
                        template_only_overrides: Vec::new(),
                        admissions,
                    },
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

fn rows_of<'o>(observed: &'o Observed, family: &str) -> Vec<&'o ClosureArgumentResponseRowObservation> {
    observed.rows.iter().filter(|row| row.family == family).collect()
}

fn assert_issued_per_specialization(family: &str) {
    let label = "two-specialization bracket";
    let issued = build_source(label, TWO_SPECIALIZATION_BRACKET, false);
    // Transition pin; RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE
    // owns the next move. MEASURED: the refusal, its code, the absence of the C4 refusal and
    // the families recorded on the two-specialization fixture.
    // CLAIMED: the boundary environment issuer and the result-proof builder
    // admit a closure-argument specialization's capture words per (owner,
    // seat), closure-argument units are lowered under their own owner,
    // pending-call admission is issued per copy, and C4 admits the covered
    // template-only overrides, so no closure-argument family refuses, and the
    // build moves past the value-position refusal and the bracket settlement
    // to the checked-IH capture refusal. THE GAP: the text is the only
    // discriminator between this and other planner-invariant N0003 refusals.
    assert_checked_ih_capture_refusal(label, &issued);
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
    for row in &rows {
        // The root is the specialization; the replaced owner is provenance.
        assert_eq!(row.root_replaced_owner, Some(replaced), "{label}: {row:?}");
        assert!(!row.root_is_replaced_declaration, "{label}: {row:?}");
        assert_eq!((row.effect_source_owner, row.operation_source_owner), (replaced, replaced), "{label}: {row:?}");
        assert_eq!(row.owner_refusal, None, "{label}: the owner law admits {row:?}");
    }

    // Revert control: without the per-specialization issue, the same family
    // holds one row owned by the replaced declaration, which the owner law
    // refuses for that declaration.
    let reverted = build_source(label, TWO_SPECIALIZATION_BRACKET, true);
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
// GAP: the build still refuses later, at the bracket settlement, so the rows
// are observed at installation rather than in an emitted artifact. The
// first-family assertion inside is a transition pin, labelled there.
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
    let paired = build_source_with(label, TWO_SPECIALIZATION_BRACKET, false, Some(true));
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
// before, so no meet refusal is raised and the build refuses later, at the
// checked-IH capture refusal
// RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE owns, with no family. A guard that refused on any same-root pair would
// refuse here. THE GAP: the agreeing pair is supplied by test support, at the
// same guarded sites where the opposite-answer row shows the companion
// reaches the guard.
#[test]
fn aggregate_ownership_meet_guard_folds_agreeing_owners_under_one_root() {
    let label = "two-specialization bracket";
    let agreeing = build_source_with(label, TWO_SPECIALIZATION_BRACKET, false, Some(false));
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
    assert_checked_ih_capture_refusal(label, &agreeing);
}

// Transition sentinel, retired by
// RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE, which takes this
// fixture to close. MEASURED: the first code/text, absence of the C4
// refusal, and no refused owner family or boundary environment read.
// CLAIMED: the single-copy fixture moves past owner validation, C4, the
// value-position refusal and the bracket settlement (its K transfers through
// the row's own context, RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE), and
// stops at the checked-IH capture refusal, byte-identical to the
// two-specialization fixture's. THE GAP: the
// test itself pins the text, not its producer, and this fixture is outside
// the 21-region 7e D0 census, so its region placement is unmeasured.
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
    assert!(
        !observed.refusal.contains(WORKER_TEMPLATE_REFUSAL),
        "{label}: regressed to the C4 refusal: {}", observed.refusal
    );
    assert_eq!(observed.code, "N0003", "{label}: {}", observed.refusal);
    assert_eq!(observed.refusal, CHECKED_IH_CAPTURE_REFUSAL, "{label}");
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
/// refusal's code and text. With `drop_capturing_workers`, the template-only
/// decision ignores the capturing-worker class of its census on this thread.
fn census_refusal(label: &str, source: &str, drop_capturing_workers: bool) -> (String, String) {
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
                let error = match built {
                    Ok(_) => panic!("{label}: the native build was expected to refuse"),
                    Err(error) => error,
                };
                (error.code().as_str().to_owned(), error.to_string())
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
    let (code, refusal) = census_refusal(label, TWO_SPECIALIZATION_BRACKET, true);
    assert_eq!(code, "N0003", "{label}: {refusal}");
    assert_eq!(refusal, TEMPLATE_ONLY_CENSUS_DISAGREEMENT, "{label}");
    let (_, unmutated) = census_refusal(label, TWO_SPECIALIZATION_BRACKET, false);
    assert_ne!(
        unmutated, TEMPLATE_ONLY_CENSUS_DISAGREEMENT,
        "{label}: the census disagreement refusal fired without the mutation"
    );
}
