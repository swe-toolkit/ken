// Checked-source admission and native artifact emission. The planner rows
// below are not a proxy for execution or for consumption at the D2 gate.

const PX7L: &str = r#"program capabilities FS ReadOnly
import Capability.Console.Text (flush, is_terminal, print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc selected_body (terminal : Bool) (message : String)
  : Unit -> HostIO ReadOnly Unit visits [Console] =
  \_. match terminal {
    False |-> host_console ReadOnly Unit (print_line message) ;
    True |-> host_bind ReadOnly (Result IOError Unit) Unit
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure ReadOnly Unit MkUnit)
  }

proc delayed (body : Unit -> HostIO ReadOnly Unit)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode
    (body MkUnit)
    (\_. host_bind ReadOnly (Result IOError Unit) ExitCode
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure ReadOnly ExitCode ExitCode.Success))

proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Bool ExitCode
    (host_console ReadOnly Bool (is_terminal ConsoleStream.Stdout))
    (\terminal. delayed (selected_body terminal "captured"))
"#;

/// The program that takes the route. Two arms of the choice share the outer
/// constructor `MkFileError`, so an arm stops at the inner choice, and the bind
/// over it stays data. A choice as in `PX7L` is performed where it stands.
const NESTED: &str = r#"program capabilities FS ReadOnly
import Capability.Console.Text (flush, print_line)
import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
proc selected_body (read : Result FileError Bytes) (message : String)
  : Unit -> HostIO ReadOnly Unit visits [Console] =
  \_. match read {
    Err (MkFileError _ (Some _) _) |-> host_console ReadOnly Unit (print_line message) ;
    Err (MkFileError _ None _) |-> host_pure ReadOnly Unit MkUnit ;
    Ok _ |-> host_bind ReadOnly (Result IOError Unit) Unit
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure ReadOnly Unit MkUnit)
  }

proc delayed (body : Unit -> HostIO ReadOnly Unit)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode
    (body MkUnit)
    (\_. host_bind ReadOnly (Result IOError Unit) ExitCode
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure ReadOnly ExitCode ExitCode.Success))

proc main (_input : ProcessInput) (caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind ReadOnly (Result FileError Bytes) ExitCode
        (host_fs ReadOnly (Result FileError Bytes)
          (readFile ReadOnly cap (bytes_encode "missing.bin")))
        (\read. delayed (selected_body read "captured"))
  }
"#;

/// Promise class: durable invariant. MEASURED: the real selected-pending
/// source elaborates at the strict entry with checked Console/HostIO imports;
/// omitting either flush or is_terminal refuses that exact name. CLAIMED:
/// these two H homes are required by their actual Console user, without
/// widening the ambient floor. THE GAP: the original native owner-admission
/// tests separately observe planner and runtime behavior.
#[test]
fn strict_pending_console_source_requires_each_operation_import() {
    let catalog = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/packages")
        .canonicalize()
        .expect("catalog root");
    let imported_body = PX7L
        .strip_prefix("program capabilities FS ReadOnly\n")
        .expect("source program header");
    let body = imported_body
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("import "))
        .collect::<String>();
    assert_ne!(
        body.as_str(),
        imported_body,
        "fixture imports must be removed"
    );
    let process = "import Capability.Process.Exit (host_console, host_bind, host_pure)\n";
    let with_console = |members: &str| {
        format!(
            "program capabilities FS ReadOnly\n{process}\
             import Capability.Console.Text ({members})\n{body}"
        )
    };
    let imported_source = with_console("print_line, flush, is_terminal");
    let mut selected = ken_elaborator::ElabEnv::new().expect("prelude");
    selected
        .elaborate_isolated_file_strict_v1(&[catalog.clone()], &imported_source)
        .expect("checked Console operations import for the real source");
    for (missing, members) in [
        ("flush", "print_line, is_terminal"),
        ("is_terminal", "print_line, flush"),
    ] {
        let source = with_console(members);
        assert_ne!(
            source, imported_source,
            "negative must differ from imported source"
        );
        let missing_is_imported = source
            .lines()
            .filter(|line| line.starts_with("import "))
            .any(|line| {
                let (_, selected) = line.split_once('(').expect("selective import members");
                let (selected, _) = selected.split_once(')').expect("closed import members");
                selected.split(',').any(|name| name.trim() == missing)
            });
        assert!(
            !missing_is_imported,
            "negative source must not import {missing}: {source}"
        );
        let mut negative = ken_elaborator::ElabEnv::new().expect("prelude");
        match negative.elaborate_isolated_file_strict_v1(&[catalog.clone()], &source) {
            Err(ken_elaborator::ElabError::UnboundName { name, .. }) => assert_eq!(name, missing),
            Err(error) => panic!("{missing}: wrong missing-import refusal {error:?}"),
            Ok(_) => panic!("{missing} available without its import"),
        }
    }
}

#[test]
fn selected_pending_call_admits_validated_owner_without_a_package() {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, rows) = ken_runtime::with_selected_pending_call_admissions(|| {
        ken_cli::build_native_program_with_roots(
            NESTED,
            ken_cli::SourceFormat::Ken,
            &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "rt-pending-admission",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    outcome.expect("the validated owner must emit a native artifact");
    let admitted: Vec<_> = rows.iter().filter_map(|row| match &row.outcome {
        ken_runtime::SelectedPendingCallOutcomeObservation::ValidatedResponseOwner {
            candidates, defining_function, visited, traversed_families,
            gates, gate_binder_pairs,
        } => Some((candidates, defining_function, visited,
                   traversed_families, gates, gate_binder_pairs)),
        _ => None,
    }).collect();
    assert_eq!(admitted.len(), 1, "one differing-unit Match is owner-validated: {rows:#?}");
    let (candidates, owner, visited, traversed_families, gates, gate_binder_pairs) = admitted[0];
    assert_eq!(*owner, 3);
    assert_eq!(candidates.iter().map(|candidate| candidate.arm).collect::<Vec<_>>(),
        vec![0, 1], "both checked Match arms must remain admitted");
    assert_eq!(candidates.iter().map(|candidate| candidate.body)
        .collect::<std::collections::BTreeSet<_>>().len(), 2,
        "the two checked arms must have distinct source bodies");
    assert!(candidates.iter().all(|candidate| matches!(candidate.callee,
        ken_runtime::SelectedPendingCalleeObservation::StaticResponseOwner(_))),
        "every admitted leaf's direct callee must be validated by its owner");
    let route_kinds = visited.iter().map(|(_, kind)| *kind)
        .filter(|kind| *kind != "Local").collect::<Vec<_>>();
    assert!(route_kinds.iter().filter(|kind| **kind == "F1").count() >= 3,
        "the source route must reach multiple F1 steps");
    let derived = route_kinds.into_iter().collect::<std::collections::BTreeSet<_>>()
        .into_iter().collect::<Vec<_>>();
    assert_eq!(derived, ["F1", "F3", "F4"],
        "the route must traverse all three supported edge families");
    assert_eq!(traversed_families, &derived);
    assert!(!gates.is_empty(), "the checked call gate must remain reachable");
    assert!(gate_binder_pairs.iter().any(|&(_, slot, binder)| slot == 4 && binder == 4),
        "checked template identity, not raw index equality, authorizes this gate");
    for &(origin, ..) in gate_binder_pairs {
        assert!(visited.contains(&(origin, "F4")));
    }
}

/// Promise class: durable parity. No such admission is needed where each arm is
/// a plain step.
#[test]
fn a_choice_that_is_performed_where_it_stands_agrees_across_executors() {
    assert_native_interpreted_route(
        PX7L, "rt-pending-performed", b"captured\n",
        &[ken_runtime::HostOpV1::ConsoleIsTerminal,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleFlush],
    );
}

// P2: mutating only the owner-fed emission's answer back to ordinary must
// expose its undisposed Vis-subtree join. This is an object-emission refusal,
// not a native result; the positive artifact is built in the test above.
#[test]
fn owner_scoped_false_ordinary_answer_restores_join_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, applied) = ken_runtime::with_owner_fed_join_forced_ordinary(|| {
        ken_cli::build_native_program_with_roots(
            NESTED,
            ken_cli::SourceFormat::Ken,
            &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "rt-pending-false-ordinary",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    assert!(applied > 0, "the owner-fed emission must be reached");
    let error = outcome.expect_err("undisposed owner Vis join must refuse object emission");
    let reason = format!("{error:?}");
    assert!(reason.contains("function left planned source join StaticOriginId(")
        && reason.contains("neither emitted nor statically unselected"),
        "the owner-fed source join must refuse before emission: {error:?}");
}

// P3: a test-only Vis-subtree ledger consumption in the owner function must
// be rejected as an already-emitted non-Ret case, before S2 can hide it.
// The normal emission above supplies the positive, unmutated control.
#[test]
fn owner_vis_join_consumption_refuses_before_dead_subtree_disposition() {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, applied) = ken_runtime::with_owner_vis_join_consumed(|| {
        ken_cli::build_native_program_with_roots(
            NESTED,
            ken_cli::SourceFormat::Ken,
            &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "rt-pending-vis-consumed",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    assert_eq!(applied, 1, "the owner-fed non-Ret subtree must supply one Vis join");
    let error = outcome.expect_err("a consumed dead Vis join must refuse object emission");
    assert!(format!("{error:?}").contains("an owner-fed Match emitted a non-Ret case body"),
        "the emitted-case check, not a later join error, must refuse: {error:?}");
}

/// Durable parity invariant: two executions of the same checked HostIO value
/// take exclusive token-claim arms, emit one artifact, and preserve both
/// ConsoleWrite effects and the exit status in native and interpreted runs.
/// The independent admission rows assert that the intended double-bind route
/// was reached, not that it executed correctly.
#[test]
fn checked_double_bind_admits_and_runs_with_native_parity() {
    const ORIGINAL: &str = "  host_bind ReadOnly Unit ExitCode\n    (body MkUnit)\n    (\\_. host_bind ReadOnly (Result IOError Unit) ExitCode\n      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))\n      (\\_. host_pure ReadOnly ExitCode ExitCode.Success))";
    const DOUBLE_BIND: &str = "  let p : HostIO ReadOnly Unit = body MkUnit in\n  host_bind ReadOnly Unit ExitCode\n    p\n    (\\_. host_bind ReadOnly Unit ExitCode\n      p\n      (\\_. host_pure ReadOnly ExitCode ExitCode.Success))";
    let [performed, source] = [PX7L, NESTED].map(|program| {
        assert_eq!(program.matches(ORIGINAL).count(), 1);
        program.replacen(ORIGINAL, DOUBLE_BIND, 1)
    });
    assert_native_interpreted_route(
        &performed, "rt-pending-duplicate-performed", b"captured\ncaptured\n",
        &[ken_runtime::HostOpV1::ConsoleIsTerminal,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleWrite],
    );
    let dir = tempfile::tempdir().unwrap();
    let (outcome, rows) = ken_runtime::with_selected_pending_call_admissions(|| {
        ken_cli::build_native_program_with_roots(
            &source,
            ken_cli::SourceFormat::Ken,
            &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "rt-pending-duplicate",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    assert_eq!(rows.len(), 2, "each execution of the checked tree reaches admission");
    let owners = rows.iter().map(|row| {
        let ken_runtime::SelectedPendingCallOutcomeObservation::ValidatedResponseOwner {
            candidates, defining_function, ..
        } = &row.outcome else {
            panic!("the checked double bind must reach validated response owners: {row:?}");
        };
        assert_eq!(*defining_function, 5);
        candidates.iter().map(|candidate| {
            let ken_runtime::SelectedPendingCalleeObservation::StaticResponseOwner(owner) =
                &candidate.callee else {
                    panic!("the reached candidate must be a response owner: {candidate:?}");
                };
            (candidate.arm, *owner)
        }).collect::<Vec<_>>()
    }).collect::<Vec<_>>();
    for execution in &owners {
        assert_eq!(execution.iter().map(|(arm, _)| *arm).collect::<Vec<_>>(), [0, 1],
            "each execution admits both arms: {owners:?}");
    }
    let distinct = owners.iter().flatten().map(|(_, owner)| *owner)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(distinct.len(), 4, "each arm of each execution has an owner of its own: {owners:?}");
    let output = outcome.expect("mutually exclusive token claims must emit a native artifact");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(), environment: Vec::new(),
            cwd: dir.path().to_owned(), plan_hash: output.plan_transport_hash,
        },
    ).expect("the emitted artifact must run");
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let interpreted = ken_cli::run_program_effect_observation(
        &source, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], &[b"ken".to_vec()], &[], b"/", &mut host,
    ).expect("the same checked source must run through the interpreter");
    assert_eq!(native, interpreted, "both effects must survive native lowering");
    assert_eq!(native.exit_status, 0);
    assert_eq!(native.stdout, b"captured\ncaptured\n");
    assert_eq!(native.effect_trace.iter().filter(|event| {
        event.operation == ken_runtime::HostOpV1::ConsoleWrite
    }).count(), 2);
}

// F1 and its controls change only the selected_body of the landed PX7L
// source. This is a fixture constructor, not an admission/execution oracle.
fn with_selected_body(body: &str) -> String {
    let start = PX7L.find("  \\_. match terminal {").unwrap();
    let end = PX7L.find("\n\nproc delayed").unwrap();
    assert!(start < end);
    format!("{}{}{}", &PX7L[..start], body, &PX7L[end..])
}

const F1_BODY: &str = r#"  \_. match terminal {
    False |-> host_bind ReadOnly (Result IOError Unit) Unit
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_console ReadOnly Unit (print_line "after-flush")) ;
    True |-> host_console ReadOnly Unit (print_line message)
  }"#;

fn assert_native_interpreted_route(
    source: &str, name: &str, stdout: &[u8], ops: &[ken_runtime::HostOpV1],
) {
    let dir = tempfile::tempdir().unwrap();
    let output = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        name,
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    ).expect("a selected route must emit an artifact");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(), environment: Vec::new(),
            cwd: dir.path().to_owned(), plan_hash: output.plan_transport_hash,
        },
    ).expect("native selected route must return a complete observation");
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let interpreted = ken_cli::run_program_effect_observation(
        source, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], &[b"ken".to_vec()], &[], b"/", &mut host,
    ).expect("the same checked source must run through the interpreter");
    assert_eq!(native, interpreted, "native cannot drop a selected continuation");
    assert_eq!(native.exit_status, 0);
    assert_eq!(native.stdout, stdout);
    assert_eq!(native.effect_trace.iter().map(|event| event.operation)
        .collect::<Vec<_>>(), ops);
}

// Durable parity invariant: a shared handler Effect row belonging to another
// Vis cannot let the reached Write case resume without dispatch. Under the
// old row-only placeholder this source exited zero with empty native stdout.
#[test]
fn selected_pending_write_arm_runs_its_bind_continuation_natively() {
    assert_native_interpreted_route(
        &with_selected_body(F1_BODY), "rt-pending-selected-write",
        b"after-flush\n",
        &[ken_runtime::HostOpV1::ConsoleIsTerminal,
          ken_runtime::HostOpV1::ConsoleFlush,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleFlush],
    );
}

// Positive controls: the same leaf without a runtime Match or in the
// non-selected arm follows the already-lawful ordinary execution path.
#[test]
fn selected_pending_write_arm_controls_agree_across_executors() {
    const NO_MATCH: &str = r#"  \_. host_bind ReadOnly (Result IOError Unit) Unit
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_console ReadOnly Unit (print_line "after-flush"))"#;
    const UNSELECTED: &str = r#"  \_. match terminal {
    False |-> host_console ReadOnly Unit (print_line message) ;
    True |-> host_bind ReadOnly (Result IOError Unit) Unit
      (host_console ReadOnly (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_console ReadOnly Unit (print_line "after-flush"))
  }"#;
    assert_native_interpreted_route(
        &with_selected_body(NO_MATCH), "rt-pending-no-match", b"after-flush\n",
        &[ken_runtime::HostOpV1::ConsoleIsTerminal,
          ken_runtime::HostOpV1::ConsoleFlush,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleFlush],
    );
    assert_native_interpreted_route(
        &with_selected_body(UNSELECTED), "rt-pending-unselected", b"captured\n",
        &[ken_runtime::HostOpV1::ConsoleIsTerminal,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleFlush],
    );
}

// Promise class: durable parity. The selected Vis is a ContinuationBodyTail,
// lowered by the ordinary Construct route rather than relocated work; both
// prints must reach native and interpreter with the same effect sequence.
#[test]
fn selected_pending_two_print_route_has_native_interpreter_parity() {
    const ONE_PRINT: &str = "|-> host_console ReadOnly Unit (print_line message)";
    const TWO_PRINTS: &str = r#"|-> host_bind ReadOnly Unit Unit
      (host_console ReadOnly Unit (print_line message))
      (\_. host_console ReadOnly Unit (print_line "second"))"#;
    let [performed, source] = [PX7L, NESTED].map(|program| {
        assert_eq!(program.matches(ONE_PRINT).count(), 1);
        program.replacen(ONE_PRINT, TWO_PRINTS, 1)
    });
    assert_native_interpreted_route(
        &performed, "rt-pending-two-print-performed", b"captured\nsecond\n",
        &[ken_runtime::HostOpV1::ConsoleIsTerminal,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleFlush],
    );
    let dir = tempfile::tempdir().unwrap();
    let (outcome, rows) = ken_runtime::with_selected_pending_call_admissions(|| {
        ken_cli::build_native_program_with_roots(
            &source,
            ken_cli::SourceFormat::Ken,
            &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "rt-pending-two-print",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    assert!(rows.iter().any(|row| matches!(
        row.outcome,
        ken_runtime::SelectedPendingCallOutcomeObservation::ValidatedResponseOwner { .. }
    )), "the selected two-print route must validate a response owner: {rows:#?}");
    assert!(!rows.iter().any(|row| matches!(
        row.outcome,
        ken_runtime::SelectedPendingCallOutcomeObservation::Refused(_)
    )), "no selected leaf may be refused: {rows:#?}");
    outcome.expect("the validated selected route must emit an artifact");
    assert_native_interpreted_route(
        &source, "rt-pending-two-print", b"captured\nsecond\n",
        &[ken_runtime::HostOpV1::FsReadFile,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleWrite,
          ken_runtime::HostOpV1::ConsoleFlush],
    );
}
