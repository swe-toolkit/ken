fn output_dir(name: &str) -> tempfile::TempDir {
    let prefix = format!("ken-px7m-{name}-");
    tempfile::Builder::new().prefix(&prefix).tempdir().unwrap()
}

const OK_PROGRAM: &str = r#"program capabilities FS APartial
import Capability.Console.Text (flush, print_line, write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc two_step (label : String) : HostIO APartial Unit visits [Console] =
  host_bind APartial Unit Unit
    (host_console APartial Unit (print_line label))
    (\_. host_bind APartial (Result IOError Unit) Unit
      (host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout))
      (\_. host_pure APartial Unit MkUnit))

proc after_write (written : Result IOError Unit)
  : HostIO APartial Unit visits [Console] =
  match written {
    Err _ |-> two_step "unexpected-error" ;
    Ok unit |-> match unit { MkUnit |-> two_step "ok-payload" }
  }

proc inner : HostIO APartial Unit visits [Console] =
  host_bind APartial (Result IOError Unit) Unit
    (host_console APartial (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode "probe:")))
    after_write

proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  host_bind APartial Unit ExitCode inner (\_. host_pure APartial ExitCode ExitCode.Success)
"#;

const ERR_PROGRAM: &str = r#"program capabilities FS APartial
import Capability.Console.Text (print_line, write)
import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
proc write_bytes_then_line (bytes : Bytes) (label : String)
  : HostIO APartial Unit visits [Console] =
  host_bind APartial (Result IOError Unit) Unit
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout bytes))
    (\_. host_bind APartial Unit Unit
      (host_console APartial Unit (print_line label))
      (\_. host_pure APartial Unit MkUnit))

fn failed_path (error : FileError) : Bytes =
  match error {
    MkFileError _operation path _kind |-> match path {
      None |-> bytes_encode "no-path" ;
      Some bytes |-> bytes
    }
  }

proc after_read (read : Result FileError Bytes)
  : HostIO APartial Unit visits [Console] =
  match read {
    Err error |-> write_bytes_then_line (failed_path error) "not-found" ;
    Ok bytes |-> write_bytes_then_line bytes "unexpected-ok"
  }

proc inner (cap : Cap APartial) : HostIO APartial Unit visits [FS, Console] =
  host_bind APartial (Result FileError Bytes) Unit
    (host_fs APartial (Result FileError Bytes)
      (readFile APartial cap (bytes_encode "missing.bin")))
    after_read

proc main (_input : ProcessInput) (caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind APartial Unit ExitCode (inner cap) (\_. host_pure APartial ExitCode ExitCode.Success)
  }
"#;

/// `ERR_PROGRAM` with two arms for `MkFileError`. An arm stops at the choice on
/// the path, so the bind over it stays data and its producer needs a validated
/// response owner. In the other programs the choice is performed where it stands.
/// The arm that runs is the only one with a step after a step.
const NESTED_PROGRAM: &str = r#"program capabilities FS APartial
import Capability.Console.Text (flush, print_line, write)
import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
proc report (bytes : Bytes) (label : String) : HostIO APartial Unit visits [Console] =
  host_bind APartial (Result IOError Unit) Unit
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout bytes))
    (\_. host_bind APartial Unit Unit
      (host_console APartial Unit (print_line label))
      (\_. host_bind APartial (Result IOError Unit) Unit
        (host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout))
        (\_. host_pure APartial Unit MkUnit)))

proc after_read (read : Result FileError Bytes)
  : HostIO APartial Unit visits [Console] =
  match read {
    Err (MkFileError _ (Some path) _) |-> report path "not-found" ;
    Err (MkFileError _ None _) |-> host_console APartial Unit (print_line "no-path") ;
    Ok _ |-> host_pure APartial Unit MkUnit
  }

proc inner (cap : Cap APartial) : HostIO APartial Unit visits [FS, Console] =
  host_bind APartial (Result FileError Bytes) Unit
    (host_fs APartial (Result FileError Bytes)
      (readFile APartial cap (bytes_encode "missing.bin")))
    after_read

proc main (_input : ProcessInput) (caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind APartial Unit ExitCode (inner cap) (\_. host_pure APartial ExitCode ExitCode.Success)
  }
"#;

/// The native program does as `ken run` does. Its build takes the route through a
/// validated response owner, whose Match traps on a Vis.
fn assert_owner_route(
    source: &str,
    name: &str,
    expected_stdout: &[u8],
    expected_operations: &[ken_runtime::HostOpV1],
) {
    let (((), admissions), match_emissions) =
        ken_runtime::with_selected_pending_match_emissions(|| {
            ken_runtime::with_selected_pending_call_admissions(|| {
                assert_agreement(source, name, expected_stdout, expected_operations)
            })
        });
    assert!(admissions.iter().any(|row| matches!(
        row.outcome,
        ken_runtime::SelectedPendingCallOutcomeObservation::ValidatedResponseOwner { .. }
    )), "native selected route needs a validated response-owner admission: {admissions:#?}");
    // P4a: the same Match origin has two distinct emitted populations. The
    // owner's Vis branch is a trap, whereas each nested ordinary continuation
    // lowers its Vis body; one aggregate count cannot prove the pairing.
    let trapped_origins = match_emissions.iter().filter(|row|
        row.kind == ken_runtime::SelectedPendingMatchEmissionKind::ValidatedOwnerVisTrap
            && row.emission_owner.starts_with("Predeclared(")
    ).map(|row| row.origin).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(trapped_origins.len(), 1,
        "one owner-fed origin must emit the trap: {match_emissions:#?}");
    let trapped_origin = *trapped_origins.iter().next().unwrap();
    let ordinary_owners = match_emissions.iter().filter(|row|
        row.origin == trapped_origin
            && row.kind == ken_runtime::SelectedPendingMatchEmissionKind::OrdinaryVisBodyLowered
            && row.emission_owner.starts_with("Specialization(")
    ).map(|row| row.emission_owner.as_str()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ordinary_owners.len(), 2,
        "both ordinary specialization copies must lower the Vis body for the trapped origin: {match_emissions:#?}");
    assert!(!match_emissions.iter().any(|row| row.origin == trapped_origin &&
        (row.kind == ken_runtime::SelectedPendingMatchEmissionKind::ValidatedOwnerVisTrap
            && row.emission_owner.starts_with("Specialization(")
         || row.kind == ken_runtime::SelectedPendingMatchEmissionKind::OrdinaryVisBodyLowered
            && row.emission_owner.starts_with("Predeclared("))),
        "the owner and ordinary outcomes must not swap: {match_emissions:#?}");
}

fn assert_agreement(
    source: &str,
    name: &str,
    expected_stdout: &[u8],
    expected_operations: &[ken_runtime::HostOpV1],
) {
    let dir = output_dir(name);
    let output = ken_cli::build_native_program_with_roots(source, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], name, dir.path(), ken_runtime::boundary_resource_profile::starter_smoke_profile());
    let output = output.expect("dynamic HostResult producer reaches the linked artifact");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: dir.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("linked artifact returns its complete observation");

    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[b"ken".to_vec()],
        &[],
        b"/",
        &mut host,
    )
    .expect("same checked source runs through the interpreter");
    assert_eq!(native, interpreted);
    assert_eq!(native.exit_status, 0);
    assert_eq!(native.stdout, expected_stdout);
    assert_eq!(
        native
            .effect_trace
            .iter()
            .map(|event| event.operation)
            .collect::<Vec<_>>(),
        expected_operations
    );
}

// Owner node: RT-CARRIED-RESIDUAL-IH-ARITY.
//
// Observed signature, exactly, re-measured 2026-09-17 at origin/main
// 3f4ae2d83 (NOT carried from the ledger):
//   unsupported runtime-IR lowering: BoundaryCarrier: a carried recursive
//   hypothesis is an eliminated value, not a callable, so it takes no
//   arguments, but the call provides 1
//
// SUPERSEDED OWNER, recorded because it is what this row was filed under and
// the old text asserted a signature this row no longer produces:
// RT-CARRIER-BYTESPAN-OBSERVE, whose signature was
//   Effect: seat Argument(0) of FsReadFile needs BytesPointerLength, which it
//   cannot observe in CarriedWord
// That refusal no longer reaches this row -- RT-SITEOP-CARRIED-WITNESS D2
// landed the carried SiteOperand port and the labels record it succeeding.
// The four px4b rows still carry RT-CARRIER-BYTESPAN-OBSERVE, with the
// OPPOSITE provenance: those were branch-introduced, this one predates the
// branch.
//
// Pre-existing base debt, NOT a bind-order regression: measured failing at
// the frozen base 21fd46dc by the D10 differential, before any
// RT-SRCBODY-BIND-ORDER commit.
// It refuses at object emission, so the program never executes and no
// binding order is observable in it.
// Annotation only -- test body and expectations are unchanged.
#[test]
// RT-SITEOP-CARRIED-WITNESS D1a/D2: FsReadFile Argument(0) was site-bound:
// FileError SiteOperand(0) could not project its carried word. D5 byte-span
// observation was not the blocker; D2 supplies the exact emitted-helper port.
// The selected return is validated Ret by its static response owner; no
// pending-call package is issued on this native path.
fn dynamic_ok_payload_selects_a_multistep_tree_across_real_executors() {
    assert_agreement(
        OK_PROGRAM,
        "px7m-ok",
        b"probe:ok-payload\n",
        &[
            ken_runtime::HostOpV1::ConsoleWrite,
            ken_runtime::HostOpV1::ConsoleWrite,
            ken_runtime::HostOpV1::ConsoleFlush,
        ],
    );
}

/// Promise class: durable invariant. MEASURED: the answer of the read selects a
/// tree of three steps through a validated response owner, whose own Match traps on
/// a Vis while both ordinary copies lower its body; the native run equals the
/// interpreter's. THE GAP: one of the three arms is run.
#[test]
fn a_nested_pattern_selects_a_multistep_tree_through_its_owner() {
    assert_owner_route(NESTED_PROGRAM, "px7m-nested", b"missing.binnot-found\n", &NESTED_OPERATIONS);
}

const NESTED_OPERATIONS: [ken_runtime::HostOpV1; 4] = [
    ken_runtime::HostOpV1::FsReadFile,
    ken_runtime::HostOpV1::ConsoleWrite,
    ken_runtime::HostOpV1::ConsoleWrite,
    ken_runtime::HostOpV1::ConsoleFlush,
];

// This source-only flip changes which outer arm names the observed label; it
// does not turn the inner Vis into a native owner return. Both executors must
// report the changed output with the same effect sequence.
#[test]
fn flipped_outer_arm_label_preserves_the_inner_owner_contract() {
    let flipped = NESTED_PROGRAM
        .replace("path \"not-found\"", "path \"flipped-path\"")
        .replace("print_line \"no-path\"", "print_line \"flipped-no-path\"");
    assert_ne!(flipped, NESTED_PROGRAM);
    assert_owner_route(&flipped, "px7m-flipped-nested", b"missing.binflipped-path\n", &NESTED_OPERATIONS);
    let flipped = OK_PROGRAM
        .replace("two_step \"unexpected-error\"", "two_step \"flipped-ok\"")
        .replace("two_step \"ok-payload\"", "two_step \"flipped-err\"");
    assert_agreement(
        &flipped,
        "px7m-flipped-outer-arm",
        b"probe:flipped-err\n",
        &[
            ken_runtime::HostOpV1::ConsoleWrite,
            ken_runtime::HostOpV1::ConsoleWrite,
            ken_runtime::HostOpV1::ConsoleFlush,
        ],
    );
}

// C4: a native counterexample to the owner-fed C2 Match. The first test-only
// hook admits a Vis past the entire finished-body layer. The second changes
// its member to an out-of-set discriminant and bypasses only the loop's
// unknown-member exit, depositing that non-member in the Result slot. C2 must
// trap at the inner Match rather than merely emit an unreachable trap branch.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn owner_nonmember_c2_ingress_reaches_inner_vis_trap_natively() {
    use std::os::unix::process::ExitStatusExt;
    let dir = output_dir("owner-vis-trap");
    let (((output, applications), emissions), nonmember_applications) =
        ken_runtime::with_pending_vis_nonmember_mutation(
            ken_runtime::PendingVisNonmemberMutation::BypassToC2, || {
                ken_runtime::with_selected_pending_match_emissions(|| {
                    ken_runtime::with_static_response_owner_body_mutation(
                        ken_runtime::StaticResponseOwnerBodyMutation::BypassRetValidationAndReturnVis,
                        || ken_cli::build_native_program_with_roots(
                            NESTED_PROGRAM, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                            "px7m-owner-vis-bypass", dir.path(),
                            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                        ),
                    )
                })
            },
        );
    assert_eq!(applications, 1, "one owner must bypass finished-body verification");
    assert_eq!(nonmember_applications, 1,
        "one protocol owner must admit the distinct out-of-set C2 ingress");
    let output = output.expect("the bypass builds a native artifact before it is run");
    assert!(emissions.iter().any(|row|
        row.kind == ken_runtime::SelectedPendingMatchEmissionKind::ValidatedOwnerVisTrap),
        "the object must emit the owner-fed inner Vis trap before native execution: {emissions:#?}");
    let native = std::process::Command::new(&output.artifact.executable_path)
        .current_dir(dir.path())
        .env_clear()
        .env("KEN_HOST_OBSERVATION_PATH", dir.path().join("bypass-trace"))
        .output().expect("the linked executable starts");
    assert_eq!(native.status.signal(), Some(4),
        "the bypassed owner must trap in the native executable, not refuse at admission or emission; status={:?} stdout={:?} stderr={:?}",
        native.status, native.stdout, native.stderr);
}

/// Promise class: durable invariant. The injected Vis is a lawful returned
/// member; bypassing finished-body verification alone must make the owner
/// drive the next host effect, not confuse an emitted C2 trap with a reached
/// one. The second Flush is absent from the unmutated run.
#[cfg(target_os = "linux")]
#[test]
fn owner_vis_verifier_bypass_drives_a_returned_member() {
    let run = |label: &str, mutated: bool| {
        let dir = output_dir(label);
        let build = || ken_cli::build_native_program_with_roots(
            NESTED_PROGRAM, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], "px7m-owner-loop-member",
            dir.path(), ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        );
        let output = if mutated {
            let (result, applications) = ken_runtime::with_static_response_owner_body_mutation(
                ken_runtime::StaticResponseOwnerBodyMutation::BypassRetValidationAndReturnVis,
                build,
            );
            assert_eq!(applications, 1, "the finished-body bypass must reach one owner");
            result
        } else { build() }.expect("both member configurations compile");
        ken_runtime::run_bound_process_effect_observation(
            &output.artifact, &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: Vec::new(), environment: Vec::new(),
                cwd: dir.path().to_owned(), plan_hash: output.plan_transport_hash,
            },
        ).expect("the member is driven to a native terminal result")
    };
    let baseline = run("px7m-member-baseline", false);
    let injected = run("px7m-member-injected", true);
    let operations = |observation: &ken_runtime::EffectObservation| observation.effect_trace
        .iter().map(|event| event.operation).collect::<Vec<_>>();
    assert_eq!(operations(&baseline), NESTED_OPERATIONS);
    let again = [&NESTED_OPERATIONS[..], &[ken_runtime::HostOpV1::ConsoleFlush]].concat();
    assert_eq!(operations(&injected), again, "the injected member must cause a distinct owner-loop dispatch");
    assert_eq!(injected.stdout, baseline.stdout);
    assert_eq!(injected.exit_status, baseline.exit_status);
}

/// Promise class: durable invariant. A non-member discriminant cannot select
/// a successor or escape to C2 while the owner loop's unknown-member exit is
/// intact. This pairs the same invalid input with the C2-bypass test above.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn owner_nonmember_refuses_at_the_loop_before_c2() {
    use std::os::unix::process::ExitStatusExt;
    let dir = output_dir("px7m-unknown-member-refusal");
    let ((output, bypass_applications), nonmember_applications) =
        ken_runtime::with_pending_vis_nonmember_mutation(
            ken_runtime::PendingVisNonmemberMutation::Refuse, || {
                ken_runtime::with_static_response_owner_body_mutation(
                    ken_runtime::StaticResponseOwnerBodyMutation::BypassRetValidationAndReturnVis,
                    || ken_cli::build_native_program_with_roots(
                        NESTED_PROGRAM, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                        "px7m-unknown-member-refusal", dir.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    ),
                )
            },
        );
    assert_eq!(bypass_applications, 1, "one owner must bypass the finished-body layer");
    assert_eq!(nonmember_applications, 1, "one owner must receive the invalid member");
    let output = output.expect("the non-member object builds before its native refusal");
    let native = std::process::Command::new(&output.artifact.executable_path)
        .current_dir(dir.path()).env_clear()
        .env("KEN_HOST_OBSERVATION_PATH", dir.path().join("nonmember-trace"))
        .output().expect("the native non-member executable starts");
    assert_eq!(native.status.code(), Some(1),
        "the unknown member must fail by status, not SIGILL: {native:?}");
    assert!(native.status.signal().is_none(),
        "the loop refused before the inner C2 trap: {native:?}");
    let error = ken_runtime::run_bound_process_effect_observation(
        &output.artifact, &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(), environment: Vec::new(),
            cwd: dir.path().to_owned(), plan_hash: output.plan_transport_hash,
        },
    ).expect_err("the unknown member returns a native failure");
    assert!(format!("{error:?}").contains("UnclassifiedRuntimeTrap { terminal_value: -1 }"),
        "the unknown-member exit must propagate its exact -1: {error:?}");
}

// Owner node: RT-CARRIED-RESIDUAL-IH-ARITY.
//
// Observed signature, exactly, re-measured 2026-09-17 at origin/main
// 3f4ae2d83 (NOT carried from the ledger):
//   unsupported runtime-IR lowering: BoundaryCarrier: a carried recursive
//   hypothesis is an eliminated value, not a callable, so it takes no
//   arguments, but the call provides 1
//
// SUPERSEDED OWNER, recorded because it is what this row was filed under and
// the old text asserted a signature this row no longer produces:
// RT-CARRIER-BYTESPAN-OBSERVE, whose signature was
//   Effect: seat Argument(0) of FsReadFile needs BytesPointerLength, which it
//   cannot observe in CarriedWord
// That refusal no longer reaches this row -- RT-SITEOP-CARRIED-WITNESS D2
// landed the carried SiteOperand port and the labels record it succeeding.
// The four px4b rows still carry RT-CARRIER-BYTESPAN-OBSERVE, with the
// OPPOSITE provenance: those were branch-introduced, this one predates the
// branch.
//
// Pre-existing base debt, NOT a bind-order regression: measured failing at
// the frozen base 21fd46dc by the D10 differential, before any
// RT-SRCBODY-BIND-ORDER commit.
// It refuses at object emission, so the program never executes and no
// binding order is observable in it.
// Historical D10 attribution; the current parity row is governed below.
#[test]
// RT-SITEOP-CARRIED-WITNESS D1a/D2: FsReadFile Argument(0) was site-bound:
// FileError SiteOperand(0) could not project its carried word. D5 byte-span
// observation was not the blocker; D2 supplies the exact emitted-helper port.
fn dynamic_err_payload_selects_a_multistep_tree_across_real_executors() {
    assert_agreement(
        ERR_PROGRAM,
        "px7m-err",
        b"missing.binnot-found\n",
        &[
            ken_runtime::HostOpV1::FsReadFile,
            ken_runtime::HostOpV1::ConsoleWrite,
            ken_runtime::HostOpV1::ConsoleWrite,
        ],
    );
}

// Promise class: durable invariant. MEASURED: the checked ERR producer has
// a validated response owner, and both the issuer and that owner's own
// emission close out the joins they actually consumed. CLAIMED: copies of
// its operation are independently accounted per emission. THE GAP: these
// records cover this fixture's selected producer, not all response owners;
// the remaining rows run in the response-owner regression suites.
#[test]
fn dynamic_err_pending_route_accounts_joins_in_both_emissions() {
    // The text of the first step is a choice, so the operation has a join.
    let source = NESTED_PROGRAM.replace(
        "report path",
        "report (match eq_int (bytes_length path) (0 : Int) { True |-> bytes_encode \"empty\" ; False |-> path })",
    );
    assert_ne!(source, NESTED_PROGRAM);
    let dir = output_dir("err-admission");
    let scope = ken_runtime::checked_ih_realization_observation_scope();
    let (result, admissions) = ken_runtime::with_selected_pending_call_admissions(|| {
        ken_cli::build_native_program_with_roots(
            &source,
            ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "px7m-err-admission",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    let closeouts = scope.finish();
    result.expect("the owner-validated ERR route must emit a native artifact");
    // A build may start over, with a plan and an emission of its own for each
    // attempt. The artifact comes from the last one, which begins where the
    // function that is closed out first is closed out for the last time.
    let last = admissions.iter().map(|row| row.plan).max();
    let emitted = |row: &ken_runtime::CheckedIhRealizationObservation| match row {
        ken_runtime::CheckedIhRealizationObservation::EmissionJoinCloseout { function, .. } => Some(*function),
        _ => None,
    };
    let first = closeouts.iter().find_map(emitted).expect("a function is emitted");
    let start = closeouts.iter().rposition(|row| emitted(row) == Some(first)).unwrap();
    let closeouts = &closeouts[start..];
    let validated = admissions.iter().filter(|row| Some(row.plan) == last).filter_map(|row| match &row.outcome {
        ken_runtime::SelectedPendingCallOutcomeObservation::ValidatedResponseOwner {
            defining_function, candidates, ..
        } => Some((*defining_function, candidates)),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(validated.len(), 1, "one owner-validated pending producer: {admissions:#?}");
    let (issuer_id, candidates) = validated[0];
    assert!(candidates.iter().all(|candidate| matches!(
        &candidate.callee,
        ken_runtime::SelectedPendingCalleeObservation::StaticResponseOwner(_)
    )), "C3 must not admit an ordinary-specialization-fed leaf: {candidates:#?}");
    let issuer = closeouts.iter().filter_map(|row| match row {
        ken_runtime::CheckedIhRealizationObservation::EmissionJoinCloseout {
            function, required, consumed, ..
        } if *function == issuer_id => Some((required, consumed)),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(issuer.len(), 1, "the issuer must close out its own joins: {closeouts:#?}");
    let (issuer_required, issuer_consumed) = issuer[0];
    let mut relocated = 0;
    for candidate in candidates {
        let ken_runtime::SelectedPendingCalleeObservation::StaticResponseOwner(owner_id) = &candidate.callee
        else {
            panic!("each selected leaf must have a static response owner: {candidate:?}");
        };
        let response = closeouts.iter().filter_map(|row| match row {
            ken_runtime::CheckedIhRealizationObservation::ResponseJoinCloseout {
                owner, required, consumed, dispositioned
            } if *owner == *owner_id => Some((required, consumed, dispositioned)),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(response.len(), 1, "the response owner must close out its own joins: {closeouts:#?}");
        let (response_required, response_consumed, response_dispositioned) = response[0];
        relocated += usize::from(!response_consumed.is_empty());
        for origin in response_consumed {
            assert!(response_required.contains(origin) && issuer_required.contains(origin)
                && issuer_consumed.contains(origin),
                "join {origin} must be covered and consumed in both emitted copies: {closeouts:#?}");
        }
        let covered = response_consumed.iter().chain(response_dispositioned.iter())
            .copied().collect::<std::collections::BTreeSet<_>>();
        let required = response_required.iter().copied()
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(covered, required, "response closeout must cover its entire source set");
    }
    assert_eq!(relocated, 1, "the operation whose text is a choice has relocated join copies: {closeouts:#?}");
}
