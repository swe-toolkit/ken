//! PX8-F linked checked `writeAll` reachability through PX8-N bounded Nat.

const WRITE_ALL: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Buffer (BufferHandle, MkBufferWindow)
import Capability.System.IO (readAt, writeAll)
import Capability.System.Resource (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult, withBuffer, withResource)
fn body_from_write (outcome : Result ResourceError Unit)
  : ResourceBodyResult Unit Unit =
  match outcome {
    Err error |-> ResourceBodyErr Unit Unit MkUnit;
    Ok value |-> ResourceBodyOk Unit Unit MkUnit
  }

fn after_write (outcome : Result ResourceError Unit)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (body_from_write outcome)

fn read_error_body (error : ResourceError)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)

fn read_eof_body (_unit : Unit)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)

proc after_read
  (output : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
  (outcome : Result ResourceError ReadProgress)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS] =
  match outcome {
    Err error |-> read_error_body error;
    Ok progress |-> match progress {
      ReadProgress.ReadEof |-> read_eof_body MkUnit;
      ReadProgress.ReadSome span count |->
        host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult Unit Unit)
          (writeAll FullAccess output (0 : Int) buffer span)
          (\written. after_write written)
    }
  }

proc buffer_body
  (input : Resource ResourceKind.FsHandle) (output : Resource ResourceKind.FsHandle)
  (buffer : BufferHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS] =
  host_bind FullAccess (Result ResourceError ReadProgress) (ResourceBodyResult Unit Unit)
    (readAt FullAccess input (0 : Int) buffer (MkBufferWindow (0 : Int) (6 : Int)))
    (\outcome. after_read output buffer outcome)

fn buffer_bracket_body
  (outcome : Result ResourceError (ResourceBracketResult Unit Unit))
  : ResourceBodyResult Unit Unit =
  match outcome {
    Err error |-> ResourceBodyErr Unit Unit MkUnit;
    Ok bracket |-> match bracket {
      ResourceBracketOk value |-> ResourceBodyOk Unit Unit MkUnit;
      ResourceBracketBodyError error |-> ResourceBodyErr Unit Unit MkUnit;
      ResourceBracketReleaseError error |-> ResourceBodyErr Unit Unit MkUnit;
      ResourceBracketBodyAndReleaseError body_error release_error |->
        ResourceBodyErr Unit Unit MkUnit
    }
  }

fn after_buffer
  (outcome : Result ResourceError (ResourceBracketResult Unit Unit))
  : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (buffer_bracket_body outcome)

proc output_body
  (input : Resource ResourceKind.FsHandle) (output : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit))
    (ResourceBodyResult Unit Unit)
    (withBuffer FullAccess Unit Unit (6 : Int) (buffer_body input output))
    (\outcome. after_buffer outcome)

fn file_bracket_body
  (outcome : Result FileError (ResourceBracketResult Unit Unit))
  : ResourceBodyResult Unit Unit =
  match outcome {
    Err error |-> ResourceBodyErr Unit Unit MkUnit;
    Ok bracket |-> match bracket {
      ResourceBracketOk value |-> ResourceBodyOk Unit Unit MkUnit;
      ResourceBracketBodyError error |-> ResourceBodyErr Unit Unit MkUnit;
      ResourceBracketReleaseError error |-> ResourceBodyErr Unit Unit MkUnit;
      ResourceBracketBodyAndReleaseError body_error release_error |->
        ResourceBodyErr Unit Unit MkUnit
    }
  }

fn after_output
  (outcome : Result FileError (ResourceBracketResult Unit Unit))
  : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (file_bracket_body outcome)

proc input_body (cap : Cap FullAccess) (input : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Unit Unit))
    (ResourceBodyResult Unit Unit)
    (withResource FullAccess Unit Unit cap (bytes_encode "output.bin")
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate) (output_body input))
    (\outcome. after_output outcome)

fn finish (outcome : Result FileError (ResourceBracketResult Unit Unit))
  : HostIO FullAccess ExitCode =
  match outcome {
    Err error |-> host_pure FullAccess ExitCode (ExitCode.Failure 81);
    Ok bracket |-> match bracket {
      ResourceBracketOk value |-> host_pure FullAccess ExitCode ExitCode.Success;
      ResourceBracketBodyError error |-> host_pure FullAccess ExitCode (ExitCode.Failure 82);
      ResourceBracketReleaseError error |-> host_pure FullAccess ExitCode (ExitCode.Failure 83);
      ResourceBracketBodyAndReleaseError body_error release_error |->
        host_pure FullAccess ExitCode (ExitCode.Failure 84)
    }
  }

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind FullAccess (Result FileError (ResourceBracketResult Unit Unit)) ExitCode
        (withResource FullAccess Unit Unit cap (bytes_encode "input.bin")
          ResourceOpenMode.ResourceRead (input_body cap))
        (\outcome. finish outcome)
  }
"#;

#[cfg(target_os = "linux")]
fn build_short_pwrite_preload(dir: &std::path::Path) -> std::path::PathBuf {
    let source = dir.join("short_pwrite.c");
    let library = dir.join("libshort_pwrite.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <stddef.h>
#include <sys/types.h>
#include <unistd.h>

ssize_t pwrite(int fd, const void *buf, size_t count, off_t offset) {
  static ssize_t (*next_pwrite)(int, const void *, size_t, off_t) = 0;
  if (!next_pwrite) {
    next_pwrite = dlsym(RTLD_NEXT, "pwrite");
  }
  size_t capped = count > 2 ? 2 : count;
  return next_pwrite(fd, buf, capped, offset);
}

ssize_t pwrite64(int fd, const void *buf, size_t count, off64_t offset) {
  static ssize_t (*next_pwrite64)(int, const void *, size_t, off64_t) = 0;
  if (!next_pwrite64) {
    next_pwrite64 = dlsym(RTLD_NEXT, "pwrite64");
  }
  size_t capped = count > 2 ? 2 : count;
  return next_pwrite64(fd, buf, capped, offset);
}
"#,
    )
    .unwrap();
    let status = std::process::Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile short-pwrite preload");
    assert!(status.success(), "short-pwrite preload compilation failed");
    library
}

#[cfg(target_os = "linux")]
const RETAINED_UNIT_CALL_TARGET_MUTATION_CHILD: &str =
    "KEN_RT_RETAINED_UNIT_CALL_TARGET_MUTATION_CHILD";

#[cfg(target_os = "linux")]
const RETAINED_RESULT_CLOSURE_PROOF_MUTATION_CHILD: &str =
    "KEN_RT_RETAINED_RESULT_CLOSURE_PROOF_MUTATION_CHILD";

#[cfg(target_os = "linux")]
const HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_CHILD: &str =
    "KEN_RT_HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_CHILD";

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum RetainedResultClosureOwner {
    Predeclared(u64),
    Specialization(u64),
}

#[cfg(target_os = "linux")]
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct RetainedResultClosureRow {
    owner: RetainedResultClosureOwner,
    result: u64,
    construct: u64,
    field: u64,
    seat: u64,
    body: u64,
    captures: Vec<u64>,
    target: u64,
}

#[cfg(target_os = "linux")]
fn parse_decimal_after(text: &str, prefix: &str) -> u64 {
    let tail = text
        .split_once(prefix)
        .unwrap_or_else(|| panic!("retained-result row has no {prefix}: {text}"))
        .1;
    let digits = tail
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>();
    assert!(
        !digits.is_empty(),
        "retained-result row has no decimal after {prefix}: {text}"
    );
    digits
        .parse()
        .unwrap_or_else(|_| panic!("retained-result row has invalid {prefix}: {text}"))
}

#[cfg(target_os = "linux")]
fn parse_retained_result_closure_row(line: &str) -> Option<RetainedResultClosureRow> {
    if !line.starts_with("retained-result-closure-control mutation=") {
        return None;
    }
    let owner = if line.contains(" owner=Predeclared(PredeclaredFunctionId(") {
        RetainedResultClosureOwner::Predeclared(parse_decimal_after(
            line,
            " owner=Predeclared(PredeclaredFunctionId(",
        ))
    } else if line.contains(" owner=Specialization(ContinuationSpecializationId(") {
        RetainedResultClosureOwner::Specialization(parse_decimal_after(
            line,
            " owner=Specialization(ContinuationSpecializationId(",
        ))
    } else {
        panic!("retained-result row has an unknown owner: {line}");
    };
    let capture_text = line
        .split_once(" captures=[")
        .unwrap_or_else(|| panic!("retained-result row has no captures: {line}"))
        .1
        .split_once("] target=")
        .unwrap_or_else(|| panic!("retained-result row has no target after captures: {line}"))
        .0;
    let captures = if capture_text.is_empty() {
        Vec::new()
    } else {
        capture_text
            .split(", ")
            .map(|capture| parse_decimal_after(capture, "StaticOriginId("))
            .collect()
    };
    Some(RetainedResultClosureRow {
        owner,
        result: parse_decimal_after(line, " result=StaticOriginId("),
        construct: parse_decimal_after(line, " construct=StaticOriginId("),
        field: parse_decimal_after(line, " field="),
        seat: parse_decimal_after(line, " seat=StaticOriginId("),
        body: parse_decimal_after(line, " body=StaticOriginId("),
        captures,
        target: parse_decimal_after(line, " target=ContinuationSpecializationId("),
    })
}

#[cfg(target_os = "linux")]
fn assert_retained_result_closure_population(stderr: &str, mode: &str) {
    let reported = stderr
        .lines()
        .filter_map(parse_retained_result_closure_row)
        .collect::<Vec<_>>();
    assert!(
        !reported.is_empty() && reported.len() % 6 == 0,
        "{mode}: every proof projection must report the fixed fixture's six retained result-closure rows; stderr:\n{stderr}"
    );
    let expected = reported[..6]
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        expected.len(),
        6,
        "{mode}: one retained result-closure row is duplicated in a projection; stderr:\n{stderr}"
    );
    for projection in reported.chunks_exact(6) {
        assert_eq!(
            projection
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>(),
            expected,
            "{mode}: repeated proof projection changed the typed population; stderr:\n{stderr}"
        );
    }
    let rows = expected.into_iter().collect::<Vec<_>>();

    let projections: [fn(&RetainedResultClosureRow) -> u64; 5] = [
        |row| row.result,
        |row| row.construct,
        |row| row.seat,
        |row| row.body,
        |row| row.target,
    ];
    for project in projections {
        assert_eq!(
            rows.iter()
                .map(project)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            rows.len(),
            "{mode}: one typed retained-result coordinate is duplicated; stderr:\n{stderr}"
        );
    }

    for row in &rows {
        assert_eq!(
            row.field, 1,
            "{mode}: retained result closure is not the recursive Result field: {row:?}"
        );
        assert!(
            row.body < row.seat,
            "{mode}: retained closure body does not precede its seat: {row:?}"
        );
        assert_eq!(
            row.captures,
            ((row.body + 1)..row.seat).rev().collect::<Vec<_>>(),
            "{mode}: retained closure captures are not the exact positional child run: {row:?}"
        );
    }

    let predeclared = rows
        .iter()
        .filter(|row| matches!(row.owner, RetainedResultClosureOwner::Predeclared(_)))
        .count();
    let specialized = rows
        .iter()
        .filter_map(|row| match row.owner {
            RetainedResultClosureOwner::Predeclared(_) => None,
            RetainedResultClosureOwner::Specialization(owner) => Some((owner, row)),
        })
        .collect::<Vec<_>>();
    // The read is at a literal offset, whose check reduces while compiling, so
    // each of the fixture's three predeclared rows has one row nested in it.
    assert_eq!(predeclared, 3, "{mode}: fixed fixture predeclared rows");
    assert_eq!(specialized.len(), 3, "{mode}: fixed fixture nested rows");
    for (source_target, child) in specialized {
        let parents = rows
            .iter()
            .filter(|parent| {
                matches!(parent.owner, RetainedResultClosureOwner::Predeclared(_))
                    && parent.target == source_target
                    && parent.body == child.result
            })
            .collect::<Vec<_>>();
        assert_eq!(
            parents.len(),
            1,
            "{mode}: a specialization-owned retained row lacks its unique parent target/body relation: {child:?}"
        );
    }
}

#[cfg(target_os = "linux")]
fn assert_retained_unit_call_target_mutation_child() {
    use ken_runtime::RetainedUnitCallTargetMutation as Mutation;

    let mode = std::env::var(RETAINED_UNIT_CALL_TARGET_MUTATION_CHILD)
        .expect("retained-unit call-target mutation child mode");
    let mutation = match mode.as_str() {
        "unrelated-owner-root" => Mutation::SubstituteUnrelatedOwnerRoot,
        "suppress-graph-claims" => Mutation::SuppressGraphClaims,
        "wrong-target" => Mutation::SubstituteWrongTarget,
        "ambiguous-target" => Mutation::DuplicateTargetClaim,
        other => panic!("unknown retained-unit call-target mutation: {other}"),
    };
    let dir = tempfile::Builder::new()
        .prefix("ken-px8f-retained-target-control-")
        .tempdir()
        .unwrap();
    let result = ken_runtime::with_retained_unit_call_target_mutation(mutation, || {
        ken_cli::build_native_program_with_roots(
            WRITE_ALL,
            ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "px8f_write_all_retained_target_control",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    result.unwrap_or_else(|error| {
        panic!("{mode}: the B1a fixture has no retained-unit graph claims: {error:?}")
    });
    assert!(
        ken_runtime::retained_unit_call_target_mutation_is_exact(),
        "{mode}: scoped retained-unit target mutation did not restore"
    );
}

#[cfg(target_os = "linux")]
fn assert_retained_result_closure_proof_mutation_child() {
    use ken_runtime::RetainedResultClosureProofMutation as Mutation;

    let mode = std::env::var(RETAINED_RESULT_CLOSURE_PROOF_MUTATION_CHILD)
        .expect("retained result-closure proof mutation child mode");
    let (mutation, expected) = match mode.as_str() {
        "exact" => (Mutation::Exact, None),
        "missing" => (
            Mutation::DropTypedOccurrence,
            Some("proof population omits an exact typed occurrence"),
        ),
        "duplicate" => (
            Mutation::DuplicateTypedOccurrence,
            Some("proof population duplicates an exact typed occurrence"),
        ),
        "wrong-owner" => (
            Mutation::SubstituteEveryOtherOwner,
            Some("proof changes the exact emission owner"),
        ),
        "wrong-body" => (
            Mutation::SubstituteEveryOtherBody,
            Some("proof changes the exact closure body"),
        ),
        "wrong-field" => (
            Mutation::SubstituteEveryOtherField,
            Some("proof changes the exact result constructor field"),
        ),
        "wrong-generated-target" => (
            Mutation::SubstituteEveryOtherTarget,
            Some("proof changes the exact generated continuation target"),
        ),
        "permuted-captures" => (
            Mutation::PermuteCaptureOrder,
            Some("proof changes the exact positional capture run"),
        ),
        "widened-population" => (
            Mutation::WidenToEveryOtherCapturedClosure,
            Some("the retained result-closure control found no real neighboring row"),
        ),
        "missing-static-body-call-edge" => (
            Mutation::DropExactStaticBodyCallEdge,
            Some("proof has no unique exact static-body call edge"),
        ),
        other => panic!("unknown retained result-closure proof mutation: {other}"),
    };
    let dir = tempfile::Builder::new()
        .prefix("ken-px8f-retained-result-closure-control-")
        .tempdir()
        .unwrap();
    let result = ken_runtime::with_retained_result_closure_proof_mutation(mutation, || {
        ken_cli::build_native_program_with_roots(
            WRITE_ALL,
            ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "px8f_write_all_retained_result_closure_control",
            dir.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    if mode == "widened-population" {
        // D0-5: six proof rows survive, but all seven candidate closure
        // neighbours descend from the retired WRITE_ALL main#7 branch.
        // Scratch M-B1A restores 6*7 applications and makes this FIRST
        // assertion red; the original proof-widening refusal then passes.
        assert_eq!(
            ken_runtime::retained_result_closure_proof_mutation_applied(),
            0,
            "B1a has no captured-closure neighbors for proof widening"
        );
        let error = result.expect_err("widening without neighbors refuses before proof mutation");
        let rendered = format!("{error:?}");
        assert!(rendered.contains(expected.unwrap()), "{mode}: {rendered}");
        eprintln!("{mode}: {rendered}");
    } else {
        match expected {
            None => {
                result.expect("the exact typed retained result-closure proof must compile");
                assert_eq!(
                    ken_runtime::retained_result_closure_proof_mutation_applied(),
                    0,
                    "the exact positive must not perturb the proof population"
                );
            }
            Some(expected) => {
                let error = result.expect_err("a malformed retained result-closure proof compiled");
                let rendered = format!("{error:?}");
                assert!(
                    rendered.contains(expected),
                    "{mode}: mutation missed intended refusal; error:\n{rendered}"
                );
                assert!(
                    ken_runtime::retained_result_closure_proof_mutation_applied() > 0,
                    "{mode}: no exact retained-result relation or consumer was changed"
                );
                eprintln!("{mode}: {rendered}");
            }
        }
    }
    assert!(
        ken_runtime::retained_result_closure_proof_mutation_is_exact(),
        "{mode}: scoped retained result-closure proof mutation did not restore"
    );
}

#[cfg(target_os = "linux")]
fn assert_handler_owned_deferred_response_mutation_child() {
    use ken_runtime::HandlerOwnedDeferredResponseMutation as Mutation;

    let mode = std::env::var(HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_CHILD)
        .expect("handler-owned Deferred-response mutation child mode");
    let mutation = match mode.as_str() {
        "suppress-unitless-drive" => Mutation::SuppressUnitlessDrive,
        "suppress-bracket-in-place-continuation" => Mutation::SuppressBracketInPlaceContinuation,
        other => panic!("unknown handler-owned Deferred-response mutation: {other}"),
    };
    let dir = tempfile::Builder::new()
        .prefix("ken-px8f-handler-owned-response-control-")
        .tempdir()
        .unwrap();
    std::fs::write(dir.path().join("input.bin"), b"abcdef").unwrap();
    let (compiled, applications) =
        ken_runtime::with_handler_owned_deferred_response_mutation(mutation, || {
            ken_cli::build_native_program_with_roots(
                WRITE_ALL,
                ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                "px8f_write_all_handler_owned_response_control",
                dir.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        });
    if mode == "suppress-unitless-drive" {
        assert_eq!(
            applications, 0,
            "{mode}: D0-5 retired the only unitless P1 response"
        );
    } else {
        assert!(
            applications >= 1,
            "{mode}: the bracket-local K still has natural production consumers"
        );
    }
    match mode.as_str() {
        "suppress-unitless-drive" => {
            compiled.expect("no unitless P1 drive remains to suppress under B1a");
            // The separate linked_checked_write_all positive row pins native
            // versus interpreter parity and its three short-progress writes.
        }
        "suppress-bracket-in-place-continuation" => {
            let error = compiled
                .expect_err("suppressing the handler-local continuation drive crossed its closure");
            assert!(
                format!("{error:?}").contains("without matched InPlace lowerings"),
                "the live bracket-local mutation must refuse unmatched settlement: {error:?}"
            );
        }
        _ => unreachable!("the mode was validated above"),
    }
    assert!(
        ken_runtime::handler_owned_deferred_response_mutation_is_exact(),
        "{mode}: scoped handler-owned response mutation did not restore"
    );
}

#[cfg(target_os = "linux")]
/// Promise class: durable invariant. The native run and interpreter must agree
/// on the ordered short-write observations required by runtime evaluation
/// (`spec/40-runtime/42-evaluation.md` section 6.2 and
/// `spec/40-runtime/45-native-backend.md` section 4).
#[test]
fn linked_checked_write_all_observes_short_progress_and_matches_interpreter() {
    std::thread::Builder::new()
        .name("px8f-write-all".to_string())
        .stack_size(256 * 1024 * 1024)
        .spawn(run_linked_checked_write_all)
        .expect("spawn large-stack PX8-F fixture")
        .join()
        .expect("PX8-F fixture thread");
}

#[cfg(target_os = "linux")]
/// Promise class: transition sentinel for the exact B1a WRITE_ALL projection.
/// MEASURED (D0-5): all four mutations encounter zero nonempty graph-claim
/// populations on the candidate; SubstituteUnrelatedOwnerRoot traverses nine
/// empty roots, while the base had one nonempty seven-claim graph. The same
/// WRITE_ALL fixture builds under each existing mutation on B1a; scratch
/// M-B1A restores the original exact refusal in every mode.
/// CLAIMED: with the unchanged retained-unit derivation, Ok under each scoped
/// corruption means no graph claim remains to corrupt on this fixture.
/// THE GAP: the call-target guard's bite has no known B1a population; the
/// Steward must decide deletion versus a new positive witness.
#[test]
fn retained_unit_call_target_mutations_are_inert_without_graph_claims() {
    for mode in [
        "unrelated-owner-root",
        "suppress-graph-claims",
        "wrong-target",
        "ambiguous-target",
    ] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "linked_checked_write_all_observes_short_progress_and_matches_interpreter",
                "--nocapture",
            ])
            .env(RETAINED_UNIT_CALL_TARGET_MUTATION_CHILD, mode)
            .env_remove("RUST_MIN_STACK")
            .output()
            .expect("spawn isolated retained-unit call-target mutation child");
        assert!(
            output.status.success(),
            "{mode}: mutation child failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[cfg(target_os = "linux")]
/// Promise class: durable invariant. The admitted proof population is exactly
/// the planner's typed continuation-result relation for this occurrence, and
/// its capture run is positional (`spec/40-runtime/45-native-backend.md`
/// sections 3.2 and 7). Each of the nine faults below is refused.
///
/// The number of rows, three predeclared with one nested row each, is a
/// transition sentinel for this fixture only. Revisit it when a lawful change
/// moves code of WRITE_ALL between functions. It was four and two before the
/// check of a literal read offset reduced while compiling.
///
/// MEASURED: the same real px8f compile accepts the exact population, while
/// dropping, duplicating, substituting real owner/body/field/target rows,
/// permuting the real capture run, or dropping the exact downstream call edge
/// reaches a distinct production refusal. Under B1a, widening to every other
/// captured lexical occurrence sees zero neighbors and refuses at the
/// no-neighbor guard without changing the proof population (D0-5: the seven
/// original neighbors descended from retired WRITE_ALL slot 7). Scratch
/// M-B1A restores 42 applications and the original proof-widening refusal.
/// Each malformed child still reports the fixture's six unique proof rows,
/// exact descending capture runs, and all three nested parent-target/body joins.
/// CLAIMED: only the exact result/constructor/field/closure/body/capture/target
/// tuple and its joined static call edge may acquire the existing M4 environment
/// representation. Handler-owned Deferred continuations no longer cross this
/// boundary; their replacement control is
/// `handler_owned_deferred_response_controls_are_load_bearing`.
/// THE GAP: the fixed fixture supplies three predeclared rows with one nested
/// row each, but no captured neighbor for the widening mutation under B1a. Its guard
/// has no known B1a population; Steward decides deletion versus a witness.
/// Other assertions identify typed relations, never planner allocation ids.
#[test]
fn retained_result_closure_proof_controls_are_exact_and_positional() {
    let cases = [
        ("exact", None),
        (
            "missing",
            Some("proof population omits an exact typed occurrence"),
        ),
        (
            "duplicate",
            Some("proof population duplicates an exact typed occurrence"),
        ),
        (
            "wrong-owner",
            Some("proof changes the exact emission owner"),
        ),
        ("wrong-body", Some("proof changes the exact closure body")),
        (
            "wrong-field",
            Some("proof changes the exact result constructor field"),
        ),
        (
            "wrong-generated-target",
            Some("proof changes the exact generated continuation target"),
        ),
        (
            "permuted-captures",
            Some("proof changes the exact positional capture run"),
        ),
        (
            "widened-population",
            Some("the retained result-closure control found no real neighboring row"),
        ),
        (
            "missing-static-body-call-edge",
            Some("proof has no unique exact static-body call edge"),
        ),
    ];
    for (mode, expected) in cases {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "linked_checked_write_all_observes_short_progress_and_matches_interpreter",
                "--nocapture",
            ])
            .env(RETAINED_RESULT_CLOSURE_PROOF_MUTATION_CHILD, mode)
            .env_remove("RUST_MIN_STACK")
            .output()
            .expect("spawn isolated retained result-closure proof mutation child");
        assert!(
            output.status.success(),
            "{mode}: mutation child failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        if let Some(expected) = expected {
            assert!(
                stderr.contains(expected),
                "{mode}: child did not publish intended refusal; stderr:\n{stderr}"
            );
            assert_retained_result_closure_population(&stderr, mode);
        }
    }
}

#[cfg(target_os = "linux")]
/// Promise class: durable mutation proof. Both halves of the single-owner recut
/// have distinct B1a populations on WRITE_ALL. MEASURED (D0-5): the
/// SuppressUnitlessDrive child has zero applications because its sole P1 row
/// descended from retired main slot 7; the independent unmutated native/
/// interpreter parity row still writes three short-progress events. The
/// bracket-local drive applies 18 times on B1a versus 1 on M-B1A and
/// refuses an unmatched InPlace settlement.
/// CLAIMED: B1a's direct-style performed write no longer needs a unitless P1
/// drive; suppressing a live bracket-local K leaves settlement unmatched.
/// THE GAP: the unitless-drive guard has no known B1a population; the
/// closure-boundary refusal is not reached by this bracket-local mutation
/// under B1a. Steward decides deletion versus a witness for the dead guard.
/// Scratch M-B1A restores one unitless application and its original no-write
/// Result trap.
#[test]
fn handler_owned_deferred_response_controls_are_load_bearing() {
    for mode in ["suppress-unitless-drive", "suppress-bracket-in-place-continuation"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "linked_checked_write_all_observes_short_progress_and_matches_interpreter",
                "--nocapture",
            ])
            .env(HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_CHILD, mode)
            .env_remove("RUST_MIN_STACK")
            .output()
            .expect("spawn isolated handler-owned Deferred-response mutation child");
        assert!(
            output.status.success(),
            "{mode}: mutation child failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[cfg(target_os = "linux")]
fn run_linked_checked_write_all() {
    use std::os::unix::ffi::OsStrExt as _;

    if std::env::var_os(RETAINED_UNIT_CALL_TARGET_MUTATION_CHILD).is_some() {
        assert_retained_unit_call_target_mutation_child();
        return;
    }
    if std::env::var_os(RETAINED_RESULT_CLOSURE_PROOF_MUTATION_CHILD).is_some() {
        assert_retained_result_closure_proof_mutation_child();
        return;
    }
    if std::env::var_os(HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_CHILD).is_some() {
        assert_handler_owned_deferred_response_mutation_child();
        return;
    }

    let dir = tempfile::Builder::new()
        .prefix("ken-px8f-write-all-")
        .tempdir()
        .unwrap();
    std::fs::write(dir.path().join("input.bin"), b"abcdef").unwrap();
    let preload = build_short_pwrite_preload(dir.path());

    eprintln!("PX8-F: compiling checked writeAll fixture");
    let output = ken_cli::build_native_program_with_roots(
        WRITE_ALL,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        "px8f_write_all_native",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("checked writeAll reaches linked native lowering");
    eprintln!("PX8-F: running linked fixture");
    let observation = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: vec![("LD_PRELOAD".into(), preload.into_os_string())],
            cwd: dir.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("linked checked writeAll runs");
    eprintln!("PX8-F: running interpreter fixture");

    if observation.exit_status != 0 {
        let frontier = format!(
            "{:?}",
            observation
                .terminal_error
                .as_ref()
                .expect("a nonzero linked run must report its terminal error")
        );
        assert!(
            frontier.contains("PatternMatchFailure") && frontier.contains("ResourceBodyResult"),
            "the represented call stopped at an unnamed frontier: {frontier}"
        );
        eprintln!(
            "PX8-F: retained result-closure representation advanced to the named D3 frontier: \
             {frontier}"
        );
    }
    assert_eq!(observation.exit_status, 0);
    assert_eq!(observation.terminal_error, None);
    assert_eq!(
        std::fs::read(dir.path().join("output.bin")).unwrap(),
        b"abcdef"
    );
    let reads: Vec<_> = observation
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_runtime::HostOpV1::FsReadAt)
        .collect();
    assert_eq!(reads.len(), 1, "the source must be read exactly once");
    assert!(matches!(
        &reads[0].outcome,
        ken_runtime::CanonicalOutcomeV1::Success(
            ken_runtime::CanonicalReplyV1::ReadProgress(
                ken_runtime::ReadProgressV1::ReadSome { span, transferred }
            )
        ) if span.start() == 0
            && span.length() == 6
            && transferred.get() == 6
            && transferred.effective_request() == 6
    ));

    let writes: Vec<_> = observation
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_runtime::HostOpV1::FsWriteAt)
        .collect();
    assert_eq!(writes.len(), 3, "short progress must recurse twice");
    for (event, expected) in writes.iter().zip([(0, 0, 6), (2, 2, 4), (4, 4, 2)]) {
        assert!(matches!(
            (&event.request, &event.outcome),
            (
                ken_runtime::CanonicalRequestV1::FsWriteAt {
                    file_offset,
                    buffer_start,
                    length,
                },
                ken_runtime::CanonicalOutcomeV1::Success(
                    ken_runtime::CanonicalReplyV1::WriteProgress(_)
                )
            ) if (*file_offset, *buffer_start, *length) == expected
        ));
    }
    let releases: Vec<_> = observation
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_runtime::HostOpV1::ResourceRelease)
        .collect();
    assert_eq!(releases.len(), 3, "every acquired resource must be released");
    assert!(releases.iter().all(|event| matches!(
        &event.outcome,
        ken_runtime::CanonicalOutcomeV1::Success(
            ken_runtime::CanonicalReplyV1::ResourceSettlement(settlement)
        ) if format!("{:?}", settlement.outcome) == "Released"
    )));

    let mut unsupported_virtual = ken_interp::CaptureHost::new(Vec::new());
    unsupported_virtual.insert_file(b"input.bin".to_vec(), b"abcdef".to_vec());
    let virtual_observation = ken_cli::run_program_effect_observation(
        WRITE_ALL,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[],
        &[],
        b".",
        &mut unsupported_virtual,
    )
    .expect("the virtual-root control reaches the resource-open boundary");
    assert_eq!(virtual_observation.exit_status, 81);
    let denied_open = virtual_observation
        .effect_trace
        .first()
        .expect("virtual-root control records its denied resource open");
    assert_eq!(denied_open.operation, ken_runtime::HostOpV1::FsOpen);
    let ken_runtime::CanonicalOutcomeV1::Error(ken_runtime::SemanticErrorV1::File(error)) =
        &denied_open.outcome
    else {
        panic!("virtual-root resource open did not return a file error");
    };
    assert_eq!(format!("{:?}", error.cause), "Capability(ScopeEscape)");

    let mut interpreter = ken_interp::PosixHost::new_at(dir.path());
    let interpreted = ken_cli::run_program_effect_observation(
        WRITE_ALL,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[],
        &[],
        dir.path().as_os_str().as_bytes(),
        &mut interpreter,
    )
    .expect("the same checked writeAll runs in the interpreter");
    eprintln!("PX8-F: comparing observations");
    assert_eq!(interpreted.exit_status, observation.exit_status);
    assert_eq!(interpreted.terminal_error, observation.terminal_error);
    assert_eq!(
        std::fs::read(dir.path().join("output.bin")).unwrap(),
        b"abcdef"
    );
}

#[cfg(target_os = "linux")]
// Baseline provisioning, not a depth claim. With ambient RUST_MIN_STACK absent,
// the exact three-arm compile aborted at 2 MiB twice and completed at 4 MiB
// twice. Treat 4 MiB as the conservative measured peak. Retaining this test's
// pre-existing 256 MiB provision adds exactly 252 MiB of headroom; the named
// local Builder stack, rather than an ambient harness default, is operative.
const WRITE_ALL_CLASSIFIER_STACK_MEASURED_PEAK_BYTES: usize = 4 * 1024 * 1024;
#[cfg(target_os = "linux")]
const WRITE_ALL_CLASSIFIER_STACK_HEADROOM_BYTES: usize = 252 * 1024 * 1024;
#[cfg(target_os = "linux")]
const WRITE_ALL_CLASSIFIER_STACK_BYTES: usize =
    WRITE_ALL_CLASSIFIER_STACK_MEASURED_PEAK_BYTES + WRITE_ALL_CLASSIFIER_STACK_HEADROOM_BYTES;

#[cfg(target_os = "linux")]
/// Promise class: durable invariant.
///
/// MEASURED: two actual compilations of the same PX8-F source differ in exactly
/// one planner-derived expected-source validation input. Their typed graph
/// topology and independently observed terminal population are equal, while the
/// selected query changes from Ok to the missing-seed refusal. The selected
/// validation is the sorted-first specialized row (response owner 0, entered by
/// a value-returning checked-IH transport call attributed to its construct).
/// CLAIMED: a D0 expected source is an input to validation, never an input to
/// graph construction or terminal observation; and the selected owner's actual
/// entry is attributed and validates. CAPACITY (Architect PX8-F rulings,
/// Steward evt_5wwzm7489jp88): recording that entry as a dispatch instead turns
/// the same baseline into the can_exit refusal, so the Ok is the entry-kind law
/// and not a blind instrument.
/// THE GAP: only the selected validation is asserted here. Every owner's row,
/// owner 1 included, is asserted under the seed-relative law by
/// `grafted_spine_every_response_owner_settles_under_the_seed_relative_law`.
/// This does not decide placement or execute the later D0/D1/D2 repair.
#[test]
fn grafted_spine_expected_source_changes_validation_not_actual_lowering_graph() {
    std::thread::Builder::new()
        .name("px8f-grafted-spine-ac3".to_string())
        .stack_size(WRITE_ALL_CLASSIFIER_STACK_BYTES)
        .spawn(|| {
            let dir = tempfile::Builder::new()
                .prefix("ken-px8f-grafted-spine-ac3-")
                .tempdir()
                .unwrap();
            let (exact_compile, exact_observations, exact_applications) =
                ken_runtime::with_grafted_spine_validation_mutation(
                    ken_runtime::GraftedSpineValidationMutation::Exact,
                    || {
                        ken_cli::build_native_program_with_roots(
                            WRITE_ALL,
                            ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                            "px8f_grafted_spine_ac3_exact",
                            dir.path(),
                            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                        )
                    },
                );
            exact_compile.expect("the exact PX8-F fixture compiles");
            assert_eq!(exact_applications, 0, "the exact arm applies no mutation");
            let [exact] = exact_observations.as_slice() else {
                panic!(
                    "one actual compilation must produce one graph observation, got {}",
                    exact_observations.len()
                );
            };
            let [selected] = exact.validations.as_slice() else {
                panic!(
                    "PX8-F must carry one reached planner-derived validation: {:?}",
                    exact.validations
                );
            };
            assert!(
                selected.owner.is_some(),
                "the selected validation must be a specialized response-owner row: {selected:?}"
            );
            if let Err(exact_refusal) = &selected.outcome {
                panic!("the selected baseline validation must be Ok: {exact_refusal}");
            }
            let replacement = u32::MAX;
            assert_ne!(selected.expected_source, replacement);

            let mutation = ken_runtime::GraftedSpineValidationMutation::SubstituteExpectedSource {
                owner: selected.owner,
                member: selected.member,
                original: selected.expected_source,
                replacement,
            };
            let (mutated_compile, mutated_observations, mutated_applications) =
                ken_runtime::with_grafted_spine_validation_mutation(mutation, || {
                    ken_cli::build_native_program_with_roots(
                        WRITE_ALL,
                        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                        "px8f_grafted_spine_ac3_mutated",
                        dir.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                });
            mutated_compile
                .expect("changing a validation input must not change lowering acceptance");
            assert_eq!(
                mutated_applications, 1,
                "the expected-source mutation must apply exactly once"
            );
            let [mutated] = mutated_observations.as_slice() else {
                panic!(
                    "one mutated compilation must produce one graph observation, got {}",
                    mutated_observations.len()
                );
            };

            assert_eq!(
                mutated.topology, exact.topology,
                "the D0 expected source must not shape emitted graph topology"
            );
            assert_eq!(
                mutated.terminals, exact.terminals,
                "the D0 expected source must not shape terminal observation"
            );
            assert_eq!(mutated.validations.len(), exact.validations.len());
            let mut changed = 0usize;
            for (before, after) in exact.validations.iter().zip(&mutated.validations) {
                if before.owner == selected.owner
                    && before.member == selected.member
                    && before.expected_source == selected.expected_source
                {
                    changed += 1;
                    assert_eq!(after.owner, before.owner);
                    assert_eq!(after.member, before.member);
                    assert_eq!(after.expected_source, replacement);
                    let error = after
                        .outcome
                        .as_ref()
                        .expect_err("the substituted source must change validation only");
                    assert!(error.contains("no actual seed edge"), "{error}");
                    eprintln!(
                        "grafted-spine AC-3: member={} expected-source {} -> {}; \
                         topology-edges={} terminals={}; exact=Ok; mutated={}",
                        before.member,
                        before.expected_source,
                        after.expected_source,
                        exact.topology.len(),
                        exact.terminals.len(),
                        error,
                    );
                } else {
                    assert_eq!(after, before, "an untargeted validation changed");
                }
            }
            assert_eq!(changed, 1, "exactly one validation must differ");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[cfg(target_os = "linux")]
/// Promise class: durable invariant.
///
/// MEASURED: one actual compilation of the PX8-F source, observed with every
/// planner-derived validation row queried. Every row is Ok, and the rows
/// include specialized response owners 0, 1 and 2.
/// CLAIMED: under the seed-relative law (RT-NATIVE-GRAFTED-SPINE-SEED-
/// RELATIVE-REACHABILITY, Architect evt_42pp63ymp7m5x) each owner's seeds
/// settle at exactly its selected terminal. Owner 1's continuation context
/// enters owner 0, but that nested activation's terminal settles only
/// itself. Recording P3 as a dispatch (N2) turns owners 0 and 1 into the
/// unsettled refusal at the caller exit.
/// THE GAP: only PX8-F's rows are measured. Each selected terminal lies in
/// its own seed's callee, and no other member's terminal lies in a seed's
/// own frames. So the member rule and the abort record are inert here, and
/// each has its own synthetic row in the graph module. Owner 1 is held by the
/// call boundary: its seed's facts never enter its continuation context, so
/// owner 0's terminal is not on any of its paths.
#[test]
fn grafted_spine_every_response_owner_settles_under_the_seed_relative_law() {
    std::thread::Builder::new()
        .name("px8f-grafted-spine-every-owner".to_string())
        .stack_size(WRITE_ALL_CLASSIFIER_STACK_BYTES)
        .spawn(|| {
            let dir = tempfile::Builder::new()
                .prefix("ken-px8f-grafted-spine-every-owner-")
                .tempdir()
                .unwrap();
            let (compile, observations, applications) =
                ken_runtime::with_grafted_spine_validation_mutation(
                    ken_runtime::GraftedSpineValidationMutation::AllRows,
                    || {
                        ken_cli::build_native_program_with_roots(
                            WRITE_ALL,
                            ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                            "px8f_grafted_spine_every_owner",
                            dir.path(),
                            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                        )
                    },
                );
            compile.expect("the PX8-F fixture compiles");
            assert_eq!(applications, 0, "the every-row arm applies no mutation");
            let [observation] = observations.as_slice() else {
                panic!(
                    "one actual compilation must produce one graph observation, got {}",
                    observations.len()
                );
            };
            for row in &observation.validations {
                eprintln!(
                    "grafted-spine every-owner: owner={:?} member={} expected-source={} outcome={:?}",
                    row.owner, row.member, row.expected_source, row.outcome
                );
            }
            let refusals = observation
                .validations
                .iter()
                .filter(|row| row.outcome.is_err())
                .collect::<Vec<_>>();
            assert!(refusals.is_empty(), "every PX8-F row must validate: {refusals:?}");
            let owners = observation
                .validations
                .iter()
                .filter_map(|row| row.owner)
                .collect::<std::collections::BTreeSet<_>>();
            for owner in [0, 1, 2] {
                assert!(
                    owners.contains(&owner),
                    "PX8-F must carry response owner {owner}'s row: {owners:?}"
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[cfg(target_os = "linux")]
/// Promise class: durable invariant. The checked `writeAll` response plane
/// promotes exactly its two exclusively-predeclared ordinary producer groups;
/// the performed FsWriteAt call has no residual response row under B1a, and
/// all marked release S rows are bracket-owned.
///
/// MEASURED (B1a D0-5 and px10-b1a-r1-px8f-projection-probe.log): the old
/// FsWriteAt P1 Vis 1257 descends from retired WRITE_ALL slot 7. The exact
/// candidate projection has zero FsWriteAt owners and no Deferred rows;
/// ordinary FsReadAt/BufferAllocate owners compile beside three distinct
/// authenticated bracket settlements. On the candidate, suppressing
/// execute-then-resume leaves FsReadAt Specialized alongside BufferAllocate
/// and FsOpen, with zero UnconsumedTransportCaller P2 rows and the same three
/// bracket S rows. On M-B1A, the original row instead sees only
/// [BufferAllocate, FsOpen] Specialized and one FsReadAt P2; its parent
/// assertions passed in px10-b1a-r1-mb1a-whole-px8f-original.log.
/// CLAIMED: bracket authority never borrows ordinary ownership; on this
/// fixture suppressing execute-then-resume reopens no ordinary P2 veto.
/// THE GAP: no known positive-controlled B1a fixture witnesses the ordinary
/// execute-then-resume P2 veto; Steward decides deletion versus a witness.
/// Plan-close exclusion does not establish the held parent carry WP's
/// successful `ReadSome` runtime body. Inserting each marked row, one at a
/// time, into ordinary ownership is independently refused by plan close.
#[test]
fn write_all_classifies_mixed_specialized_and_deferred_responses() {
    std::thread::Builder::new()
        .name("px8f-classify-mixed".to_string())
        .stack_size(WRITE_ALL_CLASSIFIER_STACK_BYTES)
        .spawn(|| {
            let dir = tempfile::Builder::new()
                .prefix("ken-px8f-classify-mixed-")
                .tempdir()
                .unwrap();
            let compile = |package: &str| {
                ken_runtime::with_static_response_feasibility_diagnostics(|| {
                    ken_cli::build_native_program_with_roots(
                        WRITE_ALL,
                        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
                        package,
                        dir.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                })
            };

            let (result, diagnostics) = compile("px8f_write_all_plane_closed");
            result.expect("the sound mixed response plane compiles without owner escape");
            assert_eq!(diagnostics.len(), 1, "one compile publishes one plan");
            let diagnostic = diagnostics.into_iter().next().unwrap();
            assert_eq!(diagnostic.static_response_infeasible, None);
            assert_eq!(diagnostic.all_static_response_infeasible, None);
            // First assertion arm for M-B1A: the pre-B1a FsWriteAt P1 Vis
            // 1257 returns on the whole-product revert and this count becomes 1.
            let write_responses = diagnostic
                .all_static_response_rows
                .iter()
                .filter(|row| row.operation == "FsWriteAt")
                .count()
                + diagnostic
                    .static_response_deferred
                    .iter()
                    .filter(|row| row.operation == "FsWriteAt")
                    .count();
            assert_eq!(
                write_responses, 0,
                "B1a performs FsWriteAt without a static response row"
            );
            assert!(
                diagnostic.static_response_deferred.is_empty(),
                "B1a's original WRITE_ALL fixture has no Deferred P1 row: {:?}",
                diagnostic.static_response_deferred
            );

            let specialized = diagnostic
                .all_static_response_rows
                .iter()
                .map(|row| row.operation.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(diagnostic.all_static_response_rows.len(), 3);
            assert_eq!(
                specialized,
                std::collections::BTreeSet::from(["FsReadAt", "BufferAllocate", "FsOpen",]),
                "only the two exclusively-predeclared groups join the preexisting open row"
            );
            let deferred = diagnostic.static_response_deferred.iter().fold(
                std::collections::BTreeMap::new(),
                |mut counts, row| {
                    *counts
                        .entry((row.operation.as_str(), row.sub_case.as_str()))
                        .or_insert(0usize) += 1;
                    counts
                },
            );
            assert!(
                deferred.is_empty(),
                "the original P1 row was a retired re-emission branch, not a live Deferred response: {deferred:?}"
            );
            let bracket = &diagnostic.bracket_response_rows;
            assert_eq!(bracket.len(), 3, "three mixed-owner release rows move to bracket S");
            let bracket_vis = bracket.iter().map(|row| row.vis_origin)
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(bracket_vis.len(), 3, "three distinct release Vis identities");
            assert_eq!(bracket_vis, diagnostic.bracket_settlement_vis_origins.iter()
                .copied().collect(), "each moved row belongs to an authenticated S");
            assert!(bracket.iter().all(|row| row.operation == "ResourceRelease"));
            assert!(bracket_vis.is_disjoint(&diagnostic.all_static_response_rows.iter()
                .map(|row| row.vis_origin).collect()),
                "bracket S rows must not be ordinary specialized owners");

            // Gate 0, on continuation structure rather than the RecursiveBackedge
            // marker. The maximum path use is one, every tail returns or makes one
            // static declared call, and no other exit can publish the continuation.
            // No FsWriteAt owner remains to project: the direct-style member
            // call's observable writes stay covered by the independent native
            // versus interpreter WRITE_ALL parity row. The no-unit P1 handler
            // owner has no known B1a population; M-B1A restores its original
            // one-row owner assertion without changing this product tree.

            let (suppressed_result, suppressed_diagnostics) =
                ken_runtime::with_suppressed_execute_then_resume_response(|| {
                    compile("px8f_write_all_plane_suppressed")
                });
            suppressed_result.expect("the suppression control retains main lowering");
            assert_eq!(
                suppressed_diagnostics.len(),
                1,
                "one suppressed compile publishes one plan"
            );
            let suppressed = suppressed_diagnostics.into_iter().next().unwrap();
            let suppressed_specialized = suppressed
                .all_static_response_rows
                .iter()
                .map(|row| row.operation.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                suppressed_specialized,
                vec!["FsReadAt", "BufferAllocate", "FsOpen"],
                "the performed read's candidate response owner is no longer removed by the old suppression mode"
            );
            let suppressed_p2 = suppressed
                .static_response_deferred
                .iter()
                .filter(|row| row.sub_case == "UnconsumedTransportCaller")
                .fold(std::collections::BTreeMap::new(), |mut counts, row| {
                    *counts.entry(row.operation.as_str()).or_insert(0usize) += 1;
                    counts
                });
            assert!(
                suppressed_p2.is_empty(),
                "the old suppression has no candidate P2 response population: {suppressed_p2:?}"
            );
            assert_eq!(suppressed.bracket_response_rows.len(), 3,
                "suppressing ordinary promotion cannot move bracket settlements");
            assert_eq!(suppressed.bracket_settlement_vis_origins,
                diagnostic.bracket_settlement_vis_origins);
            assert!(
                ken_runtime::suppressed_execute_then_resume_response_is_exact(),
                "the suppression hook did not restore"
            );

            let ((mutated_result, mutated_diagnostics), applications) =
                ken_runtime::with_bracket_ordinary_owner_mutation(|| {
                    compile("px8f_write_all_plane_bracket_owner_mutated")
                });
            let error = mutated_result.expect_err(
                "a bracket settlement reinserted as an ordinary owner compiled"
            );
            assert!(format!("{error:?}").contains(
                "the installed response context/continuation plane is not its exact closed derivation"
            ), "the owner mutation reached the wrong refusal: {error:?}");
            assert!(mutated_diagnostics.is_empty(),
                "plan close must refuse before diagnostic publication");
            assert_eq!(applications, 3,
                "each of the three marked S rows must independently red ordinary ownership");
            assert!(ken_runtime::bracket_ordinary_owner_mutation_is_exact(),
                "the bracket owner mutation hook did not restore");
        })
        .expect("spawn large-stack classify-mixed probe")
        .join()
        .expect("classify-mixed probe thread");
}
