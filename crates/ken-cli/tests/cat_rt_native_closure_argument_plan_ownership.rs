//! RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP slice 1.
//!
//! The continuation families of a declaration replaced by closure-argument
//! specializations are re-issued once per specialization. Both sentinels,
//! line_service and supervisor, still refuse with the LSCA text; these rows
//! observe WHICH plan family refuses, which the text cannot show, and the
//! capture-run projection of the static formal their continuations carry.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};

use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use ken_runtime::StaticFormalRunObservation;

const LSCA_REFUSAL: &str = concat!(
    "an occurrence in decl:native-program::run_actions has a plan owned per ",
    "declaration, which a closure-argument specialization does not own"
);

/// The families slice 1 leaves unowned. The first refusal on a sentinel
/// plan must come from one of them once the continuation families are
/// re-issued.
const UNOWNED_FAMILIES: [&str; 5] = [
    "responses.static_response_continuations",
    "responses.bracket_rows",
    "aggregates.recursive_residual_dispositions",
    "aggregates.per_emitter_materializations",
    "aggregates.unclassified_materializations",
];

/// The families slice 1 re-issues, plus proof authorization, which reads
/// them. Without the re-issue one of these refuses first.
const CONTINUATION_FAMILIES: [&str; 6] = [
    "continuations.specializations",
    "continuations.calls",
    "continuations.contexts",
    "continuations.result_proof_authorization",
    "continuations.call_selector",
    "lowering.closure_argument_continuations",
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
}

/// Build `example` in process, as `ken native-build` does for an isolated
/// source, and return the build's refusal with the families and static
/// formal runs observed while planning it.
fn build(example: &str, suppress_reissue: bool) -> Observed {
    let path = repository().join(format!("examples/{example}/{example}.ken"));
    let source = std::fs::read_to_string(&path).unwrap();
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
                        ken_runtime::with_closure_argument_owner_refusal_families(|| {
                            ken_cli::build_native_program_with_roots(
                                &source,
                                ken_cli::SourceFormat::Ken,
                                &roots,
                                "native-program",
                                artifacts.path(),
                                profile(),
                            )
                        })
                    })
                };
                let ((built, families), runs) = if suppress_reissue {
                    ken_runtime::with_suppressed_closure_argument_continuation_reissue(run)
                } else {
                    run()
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
                Observed { refusal, families, runs }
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
fn expected_run(run: &StaticFormalRunObservation) -> Vec<u32> {
    let index = run
        .arguments
        .iter()
        .position(|&(position, _)| position == run.formal)
        .expect("the formal is one of the specialization's static arguments");
    assert_eq!(
        run.arguments.iter().filter(|&&(position, _)| position == run.formal).count(),
        1,
        "exactly one static argument at the formal"
    );
    let preceding: u32 = run.arguments[..index].iter().map(|&(_, captures)| captures).sum();
    let start = run.entry_parameters + run.first_run_ordinal + preceding;
    (start..start + run.arguments[index].1).collect()
}

fn assert_moved(example: &str) {
    let reissued = build(example, false);
    assert!(
        reissued.refusal.contains(LSCA_REFUSAL),
        "{example}: {}",
        reissued.refusal
    );
    let first = *reissued
        .families
        .first()
        .unwrap_or_else(|| panic!("{example}: no family refused: {}", reissued.refusal));
    assert!(
        UNOWNED_FAMILIES.contains(&first),
        "{example}: first refusing family {first}; all {:?}",
        reissued.families
    );
    assert!(
        reissued.families.iter().all(|family| !CONTINUATION_FAMILIES.contains(family)),
        "{example}: a continuation family refused: {:?}",
        reissued.families
    );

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
        CONTINUATION_FAMILIES.contains(&first),
        "{example}: without the re-issue the first refusing family is {first}; all {:?}",
        reverted.families
    );
}

// Transition sentinel, named for the slice-1 boundary. MEASURED: the plan
// family recorded at each closure-argument owner refusal while line_service
// builds, with and without the continuation re-issue, and the entry positions
// each static formal `next` projects to. CLAIMED: slice 1
// re-issues the continuation families per specialization, so the first
// refusal moves to a family slices 2 and 3 own, and the static formal
// crosses as its capture run. THE GAP: the LSCA text is identical for every
// family; only the recorded family distinguishes them. Retired when slice 3
// re-issues the last unowned family and the sentinel stops refusing.
#[test]
fn line_service_refusal_moves_past_continuation_families() {
    assert_moved("line_service");
}

// Transition sentinel, as above, for supervisor.
#[test]
fn supervisor_refusal_moves_past_continuation_families() {
    assert_moved("supervisor");
}
