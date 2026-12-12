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
//! closure response family.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};

use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use ken_runtime::{
    AggregateOwnershipMeetRefusalObservation, ClosureArgumentResponseRowObservation,
    StaticFormalRunObservation,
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

/// The family supervisor refuses in first once its static response
/// arguments are substituted.
const PRODUCER_ALTERNATIVE_FAMILY: &str = "aggregates.producer_alternative_sets";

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
    families: Vec<&'static str>,
    runs: Vec<StaticFormalRunObservation>,
    rows: Vec<ClosureArgumentResponseRowObservation>,
    /// The meet guard's refusals; observed only under `meet_companion`.
    meet_refusals: Vec<AggregateOwnershipMeetRefusalObservation>,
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
    let roots = [repository().join("catalog/packages")];
    let artifacts = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        // The CLI runs native-build on its 256 MiB elaboration worker; this
        // calls the library directly, so it supplies the same stack.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                let run = || {
                    ken_runtime::with_static_formal_run_observations(|| {
                        ken_runtime::with_closure_argument_response_row_observations(|| {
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
                let ((((built, families), rows), runs), meet_refusals) = if suppress_reissue {
                    ken_runtime::with_suppressed_closure_argument_continuation_reissue(windowed)
                } else {
                    windowed()
                };
                let refusal = match built {
                    Ok(_) => panic!("{example}: the native build was expected to refuse"),
                    Err(error) => error.to_string(),
                };
                assert_eq!(
                    std::fs::read_dir(artifacts.path()).unwrap().count(),
                    0,
                    "{example}: a refused build leaves no artifact"
                );
                Observed { refusal, families, runs, rows, meet_refusals }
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

fn assert_moved(example: &str, next: &str) {
    let reissued = build(example, false);
    assert!(
        reissued.refusal.contains(LSCA_REFUSAL),
        "{example}: {}",
        reissued.refusal
    );
    assert!(
        reissued.families.iter().all(|family| *family != STATIC_CLOSURE_RESPONSE_FAMILY),
        "{example}: a static response argument refused as a static closure value: {:?}",
        reissued.families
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
}

// Transition sentinel, named for the static-closure-response boundary.
// MEASURED: the plan family recorded at each closure-argument owner refusal
// while line_service builds, with and without the continuation re-issue, and
// the entry positions each static formal `next` projects to. CLAIMED: the
// continuation, response and aggregate families are issued per
// specialization, and each static response argument whose free variable is
// a static closure value is substituted by its run words
// (RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT, Architect evt_2bv1w87ktcr3q),
// so no refusal is recorded in responses.static_closure_response_arguments
// and the first is native lowering of the issued continuations. The static
// formal crosses as its capture run. THE GAP: the LSCA text is identical for
// every family; only the recorded family distinguishes them, and the
// substituted binding is not lowered while the plan refuses first. Moves
// when native lowering emits a closure-argument specialization's
// continuations.
#[test]
fn line_service_refusal_moves_past_static_closure_response_arguments() {
    assert_moved("line_service", CONTINUATION_LOWERING_FAMILY);
}

// Transition sentinel, as above, for supervisor, whose static slot belongs
// to a sibling specialization of the K's worker. Its first refusal is the
// aggregate producer alternative sets. Moves when that family is issued per
// specialization.
#[test]
fn supervisor_refusal_moves_past_static_closure_response_arguments() {
    assert_moved("supervisor", PRODUCER_ALTERNATIVE_FAMILY);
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

fn rows_of<'o>(observed: &'o Observed, family: &str) -> Vec<&'o ClosureArgumentResponseRowObservation> {
    observed.rows.iter().filter(|row| row.family == family).collect()
}

fn assert_issued_per_specialization(family: &str) {
    let label = "two-specialization bracket";
    let issued = build_source(label, TWO_SPECIALIZATION_BRACKET, false);
    // Transition pin (Architect evt_4pndc84qvrje8). MEASURED: the first
    // refusing family on the two-specialization fixture. CLAIMED: the
    // boundary environment issuer and the result-proof builder admit a
    // closure-argument specialization's capture words per (owner, seat), so
    // the build reaches native continuation lowering. THE GAP: a transition
    // pin; it moves when continuation lowering for closure-argument
    // specializations is built.
    let first = *issued.families.first().unwrap_or_else(|| {
        panic!("{label}: no family refused: {}", issued.refusal)
    });
    assert_eq!(
        first, CONTINUATION_LOWERING_FAMILY,
        "{label}: the aggregate ownership plan admits the per-seat capture words; first refusing family {first}; all {:?}",
        issued.families
    );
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
// GAP: the build still refuses later, in continuation lowering, so the rows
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
// the pair into one verdict and the build refuses later, in continuation
// lowering. The refusing group is observed, and must hold the pair itself:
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
// before, so no meet refusal is raised and the build refuses later, in
// continuation lowering. A guard that refused on any same-root pair would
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
    let first = *agreeing.families.first().unwrap_or_else(|| {
        panic!("{label}: no family refused under the agreeing companion: {}", agreeing.refusal)
    });
    assert_eq!(
        first, CONTINUATION_LOWERING_FAMILY,
        "{label}: first refusing family {first}; all {:?}",
        agreeing.families
    );
}
