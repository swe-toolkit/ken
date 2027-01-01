//! PX7-F public checked-Ken linked-native discriminators.

fn output_dir(name: &str) -> tempfile::TempDir {
    let prefix = format!("ken-px7f-{name}-");
    tempfile::Builder::new().prefix(&prefix).tempdir().unwrap()
}

fn run(name: &str, source: &str) -> ken_runtime::EffectObservation {
    let dir = output_dir(name);
    std::fs::write(dir.path().join("held.bin"), b"held resource").unwrap();
    let output = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        name,
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
        .expect("PX7-F checked program reaches the native resource lane");
    let oriented = output
        .runtime_program
        .erased_core
        .metadata
        .checked_core
        .metadata
        .values()
        .find(|bytes| bytes.starts_with(ken_runtime::ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER))
        .and_then(|bytes| ken_runtime::OrientedSubcontinuationPlanV1::decode(bytes).ok())
        .expect("resource bracket carries its checked oriented plan");
    assert!(
        !oriented.frames.is_empty(),
        "the reaching resource bracket must retain checked answer interfaces"
    );
    let observation = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: dir.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("linked PX7-F child emits its canonical observation");
    observation
}

/// Promise class: durable invariant. The interpreter and native owner must
/// perform the same ordered effect sequence and return the same terminal
/// result on an identical checked program. Neither side supplies the other's
/// expected trace; removing the pending-Vis protocol restores a native trap.
fn run_with_interpreter(name: &str, source: &str) -> (
    ken_runtime::EffectObservation,
    ken_runtime::EffectObservation,
) {
    let dir = output_dir(name);
    std::fs::write(dir.path().join("held.bin"), b"held resource").unwrap();
    let output = ken_cli::build_native_program_with_roots(
        source, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], name, dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    ).expect("checked PX7-F program compiles to the linked native artifact");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: dir.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    ).expect("the linked PX7-F native child runs");
    let mut host = ken_interp::PosixHost::new_at(dir.path());
    let interpreted = ken_cli::run_program_effect_observation(
        source, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], &[], &[],
        dir.path().as_os_str().as_encoded_bytes(), &mut host,
    ).expect("the PX7-F source runs in the interpreter");
    (native, interpreted)
}

fn assert_exact_operation_and_terminal_parity(
    native: &ken_runtime::EffectObservation,
    interpreted: &ken_runtime::EffectObservation,
) {
    assert_eq!(native.effect_trace, interpreted.effect_trace,
        "every host operation, request, outcome and its order must agree");
    assert_eq!(native.terminal_exit, interpreted.terminal_exit,
        "the terminal exit class must agree");
    assert_eq!(native.terminal_error, interpreted.terminal_error,
        "the terminal error must agree");
    assert_eq!(native.exit_status, interpreted.exit_status,
        "the terminal status must agree");
}

const ESCAPE_CLOSED: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Resource (ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult, resourceMetadata, withResource)
fn escape_body (resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit (Resource ResourceKind.FsHandle)) =
  host_pure FullAccess (ResourceBodyResult Unit (Resource ResourceKind.FsHandle))
    (ResourceBodyOk Unit (Resource ResourceKind.FsHandle) resource)

proc after_escape (bracket : ResourceBracketResult Unit (Resource ResourceKind.FsHandle))
  : HostIO FullAccess ExitCode visits [FS] =
  match bracket {
    ResourceBracketOk resource |->
      host_bind FullAccess (Result ResourceError FileMetadata) ExitCode
        (resourceMetadata FullAccess resource)
        (\used. match used {
          Err ResourceError.Closed |-> host_pure FullAccess ExitCode ExitCode.Success;
          Err error |-> host_pure FullAccess ExitCode (ExitCode.Failure 91);
          Ok metadata |-> host_pure FullAccess ExitCode (ExitCode.Failure 92)
        });
    ResourceBracketBodyError error |-> host_pure FullAccess ExitCode (ExitCode.Failure 93);
    ResourceBracketReleaseError error |-> host_pure FullAccess ExitCode (ExitCode.Failure 94);
    ResourceBracketBodyAndReleaseError body_error release_error |->
      host_pure FullAccess ExitCode (ExitCode.Failure 95)
  }

proc after_outer
  (outcome : Result FileError (ResourceBracketResult Unit (Resource ResourceKind.FsHandle)))
  : HostIO FullAccess ExitCode visits [FS] =
  match outcome {
    Err open_error |-> host_pure FullAccess ExitCode (ExitCode.Failure 96);
    Ok bracket |-> after_escape bracket
  }

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind FullAccess (Result FileError (ResourceBracketResult Unit (Resource ResourceKind.FsHandle))) ExitCode
        (withResource FullAccess Unit (Resource ResourceKind.FsHandle)
          cap (bytes_encode "held.bin") ResourceOpenMode.ResourceMetadata
          (\resource. host_pure FullAccess (ResourceBodyResult Unit (Resource ResourceKind.FsHandle))
            (ResourceBodyOk Unit (Resource ResourceKind.FsHandle) resource)))
        (\outcome. after_outer outcome)
  }
"#;

const RIGHT_NOT_HELD: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.IO (setLength)
import Capability.System.Resource (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult, withResource)
fn length_after (outcome : Result ResourceError Unit)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) =
  match outcome {
    Err error |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyErr ResourceError Unit error);
    Ok unit |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyOk ResourceError Unit MkUnit)
  }

proc length_body (resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) visits [FS] =
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult ResourceError Unit)
    (setLength FullAccess resource 0) (\outcome. length_after outcome)

fn right_masks (error : ResourceError) : Bool =
  match error {
    ResourceError.ResourceHostIO io |-> False;
    ResourceError.Closed |-> False;
    ResourceError.MalformedResource |-> False;
    ResourceError.RightNotHeld required held |->
      match eq_int required 2 {
        True |-> eq_int held 33;
        False |-> False
      };
    ResourceError.ReleaseFailed kind identity io |-> False;
    ResourceError.ResourceKindMismatch expected actual |-> False;
    ResourceError.BufferLimit |-> False;
    ResourceError.AllocationFailed |-> False;
    ResourceError.InvalidOffset |-> False;
    ResourceError.InvalidBounds |-> False;
    ResourceError.NoProgress |-> False;
    ResourceError.MappingLimit |-> False
  }

fn bracket_has_right_denial (bracket : ResourceBracketResult ResourceError Unit) : Bool =
  match bracket {
    ResourceBracketOk unit |-> False;
    ResourceBracketBodyError error |-> right_masks error;
    ResourceBracketReleaseError error |-> False;
    ResourceBracketBodyAndReleaseError body_error release_error |-> False
  }

fn after_right_outer
  (outcome : Result FileError (ResourceBracketResult ResourceError Unit))
  : HostIO FullAccess ExitCode =
  match outcome {
    Err open_error |-> host_pure FullAccess ExitCode (ExitCode.Failure 81);
    Ok bracket |-> match bracket_has_right_denial bracket {
      True |-> host_pure FullAccess ExitCode ExitCode.Success;
      False |-> host_pure FullAccess ExitCode (ExitCode.Failure 82)
    }
  }

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError Unit)) ExitCode
        (withResource FullAccess ResourceError Unit
          cap (bytes_encode "held.bin") ResourceOpenMode.ResourceRead length_body)
        (\outcome. after_right_outer outcome)
  }
"#;

const DOUBLE_RELEASE: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Resource (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult, release, withResource)
fn double_release_unexpected (error : ResourceError)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) =
  host_pure FullAccess (ResourceBodyResult ResourceError Unit)
    (ResourceBodyErr ResourceError Unit error)

fn double_release_second_error (error : ResourceError)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) =
  match error {
    ResourceError.Closed |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyOk ResourceError Unit MkUnit);
    ResourceError.ResourceHostIO io |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyErr ResourceError Unit (ResourceError.ResourceHostIO io));
    ResourceError.MalformedResource |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyErr ResourceError Unit ResourceError.MalformedResource);
    ResourceError.RightNotHeld required held |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyErr ResourceError Unit (ResourceError.RightNotHeld required held));
    ResourceError.ReleaseFailed kind identity io |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyErr ResourceError Unit (ResourceError.ReleaseFailed kind identity io));
    ResourceError.ResourceKindMismatch expected actual |->
      double_release_unexpected (ResourceError.ResourceKindMismatch expected actual);
    ResourceError.BufferLimit |-> double_release_unexpected ResourceError.BufferLimit;
    ResourceError.AllocationFailed |-> double_release_unexpected ResourceError.AllocationFailed;
    ResourceError.InvalidOffset |-> double_release_unexpected ResourceError.InvalidOffset;
    ResourceError.InvalidBounds |-> double_release_unexpected ResourceError.InvalidBounds;
    ResourceError.NoProgress |-> double_release_unexpected ResourceError.NoProgress;
    ResourceError.MappingLimit |-> double_release_unexpected ResourceError.MappingLimit
  }

fn double_release_after_second (outcome : Result ResourceError Unit)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) =
  match outcome {
    Err error |-> double_release_second_error error;
    Ok unit |-> host_pure FullAccess (ResourceBodyResult ResourceError Unit)
      (ResourceBodyErr ResourceError Unit ResourceError.MalformedResource)
  }

proc double_release_after_first
  (resource : Resource ResourceKind.FsHandle) (first : Result ResourceError Unit)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) visits [FS] =
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult ResourceError Unit)
    (release FullAccess resource) (\second. double_release_after_second second)

proc double_release_body (resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError Unit) visits [FS] =
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult ResourceError Unit)
    (release FullAccess resource) (\first. double_release_after_first resource first)

fn double_release_done
  (outcome : Result FileError (ResourceBracketResult ResourceError Unit))
  : HostIO FullAccess ExitCode =
  match outcome {
    Ok (ResourceBracketOk unit) |-> host_pure FullAccess ExitCode ExitCode.Success;
    Ok bracket |-> host_pure FullAccess ExitCode (ExitCode.Failure 74);
    Err error |-> host_pure FullAccess ExitCode (ExitCode.Failure 75)
  }

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError Unit)) ExitCode
        (withResource FullAccess ResourceError Unit cap (bytes_encode "held.bin")
          ResourceOpenMode.ResourceMetadata double_release_body)
        (\outcome. double_release_done outcome)
  }
"#;

#[cfg(target_os = "linux")]
// Readmitted under RT-IGNORED-PASSING-ROWS, row 1 of 11.
//
// The prior label read: "RT-CARRIED-RESOURCE-SCALAR: the FsHandleMetadata seat
// cannot observe a carried word as a resource scalar; fails at base 21fd46dc",
// on the signature "Effect: seat Argument(0) of FsHandleMetadata needs
// ResourceScalar, which it cannot observe in CarriedWord", and asserted that the
// row "refuses at object emission, so the program never executes". None of that
// still holds: the program emits, executes, and the row passes un-ignored.
//
// The readmission does NOT rest on that green. Mutating the stale-generation arm
// of ken-host effect_v1.rs fn lookup (Err(Closed) -> Err(RightNotHeld{0,0})) reds
// the row with the perturbation visible AT the assertion -- event 2 outcome
// Error(Resource(RightNotHeld{0,0})) where Closed is asserted, exit_status 91
// rather than 0. Two earlier mutations of resolve_fs_handle's state-match arms
// left it green because lookup's generation check returns before that match is
// reached; a green under mutation is "vacuous row" OR "mutation did not reach",
// and only the third mutation separated them.
#[test]
fn linked_public_escape_is_exact_closed() {
    let observation = run("escape-closed", ESCAPE_CLOSED);
    assert_eq!(observation.exit_status, 0, "{observation:?}");
    assert_eq!(
        observation
            .effect_trace
            .iter()
            .map(|event| event.operation)
            .collect::<Vec<_>>(),
        vec![
            ken_runtime::HostOpV1::FsOpen,
            ken_runtime::HostOpV1::ResourceRelease,
            ken_runtime::HostOpV1::FsHandleMetadata,
        ]
    );
    assert!(matches!(
        observation.effect_trace[2].outcome,
        ken_runtime::CanonicalOutcomeV1::Error(ken_runtime::SemanticErrorV1::Resource(
            ken_runtime::ResourceErrorV1::Closed
        ))
    ));
}

#[cfg(target_os = "linux")]
#[test]
fn bounded_epoch_refuses_before_the_checked_program_issues_an_effect() {
    use ken_runtime::boundary_resource_profile::starter_smoke_profile;
    for (limit, expected_trace_len) in [(0u64, 0usize), (1u64, 3usize)] {
        // Each executable launches in its own OS process. The positive limit
        // admits its first epoch; zero refuses the same checked program before
        // generated code can execute. The same wire decoder serves both.
        let dir = output_dir(&format!("epoch-profile-{limit}"));
        std::fs::write(dir.path().join("held.bin"), b"held resource").unwrap();
        let mut profile = starter_smoke_profile();
        profile.runtime.invocation_epochs = limit;
        let output = ken_cli::build_native_program_with_roots(
            ESCAPE_CLOSED,
            ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "epoch-profile",
            dir.path(),
            profile,
        )
        .expect("the explicit epoch profile packages with the checked source");
        let observation = ken_runtime::run_bound_process_effect_observation(
            &output.artifact,
            &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: Vec::new(),
                environment: Vec::new(),
                cwd: dir.path().to_owned(),
                plan_hash: output.plan_transport_hash,
            },
        )
        .expect("the linked trace decodes");
        assert_eq!(observation.effect_trace.len(), expected_trace_len);
        if limit == 0 {
            assert_eq!(observation.exit_status, 1);
            let exact_failure = ken_runtime::CapacityExhaustedV1 {
                scope: ken_runtime::CapacityScopeV1::Runtime,
                resource: ken_runtime::CapacityResourceV1::InvocationEpochs,
                limit: 0,
                requested: 1,
            };
            assert_eq!(
                observation.terminal_error,
                Some(ken_runtime::TerminalErrorV1::CapacityExhausted(
                    exact_failure
                ),)
            );
            assert_eq!(
                String::from_utf8_lossy(&observation.stderr),
                "ken native trap: capacity exhausted: runtime invocation epochs: \
                 limit 0, requested 1\n"
            );
            // The REAL linked path above is the positive control. A forged
            // linked trace with the same plan but a different negative token
            // or resource ceiling must not pass the profile-bound observer,
            // and the right trace must not pass with an end that is not the
            // starter's.
            use std::os::unix::fs::PermissionsExt;
            let fixture_path = dir.path().join("forged-trace");
            let script_path = dir.path().join("forged-starter.sh");
            let ends_by = |end: &str| {
                std::fs::write(
                    &script_path,
                    format!(
                        "#!/bin/sh\ncp '{}' \"$KEN_HOST_OBSERVATION_PATH\"\n{end}\n",
                        fixture_path.display(),
                    ),
                )
                .unwrap();
            };
            const AS_THE_STARTER: &str = "ulimit -c 0; kill -s ABRT $$";
            ends_by(AS_THE_STARTER);
            let mut perms = std::fs::metadata(&script_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&script_path, perms).unwrap();
            let mut forged = output.artifact.clone();
            forged.executable_path = script_path.clone();
            let encoded = |fault: Option<ken_runtime::CapacityExhaustedV1>| {
                ken_runtime::encode_linked_effect_trace(&ken_runtime::LinkedEffectTrace {
                    plan_hash: output.plan_transport_hash,
                    target_abi_hash: ken_runtime::TARGET_ABI_MANIFEST_HASH,
                    host_effect_abi_hash: ken_runtime::HOST_EFFECT_ABI_V1_HASH,
                    terminal_value: -7,
                    terminal_error: fault.map(ken_runtime::TerminalErrorV1::CapacityExhausted),
                    effect_trace: Vec::new(),
                    terminal_exit: ken_runtime::TerminalExitClass::ControlledTrap,
                    region_end: None,
                })
                .unwrap()
            };
            let observed = || {
                ken_runtime::run_bound_process_effect_observation(
                    &forged,
                    &ken_runtime::NativeEffectRunOptionsV1 {
                        arguments: Vec::new(),
                        environment: Vec::new(),
                        cwd: dir.path().to_owned(),
                        plan_hash: output.plan_transport_hash,
                    },
                )
            };
            std::fs::write(&fixture_path, encoded(Some(exact_failure))).unwrap();
            for (end, passes) in [
                (AS_THE_STARTER, true),
                ("exit 1", false),
                // The number of the signal, and another signal.
                ("exit 6", false),
                ("kill -s KILL $$", false),
            ] {
                ends_by(end);
                match observed() {
                    Ok(run) => assert!(passes && run.exit_status == 1, "{end}: {run:?}"),
                    Err(refusal) => assert!(
                        !passes
                            && matches!(
                                refusal,
                                ken_runtime::NativeEffectRunErrorV1::MalformedTrace
                            ),
                        "{end}: {refusal:?}"
                    ),
                }
            }
            for (token, fault) in [
                (-8i64, Some(exact_failure)),
                (
                    -7,
                    Some(ken_runtime::CapacityExhaustedV1 {
                        limit: 1,
                        requested: 2,
                        ..exact_failure
                    }),
                ),
                (
                    -7,
                    Some(ken_runtime::CapacityExhaustedV1 {
                        requested: 2,
                        ..exact_failure
                    }),
                ),
                (-7, None),
            ] {
                let mut bytes = encoded(fault);
                if token != -7 {
                    // Wire-format compatibility vector: magic(8), plan(8),
                    // target hash(32), host hash(32), then terminal i64.
                    bytes[80..88].copy_from_slice(&token.to_le_bytes());
                }
                std::fs::write(&fixture_path, bytes).unwrap();
                // With no typed failure the end is the one of an ordinary trap.
                ends_by(if fault.is_some() {
                    AS_THE_STARTER
                } else {
                    "exit 1"
                });
                let refusal =
                    observed().expect_err("forged terminal cannot borrow capacity authority");
                if fault.is_none() {
                    assert!(
                        matches!(
                            refusal,
                            ken_runtime::NativeEffectRunErrorV1::UnclassifiedRuntimeTrap {
                                terminal_value: -7
                            }
                        ),
                        "{refusal:?}"
                    );
                } else {
                    assert!(
                        matches!(refusal, ken_runtime::NativeEffectRunErrorV1::MalformedTrace),
                        "{refusal:?}"
                    );
                }
            }
        } else {
            assert_eq!(observation.exit_status, 0, "{observation:?}");
            assert!(observation.terminal_error.is_none());
            assert_eq!(
                observation.effect_trace[2].operation,
                ken_runtime::HostOpV1::FsHandleMetadata
            );
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
// RT-SITEOP-CARRIED-WITNESS D1a/D2: FsReadFile Argument(0) was site-bound:
// FileError SiteOperand(0) could not project its carried word. D5 byte-span
// observation was not the blocker; D2 supplies the exact emitted-helper port.
fn linked_public_right_denial_preserves_exact_masks() {
    let (observation, interpreted) = run_with_interpreter("right-denial", RIGHT_NOT_HELD);
    assert_eq!(observation.exit_status, 0, "{observation:?}");
    assert!(observation.effect_trace.iter().any(|event| matches!(
        event.outcome,
        ken_runtime::CanonicalOutcomeV1::Error(ken_runtime::SemanticErrorV1::Resource(
            ken_runtime::ResourceErrorV1::RightNotHeld {
                required: 2,
                held: 33
            }
        ))
    )));
    assert_exact_operation_and_terminal_parity(&observation, &interpreted);
}

#[cfg(target_os = "linux")]
#[test]
// RT-SITEOP-CARRIED-WITNESS D1a/D2: FsReadFile Argument(0) was site-bound:
// FileError SiteOperand(0) could not project its carried word. D5 byte-span
// observation was not the blocker; D2 supplies the exact emitted-helper port.
fn linked_public_second_release_is_closed_and_the_handle_closes_once() {
    let (observation, interpreted) = run_with_interpreter("double-release", DOUBLE_RELEASE);
    assert_eq!(observation.exit_status, 0, "{observation:?}");
    assert_eq!(observation.terminal_error, None);
    let releases = observation
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_runtime::HostOpV1::ResourceRelease)
        .collect::<Vec<_>>();
    assert_eq!(
        releases.len(),
        3,
        "two public calls plus bracket settlement"
    );
    assert!(matches!(
        releases[0].outcome,
        ken_runtime::CanonicalOutcomeV1::Success(
            ken_runtime::CanonicalReplyV1::ResourceSettlement(_)
        )
    ));
    assert!(matches!(
        releases[1].outcome,
        ken_runtime::CanonicalOutcomeV1::Error(ken_runtime::SemanticErrorV1::Resource(
            ken_runtime::ResourceErrorV1::Closed
        ))
    ));
    assert_eq!(
        releases
            .iter()
            .filter(|event| matches!(
                event.outcome,
                ken_runtime::CanonicalOutcomeV1::Success(
                    ken_runtime::CanonicalReplyV1::ResourceSettlement(_)
                )
            ))
            .count(),
        1,
        "the owned descriptor is actually closed exactly once"
    );
    assert_exact_operation_and_terminal_parity(&observation, &interpreted);
}

/// Promise class: durable invariant over the fixture's owner/member roles;
/// source-origin ordinals may change when unrelated prelude bindings grow.
/// MEASURED: returned source origins, derived rows, actual K captures, and
/// the emitted owner region against the caller's actual CLIF payload slot.
/// CLAIMED: each selected px7f owner call allocates exactly its closed-chain
/// frame, including the record tail. THE GAP: matching planner widths to the
/// owner's binding alone misses caller under-allocation; this pin joins the
/// separate emitted call payload by response identity. The two executable
/// differentials and finished-body verifier cover effect and record behavior.
#[cfg(target_os = "linux")]
#[test]
fn owner_vis_return_protocol_px7f_planned_fixpoints() {
    use std::collections::{BTreeMap, BTreeSet};

    let fixtures: &[(&str, &str, &[(u32, &[usize])])] = &[
        ("right-denial-protocol", RIGHT_NOT_HELD, &[(0, &[0])]),
        ("double-release-protocol", DOUBLE_RELEASE, &[(0, &[0]), (1, &[1])]),
    ];
    for &(label, source, expected) in fixtures {
        let dir = output_dir(label);
        let ((((compiled, plans), captures), frames), callers) =
            ken_runtime::with_pending_vis_caller_payload_observations(|| {
                ken_runtime::with_pending_vis_owner_frame_observations(|| {
                    ken_runtime::with_returned_vis_capture_observations(|| {
                        ken_runtime::with_static_response_feasibility_diagnostics(|| {
                            ken_cli::build_native_program_with_roots(
                                source, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], label, dir.path(),
                                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                            )
                        })
                    })
                })
            });
        let _output = compiled.expect("static-operation fixture compiles without execution");
        let observed = plans.iter().flat_map(|plan| &plan.returned_vis_protocols)
            .collect::<Vec<_>>();
        assert_eq!(observed.len(), 1, "{label}: exactly one generated response owner");
        let observed = observed[0];
        let owner = observed.owner_origin;
        assert!(observed.error.is_none(), "{label}: {:?}", observed.error);
        assert!(!observed.excluded_by_relay, "{label}: static-operation owner excluded");
        let mut ordinals = BTreeMap::<u32, usize>::new();
        let actual = observed.contexts.iter()
            .map(|(context, members)| (*context, members))
            .collect::<BTreeMap<_, _>>()
            .into_iter().map(|(context, members)| {
                let names = members.iter().map(|member| {
                    let next = ordinals.len();
                    *ordinals.entry(member.origin).or_insert(next)
                }).collect::<BTreeSet<_>>();
                (context, names)
            }).collect::<BTreeMap<_, _>>();
        let expected = expected.iter().map(|(context, members)|
            (*context, members.iter().copied().collect::<BTreeSet<_>>())
        ).collect::<BTreeMap<_, _>>();
        assert_eq!(actual, expected, "{label}: returned-origin context/member shape");
        let context_zero = observed.contexts.iter().filter(|(context, _)| *context == 0)
            .collect::<Vec<_>>();
        assert_eq!(context_zero.len(), 1, "{label}: one context-0 origin group");
        let marked = plans.iter().flat_map(|plan| &plan.bracket_response_rows)
            .filter(|row| context_zero[0].1.iter().any(|member| member.origin == row.vis_origin))
            .collect::<Vec<_>>();
        assert_eq!(marked.len(), 1, "{label}: context-0 member is bracket-owned");
        let bracket_origin = marked[0].vis_origin;
        eprintln!("RT-OWNER-VIS FIXPOINT {label} owner={owner} contexts={:?}",
            observed.contexts);
        let owner_frames = frames.iter().filter(|frame| frame.owner_origin == owner)
            .collect::<Vec<_>>();
        assert_eq!(owner_frames.len(), 1,
            "{label}: actual response-owner frame was not emitted exactly once");
        assert!(plans.iter().any(|plan|
            plan.bracket_settlement_vis_origins.contains(&bracket_origin)),
            "{label}: the moved Vis must belong to an authenticated S");
        assert!(plans.iter().flat_map(|plan| &plan.all_static_response_rows)
            .any(|row| row.vis_origin == owner));
        assert!(plans.iter().flat_map(|plan| &plan.all_static_response_rows)
            .all(|row| row.vis_origin != bracket_origin),
            "{label}: bracket S cannot also be an ordinary owner");
        let bracket_members = observed.contexts.iter().flat_map(|(_, members)| members)
            .filter(|member| member.origin == bracket_origin).collect::<Vec<_>>();
        assert_eq!(bracket_members.len(), 1,
            "{label}: one bracket member survives in the returned-origin fixpoint");
        let bracket_member = bracket_members[0];
        assert!(bracket_member.successor_id.is_none()
            && bracket_member.successor_context.is_none()
            && bracket_member.capture_origins.is_empty(),
            "{label}: a bracket member cannot retain an ordinary successor: {bracket_member:?}");
        let ordinary_members = observed.contexts.iter().flat_map(|(_, members)| members)
            .filter(|member| member.origin != bracket_origin).collect::<Vec<_>>();
        if ordinary_members.is_empty() {
            // ESCAPE_CLOSED no longer emits an ordinary owner. This right-denial
            // owner is the live no-ordinary-successor frame/control instead.
            let frame = owner_frames[0];
            assert!(frame.widths.is_none() && frame.frame_bytes.is_none(),
                "{label}: the ordinary owner has no pending-Vis record tail: {frame:?}");
            let incoming = callers.iter().filter(|call| call.response_id == frame.response_id)
                .collect::<Vec<_>>();
            assert_eq!(incoming.len(), 1, "one owner call must allocate a base frame");
            assert_eq!(incoming[0].base_frame_bytes, frame.base_frame_bytes);
            assert_eq!(incoming[0].allocated_bytes, frame.base_frame_bytes);
            continue;
        }
        let expected_capture_width = ordinary_members.iter()
            .map(|member| member.capture_origins.len())
            .max().expect("a protocol has a nonempty successor set");
        let width = owner_frames[0].widths.expect("the active owner needs a record tail");
        assert_eq!(usize::try_from(width.0).unwrap(), expected_capture_width,
            "{label}: owner capture tail must match its own successor fixpoint");
        let expected_input_width = ordinary_members.iter()
            .map(|member| member.continuation_input_count
                .expect("a returned member needs one existing response row"))
            .max().expect("a protocol has a successor row");
        assert_eq!(usize::try_from(width.1).unwrap(), expected_input_width,
            "{label}: owner input tail must match its own successor fixpoint");
        let owner_frame = owner_frames[0];
        let incoming = callers.iter().filter(|call|
            call.response_id == owner_frame.response_id).collect::<Vec<_>>();
        assert_eq!(incoming.len(), 1,
            "{label}: selected response-owner call must allocate one payload: {callers:?}");
        let incoming = incoming[0];
        assert_eq!(incoming.base_frame_bytes, owner_frame.base_frame_bytes,
            "{label}: selected caller and owner disagree on base frame size");
        let bound = owner_frame.frame_bytes.expect("active owner binds a record tail");
        let expected_bytes = owner_frame.base_frame_bytes + 8 * (1 + width.0 + width.1);
        assert_eq!(bound, expected_bytes, "{label}: owner region does not fit its widths");
        assert_eq!(incoming.allocated_bytes, bound,
            "{label}: selected caller did not allocate its owner's record tail");
        eprintln!("RT-OWNER-VIS FRAME {label} owner={owner} widths={width:?} all={frames:?} caller={incoming:?}");
        for (_, members) in &observed.contexts {
            for member in members {
                if member.origin == bracket_origin { continue; }
                assert!(!member.relay, "{label}: a returned member needs relay representation");
                assert!(member.successor_id.is_some() && member.successor_context.is_some()
                    && member.effect_origin.is_some(),
                    "{label}: a returned member has no row or host-effect seat: {member:?}");
                let k_origin = member.k_origin.expect("derived row names K closure origin");
                let actual_captures = captures.iter().filter(|capture| {
                    capture.closure_origin == k_origin
                        && capture.record_member_origin.is_none()
                        && capture.scope.contains("ContinuationContext")
                }).collect::<Vec<_>>();
                assert!(!actual_captures.is_empty(),
                    "{label}: returned K closure never entered lowering: {member:?}");
                eprintln!("RT-OWNER-VIS CAPTURES {label} vis={} row={:?} effect={:?} seat=true K={} actual={actual_captures:?}",
                    member.origin, member.successor_id, member.effect_origin, k_origin);
                assert!(actual_captures.iter().all(|capture| !capture.forbidden),
                    "{label}: forbidden K capture: {actual_captures:?}");
                let actual_origins = actual_captures.iter().map(|capture| capture.capture_origin)
                    .collect::<BTreeSet<_>>();
                let planned_origins = member.capture_origins.iter().copied()
                    .collect::<BTreeSet<_>>();
                assert_eq!(actual_origins, planned_origins,
                    "{label}: lowering and planner disagree on K capture population");
                let written = captures.iter().filter(|capture|
                    capture.record_member_origin == Some(member.origin)
                        && capture.capture_position < member.capture_origins.len()
                ).collect::<Vec<_>>();
                assert!(!written.is_empty(),
                    "{label}: no producer-origin record write reached the returned Vis");
                assert!(written.iter().all(|capture| capture.record_admissible == Some(true)),
                    "{label}: a record capture bypassed admissibility: {written:?}");
                let written_origins = written.iter().map(|capture| capture.capture_origin)
                    .collect::<BTreeSet<_>>();
                assert_eq!(written_origins, planned_origins,
                    "{label}: the record did not carry the exact derived K captures");
                eprintln!("RT-OWNER-VIS RECORD {label} member={} captures={written:?}",
                    member.origin);
            }
        }
    }
}

/// Promise class: durable invariant. E4 compares each source parameter's
/// descriptor metadata with the ordinary response-owner slot actually loaded
/// by the emitter. DOUBLE_RELEASE retains an ordinary owner beside a separate
/// bracket S; the bracket route itself has no owner-frame Load. MEASURED:
/// two distinct source positions reach two distinct loaded slots and offsets.
/// CLAIMED: owner-frame values are selected by producer ABI slot, never by
/// metadata coordinates. THE GAP: the existing in-emitter checks join the
/// actual Load offset to the owner descriptor, rather than rereading the plan.
#[cfg(target_os = "linux")]
#[test]
fn e4_ordinary_response_owner_reads_two_distinct_source_parameter_slots() {
    let dir = output_dir("e4-double-release-owner-slots");
    let ((compiled, plans), pairs) = ken_runtime::with_rt_seed_response_metadata_observations(|| {
        ken_runtime::with_static_response_feasibility_diagnostics(|| {
            ken_cli::build_native_program_with_roots(
                DOUBLE_RELEASE, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], "e4-double-release-owner-slots",
                dir.path(), ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        })
    });
    compiled.expect("the ordinary two-parameter response owner compiles");
    let ordinary = plans.iter().flat_map(|plan| &plan.all_static_response_rows)
        .collect::<Vec<_>>();
    assert_eq!(ordinary.len(), 1, "this fixture has exactly one ordinary response owner");
    assert_eq!(ordinary[0].operation, "ResourceRelease",
        "E4 observes the checked ordinary release owner");
    let owner_vis = ordinary[0].vis_origin;
    // Promise class: durable invariant. MEASURED: the actual generated K
    // context query returns None for the ordinary owner with no completed
    // detached-return boundary. CLAIMED: the declared Result contract must
    // not be minted from the response row alone. THE GAP: this E4 fixture
    // has a response row and owner but no completed boundary; the companion
    // fixed-product pin proves a completed boundary retains Some(Ret).
    for plan in &plans {
        for row in plan.all_static_response_rows.iter().filter(|row| row.vis_origin == owner_vis) {
            let contracts = plan.generated_context_result_contracts.iter()
                .filter(|(context, _)| *context == row.k_context)
                .collect::<Vec<_>>();
            assert!(!contracts.is_empty(), "E4 must query the generated K context");
            assert!(contracts.iter().all(|(_, contract)| contract.is_none()),
                "E4 has no completed return boundary and must not demand Ret: {contracts:?}");
        }
    }
    let bracket = plans.iter().flat_map(|plan| &plan.bracket_response_rows)
        .filter(|row| row.operation == "ResourceRelease")
        .collect::<Vec<_>>();
    assert_eq!(bracket.len(), 1, "the distinct checked release remains bracket-owned");
    assert_ne!(bracket[0].vis_origin, owner_vis,
        "the E4 ordinary release owner cannot also be bracket-owned");
    assert!(plans.iter().any(|plan|
        plan.bracket_settlement_vis_origins.contains(&bracket[0].vis_origin)),
        "the bracket release must be independently authenticated");
    assert_eq!(pairs.len(), 2, "both source parameter captures must reach the response emitter");
    let source_positions = pairs.iter().map(|(source, _, _)| *source)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(source_positions, std::collections::BTreeSet::from([0, 1]));
    assert_ne!(pairs[0].1, pairs[1].1, "the capture values occupy distinct response slots");
    assert_ne!(pairs[0].2, pairs[1].2, "the capture values load from distinct frame offsets");
}

/// Promise class: durable invariant. An owner whose generated K result is
/// loaded before the Trap branch must be rejected by the pending-Vis finished
/// CLIF verifier, not merely by a Ret-only verifier or a runtime trap. The
/// refusal code is shared with the Ret-only verifier, so the owner's record
/// tail, not the reason, names the pending-Vis arm. MEASURED: a typed N0004
/// packaging refusal and pending-Vis record tail. CLAIMED: this finished-code
/// failure is stable under reason rewording. THE GAP: the response-owner
/// mutation must reach this verifier, not a prior object-emission refusal.
#[cfg(target_os = "linux")]
#[test]
fn owner_vis_pending_verifier_rejects_unchecked_k_result() {
    let dir = output_dir("double-release-unchecked-k-result");
    let (((compiled, plans), frames), applications) =
        ken_runtime::with_static_response_owner_body_mutation(
            ken_runtime::StaticResponseOwnerBodyMutation::BypassTrapBeforeResult,
            || ken_runtime::with_pending_vis_owner_frame_observations(|| {
                ken_runtime::with_static_response_feasibility_diagnostics(|| {
                    ken_cli::build_native_program_with_roots(
                        DOUBLE_RELEASE, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                        "double-release-unchecked-k-result", dir.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                })
            }),
        );
    assert_eq!(applications, 1, "the pending-Vis owner must receive the K mutation");
    let error = compiled.expect_err("an unchecked K result must not emit an object");
    assert_eq!(error.code().as_str(), "N0004", "finished-code cause: {error:?}");
    let ken_elaborator::compiler_driver::NativeProgramBuildError::Packaging(packaging) = &error
    else {
        panic!("the finished-code verifier must refuse during packaging: {error:?}");
    };
    assert_eq!(packaging.stage, ken_runtime::ObjectLinkerPackagingStage::ObjectEmission);
    assert_eq!(packaging.field, "checked_process_object");
    assert_eq!(packaging.source_cause, Some(ken_runtime::LoweringCause::FinishedCode));
    // The refusal code is shared with the Ret-only verifier. The refused owner
    // is the last one emitted; its planned record tail places it on the
    // pending-Vis verifier.
    let ordinary = plans.iter().flat_map(|plan| &plan.all_static_response_rows)
        .filter(|row| row.operation == "ResourceRelease").collect::<Vec<_>>();
    assert_eq!(ordinary.len(), 1, "one same-build ordinary ResourceRelease owner");
    let refused = frames.last().expect("the refused owner was emitted");
    assert_eq!(refused.owner_origin, ordinary[0].vis_origin,
        "the refused owner is the ordinary K protocol owner");
    assert!(refused.widths.is_some(), "the refused owner took the pending-Vis arm: {frames:?}");
}

/// Promise class: durable invariant. MEASURED: the same licensed placeholder
/// accepted for its response-owner target refuses when only the declared
/// target identity changes to a non-owner scheduling entry. CLAIMED: the sole
/// mint cannot issue the inert zero to a non-owner. THE GAP: the test mutation
/// changes the checked target at the actual slot-loop mint, not an earlier
/// parser or carrier refusal; the restored executable bytes must agree.
#[cfg(target_os = "linux")]
#[test]
fn owner_vis_placeholder_nonowner_target_refuses_at_sole_mint() {
    let build = || {
        let dir = output_dir("right-denial-placeholder-pin");
        let output = ken_cli::build_native_program_with_roots(
            RIGHT_NOT_HELD, ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")], "right-denial-placeholder-pin",
            dir.path(), ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        );
        (dir, output)
    };
    let (baseline_root, baseline) = build();
    let baseline = baseline.expect("licensed owner baseline compiles");
    let baseline_bytes = std::fs::read(&baseline.artifact.executable_path)
        .expect("baseline executable bytes");
    let ((mutated_root, mutated), applications) =
        ken_runtime::with_placeholder_nonowner_target_mutation(build);
    let refused = mutated.expect_err("a placeholder to a non-owner target must refuse");
    assert_eq!(applications, 1, "the actual target-aware mint must be reached once");
    assert!(format!("{refused:?}").contains(
        "a deferred host response may only mint owner parameter zero at its licensed site"
    ), "wrong refusal: {refused:?}");
    let (restored_root, restored) = build();
    let restored = restored.expect("owner mint restores after the mutation");
    assert_eq!(std::fs::read(&restored.artifact.executable_path)
        .expect("restored executable bytes"), baseline_bytes);
    drop(mutated_root);
    drop(restored_root);
    drop(baseline_root);
}
