//! RT-PARITY executable interpreter/native exact-variant differential.
//!
//! Each case is its own `#[test]` so that every constructible overlap reaches
//! independently: a composite driver aborts on the first failing arm and leaves
//! the later arms unexecuted, which cannot demonstrate a per-arm pre-fix ->
//! post-fix flip.
//!
//! Every *narrowing* case asserts two independent discriminators. The one
//! non-narrowing case asserts neither by design: the producer-closure case is a
//! source-scope check that runs no fixture.
//!
//! 1. **Exact variant.** The Ken fixture matches the one expected
//!    `ResourceError` constructor and exits `0`; every other error constructor
//!    takes a distinct non-zero exit. Both executors must exit `0`, so the
//!    assertion is on the exact public variant rather than on `is_err`.
//! 2. **Dispatch skip.** Narrowing now rejects at the consuming operation, so
//!    neither executor records a canonical effect event for that operation.
//!    Before the repair the interpreter substituted a sentinel and entered
//!    shared dispatch, recording an event native never had.
//!
//! Carrying both axes is what makes every *narrowing* case discriminating. On
//! the variant axis alone the `u64::MAX`-sentinel single-fault cases are
//! green-vs-green:
//! shared dispatch rejects a `u64::MAX` argument with the very same
//! `InvalidOffset`/`InvalidBounds` the repair produces, so no single-fault
//! input can separate the implementations for those consumers. The dispatch-
//! skip axis separates them anyway, because pre-fix the interpreter still
//! entered dispatch and recorded an event native never had.
//!
//! Measured pre-fix (this suite against `origin/main` interpreter production).
//! All six *narrowing* cases fail pre-fix; the one non-narrowing case is
//! deliberately fix-independent and is never cited as flip evidence:
//!
//! | Case | Pre-fix | Discriminating axis |
//! |---|---|---|
//! | `buffer_allocate_malformed_capacity` | FAILS | variant (`BufferLimit`) |
//! | `fs_read_at_malformed_offset_without_read_right` | FAILS | variant (`RightNotHeld`) |
//! | `fs_write_at_malformed_offset_without_write_right` | FAILS | variant (`RightNotHeld`) |
//! | `fs_read_at_malformed_offset` | FAILS | dispatch skip |
//! | `fs_read_at_malformed_window` | FAILS | dispatch skip |
//! | `fs_write_at_malformed_offset` | FAILS | dispatch skip |
//! | `buffer_freeze_malformed_span_is_unconstructible...` | passes | none -- source-scope pin, not interpreter behaviour |
//!
//! Post-fix (D3-RECUT, this WP): the four `fs_*_at_malformed_*` narrowing cases
//! observe the exact variant with exit 0 and are durable, non-ignored products
//! -- the governed Tail composed return takes the forward SSA edge to the shared
//! Ret block. `buffer_allocate_malformed_capacity` stays ignored under its own
//! owner (RT-SITEOP-CARRIED-WITNESS), out of this WP's scope.
//!
//! `BufferFreeze` has no *narrowing* case here because no malformed span is
//! constructible from checked source at the landed surface -- an empirical
//! finding, not a derived closure result, and not an omission. See
//! `buffer_freeze_malformed_span_is_unconstructible_at_the_landed_surface`
//! for exactly what that rests on and what it does not claim. Its narrowing
//! guards stay covered at the dispatch boundary in `ken-interp`.

#![cfg(target_os = "linux")]

fn output_dir(name: &str) -> tempfile::TempDir {
    let prefix = format!("ken-rt-parity-{name}-");
    tempfile::Builder::new().prefix(&prefix).tempdir().unwrap()
}

const RT_PARITY_SOURCE: &str = include_str!("fixtures/d0_rt_parity_source.ken");

/// The parity source with one stage as its entry.
///
/// `readAt` checks an offset that is known only at run time, so such a read is a
/// choice between a step and an answer, and a step chosen inside a bracket is
/// performed where it stands. The two `beside_a_bracket` stages put the read in
/// one arm of a choice whose other arm, which no run takes, opens a buffer. That
/// choice is not performed where it stands. Its answer goes through the planned
/// response owners and generated entries, which the rows on those stages pin.
fn parity_source(entry: &str) -> String {
    let Some(stage) = entry.strip_suffix("_beside_a_bracket_stage") else {
        return RT_PARITY_SOURCE.replace("__RT_PARITY_ENTRY__", entry);
    };
    let chosen = r#"proc rt_read_chosen
  (rt_source : Int) (file : Resource ResourceKind.FsHandle) (offset : Int) (buffer : BufferHandle)
  : HostIO FullAccess (Result ResourceError ReadProgress) visits [FS] =
  match leq_int rt_source (0 : Int) {
    True |-> host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) (Result ResourceError ReadProgress)
      (withBuffer FullAccess Unit Unit (1 : Int) rt_body_ok)
      (\_. host_pure FullAccess (Result ResourceError ReadProgress) (Ok ResourceError ReadProgress ReadProgress.ReadEof));
    False |-> readAt FullAccess file offset buffer (MkBufferWindow (0 : Int) (1 : Int))
  }

proc rt_read_offset_body"#;
    let mut source = RT_PARITY_SOURCE.replace("__RT_PARITY_ENTRY__", &format!("{stage}_stage"));
    let window = "buffer (MkBufferWindow (0 : Int) (1 : Int)))";
    for (read, read_chosen) in [
        ("proc rt_read_offset_body".to_owned(), chosen),
        (
            format!("(readAt FullAccess file (rt_negative_from rt_source) {window}"),
            "(rt_read_chosen rt_source file (rt_negative_from rt_source) buffer)",
        ),
        (
            format!("(readAt FullAccess source (rt_zero_from rt_source) {window}"),
            "(rt_read_chosen rt_source source (rt_zero_from rt_source) buffer)",
        ),
    ] {
        assert_eq!(source.matches(&read).count(), 1, "the source edit must be unique");
        source = source.replacen(&read, read_chosen, 1);
    }
    source
}

fn checked_catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/packages")]
}

/// One case's differential outcome, used for the exact-variant assertions.
struct Differential {
    interpreted: ken_runtime::EffectObservation,
    native: ken_runtime::EffectObservation,
}

/// Compile the fixture at `entry` to a linked native artifact, run it, then run
/// the identical source through the reference interpreter against the same
/// root, and return both canonical observations.
fn differential(case: &str, entry: &str) -> Differential {
    differential_source(
        case,
        &parity_source(entry),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
}

fn differential_source(
    case: &str,
    source: &str,
    profile: ken_runtime::boundary_resource_profile::BoundaryResourceProfileV3,
) -> Differential {
    let root = output_dir(case);
    std::fs::write(root.path().join("source"), b"ab").unwrap();
    let catalog = [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/packages")];

    let (output, applications) = ken_runtime::with_pending_checked_ret_sink_applications(|| {
        ken_cli::build_native_program_with_roots(
            source,
            ken_cli::SourceFormat::Ken,
            &catalog,
            &format!("rt_parity_{}", case.replace('-', "_")),
            root.path(),
            profile,
        )
    });
    assert!(
        applications.is_empty(),
        "{case}: unexpected checked-control Ret applications: {applications:?}"
    );
    let output = output
        .unwrap_or_else(|error| panic!("{case}: reaches linked native lowering: {error:?}"));
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: root.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .unwrap_or_else(|error| panic!("{case}: linked artifact runs: {error:?}"));

    let mut host = ken_interp::PosixHost::new_at(root.path());
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog,
        &[],
        &[],
        root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .unwrap_or_else(|error| panic!("{case}: source runs in interpreter: {error:?}"));

    Differential {
        interpreted,
        native,
    }
}

fn operation_events(
    observation: &ken_runtime::EffectObservation,
    operation: ken_runtime::HostOpV1,
) -> Vec<(
    ken_runtime::CanonicalRequestV1,
    ken_runtime::CanonicalOutcomeV1,
)> {
    observation
        .effect_trace
        .iter()
        .filter(|event| event.operation == operation)
        .map(|event| (event.request.clone(), event.outcome.clone()))
        .collect()
}

/// Assert both discriminators for one narrowing case.
///
/// `operation` is the consuming host operation whose narrowing rejects the
/// malformed argument; after the repair neither executor dispatches it.
fn assert_narrowed_alike(
    case: &str,
    entry: &str,
    operation: ken_runtime::HostOpV1,
    expected_variant: &str,
) {
    let Differential {
        interpreted,
        native,
    } = differential(case, entry);

    // Axis 1 -- exact public variant. The fixture exits 0 only on
    // `expected_variant`; any other `ResourceError` constructor exits non-zero.
    assert_eq!(
        interpreted.exit_status, 0,
        "{case}: interpreter must observe exactly {expected_variant}; got {interpreted:?}"
    );
    assert_eq!(
        native.exit_status, 0,
        "{case}: native must observe exactly {expected_variant}; got {native:?}"
    );
    assert_eq!(interpreted.terminal_error, None, "{case}: interpreter");
    assert_eq!(native.terminal_error, None, "{case}: native");
    assert_eq!(
        native.effect_trace, interpreted.effect_trace,
        "{case}: complete ordered host effects, releases, requests, outcomes and provenance",
    );
    assert_eq!(
        interpreted.terminal_exit, native.terminal_exit,
        "{case}: terminal exit class must agree across executors"
    );

    // Axis 2 -- dispatch skip. Narrowing rejects at the consuming operation, so
    // the malformed request never reaches shared dispatch in either executor.
    let interpreted_events = operation_events(&interpreted, operation);
    let native_events = operation_events(&native, operation);
    assert_eq!(
        interpreted_events, native_events,
        "{case}: canonical {operation:?} events must agree across executors"
    );
    assert!(
        interpreted_events.is_empty(),
        "{case}: a narrowed {operation:?} must not enter shared dispatch; got {interpreted_events:?}"
    );

    // Execute-then-resume materialization. A malformed write is rejected before
    // FsWriteAt dispatch, but its synchronous prefix must execute exactly once:
    // allocate the buffer, read the source, then enter the write continuation
    // that performs the narrowing. Zero means the old `InlineNoCall` collapse;
    // two means the continuation was replayed.
    if operation == ken_runtime::HostOpV1::FsWriteAt {
        for required in [
            ken_runtime::HostOpV1::BufferAllocate,
            ken_runtime::HostOpV1::FsReadAt,
        ] {
            let native_count = native
                .effect_trace
                .iter()
                .filter(|event| event.operation == required)
                .count();
            let interpreted_count = interpreted
                .effect_trace
                .iter()
                .filter(|event| event.operation == required)
                .count();
            assert_eq!(
                (native_count, interpreted_count),
                (1, 1),
                "{case}: execute-then-resume must perform {required:?} exactly once"
            );
        }
    }
}

/// Assert the contract-pinned zero-effective-read result on one co-indexed
/// native/interpreter execution.
///
/// Promise class: durable invariant. MEASURED: the fixture's sole successful
/// branch is `Ok ReadEof`; both engines exit successfully without a terminal
/// error, agree on the complete ordered trace, and record no `FsReadAt`.
/// CLAIMED: a valid endpoint window yields `ReadEof` without visiting the host.
/// THE GAP: the internal `ReadProgress` is observed through the fixture's exact
/// branch-to-exit discriminator rather than as a public effect event.
fn assert_read_eof_alike(case: &str, result: &Differential) {
    let Differential {
        interpreted,
        native,
    } = result;
    assert_eq!(
        interpreted.exit_status, 0,
        "{case}: interpreter must observe exactly Ok ReadEof: {interpreted:?}"
    );
    assert_eq!(
        native.exit_status, 0,
        "{case}: native must observe exactly Ok ReadEof: {native:?}"
    );
    assert_eq!(interpreted.terminal_error, None, "{case}: interpreter");
    assert_eq!(native.terminal_error, None, "{case}: native");
    assert_eq!(
        native.effect_trace, interpreted.effect_trace,
        "{case}: complete ordered host effects and releases must agree"
    );
    assert_eq!(
        interpreted.terminal_exit, native.terminal_exit,
        "{case}: terminal exit class must agree"
    );
    let interpreted_reads = operation_events(interpreted, ken_runtime::HostOpV1::FsReadAt);
    let native_reads = operation_events(native, ken_runtime::HostOpV1::FsReadAt);
    assert_eq!(
        interpreted_reads, native_reads,
        "{case}: canonical FsReadAt events must agree"
    );
    assert!(
        interpreted_reads.is_empty(),
        "{case}: effective=0 must yield ReadEof without FsReadAt dispatch"
    );
}

fn in_large_stack_thread(name: &'static str, body: fn()) {
    std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(256 * 1024 * 1024)
        .spawn(body)
        .expect("spawn large-stack RT-PARITY fixture")
        .join()
        .expect("RT-PARITY fixture thread");
}

// Measured on the complete seven-test generated-entry suite at exact blocked
// candidate 85b0d624: 2 MiB passes every row, while the total-population row
// aborts from stack overflow at 1 MiB. The conservative measured peak is
// therefore 2 MiB. Retaining this file's pre-existing 256 MiB provision applies
// 254 MiB of explicit headroom; this respin states the budget and does not raise
// it. Builder::stack_size makes the provision local rather than ambient.
const GENERATED_ENTRY_STACK_MEASURED_PEAK_BYTES: usize = 2 * 1024 * 1024;
const GENERATED_ENTRY_STACK_HEADROOM_BYTES: usize = 254 * 1024 * 1024;
const GENERATED_ENTRY_STACK_BYTES: usize =
    GENERATED_ENTRY_STACK_MEASURED_PEAK_BYTES + GENERATED_ENTRY_STACK_HEADROOM_BYTES;

fn in_generated_entry_stack_thread(name: &'static str, body: fn()) {
    std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(GENERATED_ENTRY_STACK_BYTES)
        .spawn(body)
        .expect("spawn stated-stack generated-entry fixture")
        .join()
        .expect("generated-entry fixture thread");
}

/// Canonicalize only allocation ordinals, preserving every equality and alias
/// relation among checked source constructs in the complete debug key. A
/// prelude extension may renumber origins but must not change their roles.
fn key_shape_without_origin_ordinals(text: &str) -> String {
    let mut canonical = String::new();
    let mut names = std::collections::BTreeMap::<u32, usize>::new();
    let mut rest = text;
    while let Some((prefix, tail)) = rest.split_once("StaticOriginId(") {
        canonical.push_str(prefix);
        let (number, suffix) = tail.split_once(')')
            .expect("complete checked source origin in specialization key");
        let origin: u32 = number.parse().expect("numeric source-origin ordinal");
        let next = names.len();
        let name = *names.entry(origin).or_insert(next);
        canonical.push_str(&format!("StaticOriginId(source#{name})"));
        rest = suffix;
    }
    canonical.push_str(rest);
    canonical
}

fn parse_static_origin_id(rendered: &str) -> u32 {
    rendered
        .strip_prefix("StaticOriginId(")
        .and_then(|origin| origin.strip_suffix(')'))
        .unwrap_or_else(|| panic!("invalid StaticOriginId rendering: {rendered}"))
        .parse()
        .unwrap_or_else(|_| panic!("invalid StaticOriginId number: {rendered}"))
}

fn assert_checked_ih_call_origin_adjacency(
    invocation_origin: u32,
    call_origin: u32,
    callee_origin: u32,
    label: &str,
) {
    assert_eq!(
        (call_origin.checked_add(1), callee_origin.checked_add(1)),
        (Some(invocation_origin), Some(call_origin)),
        "{label}: invocation, call, and callee origins must remain consecutive"
    );
}

fn assert_checked_ih_direct_application_origin_adjacency(
    row: &ken_runtime::CheckedIhDirectApplicationObservation,
) {
    assert_checked_ih_call_origin_adjacency(
        parse_static_origin_id(&row.invocation_origin),
        parse_static_origin_id(&row.application_origin),
        parse_static_origin_id(&row.callee_origin),
        "Direct checked-IH application",
    );
}

type CheckedIhAdmissionCoordinate = (u32, u32, u32, u32);

fn assert_checked_ih_admission_partition(
    label: &str,
    rows: &[ken_runtime::CheckedIhGeneratedEntryAdmissionObservation],
    expected_partitions: &[Vec<bool>],
) -> Vec<std::collections::BTreeMap<CheckedIhAdmissionCoordinate, bool>> {
    assert_eq!(
        rows.len(),
        expected_partitions.iter().map(Vec::len).sum::<usize>(),
        "{label}: the fixed fixture's admission cardinality changed"
    );

    let mut groups = std::collections::BTreeMap::new();
    for row in rows {
        assert_eq!(
            row.binding_recursive_position, 1,
            "{label}: every admission must retain the recursive binding seat"
        );
        assert_eq!(
            row.binding_frame_origin.checked_add(4),
            Some(row.invocation_origin),
            "{label}: the fixed call must remain four local origins after its binding frame"
        );
        assert_checked_ih_call_origin_adjacency(
            row.invocation_origin,
            row.call_origin,
            row.callee_origin,
            label,
        );
        assert!(
            row.worker_body_origin > row.invocation_origin,
            "{label}: each worker body must remain downstream of its admitted calls"
        );
        groups
            .entry((row.enclosing_specialization, row.worker_body_origin))
            .or_insert_with(Vec::new)
            .push(row);
    }
    assert_eq!(
        groups.len(),
        expected_partitions.len(),
        "{label}: the specialization/worker partition changed"
    );
    assert_eq!(
        groups
            .keys()
            .map(|(specialization, _)| *specialization)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        groups.len(),
        "{label}: one specialization must select one worker group"
    );
    assert_eq!(
        groups
            .keys()
            .map(|(_, worker)| *worker)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        groups.len(),
        "{label}: one worker body must belong to one specialization group"
    );

    let mut actual = groups
        .into_values()
        .map(|mut group| {
            group.sort_by_key(|row| row.binding_frame_origin);
            let partition = group.iter().map(|row| row.governed).collect::<Vec<_>>();
            let mut coordinates = std::collections::BTreeMap::new();
            for row in group {
                let coordinate = (
                    row.binding_frame_origin,
                    row.invocation_origin,
                    row.call_origin,
                    row.callee_origin,
                );
                assert!(
                    coordinates.insert(coordinate, row.governed).is_none(),
                    "{label}: an admission coordinate was duplicated: {coordinate:?}"
                );
            }
            (partition, coordinates)
        })
        .collect::<Vec<_>>();
    actual.sort_by_key(|(partition, _)| partition.len());
    assert_eq!(
        actual
            .iter()
            .map(|(partition, _)| partition.clone())
            .collect::<Vec<_>>()
            .as_slice(),
        expected_partitions,
        "{label}: the relative governed/non-governed partition changed"
    );
    actual
        .into_iter()
        .map(|(_, coordinates)| coordinates)
        .collect()
}

#[test]
fn uint64_checked_wrapper_admits_max_and_rejects_both_neighbors() {
    in_large_stack_thread("uint64-checked-bounds", || {
        let Differential {
            interpreted,
            native,
        } = differential("uint64-checked-bounds", "rt_uint64_checked_bounds_stage");
        assert_eq!(
            interpreted.exit_status, 0,
            "interpreter must admit UInt64::MAX and reject both neighbors: {interpreted:?}"
        );
        assert_eq!(
            native.exit_status, 0,
            "native must admit UInt64::MAX and reject both neighbors: {native:?}"
        );
        assert_eq!(interpreted.terminal_error, None);
        assert_eq!(native.terminal_error, None);
        assert_eq!(interpreted.terminal_exit, native.terminal_exit);
    });
}

// -- BufferAllocate ------------------------------------------------------
//
// Single fault only. `BufferAllocate` consumes no resource, so no
// liveness/rights fault can coincide with the malformed capacity; the
// overlapping-fault obligation is structurally unreachable and is reported
// rather than silently dropped (frame AC-5).
//
// This consumer's pre-repair sentinel was `0`, not `u64::MAX`: a lawful
// capacity. It failed closed only because the resource table rejects a
// zero-capacity request as `BufferLimit` -- the wrong public variant, but not a
// silent success (frame AC-4).

// Readmitted under RT-IGNORED-PASSING-ROWS, row 11 of 11.
//
// Three annotation layers struck: a byte-span block claiming the row "refuses at
// object emission, so the program never executes"; a D1a/D2 note below it saying
// the byte-span observation "was not the blocker"; and a live label claiming the
// row "next refuses because a carried recursive hypothesis is an eliminated
// value, not a callable". None reproduces -- the program emits, both engines
// execute, and the BytesPointerLength signature is absent from the output.
//
// READMITTED ON A MUTATION, NOT ON THE GREEN, and the mutation is native-lane
// only by construction. Changing the BufferAllocate arm's narrow-failure detail
// in crates/ken-runtime/src/cranelift_backend/lowering/effects.rs
// (RESOURCE_ERROR_INVALID_BOUNDS -> RESOURCE_ERROR_INVALID_OFFSET) reds this row
// at the native axis-1 assertion:
//
//   buffer-allocate-single: native must observe exactly InvalidBounds;
//     got EffectObservation { ..., terminal_exit: ReturnedError,
//                             exit_status: 41 }
//     left: 41   right: 0
//
// The interpreter assertion immediately above it still passes, because the
// interpreter does not go through this lowering. So the red is a DIFFERENTIAL
// against an untouched independent producer, not a self-check: the fixture exits
// 0 only on InvalidBounds, and only the native lane stopped observing it.
#[test]
fn buffer_allocate_malformed_capacity_narrows_to_invalid_bounds() {
    in_large_stack_thread("rt-parity-allocate", || {
        assert_narrowed_alike(
            "buffer-allocate-single",
            "rt_allocate_stage",
            ken_runtime::HostOpV1::BufferAllocate,
            "InvalidBounds",
        )
    });
}

// -- FsReadAt ------------------------------------------------------------

/// Promise class: durable invariant. This instantiates the contract assertion
/// above at the capacity-8 endpoint and deliberately stays non-ignored so the
/// native-slow CI lane executes it.
#[test]
fn fs_read_at_endpoint_yields_read_eof_without_host_dispatch() {
    in_large_stack_thread("rt-parity-cap41-read-eof", || {
        let result = differential("cap41-read-eof", "rt_cap41_endpoint_stage");
        assert_read_eof_alike("cap41-read-eof", &result);
    });
}

/// Promise class: normative compatibility vector. The capacity-8 endpoint
/// window and its nearest out-of-range neighbor must select different exact
/// `ReadProgress` results before either can visit the host.
///
/// MEASURED: start 9 reaches the fixture's sole `InvalidBounds` success arm;
/// changing only that arm's expected continuation to the ReadEof discriminator
/// makes both engines exit non-zero, and the unchanged ReadEof assertion rejects
/// it. CLAIMED: the endpoint ReadEof witness does not also accept InvalidBounds.
/// THE GAP: exact internal results are observed through branch-to-exit
/// discriminators because narrowing emits no public `FsReadAt` event.
#[test]
fn fs_read_at_out_of_range_invalid_bounds_rejects_read_eof_witness() {
    in_large_stack_thread("rt-parity-cap41-read-eof-control", || {
        let invalid_bounds = differential(
            "cap41-out-of-range-invalid-bounds",
            "rt_cap41_out_of_range_stage",
        );
        assert_eq!(
            (
                invalid_bounds.interpreted.exit_status,
                invalid_bounds.native.exit_status
            ),
            (0, 0),
            "the sibling fixture's sole success branch must observe InvalidBounds"
        );
        assert_eq!(invalid_bounds.interpreted.terminal_error, None);
        assert_eq!(invalid_bounds.native.terminal_error, None);
        assert_eq!(
            invalid_bounds.interpreted.terminal_exit,
            invalid_bounds.native.terminal_exit
        );
        assert_eq!(
            invalid_bounds.native.effect_trace,
            invalid_bounds.interpreted.effect_trace,
            "out-of-bounds complete ordered trace"
        );
        assert!(
            operation_events(&invalid_bounds.interpreted, ken_runtime::HostOpV1::FsReadAt)
                .is_empty()
        );
        assert!(
            operation_events(&invalid_bounds.native, ken_runtime::HostOpV1::FsReadAt).is_empty()
        );

        let rejected = differential(
            "cap41-out-of-range-read-eof",
            "rt_cap41_out_of_range_eof_stage",
        );
        assert_eq!(
            rejected.interpreted.exit_status, rejected.native.exit_status,
            "both engines must reject the same out-of-range value"
        );
        assert_ne!(
            rejected.interpreted.exit_status, 0,
            "InvalidBounds must not satisfy the ReadEof discriminator"
        );
        assert_eq!(rejected.interpreted.terminal_error, None);
        assert_eq!(rejected.native.terminal_error, None);
        assert_eq!(
            rejected.interpreted.terminal_exit,
            rejected.native.terminal_exit
        );
        assert_eq!(
            rejected.native.effect_trace,
            rejected.interpreted.effect_trace,
            "ReadEof-refusal complete ordered trace"
        );
        assert!(
            operation_events(&rejected.interpreted, ken_runtime::HostOpV1::FsReadAt).is_empty()
        );
        assert!(operation_events(&rejected.native, ken_runtime::HostOpV1::FsReadAt).is_empty());

        let witness_rejected = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_read_eof_alike("cap41-out-of-range-read-eof", &rejected)
        }));
        assert!(
            witness_rejected.is_err(),
            "the unchanged ReadEof witness must reject its InvalidBounds neighbor"
        );
    });
}

// RETIRED by D3-RECUT. The transition sentinel
// `fs_read_at_malformed_offset_reaches_resource_body_result_frontier` asserted
// that native terminated at the ResourceBodyResult fail-closed frontier with a
// PatternMatchFailure planner trap -- the malformed ExitCode::Failure payload.
// Its own contract retired it "when the durable nonignored InvalidOffset product
// witness" replaced the frontier. The governed Tail forward SSA edge is that
// replacement: `fs_read_at_malformed_offset_narrows_to_invalid_offset` (below)
// now observes exact InvalidOffset with exit 0, so the trap the sentinel pinned
// no longer occurs and the sentinel is removed rather than left to red.

/// **Promise class: durable invariant.** Dense semantic-plane numbering may
/// move, but each fixed fixture's first two-frame inheritance must retain its
/// local origin relationships, exact K locator, and independent call identity.
#[test]
fn checked_ih_continuation_inheritance_derives_read_and_write_independently() {
    in_large_stack_thread("rt-parity-continuation-inheritance", || {
        let (read_result, read) =
            ken_runtime::with_checked_ih_continuation_inheritance_observations(|| {
                differential("fs-read-at-offset-single", "rt_read_offset_beside_a_bracket_stage")
            });
        let (write_result, write) =
            ken_runtime::with_checked_ih_continuation_inheritance_observations(|| {
                differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
            });
        let (shifted_read_result, shifted_read) =
            ken_runtime::with_checked_ih_continuation_inheritance_mutation(
                ken_runtime::CheckedIhContinuationInheritanceMutation::InsertInterveningBinder,
                || {
                    ken_runtime::with_checked_ih_continuation_inheritance_observations(|| {
                        differential("fs-read-at-offset-single", "rt_read_offset_beside_a_bracket_stage")
                    })
                },
            );
        assert!(ken_runtime::checked_ih_continuation_inheritance_mutation_is_exact());

        let select =
            |label: &str, rows: &[ken_runtime::CheckedIhContinuationInheritanceObservation]| {
                let first_two_frame = rows
                    .iter()
                    .filter(|row| {
                        row.recursive_position == 1 && row.active_frame_lineage.len() == 2
                    })
                    .map(|row| row.active_frame_origin)
                    .min()
                    .unwrap_or_else(|| panic!("{label}: no two-frame checked-IH inheritance"));
                let found = rows
                    .iter()
                    .filter(|row| {
                        row.active_frame_origin == first_two_frame
                            && row.recursive_position == 1
                            && row.active_frame_lineage.len() == 2
                    })
                    .collect::<Vec<_>>();
                assert_eq!(
                    found.len(),
                    1,
                    "{label}: one first two-frame transport/call identity must inherit: {found:?}"
                );
                found[0].clone()
            };
        let assert_local_shape =
            |label: &str, row: &ken_runtime::CheckedIhContinuationInheritanceObservation| {
                assert_eq!(row.fresh_result_capture_count, 1);
                assert_eq!(row.active_frame_lineage.len(), 2);
                let inherited_frame = row.active_frame_lineage[0];
                assert_eq!(row.active_frame_lineage[1], row.active_frame_origin);
                assert!(inherited_frame > row.active_frame_origin);
                assert_eq!(row.destination_construct_origin, inherited_frame + 6);
                assert_eq!(row.recursive_child_origin, inherited_frame + 4);
                assert_eq!(row.selected_case_body_origin, row.active_frame_origin + 7);
                assert_eq!(row.invocation_origin, row.active_frame_origin + 4);
                assert_checked_ih_call_origin_adjacency(
                    row.invocation_origin,
                    row.call_origin,
                    row.callee_origin,
                    label,
                );
                assert_eq!(row.immediate_k_locator_count, 1);
                assert_eq!(
                    row.immediate_k_locator_invocation_origin,
                    row.invocation_origin
                );
                assert_eq!(row.immediate_k_locator_callee_origin, row.callee_origin);
                assert_eq!(
                    row.immediate_k_locator_domain,
                    "ImmediateInvocationEnvironment"
                );
                assert_eq!(row.ret_case_body_origin + 5, inherited_frame);
                assert_eq!(row.closure_origin + 11, inherited_frame);
                assert_eq!(row.capture_occurrence + 1, row.closure_origin);
                assert_eq!(row.closure_body_origin + 8, row.closure_origin);
                assert_eq!(row.body_capture_reads.len(), 1);
                assert_eq!(row.body_capture_reads[0] + 2, row.closure_body_origin);
                assert_eq!(row.capture_ordinal, 0);
                assert_eq!(row.closure_parameter_count, 1);
                assert_ne!(row.source_specialization, row.destination_specialization);
                assert!(!row.fresh_destination_mentions_source_result);
                assert!(row.ordinary_non_governed_exclusion_count > 0);
            };

        let read_target = select("read", &read);
        let write_target = select("write", &write);
        let shifted_read_target = select("shifted read", &shifted_read);
        assert_local_shape("read", &read_target);
        assert_local_shape("write", &write_target);
        assert_local_shape("shifted read", &shifted_read_target);
        for target in [&read_target, &write_target] {
            assert_eq!(target.immediate_k_environment_index, 0);
            assert_eq!(target.immediate_k_preceding_environment_provenance, None);
            assert_eq!(target.immediate_k_lineage_environment_indices, vec![0, 0]);
        }
        assert_ne!(
            read_target.active_frame_origin, write_target.active_frame_origin,
            "read and write must select distinct inherited frames"
        );
        assert_ne!(
            read_target.destination_specialization, write_target.destination_specialization,
            "read and write must inherit into distinct specializations"
        );
        assert!(write_target.descriptor_only_exclusion_count > 0);

        assert_eq!(
            shifted_read_target.source_call_identity, read_target.source_call_identity,
            "inserting a binder must not change transport or call identity"
        );
        assert_eq!(
            (
                shifted_read_target.destination_specialization,
                shifted_read_target.destination_body_origin,
                shifted_read_target.active_frame_origin,
                shifted_read_target.recursive_position,
                shifted_read_target.selected_case_body_origin,
                shifted_read_target.invocation_origin,
                shifted_read_target.call_origin,
                shifted_read_target.callee_origin,
                shifted_read_target.immediate_k_locator_invocation_origin,
                shifted_read_target.immediate_k_locator_callee_origin,
                shifted_read_target.immediate_k_locator_domain.as_str(),
            ),
            (
                read_target.destination_specialization,
                read_target.destination_body_origin,
                read_target.active_frame_origin,
                read_target.recursive_position,
                read_target.selected_case_body_origin,
                read_target.invocation_origin,
                read_target.call_origin,
                read_target.callee_origin,
                read_target.immediate_k_locator_invocation_origin,
                read_target.immediate_k_locator_callee_origin,
                read_target.immediate_k_locator_domain.as_str(),
            ),
            "inserting a binder must preserve semantic K identity and consumer identity"
        );
        assert_eq!(
            shifted_read_target.immediate_k_environment_index,
            read_target.immediate_k_environment_index + 1,
            "the immediate locator must re-derive past the inserted binder"
        );
        assert_eq!(
            shifted_read_target
                .immediate_k_preceding_environment_provenance
                .as_deref(),
            Some("Ordinary"),
            "the pre-shift slot must be the inserted ordinary binder, not K"
        );
        let mut expected_shifted_lineage =
            read_target.immediate_k_lineage_environment_indices.clone();
        *expected_shifted_lineage
            .last_mut()
            .expect("the governed inheritance has a final arrival") += 1;
        assert_eq!(
            shifted_read_target.immediate_k_lineage_environment_indices, expected_shifted_lineage,
            "only the arrival below the inserted binder may shift"
        );

        assert_ne!(
            read_target.source_call_identity, write_target.source_call_identity,
            "read and write must retain their independently issued K authority"
        );
        for rows in [&read, &write] {
            let keys = rows
                .iter()
                .map(|row| {
                    (
                        row.source_call_identity.as_str(),
                        row.destination_specialization,
                        row.active_frame_origin,
                        row.recursive_position,
                    )
                })
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(keys.len(), rows.len(), "inheritance keys must be injective");
        }
        let write_depths = write
            .iter()
            .map(|row| row.active_frame_lineage.len())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            write_depths.contains(&1) && write_depths.contains(&2),
            "the same typed self-resumption rule must close at varied depths: {write_depths:?}"
        );

        for (label, result, forbidden_operation) in [
            ("read", read_result, ken_runtime::HostOpV1::FsReadAt),
            (
                "shifted read",
                shifted_read_result,
                ken_runtime::HostOpV1::FsReadAt,
            ),
            ("write", write_result, ken_runtime::HostOpV1::FsWriteAt),
        ] {
            // Both halves are built. The read uses the forward-Ret value
            // closeout; the write uses execute-then-resume response owners for
            // its effect-performing continuation. Each fixture exits 0 only on
            // its expected InvalidOffset result.
            assert_eq!(
                result.native.exit_status, 0,
                "{label}: native must return clean InvalidOffset: {:?}",
                result.native
            );
            assert_eq!(
                result.native.terminal_error, None,
                "{label}: the built narrowing path does not trap"
            );
            assert!(
                result
                    .native
                    .effect_trace
                    .iter()
                    .all(|event| event.operation != forbidden_operation)
            );
        }
    });
}

/// **Promise class: durable invariant.** Dense semantic-plane numbering may
/// move, but the fixed fixtures retain their class/member cardinalities, local
/// call relationships, context partition, and exact-capsule reach.
///
/// **MEASURED:** the two fixed products' complete governed certificate classes,
/// installation state, class-common route kinds, per-member Tail coordinates,
/// and successful terminal validation observations.
/// **CLAIMED:** W0/W1 share one typed Direct projection while context-sharing
/// siblings remain separate, every governed key is reached, and each selected
/// Tail member retains its own source, intermediate edge and sink relationships.
/// **THE GAP:** the fixed cardinalities and relative origin relationships are
/// independent of the certificate builder and are paired with population-side
/// disagreement mutations below; numeric origins are deliberately not authority.
#[test]
fn checked_ih_generated_entry_confluence_reaches_exact_capsules() {
    in_generated_entry_stack_thread("rt-parity-generated-entry-confluence", || {
        let (read_result, read) = ken_runtime::with_checked_ih_generated_entry_observations(|| {
            differential("fs-read-at-offset-single", "rt_read_offset_beside_a_bracket_stage")
        });
        let (write_result, write) =
            ken_runtime::with_checked_ih_generated_entry_observations(|| {
                differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
            });

        assert_eq!(read.len(), 2, "read has two distinct entry coordinates");
        assert_eq!(write.len(), 3, "write has three distinct entry coordinates");
        assert_eq!(
            read.iter()
                .map(|row| row.context)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            1,
            "read context sharing must not quotient distinct coordinates"
        );
        assert_eq!(
            write
                .iter()
                .map(|row| row.context)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            2,
            "write context count remains unchanged"
        );
        // The read's choice has two ways to one entry, so its class there has a
        // member for each. The write's Direct class has them beside its own step.
        assert_eq!(read.iter().map(|row| row.members.len()).sum::<usize>(), 3);
        assert_eq!(write.iter().map(|row| row.members.len()).sum::<usize>(), 5);

        let collisions = write
            .iter()
            .filter(|row| row.members.len() > 1)
            .collect::<Vec<_>>();
        assert_eq!(
            collisions.len(),
            1,
            "exactly one write class must quotient its members: {collisions:#?}"
        );
        let collision = collisions[0];
        assert_eq!(
            collision.members.iter().collect::<std::collections::BTreeSet<_>>().len(),
            collision.members.len(),
            "the members of the quotient class are distinct"
        );
        assert_eq!(collision.locator_index, 0);
        assert_eq!(collision.locator_domain, "ImmediateInvocationEnvironment");
        assert!(
            collision
                .fresh_result_route
                .starts_with("DirectInvocationReturn"),
            "the body-refined invocation-return edge is the direct route: {collision:?}"
        );
        for coordinate in [
            format!(
                "invocation_origin: StaticOriginId({})",
                collision.invocation_origin
            ),
            format!("call_origin: StaticOriginId({})", collision.call_origin),
            format!("callee_origin: StaticOriginId({})", collision.callee_origin),
            format!(
                "binding: CheckedIhBinding {{ frame_origin: StaticOriginId({}), recursive_position: {} }}",
                collision.binding_frame_origin, collision.binding_recursive_position
            ),
        ] {
            assert!(
                collision.fresh_result_route.contains(&coordinate),
                "the direct route must retain {coordinate}: {collision:?}"
            );
        }
        assert!(
            collision.reached_count > 0,
            "the real collision certificate is reused by at least one arrival"
        );

        let context_singletons = write
            .iter()
            .filter(|row| row.context == collision.context && row.members.len() == 1)
            .collect::<Vec<_>>();
        assert_eq!(
            context_singletons.len(),
            1,
            "W2 must stay a singleton despite sharing W0/W1's context: {write:#?}"
        );
        let write_singleton = context_singletons[0];
        assert_ne!(write_singleton.callee_origin, collision.callee_origin);
        assert!(
            write_singleton
                .fresh_result_route
                .starts_with("TailProducerToRet"),
            "the Tail case must name the governed producer-to-Ret route: {write_singleton:?}"
        );
        let all_rows = read.iter().chain(&write).collect::<Vec<_>>();
        let tail_rows = all_rows
            .iter()
            .copied()
            .filter(|row| row.fresh_result_route.starts_with("TailProducerToRet"))
            .collect::<Vec<_>>();
        let direct_rows = all_rows
            .iter()
            .copied()
            .filter(|row| row.fresh_result_route.starts_with("DirectInvocationReturn"))
            .collect::<Vec<_>>();
        assert_eq!(
            tail_rows.len(),
            4,
            "the fixed products have four tail routes"
        );
        assert_eq!(
            direct_rows.len(),
            1,
            "the fixed products have one direct route"
        );
        assert_eq!(
            tail_rows
                .iter()
                .flat_map(|row| row.forward_ret_coordinates.iter())
                .map(|coordinate| &coordinate.active_frame_origin)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            tail_rows.len(),
            "each fixed-product tail route has a distinct producer active frame"
        );
        for row in &tail_rows {
            assert_eq!(row.forward_ret_coordinates.len(), row.members.len());
            for coordinate in &row.forward_ret_coordinates {
                assert_eq!(
                    coordinate.entry_invocation_origin,
                    format!("StaticOriginId({})", row.invocation_origin)
                );
                assert_eq!(
                    coordinate.entry_call_origin,
                    format!("StaticOriginId({})", row.call_origin)
                );
                assert_eq!(
                    coordinate.entry_callee_origin,
                    format!("StaticOriginId({})", row.callee_origin)
                );
                assert_eq!(
                    coordinate.entry_binding,
                    format!(
                        "CheckedIhBinding {{ frame_origin: StaticOriginId({}), recursive_position: {} }}",
                        row.binding_frame_origin, row.binding_recursive_position
                    )
                );
                assert_ne!(
                    (
                        &coordinate.entry_binding,
                        &coordinate.entry_invocation_origin,
                        &coordinate.entry_call_origin,
                        &coordinate.entry_callee_origin,
                    ),
                    (
                        &coordinate.binding,
                        &coordinate.invocation_origin,
                        &coordinate.call_origin,
                        &coordinate.callee_origin,
                    ),
                    "Tail generated-entry E and producer source S must remain distinct"
                );
                assert_eq!(coordinate.direction, "Forward", "member Tail direction");
                assert_eq!(coordinate.delivery, "ProducerResultDirect", "member Tail delivery");
                assert!(
                    coordinate.ret_input_binder.starts_with("ConstructorChild"),
                    "member Tail sink binder: {coordinate:?}"
                );
                assert_ne!(
                    coordinate.binding, coordinate.entry_binding,
                    "Tail producer binding must differ from generated-entry binding"
                );
            }
        }
        for row in all_rows {
            assert!(row.installed, "every certificate key is installed: {row:?}");
            assert!(
                row.reached_count > 0,
                "every installed governed key is validated on at least one arrival: {row:?}"
            );
            assert!(
                row.reached_exact_capsule,
                "the exact recursor arm is required"
            );
            assert!(row.reached_carried_residual, "K's residual remains Carried");
            assert_eq!(row.destination_body_origin, row.worker_body_origin);
            assert_eq!(row.binding_recursive_position, 1);
            assert_eq!(
                row.binding_frame_origin.checked_add(4),
                Some(row.invocation_origin),
                "the fixed source call remains four local origins after its binding frame"
            );
            assert_checked_ih_call_origin_adjacency(
                row.invocation_origin,
                row.call_origin,
                row.callee_origin,
                "generated-entry certificate",
            );
            assert_eq!(row.invocation_origin, row.locator_invocation_origin);
            assert_eq!(row.callee_origin, row.locator_callee_origin);
        }

        // READ half: inc1's BUILT deliverable -- the forward-Ret edge forms the
        // ResourceBodyResult, so InvalidOffset reaches exit CLEANLY (exit 0), not
        // the old PatternMatchFailure fail-closed trap. exit 0 iff the expected
        // InvalidOffset variant, so this is the SPECIFIC clean outcome (a regressed
        // read would trap and fail); the same read half the 3 read narrows prove.
        // Recalibrated per Architect evt_1z33cmjvapw99 (same shape as inc1's
        // fs-read-at-offset-provenance read-expectation change).
        assert_eq!(
            read_result.native.exit_status, 0,
            "read: the built read half returns clean InvalidOffset (exit 0): {:?}",
            read_result.native
        );
        assert_eq!(
            read_result.native.terminal_error, None,
            "read: the built read half does not trap"
        );
        // WRITE half: execute-then-resume materializes the nested effect chain;
        // the old pre-effect ResourceBodyResult trap is no longer reachable.
        assert_eq!(
            write_result.native.exit_status, 0,
            "write: the built write half returns clean InvalidOffset: {:?}",
            write_result.native
        );
        assert_eq!(
            write_result.native.terminal_error, None,
            "write: the built write half does not trap"
        );
    });
}

type StaticResponseMarkedKey = (u32, String);
type StaticResponseMarkedKeys = std::collections::BTreeSet<StaticResponseMarkedKey>;

/// Classify marked-S members omitted by the post-strip protocol projection.
/// Owner relay exclusion can erase the same post observation as the strip, so
/// only the non-relay, owner-surviving cases are direct strip evidence.
fn classify_marked_returned_vis_strips(
    diagnostic: &ken_runtime::StaticResponseFeasibilityDiagnostic,
    marked_keys: &StaticResponseMarkedKeys,
) -> (StaticResponseMarkedKeys, StaticResponseMarkedKeys) {
    let mut post_members_by_owner = std::collections::BTreeMap::new();
    for (owner, members) in &diagnostic.settled_returned_vis_protocols {
        let previous = post_members_by_owner.insert(
            *owner,
            members
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
        );
        assert!(previous.is_none(), "duplicate post-strip owner {owner}");
    }

    let mut observed = std::collections::BTreeSet::new();
    let mut inferred = std::collections::BTreeSet::new();
    for protocol in &diagnostic.returned_vis_protocols {
        for (_, members) in &protocol.contexts {
            for member in members {
                let matches = marked_keys
                    .iter()
                    .filter(|key| key.0 == member.origin)
                    .collect::<Vec<_>>();
                if matches.is_empty() {
                    continue;
                }
                if post_members_by_owner
                    .get(&protocol.owner_origin)
                    .is_some_and(|post_members| post_members.contains(&member.origin))
                {
                    continue;
                }
                assert_eq!(
                    matches.len(),
                    1,
                    "each removed marked-S member must join exactly one key: \
                     owner={}, member={}, matches={matches:?}",
                    protocol.owner_origin,
                    member.origin
                );
                let key = (*matches[0]).clone();
                let is_observed = !member.relay
                    && (!protocol.excluded_by_relay
                        || post_members_by_owner.contains_key(&protocol.owner_origin));
                if is_observed {
                    assert!(
                        !inferred.contains(&key),
                        "marked key has both observed and inferred strip evidence: {key:?}"
                    );
                    observed.insert(key);
                } else {
                    assert!(
                        !observed.contains(&key),
                        "marked key has both observed and inferred strip evidence: {key:?}"
                    );
                    inferred.insert(key);
                }
            }
        }
    }
    (observed, inferred)
}

/// The stripped and the settled regions are all marked ones but one: the bracket
/// in the other arm of the choice, whose answer is an ordinary answer of the
/// function that chooses. It is told from the others by that function, which
/// makes no other marked region.
fn assert_only_the_other_arm_is_left(
    label: &str,
    marked: &StaticResponseMarkedKeys,
    consumed: &StaticResponseMarkedKeys,
) {
    let maker = |key: &StaticResponseMarkedKey| {
        let (_, rest) = key.1.split_once("producer_owner: ").expect("an identity names its maker");
        rest.split_once(", ").expect("the maker is not the last field").0.to_owned()
    };
    assert!(consumed.is_subset(marked), "{label}: a region that is not marked was consumed");
    let left = marked.difference(consumed).collect::<Vec<_>>();
    let [other_arm] = left[..] else {
        panic!("{label}: strip and ConsumedBySettlement take all marked regions but one: {left:?}")
    };
    assert!(
        consumed.iter().all(|key| maker(key) != maker(other_arm)),
        "{label}: the region that is left is made by a function of the stage: {other_arm:?}"
    );
}

/// **Promise class: transition sentinel.** A reviewed graph change may replace
/// these dense coordinates, but must replace the complete response-producer
/// ledger and retain one fully validated context demand per singleton K row.
///
/// **MEASURED:** the fixed products retain one exact owner ABI and selected
/// caller per response row. The read product has no Deferred
/// `UnconsumedTransportCaller` rows; its former P2 population is represented by
/// distinct marked `(S, Continuation identity)` rows partitioned between the
/// returned-Vis removal class and forward-Ret settlement, except the one of the
/// bracket in the other arm of the choice. The read removal is
/// INFERRED because its owner is relay-excluded and absent post-strip. The write
/// product still has no Deferred rows.
/// **CLAIMED:** the former P2 population belongs in the marked Continuation
/// plane, not ordinary Deferred execution. Every fixed row has one explicit
/// capture/input schema and resolves by `(ContinuationSpecializationId, worker
/// body)` after old context identities are preserved as the union prefix.
/// **THE GAP:** because the read removal is INFERRED, its absence is also
/// consistent with relay exclusion, so this row does not directly observe the
/// strip consumer. `returned_bracket_settlement -> None` fails closed at
/// packaging before this row, not as a row-redden. Finished owner body, exact
/// context-call/Ret closure, and runtime InvalidOffset behavior are independently
/// pinned below. Removing marking fails closed in `validate_direct_rebuild`,
/// and routing a marked row back to demands fails in
/// `validate_marked_bracket_demands`; neither counterfactual reaches this row's
/// assertions; marking removal is not row-mutated.
#[test]
fn static_response_context_demand_ledger_closes_fixed_products() {
    in_generated_entry_stack_thread("rt-parity-static-response-demand", || {
        let compile = |label: &str, entry: &str| {
            let source = parity_source(entry);
            let root = output_dir(&format!("static-response-demand-{label}"));
            let ((result, diagnostics), role_rows) =
                ken_runtime::with_composed_return_forward_ret_role_witnesses(|| {
                    ken_runtime::with_static_response_feasibility_diagnostics(|| {
                        ken_cli::build_native_program_with_roots(
                            &source,
                            ken_cli::SourceFormat::Ken,
                            &checked_catalog_roots(),
                            &format!("rt_parity_static_response_demand_{label}"),
                            root.path(),
                            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                        )
                    })
                });
            result.expect("the fixed response-demand product must compile");
            assert_eq!(diagnostics.len(), 1, "one compile publishes one plan");
            let diagnostic = diagnostics.into_iter().next().unwrap();
            assert_eq!(diagnostic.static_response_infeasible, None);
            assert_eq!(diagnostic.all_static_response_infeasible, None);
            // Execute-then-resume totality, count-agnostic. Every
            // BufferAllocate response with a K unit is Specialized, including a
            // transport-source K: the transport assembly is now its real selected
            // incoming owner call. A Deferred BufferAllocate can only be P1 (no K
            // unit), and these fixed products have none.
            let specialized_buffer = &diagnostic.static_response_rows;
            let all_buffer = diagnostic
                .all_static_response_rows
                .iter()
                .filter(|row| row.operation == "BufferAllocate")
                .collect::<Vec<_>>();
            let deferred_buffer = diagnostic
                .static_response_deferred
                .iter()
                .filter(|row| row.operation == "BufferAllocate")
                .collect::<Vec<_>>();
            assert!(
                specialized_buffer.len() + deferred_buffer.len() >= 1,
                "the fixed product carries at least one BufferAllocate response \
                 (Specialized={specialized_buffer:?}, Deferred={deferred_buffer:?})",
            );
            assert_eq!(
                specialized_buffer.len(),
                all_buffer.len(),
                "the BufferAllocate-filtered ledger must equal the all-producer BufferAllocate rows"
            );
            for buffer in specialized_buffer {
                assert_eq!(buffer.operation, "BufferAllocate");
                assert!(
                    all_buffer.contains(&buffer),
                    "a filtered BufferAllocate row is absent from the all-producer set"
                );
            }
            assert!(
                deferred_buffer.is_empty(),
                "a fixed-product BufferAllocate response must be materialized, not Deferred: \
                 {deferred_buffer:?}"
            );
            assert_eq!(
                diagnostic.static_response_owners.len(),
                diagnostic.all_static_response_rows.len(),
                "each feasible response row owns one forward declaration"
            );
            for (ordinal, (owner, row)) in diagnostic
                .static_response_owners
                .iter()
                .zip(&diagnostic.all_static_response_rows)
                .enumerate()
            {
                assert_eq!(owner.owner as usize, ordinal);
                assert_eq!(owner.response as usize, ordinal);
                assert_eq!(owner.base_owner, row.base_owner);
                assert_eq!(owner.selected_caller, row.k_identity);
                assert_eq!(owner.k_context, row.k_context);
                assert_eq!(owner.context_was_preexisting, row.context_was_preexisting);
                assert_eq!(owner.parameters as usize, 1 + row.captures.len());
                assert_eq!(owner.captures as usize, row.continuation_inputs.len());
                assert_eq!(
                    owner.slots.len(),
                    owner.parameters as usize + owner.captures as usize + 4
                );
                for (position, (kind, slot_ordinal)) in owner.slots.iter().enumerate() {
                    let expected = if position < owner.parameters as usize {
                        ("Parameter", position as u32)
                    } else if position < (owner.parameters + owner.captures) as usize {
                        ("Capture", position as u32 - owner.parameters)
                    } else {
                        (
                            ["Result", "Control", "Trap", "Store"]
                                [position - (owner.parameters + owner.captures) as usize],
                            0,
                        )
                    };
                    assert_eq!((kind.as_str(), *slot_ordinal), expected);
                }
                assert!(owner.frame_bytes > 0);
            }
            (diagnostic, role_rows)
        };

        let (read, read_roles) = compile("read", "rt_read_offset_beside_a_bracket_stage");
        let (write, _) = compile("write", "rt_write_writable_beside_a_bracket_stage");
        // Promise class: durable invariant. MEASURED: each completed response
        // boundary in the fixed context-demand product either yields the
        // declared Ret contract at the lowering query, or belongs to a settled
        // Protocol owner whose returned Vis carries the Ret obligation.
        // CLAIMED: a needed generated-context Result contract cannot silently
        // disappear. THE GAP: the settled projection flattens contexts, so the
        // obligation is joined by owner, not by context; the response row alone
        // does not prove a consumer exists, and the separate completed-boundary
        // and mutation controls establish that consumer.
        for (name, plan) in [("read", &read), ("write", &write)] {
            let completed = plan
                .all_static_response_rows
                .iter()
                .filter(|row| row.k_context == 0)
                .collect::<Vec<_>>();
            assert!(
                !completed.is_empty(),
                "{name}: the fixed product has a completed-boundary response row"
            );
            for row in completed {
                let published = plan.generated_context_result_contracts.iter().any(
                    |(context, contract)| {
                        *context == row.k_context && contract.as_ref() == Some(&row.k_ret_identity)
                    },
                );
                let owner_drives = plan
                    .settled_returned_vis_protocols
                    .iter()
                    .any(|(owner, members)| *owner == row.vis_origin && !members.is_empty());
                assert!(
                    published || owner_drives,
                    "{name}: completed-boundary row {} lost its Ret contract with no \
                     Protocol owner to carry it: contracts={:?}, settled={:?}",
                    row.vis_origin,
                    plan.generated_context_result_contracts,
                    plan.settled_returned_vis_protocols
                );
            }
        }
        // Structural totality for both products. The former read P2 population
        // belongs to marked Continuation regions, while the eligible write plane
        // specializes its transport sources. Each Specialized row owns one
        // forward declaration, without baked ids or counts.
        for diagnostic in [&read, &write] {
            assert!(
                !diagnostic.all_static_response_rows.is_empty(),
                "each fixed product specializes at least one response"
            );
        }
        let deferred_read_p2 = read
            .static_response_deferred
            .iter()
            .filter(|row| row.sub_case == "UnconsumedTransportCaller")
            .collect::<Vec<_>>();
        assert!(
            deferred_read_p2.is_empty(),
            "read UnconsumedTransportCaller rows must be in the marked plane: \
             {deferred_read_p2:?}"
        );

        assert!(
            read.static_response_deferred
                .iter()
                .all(|row| row.handler_owner.is_none()),
            "a P1-free plane acquired handler-owned Deferred execution: {:?}",
            read.static_response_deferred
        );

        let marked_rows = &read.bracket_response_rows;
        let marked_keys = marked_rows
            .iter()
            .map(|row| (row.vis_origin, row.k_identity.clone()))
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            marked_keys.len() == marked_rows.len() && marked_keys.len() >= 2,
            "read marked rows need at least two distinct (S, identity) keys: \
             {marked_rows:?}"
        );

        let (observed_strip_keys, inferred_strip_keys) =
            classify_marked_returned_vis_strips(&read, &marked_keys);
        assert!(
            observed_strip_keys.is_disjoint(&inferred_strip_keys),
            "a marked key cannot have both observed and inferred strip evidence"
        );
        let strip_keys = observed_strip_keys
            .union(&inferred_strip_keys)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        let mut settled_keys = std::collections::BTreeSet::new();
        for outcome in read_roles
            .iter()
            .filter(|row| row.outcome == "ConsumedBySettlement")
        {
            let matches = marked_keys
                .iter()
                .filter(|key| key.1.as_str() == outcome.selected_source_call_identity.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                matches.len(),
                1,
                "each ConsumedBySettlement identity must join exactly one marked key: \
                 outcome={outcome:?}, matches={matches:?}"
            );
            settled_keys.insert((*matches[0]).clone());
        }
        assert!(
            !strip_keys.is_empty() && !settled_keys.is_empty(),
            "both returned-Vis stripping and forward-Ret settlement must consume \
             marked regions: strip={strip_keys:?}, settled={settled_keys:?}"
        );
        assert!(
            strip_keys.is_disjoint(&settled_keys),
            "a marked region has both strip and forward-Ret consumers: \
             strip={strip_keys:?}, settled={settled_keys:?}"
        );
        let consumed_keys = strip_keys
            .union(&settled_keys)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        assert_only_the_other_arm_is_left("read", &marked_keys, &consumed_keys);
        assert!(
            write.static_response_deferred.is_empty(),
            "the eligible write plane must materialize every transport source: {:?}",
            write.static_response_deferred
        );
        for diagnostic in [&read, &write] {
            let mut contexts = std::collections::BTreeMap::new();
            for row in &diagnostic.all_static_response_rows {
                assert_eq!(
                    row.base_owner,
                    format!(
                        "Specialization(ContinuationSpecializationId({}))",
                        row.k_specialization
                    )
                );
                for exact in [
                    format!(
                        "producer_construct_origin: StaticOriginId({})",
                        row.vis_origin
                    ),
                    format!(
                        "target: ContinuationSpecializationId({})",
                        row.k_specialization
                    ),
                    format!("closure_origin: StaticOriginId({})", row.k_closure_origin),
                    format!("body_origin: StaticOriginId({})", row.k_body_origin),
                ] {
                    assert!(
                        row.k_identity.contains(&exact),
                        "K identity omitted {exact}"
                    );
                }
                assert_eq!(
                    contexts.insert((row.k_specialization, row.k_body_origin), row.k_context),
                    None,
                    "these fixed products contain no duplicate K demand key"
                );
                for (ordinal, capture) in row.captures.iter().enumerate() {
                    assert_eq!(capture.ordinal as usize, ordinal);
                    assert_eq!(capture.origin, row.k_closure_origin - 1 - ordinal as u32);
                    assert_eq!(capture.producer_abi_slot, 1 + ordinal as u32);
                    assert!(
                        capture.source.starts_with("ProducerLocal {")
                            || capture.source.starts_with("EntryAbi {")
                    );
                }
                for (ordinal, source, slot) in &row.continuation_inputs {
                    assert_eq!(*ordinal as usize + 1 + row.captures.len(), *slot as usize);
                    assert!(
                        source.starts_with("ProducerLocal {") || source.starts_with("EntryAbi {")
                    );
                }
            }
        }
    });
}

/// The demand mutation changes the population the union interner receives.
/// Every negative reaches once and fails before emission; exact duplication is
/// idempotent and leaves both the ledger and assigned context identities equal
/// to the unmutated compile.
fn static_response_context_demand_control(
    label: &str,
    mutation: ken_runtime::StaticResponseContextDemandMutation,
    expected: Option<&str>,
) {
    let source = parity_source("rt_read_offset_beside_a_bracket_stage");
    let compile = |label: &str| {
        let root = output_dir(&format!("static-response-demand-control-{label}"));
        let observed = ken_runtime::with_static_response_feasibility_diagnostics(|| {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                "rt_parity_static_response_demand_control",
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        });
        (root, observed)
    };
    let (baseline_root, (baseline_result, baseline)) = compile("baseline");
    let baseline_result = baseline_result.expect("baseline response-demand compile");
    let baseline_hash = baseline_result.artifact.executable_hash;
    let baseline_bytes = std::fs::read(&baseline_result.artifact.executable_path)
        .expect("baseline response-demand executable bytes");
    assert_eq!(baseline.len(), 1);

    if let Some(expected) = expected {
        let ((_mutated_root, (result, diagnostics)), applications) =
            ken_runtime::with_static_response_context_demand_mutation(mutation, || compile(label));
        assert_eq!(applications, 1, "{label} did not reach its demand");
        let error = result.expect_err("the reaching demand mutation must red");
        assert!(
            format!("{error:?}").contains(expected),
            "{label} failed for a different reason: {error:?}"
        );
        assert!(
            diagnostics.is_empty(),
            "a red plan must not publish a ledger"
        );
        assert!(ken_runtime::static_response_context_demand_mutation_is_exact());
        let (restored_root, (restored_result, restored)) = compile(&format!("{label}-restored"));
        let restored_result = restored_result.expect("the exact response demand must restore");
        assert_eq!(restored, baseline);
        assert_eq!(restored_result.artifact.executable_hash, baseline_hash);
        assert_eq!(
            std::fs::read(&restored_result.artifact.executable_path)
                .expect("per-control restored response-demand bytes"),
            baseline_bytes,
            "{label}: exact byte restoration failed"
        );
        drop(restored_root);
    } else {
        let ((duplicate_root, (duplicate_result, duplicate)), applications) =
            ken_runtime::with_static_response_context_demand_mutation(mutation, || {
                compile("duplicate")
            });
        let duplicate_result =
            duplicate_result.expect("an exact duplicate demand must reuse one context");
        assert_eq!(applications, 1);
        assert_eq!(duplicate, baseline);
        assert_eq!(duplicate_result.artifact.executable_hash, baseline_hash);
        assert_eq!(
            std::fs::read(&duplicate_result.artifact.executable_path)
                .expect("idempotent duplicate executable bytes"),
            baseline_bytes
        );
        assert!(ken_runtime::static_response_context_demand_mutation_is_exact());
        drop(duplicate_root);
    }
    drop(baseline_root);
}

macro_rules! static_response_context_demand_test {
    ($name:ident, $label:literal, $mutation:ident, $expected:expr) => {
        #[test]
        fn $name() {
            in_generated_entry_stack_thread("rt-parity-static-response-demand-controls", || {
                static_response_context_demand_control(
                    $label,
                    ken_runtime::StaticResponseContextDemandMutation::$mutation,
                    $expected,
                )
            });
        }
    };
}

static_response_context_demand_test!(
    static_response_context_demand_delete_reaches_and_restores,
    "delete",
    DeleteResponseOnlyDemand,
    Some("does not cover every derived response row")
);
static_response_context_demand_test!(
    static_response_context_demand_vary_k_reaches_and_restores,
    "vary-k",
    VaryKSpecialization,
    Some("disagrees with its fully validated response row")
);
static_response_context_demand_test!(
    static_response_context_demand_vary_body_reaches_and_restores,
    "vary-body",
    VaryKBody,
    Some("disagrees with its fully validated response row")
);
static_response_context_demand_test!(
    static_response_context_demand_vary_capture_reaches_and_restores,
    "vary-capture",
    VaryCaptureSource,
    Some("disagrees with its fully validated response row")
);
static_response_context_demand_test!(
    static_response_context_demand_vary_input_reaches_and_restores,
    "vary-input",
    VaryContinuationInputSource,
    Some("disagrees with its K worker or input schema")
);
static_response_context_demand_test!(
    static_response_context_demand_duplicate_is_idempotent,
    "duplicate",
    DuplicateResponseOnlyDemand,
    None
);

// D2 (CI-GATE-TIME-REDUCTION): this full-demand population grid is decomposed
// from a monolithic #[test] (42 serial native builds) into a fan-out/population
// #[test] plus one independently-schedulable #[test] per mutation arm --
// producer/K-row arms (full_demand_producer_k_test!) and per-entry census arms
// (full_demand_census_test!). BEHAVIOR-PRESERVING: same native builds, same
// mutation arms, same per-arm reach/refusal/red-plan-emptiness observations, the
// same de-baked capture/input census (applications == derived), and the same
// restoration hash/byte comparisons -- ONLY #[test] granularity changed so
// nextest can shard the arms instead of running them serially. The trailing
// whole-run mutation_is_exact union is carried by the strengthened realized-union
// pin (check-ci-shard-union.py: name + required-arm coverage), which reds if a
// decomposed arm is dropped.
//
// Promise class: durable invariant. The complete producer/K relation is affine
// by response-row identity, preserves distinct K keys for a shared producer, and
// retains every capture/input coordinate in exact order. MEASURED: row
// drop/duplicate/vary, K-key merge, three response-authority substitutions, and
// independent drop/permute/vary of every fixed READ and WRITE capture/input each
// reach the closed demand validator and red; the read's former P2 fan-out is
// measured through distinct Continuation identities in marked bracket rows,
// not Deferred rows; the write's former fan-out is measured in that same marked
// plane, while ordinary Specialized rows have no shared-producer group. The
// write's removed marked-S members are OBSERVED: their relay owners settle as
// Protocol owners, so each removal is seen against the post-strip set.
// CLAIMED: the former P2 read and write populations belong to the marked
// Continuation plane; context interning cannot launder a malformed producer/K row or an
// incomplete explicit input run. THE GAP: exact duplicate context demand reuse
// is separately pinned by static_response_context_demand_duplicate_is_idempotent;
// these controls move producer rows and each element of their typed population
// instead.

// DRY compile step for the decomposed full-demand controls -- a macro (not a fn)
// so the build/diagnostic return types stay inferred at each call site, as in the
// original monolith's local closure. Returns (TempDir, (build result, diagnostics)).
macro_rules! full_demand_compile {
    ($entry:expr, $label:expr) => {{
        let source = parity_source($entry);
        let root = output_dir(&format!("static-response-full-grid-{}-{}", $entry, $label));
        let observed = ken_runtime::with_static_response_feasibility_diagnostics(|| {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                &format!("rt_parity_static_response_full_grid_{}", $entry),
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        });
        (root, observed)
    }};
}

#[test]
fn static_response_full_demand_fan_out_population_is_distinct() {
    in_generated_entry_stack_thread("rt-parity-static-response-full-grid", || {
        // The former P2 fan-out now resides in marked bracket rows for both
        // products; ordinary write rows no longer carry a shared-producer group.
        // The write strip partition is OBSERVED: each removed member's owner is
        // in the post-strip set, so the bracket strip is seen removing it.
        // Producers are selected structurally, never by baked native ids.
        let (read_root, (read_result, read)) =
            full_demand_compile!("rt_read_offset_beside_a_bracket_stage", "baseline");
        read_result.expect("the exact READ response population compiles");
        let ((write_root, (write_result, write)), write_roles) =
            ken_runtime::with_composed_return_forward_ret_role_witnesses(|| {
                full_demand_compile!("rt_write_writable_beside_a_bracket_stage", "baseline")
            });
        write_result.expect("the exact WRITE response population compiles");
        assert_eq!(read.len(), 1);
        assert_eq!(write.len(), 1);

        let read_regions = &read[0].bracket_response_rows;
        let read_identities = read_regions
            .iter()
            .map(|row| row.k_identity.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            read_regions.len() >= 2,
            "pure read has fewer than two marked bracket regions: {read_regions:?}"
        );
        assert_eq!(
            read_identities.len(),
            read_regions.len(),
            "read marked regions must have pairwise-distinct Continuation identities: \
             {read_regions:?}"
        );

        let write_deferred_p2 = write[0]
            .static_response_deferred
            .iter()
            .filter(|row| row.sub_case == "UnconsumedTransportCaller")
            .collect::<Vec<_>>();
        assert!(
            write_deferred_p2.is_empty(),
            "write UnconsumedTransportCaller rows must be in the marked plane: \
             {write_deferred_p2:?}"
        );

        let marked_rows = &write[0].bracket_response_rows;
        let marked_keys = marked_rows
            .iter()
            .map(|row| (row.vis_origin, row.k_identity.clone()))
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            marked_keys.len() == marked_rows.len() && marked_keys.len() >= 2,
            "write marked rows need at least two distinct (S, identity) keys: \
             {marked_rows:?}"
        );
        let marked_origins = marked_rows
            .iter()
            .map(|row| row.vis_origin)
            .collect::<std::collections::BTreeSet<_>>();
        let settlement_origins = write[0]
            .bracket_settlement_vis_origins
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            marked_origins, settlement_origins,
            "write marked-row origins must equal bracket settlement origins"
        );

        let mut ordinary_by_producer: std::collections::BTreeMap<u32, Vec<_>> =
            std::collections::BTreeMap::new();
        for row in &write[0].all_static_response_rows {
            ordinary_by_producer
                .entry(row.producer_call_origin)
                .or_default()
                .push(row);
        }
        let ordinary_fan_outs = ordinary_by_producer
            .iter()
            .filter(|(_, rows)| rows.len() >= 2)
            .collect::<Vec<_>>();
        // The one ordinary fan-out is the two buffers that the program opens: its
        // own, and the one in the other arm of the choice.
        let [(_, buffers)] = ordinary_fan_outs.as_slice() else {
            panic!("ordinary write plane has one shared-producer fan-out: {ordinary_fan_outs:?}")
        };
        assert!(
            buffers.iter().all(|row| row.operation == "BufferAllocate"),
            "ordinary write plane shares a producer only between buffers: {buffers:?}"
        );
        let buffer_keys = buffers
            .iter()
            .map(|row| (row.vis_origin, row.k_identity.as_str()))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(buffer_keys.len(), buffers.len(), "each buffer has a continuation of its own");

        let mut marked_by_producer: std::collections::BTreeMap<u32, Vec<_>> =
            std::collections::BTreeMap::new();
        for row in marked_rows {
            marked_by_producer
                .entry(row.producer_call_origin)
                .or_default()
                .push(row);
        }
        let marked_fan_outs = marked_by_producer
            .iter()
            .filter(|(_, rows)| rows.len() >= 2)
            .collect::<Vec<_>>();
        assert!(
            !marked_fan_outs.is_empty(),
            "eligible write has no shared-producer marked-row fan-out: {marked_rows:?}"
        );
        for (producer, fan_out) in marked_fan_outs {
            let keys = fan_out
                .iter()
                .map(|row| (row.vis_origin, row.k_identity.as_str()))
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                keys.len(),
                fan_out.len(),
                "write marked producer {producer} merged distinct (S, identity) keys"
            );
        }

        let (observed_strip_keys, inferred_strip_keys) =
            classify_marked_returned_vis_strips(&write[0], &marked_keys);
        assert!(
            observed_strip_keys.is_disjoint(&inferred_strip_keys),
            "a marked key cannot have both observed and inferred strip evidence"
        );
        assert!(
            !observed_strip_keys.is_empty() && inferred_strip_keys.is_empty(),
            "write strip members are OBSERVED now that their relay owners settle: \
             observed={observed_strip_keys:?}, inferred={inferred_strip_keys:?}"
        );
        let strip_keys = observed_strip_keys
            .union(&inferred_strip_keys)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();

        let mut settled_keys = std::collections::BTreeSet::new();
        for outcome in write_roles
            .iter()
            .filter(|row| row.outcome == "ConsumedBySettlement")
        {
            let matches = marked_keys
                .iter()
                .filter(|key| key.1.as_str() == outcome.selected_source_call_identity.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                matches.len(),
                1,
                "each ConsumedBySettlement identity must join exactly one marked key: \
                 outcome={outcome:?}, matches={matches:?}"
            );
            settled_keys.insert((*matches[0]).clone());
        }
        assert!(
            !strip_keys.is_empty() && !settled_keys.is_empty(),
            "both returned-Vis stripping and forward-Ret settlement must consume \
             marked regions: strip={strip_keys:?}, settled={settled_keys:?}"
        );
        assert!(
            strip_keys.is_disjoint(&settled_keys),
            "a marked region has both strip and forward-Ret consumers: \
             strip={strip_keys:?}, settled={settled_keys:?}"
        );
        let consumed_keys = strip_keys
            .union(&settled_keys)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        assert_only_the_other_arm_is_left("write", &marked_keys, &consumed_keys);
        drop((write_root, read_root));
    });
}

fn full_demand_producer_k_control(
    label: &str,
    mutation: ken_runtime::StaticResponseContextDemandMutation,
    expected: &str,
) {
    let (read_root, (read_result, read)) = full_demand_compile!("rt_read_offset_beside_a_bracket_stage", "baseline");
    let read_result = read_result.expect("the exact READ response population compiles");
    let read_bytes = std::fs::read(&read_result.artifact.executable_path)
        .expect("READ response-grid executable bytes");
    let read_hash = read_result.artifact.executable_hash;
    assert_eq!(read.len(), 1);
    if label == "merge-k" {
        let bracket = &read[0].bracket_response_rows;
        assert_eq!(bracket.len(), 3, "the moved K rows remain plane-bound: two brackets of the \
            stage and the one in the other arm of its choice");
        let vis = bracket.iter().map(|row| row.vis_origin)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(vis.len(), bracket.len(), "the bracket K rows have distinct source Vis identities");
        assert_eq!(vis, read[0].bracket_settlement_vis_origins.iter()
            .copied().collect(), "the moved rows belong to authenticated S regions");
        assert!(bracket.iter().all(|row| row.operation == "ResourceRelease"));
        assert_eq!(bracket.iter().map(|row| row.producer_call_origin)
            .collect::<std::collections::BTreeSet<_>>().len(), 1,
            "the bracket K rows share one producer");
        assert_eq!(bracket.iter().map(|row| row.k_identity.as_str())
            .collect::<std::collections::BTreeSet<_>>().len(), bracket.len(),
            "the shared producer retains distinct K identities");
    }

    let ((_root, (result, diagnostics)), applications) =
        ken_runtime::with_static_response_context_demand_mutation(mutation, || {
            full_demand_compile!("rt_read_offset_beside_a_bracket_stage", label)
        });
    assert_eq!(applications, 1, "{label}: mutation did not reach");
    let error = result.expect_err("a malformed producer/K row must red");
    assert!(
        format!("{error:?}").contains(expected),
        "{label}: wrong refusal: {error:?}"
    );
    assert!(diagnostics.is_empty(), "{label}: red plan published rows");
    assert!(ken_runtime::static_response_context_demand_mutation_is_exact());
    let (restored_root, (restored, restored_rows)) =
        full_demand_compile!("rt_read_offset_beside_a_bracket_stage", &format!("{label}-restored"));
    let restored = restored.expect("the exact READ demand population must restore");
    assert_eq!(restored_rows, read, "{label}: restored rows changed");
    assert_eq!(restored.artifact.executable_hash, read_hash);
    assert_eq!(
        std::fs::read(&restored.artifact.executable_path)
            .expect("per-control restored READ executable bytes"),
        read_bytes,
        "{label}: exact byte restoration failed"
    );
    drop(restored_root);
    drop(read_root);
}

macro_rules! full_demand_producer_k_test {
    ($name:ident, $label:literal, $mutation:ident, $expected:literal) => {
        #[test]
        fn $name() {
            in_generated_entry_stack_thread("rt-parity-static-response-full-grid", || {
                full_demand_producer_k_control(
                    $label,
                    ken_runtime::StaticResponseContextDemandMutation::$mutation,
                    $expected,
                )
            });
        }
    };
}

full_demand_producer_k_test!(
    static_response_full_demand_drop_row_reds_and_restores,
    "drop-row",
    DropProducerKRow,
    "does not cover every derived response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_duplicate_row_reds_and_restores,
    "duplicate-row",
    DuplicateProducerKRow,
    "names no derived response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_vary_row_reds_and_restores,
    "vary-row",
    VaryProducerKRow,
    "disagrees with its fully validated response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_merge_k_reds_and_restores,
    "merge-k",
    MergeTwoKKeys,
    "disagrees with its fully validated response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_response_operation_reds_and_restores,
    "response-operation",
    SubstituteResponseWithOperation,
    "disagrees with its fully validated response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_response_prior_reds_and_restores,
    "response-prior",
    SubstituteResponseWithPriorResponse,
    "disagrees with its fully validated response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_response_app_env_reds_and_restores,
    "response-app-env",
    SubstituteResponseWithApplicationEnvironment,
    "disagrees with its fully validated response row"
);
full_demand_producer_k_test!(
    static_response_full_demand_causal_prefix_reds_and_restores,
    "causal-prefix",
    VaryCausalContextPrefix,
    "appending response context demands changed a causal context identity or schema"
);

fn full_demand_census_control(
    entry: &str,
    label: &str,
    mutation: ken_runtime::StaticResponseContextDemandMutation,
    axis_is_capture: bool,
) {
    let (baseline_root, (baseline_result, baseline)) = full_demand_compile!(entry, "baseline");
    let baseline_result = baseline_result.expect("the exact response population compiles");
    let baseline_bytes = std::fs::read(&baseline_result.artifact.executable_path)
        .expect("response-grid executable bytes");
    let baseline_hash = baseline_result.artifact.executable_hash;
    assert_eq!(baseline.len(), 1);
    let baseline_diag = &baseline[0];

    // Derive the expected capture/input totals from the baseline diagnostic
    // (Specialized has-K rows plus zero-count P1 residuals), never a baked
    // native constant. The
    // DropEvery{Capture,Input} mutations count applications across the FULL
    // has-K-unit population, so `applications == derived sum` is a cross-check of
    // two independent derivations, not derive-from-actual.
    let expected_captures: usize = baseline_diag
        .all_static_response_rows
        .iter()
        .map(|row| row.captures.len())
        .sum::<usize>()
        + baseline_diag
            .static_response_deferred
            .iter()
            .map(|row| row.capture_count)
            .sum::<usize>();
    let expected_inputs: usize = baseline_diag
        .all_static_response_rows
        .iter()
        .map(|row| row.continuation_inputs.len())
        .sum::<usize>()
        + baseline_diag
            .static_response_deferred
            .iter()
            .map(|row| row.continuation_input_count)
            .sum::<usize>();
    assert!(
        expected_captures > 0 && expected_inputs > 0,
        "{entry}: capture/input census population must be non-empty"
    );
    let expected_applications = if axis_is_capture {
        expected_captures
    } else {
        expected_inputs
    };

    let ((_root, (result, diagnostics)), applications) =
        ken_runtime::with_static_response_context_demand_mutation(mutation, || {
            full_demand_compile!(entry, label)
        });
    assert_eq!(
        applications, expected_applications,
        "{entry}/{label}: not every element reached independently"
    );
    let error = result.expect_err("a malformed explicit input run must red");
    assert!(
        format!("{error:?}").contains("disagrees with its fully validated response row"),
        "{entry}/{label}: wrong refusal: {error:?}"
    );
    assert!(
        diagnostics.is_empty(),
        "{entry}/{label}: red plan published rows"
    );
    assert!(ken_runtime::static_response_context_demand_mutation_is_exact());
    let (restored_root, (restored, restored_rows)) =
        full_demand_compile!(entry, &format!("{label}-restored"));
    let restored = restored.expect("the exact input population must restore");
    assert_eq!(restored_rows, baseline);
    assert_eq!(restored.artifact.executable_hash, baseline_hash);
    assert_eq!(
        std::fs::read(&restored.artifact.executable_path)
            .expect("per-control restored input-grid executable bytes"),
        baseline_bytes,
        "{entry}/{label}: exact byte restoration failed"
    );
    drop(restored_root);
    drop(baseline_root);
}

macro_rules! full_demand_census_test {
    ($name:ident, $entry:literal, $label:literal, $mutation:ident, $capture:expr) => {
        #[test]
        fn $name() {
            in_generated_entry_stack_thread("rt-parity-static-response-full-grid", || {
                full_demand_census_control(
                    $entry,
                    $label,
                    ken_runtime::StaticResponseContextDemandMutation::$mutation,
                    $capture,
                )
            });
        }
    };
}

full_demand_census_test!(
    static_response_full_demand_read_drop_capture_reaches_and_restores,
    "rt_read_offset_beside_a_bracket_stage",
    "drop-capture",
    DropEveryCapture,
    true
);
full_demand_census_test!(
    static_response_full_demand_read_permute_capture_reaches_and_restores,
    "rt_read_offset_beside_a_bracket_stage",
    "permute-capture",
    PermuteEveryCapture,
    true
);
full_demand_census_test!(
    static_response_full_demand_read_vary_capture_reaches_and_restores,
    "rt_read_offset_beside_a_bracket_stage",
    "vary-capture",
    VaryEveryCapture,
    true
);
full_demand_census_test!(
    static_response_full_demand_read_drop_input_reaches_and_restores,
    "rt_read_offset_beside_a_bracket_stage",
    "drop-input",
    DropEveryContinuationInput,
    false
);
full_demand_census_test!(
    static_response_full_demand_read_permute_input_reaches_and_restores,
    "rt_read_offset_beside_a_bracket_stage",
    "permute-input",
    PermuteEveryContinuationInput,
    false
);
full_demand_census_test!(
    static_response_full_demand_read_vary_input_reaches_and_restores,
    "rt_read_offset_beside_a_bracket_stage",
    "vary-input",
    VaryEveryContinuationInput,
    false
);
full_demand_census_test!(
    static_response_full_demand_write_drop_capture_reaches_and_restores,
    "rt_write_writable_beside_a_bracket_stage",
    "drop-capture",
    DropEveryCapture,
    true
);
full_demand_census_test!(
    static_response_full_demand_write_permute_capture_reaches_and_restores,
    "rt_write_writable_beside_a_bracket_stage",
    "permute-capture",
    PermuteEveryCapture,
    true
);
full_demand_census_test!(
    static_response_full_demand_write_vary_capture_reaches_and_restores,
    "rt_write_writable_beside_a_bracket_stage",
    "vary-capture",
    VaryEveryCapture,
    true
);
full_demand_census_test!(
    static_response_full_demand_write_drop_input_reaches_and_restores,
    "rt_write_writable_beside_a_bracket_stage",
    "drop-input",
    DropEveryContinuationInput,
    false
);
full_demand_census_test!(
    static_response_full_demand_write_permute_input_reaches_and_restores,
    "rt_write_writable_beside_a_bracket_stage",
    "permute-input",
    PermuteEveryContinuationInput,
    false
);
full_demand_census_test!(
    static_response_full_demand_write_vary_input_reaches_and_restores,
    "rt_write_writable_beside_a_bracket_stage",
    "vary-input",
    VaryEveryContinuationInput,
    false
);

/// **Promise class: durable invariant.** Every specialized response owner has
/// exactly one planner-selected incoming identity and at least one decoded
/// finished-CLIF caller targeting that owner.
///
/// **MEASURED:** removing the incoming edge reaches the caller refusal;
/// restoring its unspecialized K reaches the finished-code identity refusal.
/// With only that earlier refusal suppressed, restoring K reaches the exact
/// non-relay selected-caller refusal. Every arm restores identical bytes.
/// **CLAIMED:** neither a wrong target nor a missing incoming call can
/// silently discharge a forward-declared response owner.
/// **THE GAP:** suppression must be inert on a sound build and must skip only
/// an actually missing generated-Result certificate, leaving the later
/// selected-caller ledger unchanged.
#[test]
fn static_response_selected_caller_retarget_reaches_and_restores() {
    use ken_runtime::StaticResponseCallerRetargetMutation as Mutation;

    in_generated_entry_stack_thread("rt-parity-static-response-retarget", || {
        let source = parity_source("rt_read_offset_beside_a_bracket_stage");
        let compile = |label: &str| {
            let root = output_dir(&format!("static-response-retarget-{label}"));
            let observed = ken_runtime::with_static_response_feasibility_diagnostics(|| {
                ken_cli::build_native_program_with_roots(
                    &source,
                    ken_cli::SourceFormat::Ken,
                    &checked_catalog_roots(),
                    "rt_parity_static_response_retarget",
                    root.path(),
                    ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                )
            });
            (root, observed)
        };

        let (baseline_root, (baseline_result, baseline)) = compile("baseline");
        let baseline_result =
            baseline_result.expect("the exact response-owner retarget must compile");
        let baseline_hash = baseline_result.artifact.executable_hash;
        let baseline_bytes = std::fs::read(&baseline_result.artifact.executable_path)
            .expect("baseline response-retarget executable bytes");
        assert_eq!(baseline.len(), 1);
        assert!(!baseline[0].static_response_owners.is_empty());
        // No missing generated-Result certificate exists on the sound fixture.
        // Suppression alone must neither fire nor alter the linked executable.
        let ((inert_root, (inert_result, inert_diagnostic)), inert_applications) =
            ken_runtime::with_result_contract_layer_mutation(
                ken_runtime::ResultContractLayerMutation::SuppressMissingContractRefusal,
                || compile("suppression-inert"),
            );
        assert_eq!(inert_applications, 0, "sound retarget fixture has no missing certificate");
        assert!(ken_runtime::result_contract_layer_mutation_is_exact());
        let inert_result = inert_result.expect("suppression alone must preserve the native build");
        assert_eq!(inert_diagnostic, baseline);
        assert_eq!(inert_result.artifact.executable_hash, baseline_hash);
        assert_eq!(
            std::fs::read(&inert_result.artifact.executable_path)
                .expect("suppression-only executable bytes"),
            baseline_bytes,
            "suppression alone changed the sound executable"
        );
        drop(inert_root);

        // RECUT 2 HS7 FALLBACK (Architect evt_73r305aqtchgw; Steward scope confirm
        // evt_7xjkcw0tqnxj0). The >= 2-Specialized-owner arm
        // (RetargetToDifferentResponseOwner, which retargets BETWEEN two owners) is
        // RETIRED on non-constructibility grounds: for the rt_read_offset fixture
        // family no compilable Ken program yields >= 2 Specialized response owners.
        // Sequencing makes the link continuation capture cap (WorkerCapture, not
        // Specialized); a 2-arm branch forces both recursion-bearing arm-frames into
        // one oriented segment (shared-parent segment inheritance,
        // erasure.rs:1252-1296) so their checked endpoints do not compose (the
        // program fails to compile). NOT a universal non-existence claim over all
        // programs. The surviving single-owner controls (RestoreSelectedKTarget,
        // RemoveSelectedCaller) retarget onto the single-owner population; assert the
        // >= 1 precondition EXPLICITLY so a 0-owner degenerate reds with a diagnosed
        // message, never a silent vacuous pass.
        let distinct_specialized_callers = baseline[0]
            .static_response_owners
            .iter()
            .map(|owner| &owner.selected_caller)
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            !distinct_specialized_callers.is_empty(),
            "retarget precondition unmet: the read fixture supplies no Specialized \
             owner after transport-source deferral; the single-owner caller controls \
             need >= 1."
        );

        for (label, mutation, isolated) in [
            ("restore-k", Mutation::RestoreSelectedKTarget, false),
            ("restore-k-isolated", Mutation::RestoreSelectedKTarget, true),
            ("remove", Mutation::RemoveSelectedCaller, false),
        ] {
            let (((_mutated_root, (mutated_result, mutated_diagnostic)), applications),
                layer_applications) = if isolated {
                ken_runtime::with_result_contract_layer_mutation(
                    ken_runtime::ResultContractLayerMutation::SuppressMissingContractRefusal,
                    || ken_runtime::with_static_response_caller_retarget_mutation(mutation, || {
                        compile(label)
                    }),
                )
            } else {
                (ken_runtime::with_static_response_caller_retarget_mutation(mutation, || {
                    compile(label)
                }), 0)
            };
            assert!(applications > 0, "{label}: caller mutation did not reach");
            if isolated {
                assert!(layer_applications > 0, "{label}: no earlier refusal was suppressed");
            } else {
                assert_eq!(layer_applications, 0);
            }
            assert!(ken_runtime::result_contract_layer_mutation_is_exact());
            let error =
                mutated_result.expect_err("a caller mutation must leave an owner unentered");
            let refusal = format!("{error:?}");
            if mutation == Mutation::RestoreSelectedKTarget && !isolated {
                let owner_ret_identities = baseline[0]
                    .static_response_owners
                    .iter()
                    .map(|owner| {
                        let matching_rows = baseline[0]
                            .all_static_response_rows
                            .iter()
                            .filter(|row| row.k_context == owner.k_context)
                            .collect::<Vec<_>>();
                        let [row] = matching_rows.as_slice() else {
                            panic!("restore-k requires one baseline Ret row per owner's K context");
                        };
                        row.k_ret_identity.as_str()
                    })
                    .collect::<Vec<_>>();
                assert!(!owner_ret_identities.is_empty());
                assert!(
                    refusal.contains("source_cause: Some(FinishedCode)")
                        && refusal.contains("publishes actual constructor identity")
                        && refusal.contains("but its pending Result obligation demands"),
                    "restore-k: expected the finished-code constructor identity refusal: {error:?}"
                );
                let published = refusal
                    .split_once(" publishes actual constructor identity ")
                    .and_then(|(_, after)| after.split_once(" at "))
                    .map(|(identity, _)| identity)
                    .expect("restore-k: missing published constructor identity");
                let demanded = refusal
                    .split_once("but its pending Result obligation demands ")
                    .and_then(|(_, after)| after.split_once('"'))
                    .map(|(identity, _)| identity)
                    .expect("restore-k: missing demanded constructor identity");
                assert!(
                    owner_ret_identities.iter().all(|identity| *identity == demanded),
                    "restore-k: the demand must be the baseline Ret identity of every selected owner in this fixture; demand={demanded:?}, owners={owner_ret_identities:?}"
                );
                assert_ne!(
                    published, demanded,
                    "restore-k: the substituted K must publish a different identity"
                );
            } else if isolated {
                assert!(
                    refusal.contains("a forward-declared response owner has no verified selected incoming call")
                        && refusal.contains("source_cause: Some(PlannerInvariant)"),
                    "restore-k-isolated: the selected-caller closeout must refuse: {error:?}"
                );
            } else {
                assert_eq!(mutation, Mutation::RemoveSelectedCaller);
                assert!(
                    refusal.contains("removed one selected incoming caller"),
                    "remove: caller mutation failed for a different reason: {error:?}"
                );
            }
            let query_observations_equal = mutated_diagnostic
                .iter()
                .map(|row| &row.generated_context_result_contracts)
                .eq(baseline.iter().map(|row| &row.generated_context_result_contracts));
            if query_observations_equal {
                assert_eq!(
                    mutated_diagnostic, baseline,
                    "{label}: caller mutation altered the typed planner ledger"
                );
            } else {
                // A malformed call may stop before lowering queries its K.
                // Compare every planner fact; restored builds still compare
                // the full diagnostic, including the query observations.
                let mut baseline_planner = baseline.clone();
                let mut mutated_planner = mutated_diagnostic.clone();
                for row in baseline_planner.iter_mut().chain(mutated_planner.iter_mut()) {
                    row.generated_context_result_contracts.clear();
                }
                assert_eq!(
                    mutated_planner, baseline_planner,
                    "{label}: caller mutation altered the typed planner population"
                );
            }
            assert!(ken_runtime::static_response_caller_retarget_mutation_is_exact());
            let (restored_root, (restored_result, restored)) =
                compile(&format!("{label}-restored"));
            let restored_result =
                restored_result.expect("the response-owner retarget must restore");
            assert_eq!(restored, baseline);
            assert_eq!(restored_result.artifact.executable_hash, baseline_hash);
            assert_eq!(
                std::fs::read(&restored_result.artifact.executable_path)
                    .expect("per-control restored response-retarget bytes"),
                baseline_bytes,
                "{label}: exact byte restoration failed"
            );
            drop(restored_root);
        }
        drop(baseline_root);
    });
}

/// **Promise class: durable invariant.** A specialized response-owner body
/// emits exactly one finished-CLIF call to its exact K context, after host
/// validation and before exact Ret collapse, with status and Trap checked before
/// Result. Only that K-call Result reaches the owner Result slot.
///
/// **MEASURED:** context-zero/raw-worker substitution, three wrong response
/// authorities, raw HostResult escape, K-call omission/duplication/reordering,
/// Trap bypass, and Ret variation each alter one real emitted owner and red in
/// the unchanged finished-function verifier. Exact rebuilds restore diagnostics,
/// hashes, and executable bytes for both fixed products.
/// **CLAIMED:** declaration shape cannot stand in for the emitted owner/context/
/// call/Ret relation, and no response/control/environment value can escape in
/// place of the Trap-checked K result.
/// **THE GAP:** the verifier decodes direct callees and reads instruction/value
/// order from finalized CLIF; response provenance itself remains the typed
/// owner-local construction that the three substitution controls vary.
fn owner_body_control(
    entry: &str,
    label: &str,
    mutation: ken_runtime::StaticResponseOwnerBodyMutation,
    expected: &str,
) {
    let compile = |entry: &str, label: &str| {
        let source = parity_source(entry);
        let root = output_dir(&format!("static-response-owner-grid-{entry}-{label}"));
        let observed = ken_runtime::with_static_response_feasibility_diagnostics(|| {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                &format!("rt_parity_static_response_owner_grid_{entry}"),
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        });
        (root, observed)
    };
    let (baseline_root, (baseline_result, baseline_rows)) = compile(entry, "baseline");
    let baseline_result = baseline_result.expect("the exact response owners compile");
    let baseline_bytes = std::fs::read(&baseline_result.artifact.executable_path)
        .expect("response-owner executable bytes");
    let baseline_hashes = (
        baseline_result.plan_transport_hash,
        baseline_result.runtime_program.core_semantic_hash,
        baseline_result.runtime_program.artifact_hash,
        baseline_result.artifact.executable_hash,
    );
    // The write-targeted context control requires at least one response owner.
    // Execute-then-resume now includes transport-source BufferAllocate/FsReadAt/
    // FsWriteAt rows in that population; keep the precondition relational rather
    // than baking an owner coordinate.
    if entry.starts_with("rt_write_writable_") {
        assert!(
            !baseline_rows[0].all_static_response_rows.is_empty(),
            "the WRITE product must carry a Specialized response owner for the \
             write-targeted owner-body control (context-zero) to target"
        );
    }

    let ((_root, (result, diagnostics)), applications) =
        ken_runtime::with_static_response_owner_body_mutation(mutation, || compile(entry, label));
    assert_eq!(applications, 1, "{label}: owner mutation did not reach");
    let error = result.expect_err("a malformed response-owner body must red");
    assert!(
        format!("{error:?}").contains(expected),
        "{label}: wrong finished-body refusal: {error:?}"
    );
    // The contract-query observation is from lowering, not the typed planner
    // population: an intentionally malformed owner may stop before making
    // every query. Compare all planner facts, and keep the full diagnostic
    // (including query observations) in the restored-byte comparison below.
    let mut baseline_planner = baseline_rows.clone();
    let mut mutated_planner = diagnostics.clone();
    for row in baseline_planner.iter_mut().chain(mutated_planner.iter_mut()) {
        row.generated_context_result_contracts.clear();
    }
    assert_eq!(
        mutated_planner, baseline_planner,
        "{label}: body mutation changed the typed planner population"
    );
    assert!(ken_runtime::static_response_owner_body_mutation_is_exact());
    let (restored_root, (restored, restored_rows)) = compile(entry, &format!("{label}-restored"));
    let restored = restored.expect("the exact response-owner body must restore");
    assert_eq!(&restored_rows, &baseline_rows);
    assert_eq!(
        (
            restored.plan_transport_hash,
            restored.runtime_program.core_semantic_hash,
            restored.runtime_program.artifact_hash,
            restored.artifact.executable_hash,
        ),
        baseline_hashes,
        "{label}: restored owner artifact hashes changed"
    );
    assert_eq!(
        &std::fs::read(&restored.artifact.executable_path)
            .expect("per-control restored response-owner bytes"),
        &baseline_bytes,
        "{label}: exact byte restoration failed"
    );
    drop(restored_root);
    drop(baseline_root);
}

// D2 (CI-GATE-TIME-REDUCTION): the response-owner-body grid, decomposed from a
// monolithic #[test] into one independently-schedulable #[test] per arm via
// owner_body_control_test!. BEHAVIOR-PRESERVING: same native builds, same
// mutation arms, same per-arm reach/refusal + diagnostics==baseline +
// restoration hash/byte observations -- ONLY #[test] granularity changed so
// nextest can shard. Carried over from the HS7 re-ground: context-zero is
// de-baked-retargeted read->write (the reverted READ owner has k_context 0 -> a
// no-op; the WRITE owner has k_context 1 -> the real target); response-operation
// is KEPT (single-owner authority substitution, reaches). RETIRED as
// cited-unreachable (needing the non-constructible >= 2-Specialized-response
// population; Architect evt_7hk776pcdewv9): ResponseWithPriorResponse and
// ResponseWithApplicationEnvironment -- tracked for re-enable when the
// >= 2-Specialized-owner capability lands (operator's call from the reachability
// brief).
macro_rules! owner_body_control_test {
    ($name:ident, $label:literal, $entry:literal, $mutation:ident, $expected:literal) => {
        #[test]
        fn $name() {
            in_generated_entry_stack_thread("rt-parity-static-response-owner-grid", || {
                owner_body_control(
                    $entry,
                    $label,
                    ken_runtime::StaticResponseOwnerBodyMutation::$mutation,
                    $expected,
                )
            });
        }
    };
}

owner_body_control_test!(
    static_response_owner_body_context_zero_reds_and_restores,
    "context-zero",
    "rt_write_writable_beside_a_bracket_stage",
    SubstituteContextZero,
    "called a context or raw worker other than its exact K context"
);
owner_body_control_test!(
    static_response_owner_body_response_operation_reds_and_restores,
    "response-operation",
    "rt_read_offset_stage",
    ResponseWithOperation,
    "substituted operation, prior-response, or application-environment authority"
);
owner_body_control_test!(
    static_response_owner_body_raw_host_result_reds_and_restores,
    "raw-host-result",
    "rt_read_offset_stage",
    RawHostResultEscape,
    "raw HostResult or non-K value escape"
);
owner_body_control_test!(
    static_response_owner_body_raw_worker_reds_and_restores,
    "raw-worker",
    "rt_read_offset_stage",
    CallRawWorker,
    "called a context or raw worker other than its exact K context"
);
owner_body_control_test!(
    static_response_owner_body_omit_k_call_reds_and_restores,
    "omit-k-call",
    "rt_read_offset_stage",
    OmitKCall,
    "emitted 0 K calls instead of exactly one"
);
owner_body_control_test!(
    static_response_owner_body_duplicate_k_call_reds_and_restores,
    "duplicate-k-call",
    "rt_read_offset_stage",
    DuplicateKCall,
    "emitted 2 K calls instead of exactly one"
);
owner_body_control_test!(
    static_response_owner_body_before_host_validation_reds_and_restores,
    "before-host-validation",
    "rt_read_offset_stage",
    CallBeforeHostValidation,
    "called K before host response validation completed"
);
// Promise class: durable invariant. A finished owner loading its declared
// parameter-zero placeholder into K must fail at the exact finished-body
// verifier, not at an earlier status or caller-side disposition check.
owner_body_control_test!(
    static_response_owner_body_placeholder_load_reds_and_restores,
    "placeholder-load",
    "rt_read_offset_stage",
    LoadPlaceholderIntoK,
    "a response owner loaded its deferred parameter-zero placeholder"
);
owner_body_control_test!(
    static_response_owner_body_after_answer_collapse_reds_and_restores,
    "after-answer-collapse",
    "rt_read_offset_stage",
    CallAfterAnswerCollapse,
    "called K after its answer was already collapsed"
);
owner_body_control_test!(
    static_response_owner_body_trap_bypass_reds_and_restores,
    "trap-bypass",
    "rt_read_offset_beside_a_bracket_stage",
    BypassTrapBeforeResult,
    "without the status then Trap-before-Result branches"
);
owner_body_control_test!(
    static_response_owner_body_vary_ret_reds_and_restores,
    "vary-ret",
    "rt_read_offset_stage",
    VaryRet,
    "validated a Ret identity other than its exact K Ret"
);
owner_body_control_test!(
    static_response_owner_body_omit_owner_definition_reds_and_restores,
    "omit-owner-definition",
    "rt_read_offset_stage",
    OmitOwnerDefinition,
    "the response-owner body population is incomplete"
);

/// **Promise class: durable invariant.** Dense numbering may move, but the
/// fixed write fixture must retain one source-keyed Direct declared call and use
/// that call's Trap-checked result rather than its capture environment.
///
/// **MEASURED:** the write fixture's exact governed Direct application records
/// its invocation/call/callee provenance, a non-degenerate planner-ordered
/// capture run, one
/// emitted call and a call-derived result; the Tail-only read fixture records no
/// Direct application.
/// **CLAIMED:** each Direct emission applies its carried environment exactly
/// once, while Tail and the environment-only materializer cannot enter the
/// Direct lookup.
/// **THE GAP:** the observation is emitted at the actual declared-call seam.
/// The population mutations below independently vary every joining operand and
/// compare restored executable bytes.
#[test]
fn checked_ih_direct_application_pairs_one_declared_call_result() {
    in_generated_entry_stack_thread("rt-parity-direct-application-pairing", || {
        let compile = |label: &str, entry: &str| {
            let source = parity_source(entry);
            let root = output_dir(&format!("direct-application-pairing-{label}"));
            let ((result, observations, applications), availability) =
                ken_runtime::with_per_emitter_availability_diagnostics(|| {
                    ken_runtime::with_checked_ih_direct_application_mutation(
                        ken_runtime::CheckedIhDirectApplicationMutation::Exact,
                        || {
                            ken_cli::build_native_program_with_roots(
                                &source,
                                ken_cli::SourceFormat::Ken,
                                &checked_catalog_roots(),
                                &format!("rt_parity_direct_application_pairing_{label}"),
                                root.path(),
                                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                            )
                        },
                    )
                });
            result.expect("the exact Direct application fixture must compile");
            (observations, applications, availability)
        };

        let (read, read_applications, read_availability) = compile("read", "rt_read_offset_beside_a_bracket_stage");
        let (write, write_applications, write_availability) = compile("write", "rt_write_writable_beside_a_bracket_stage");
        assert_eq!(read_availability.len(), 1);
        let census = &read_availability[0];
        // Promise class: transition sentinel. The complete checked key shape
        // retains every source-origin alias relation and availability draft;
        // only numeric planner allocation ordinals are canonicalized. MEASURED:
        // source-key identities remain stable under prelude-origin renumbering.
        // CLAIMED: specialization structure remains fixed for this checked
        // fixture. THE GAP: shape alone cannot distinguish two source constructs
        // whose origins are swapped consistently throughout the entire key.
        // A repeated argument that still computes is bound once
        // (LANG-NATIVE-ARGUMENT-EVALUATED-ONCE), and code that used to hold a
        // copy of it captures it.
        assert_eq!(key_shape_without_origin_ordinals(&census.interned_keys.join("\n")),
            key_shape_without_origin_ordinals(include_str!(
                "rt_per_emitter_read_keys.private_bracket_release.txt")));
        assert_eq!(census.unclassified.len() + 1, census.materializations.len(),
            "one materialization is classified");
        let points_by_specialization = census.materializations.iter()
            .fold(std::collections::BTreeMap::new(), |mut counts, point| {
                *counts.entry(point.specialization).or_insert(0usize) += 1;
                counts
            });
        assert_eq!(points_by_specialization,
            [(0, 2usize), (1, 2), (2, 2), (3, 2), (4, 1), (5, 2)].into());
        let counts_by_owner = census.materializations.iter()
            .fold(std::collections::BTreeMap::new(), |mut counts, point| {
                let entry = counts.entry(point.owner.as_str()).or_insert((0usize, 0usize));
                for capture in &point.captures {
                    if capture.result.starts_with("FinalizedFrame(")
                        || capture.result.starts_with("FinalizedTransport(") {
                        assert_eq!(capture.unfinalizable_owner, None,
                            "finalized captures cannot carry an unfinalizable owner");
                        entry.0 += 1;
                    } else {
                        assert!(capture.result.starts_with("Unfinalizable {"),
                            "the census must classify every ordinal: {capture:?}");
                        assert_eq!(capture.unfinalizable_owner, Some(point.owner_id),
                            "each unfinalizable result must name its own emitting point's owner");
                        entry.1 += 1;
                    }
                }
                counts
            });
        assert_eq!(counts_by_owner,
            [
                ("Predeclared(PredeclaredFunctionId(5))", (19usize, 0usize)),
                ("Predeclared(PredeclaredFunctionId(6))", (51, 0)),
                ("Predeclared(PredeclaredFunctionId(7))", (9, 0)),
                ("Specialization(ContinuationSpecializationId(2))", (19, 0)),
                ("Specialization(ContinuationSpecializationId(4))", (62, 7)),
            ].into());
        let destinations = census.materializations.iter().filter(|point| {
            point.kind == "CheckedIhTransportDestination"
                && point.captures.len() == 15
                && point.captures.iter().any(|capture| capture.run == "Worker")
        }).collect::<Vec<_>>();
        assert_eq!(destinations.len(), 1,
            "the checked source has one 15-capture IH transport destination");
        let destination = destinations[0];
        assert!(matches!(destination.owner_id,
            ken_runtime::PerEmitterOwnerDiagnostic::Specialization(_)),
            "the transport destination belongs to a checked specialization");
        assert_eq!(destination.captures.len(), 15);
        assert_eq!(destination.captures.iter().filter(|capture| capture.run == "Worker").count(), 9);
        assert_eq!(destination.captures.iter().filter(|capture| capture.run == "Context").count(), 6);
        for (index, capture) in destination.captures.iter().enumerate() {
            assert_eq!(capture.run, if index < 9 { "Worker" } else { "Context" });
            assert_eq!(capture.ordinal, if index < 9 { index as u32 } else { (index - 9) as u32 });
            assert!(capture.result.starts_with("FinalizedTransport("),
                "the checked destination receives its own finalized W/C transport claim: {capture:?}");
            assert_eq!(capture.unfinalizable_owner, None,
                "a finalized transport claim cannot borrow an unfinalizable owner");
        }
        assert_eq!(write_availability.len(), 1);
        assert_eq!(write_availability[0].materializations.len(), 17);
        assert!(
            read.is_empty() && read_applications == 0,
            "the Tail-only read fixture must not enter the Direct application lookup: {read:#?}"
        );
        assert_eq!(
            write.len(),
            4,
            "the fixed write fixture reaches four emissions of one Direct application coordinate"
        );
        assert_eq!(write_applications, write.len());
        for row in &write {
            assert_checked_ih_direct_application_origin_adjacency(row);
            assert!(
                row.capture_count > 1,
                "the capture-order control requires a non-degenerate Direct population: {row:#?}"
            );
            assert_eq!(row.emitted_call_count, 1);
            assert!(row.emitted_call.is_some());
            assert!(row.application_result_from_call);
        }
        assert_eq!(
            write
                .iter()
                .map(|row| {
                    (
                        row.defining_function,
                        row.invocation_origin.as_str(),
                        row.application_origin.as_str(),
                        row.callee_origin.as_str(),
                        row.source_call_identity.as_str(),
                        row.capture_count,
                    )
                })
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            1,
            "all emissions must belong to one source-keyed Direct application coordinate"
        );
        assert_eq!(
            write
                .iter()
                .map(|row| row.emitted_call.as_deref().expect("one emitted call"))
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            write.len(),
            "the reached emissions must remain distinct calls"
        );
        assert!(ken_runtime::checked_ih_direct_application_mutation_is_exact());
    });
}

/// **Promise class: durable invariant.** Every joining operand of the Direct
/// application is population-controlled at the production seam.
///
/// **MEASURED:** call removal, a neighboring declared transport identity,
/// capture permutation, capture removal and environment-for-result substitution
/// each reach one real Direct arrival and return their exact refusal.
/// **CLAIMED:** one validated Direct arrival can only assemble the planner-
/// ordered capture run, select its transport's declared call once and use the
/// emitted call's Result.
/// **THE GAP:** each mutation moves the population-side operand named by the
/// claim, leaves the detector fixed, proves application provenance, then an
/// independent exact rebuild restores hashes and executable bytes to the
/// baseline.
// D2 (CI-GATE-TIME-REDUCTION): the Direct-application population grid, decomposed
// from a monolithic #[test] into one independently-schedulable #[test] per arm
// via direct_application_control_test! below. BEHAVIOR-PRESERVING: same native
// builds, same mutation arms, same per-arm exact provenance/reach observations,
// same restoration hash/byte comparisons -- ONLY #[test] granularity changed, so
// nextest can shard the arms instead of running them serially in one test. This
// helper does the full per-arm work: baseline compile, the one mutation
// (refusal + application provenance), then an independent exact rebuild that
// restores rows, hashes, and executable bytes.
//
// Promise class: durable invariant. Every joining operand of the Direct
// application is population-controlled at the production seam. MEASURED: call
// removal, a neighboring declared transport identity, capture permutation,
// capture removal and environment-for-result substitution each reach one real
// Direct arrival and return their exact refusal. CLAIMED: one validated Direct
// arrival can only assemble the planner-ordered capture run, select its
// transport's declared call once and use the emitted call's Result. THE GAP:
// each mutation moves the population-side operand named by the claim, leaves the
// detector fixed, proves application provenance, then an independent exact
// rebuild restores hashes and executable bytes to the baseline.
fn direct_application_control_arm(
    label: &str,
    mutation: ken_runtime::CheckedIhDirectApplicationMutation,
    expected: &str,
    expected_calls: usize,
) {
    use ken_runtime::CheckedIhDirectApplicationMutation as Mutation;

    let source = parity_source("rt_write_writable_beside_a_bracket_stage");
    let build = |label: &str, mutation: Mutation| {
        let root = output_dir(&format!("direct-application-control-{label}"));
        let (result, observations, applications) =
            ken_runtime::with_checked_ih_direct_application_mutation(mutation, || {
                ken_cli::build_native_program_with_roots(
                    &source,
                    ken_cli::SourceFormat::Ken,
                    &checked_catalog_roots(),
                    "rt_parity_direct_application_control",
                    root.path(),
                    ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                )
            });
        (root, result, observations, applications)
    };

    let (baseline_root, baseline, baseline_rows, baseline_applications) =
        build("baseline", Mutation::Exact);
    let baseline = baseline.expect("the exact Direct application must compile");
    assert!(!baseline_rows.is_empty());
    assert_eq!(baseline_applications, baseline_rows.len());
    let baseline_bytes = std::fs::read(&baseline.artifact.executable_path)
        .expect("baseline Direct executable bytes");
    let baseline_hashes = (
        baseline.plan_transport_hash,
        baseline.runtime_program.core_semantic_hash,
        baseline.runtime_program.artifact_hash,
        baseline.artifact.executable_hash,
    );

    let (_mutated_root, mutated, rows, applications) = build(label, mutation);
    let error = mutated.expect_err("a malformed Direct relation must refuse");
    let rendered = format!("{error:?}");
    assert!(
        rendered.contains(expected),
        "{label}: wrong refusal arm; error={rendered}; rows={rows:#?}"
    );
    assert_eq!(applications, 1, "{label}: mutation missed Direct");
    assert_eq!(rows.len(), 1, "{label}: missing application provenance");
    assert_checked_ih_direct_application_origin_adjacency(&rows[0]);
    assert_eq!(rows[0].emitted_call_count, expected_calls);
    assert_eq!(rows[0].emitted_call.is_some(), expected_calls == 1);
    assert!(!rows[0].application_result_from_call);
    assert!(ken_runtime::checked_ih_direct_application_mutation_is_exact());

    let (restored_root, restored, restored_rows, restored_applications) =
        build(&format!("{label}-restored"), Mutation::Exact);
    let restored = restored.expect("the exact Direct relation must restore");
    assert_eq!(restored_rows, baseline_rows);
    assert_eq!(restored_applications, baseline_applications);
    assert_eq!(
        (
            restored.plan_transport_hash,
            restored.runtime_program.core_semantic_hash,
            restored.runtime_program.artifact_hash,
            restored.artifact.executable_hash,
        ),
        baseline_hashes,
        "{label}: exact restoration changed an artifact hash"
    );
    assert_eq!(
        std::fs::read(&restored.artifact.executable_path)
            .expect("restored Direct executable bytes"),
        baseline_bytes,
        "{label}: exact restoration changed executable bytes"
    );
    drop(restored_root);
    drop(baseline_root);
}

macro_rules! direct_application_control_test {
    ($name:ident, $label:literal, $mutation:ident, $expected:literal, $calls:literal) => {
        #[test]
        fn $name() {
            in_generated_entry_stack_thread("rt-parity-direct-application-controls", || {
                direct_application_control_arm(
                    $label,
                    ken_runtime::CheckedIhDirectApplicationMutation::$mutation,
                    $expected,
                    $calls,
                )
            });
        }
    };
}

direct_application_control_test!(
    checked_ih_direct_application_drop_call_refuses_and_restores,
    "drop-call",
    DropCall,
    "Direct application emitted zero calls for one governed arrival",
    0
);
direct_application_control_test!(
    checked_ih_direct_application_vary_transport_refuses_and_restores,
    "vary-transport",
    VaryTransportIdentity,
    "Direct declared-call lookup varied away from the selected transport identity",
    0
);
direct_application_control_test!(
    checked_ih_direct_application_permute_captures_refuses_and_restores,
    "permute-captures",
    PermuteCaptures,
    "continuation call's independently assembled WorkerCapture suffix",
    0
);
direct_application_control_test!(
    checked_ih_direct_application_drop_capture_refuses_and_restores,
    "drop-capture",
    DropCapture,
    "Direct captured environment has a missing planner-ordered capture",
    0
);
direct_application_control_test!(
    checked_ih_direct_application_environment_for_result_refuses_and_restores,
    "environment-for-result",
    EnvironmentForResult,
    "substituted its captured environment for the emitted call Result",
    1
);

/// Durable predicate discrimination over constructed rows. No emitted route
/// is observed; a paired live route remains GAP-1.
type FreshResultPairingLeg = ken_runtime::CheckedIhFreshResultRoutePairingLeg;

fn fresh_result_leg_arm(leg: FreshResultPairingLeg) -> &'static str {
    match leg {
        FreshResultPairingLeg::SourceToActiveEdge => {
            "checked_ih_fresh_result_source_to_active_edge_is_paired"
        }
        FreshResultPairingLeg::ActiveAnswerRoute => {
            "checked_ih_fresh_result_active_answer_route_is_paired"
        }
        FreshResultPairingLeg::HeaderToRetInput => {
            "checked_ih_fresh_result_header_to_ret_input_is_paired"
        }
        FreshResultPairingLeg::RetCaseBodyOrigin => {
            "checked_ih_fresh_result_ret_case_body_origin_is_paired"
        }
        FreshResultPairingLeg::ForwardEmissionOrder => {
            "checked_ih_fresh_result_forward_emission_order_is_paired"
        }
    }
}

type FreshRow = ken_runtime::CheckedIhFreshResultRouteEmissionObservation;

fn constructed_paired_row() -> FreshRow {
    FreshRow {
        invocation_origin: "constructed".into(),
        call_origin: "constructed".into(),
        callee_origin: "constructed".into(),
        active_frame_origin: "constructed".into(),
        expected_ret_case_body_origin: "body".into(),
        actual_ret_case_body_origin: Some("body".into()),
        source_emitted: true,
        source_result_value: Some("v_src".into()),
        active_edge_value: Some("v_src".into()),
        active_answer_route: Some("CheckedSelectedRecursor".into()),
        header_block: Some("block_h".into()),
        header_input_value: Some("v_hdr".into()),
        ret_input_value: Some("v_hdr".into()),
        selected_order: 0,
        source_order: Some(1),
        active_edge_order: Some(2),
        ret_input_order: Some(3),
        sealed_binder_field: None,
        sealed_order: None,
        returned_binder_field: None,
        returned_order: None,
    }
}

// Exhaustive: adding a leg requires an independently broken input here.
fn break_only(row: &mut FreshRow, leg: FreshResultPairingLeg) {
    match leg {
        FreshResultPairingLeg::SourceToActiveEdge => row.active_edge_value = Some("v_other".into()),
        FreshResultPairingLeg::ActiveAnswerRoute => row.active_answer_route = Some("Direct".into()),
        FreshResultPairingLeg::HeaderToRetInput => row.ret_input_value = Some("v_other".into()),
        FreshResultPairingLeg::RetCaseBodyOrigin => row.actual_ret_case_body_origin = Some("other".into()),
        FreshResultPairingLeg::ForwardEmissionOrder => row.active_edge_order = Some(4),
    }
}

fn fresh_result_route_pairing_control(leg: Option<FreshResultPairingLeg>) {
    let mut row = constructed_paired_row();
    assert!(row.pairing_seats_are_coemitted());
    assert!(row.is_forward_and_paired(), "constructed baseline must pair: {row:#?}");
    if let Some(leg) = leg {
        break_only(&mut row, leg);
        assert!(row.pairing_seats_are_coemitted(), "{leg:?}: every seat stays present: {row:#?}");
        assert!(
            FreshResultPairingLeg::ALL.iter().copied().filter(|other| *other != leg)
                .all(|other| row.pairing_leg_holds(other)),
            "{leg:?}: every sibling identity holds: {row:#?}"
        );
        assert!(!row.is_forward_and_paired(), "{leg:?}: deleting this conjunct must expose it: {row:#?}");
        assert!(!row.pairing_leg_holds(leg), "{leg:?}: the named identity breaks: {row:#?}");
    } else {
        row.active_edge_value = Some("v_other".into());
        row.ret_input_value = Some("v_other2".into());
        assert!(row.pairing_seats_are_coemitted());
        assert!(!row.is_forward_and_paired(), "co-emission without value identity must not pair: {row:#?}");
    }
}

/// Transition sentinel for the checked fs-write population. Each route must
/// positively pair, seal, or return. Return suppression removes only the
/// observation; this is emission evidence, not execution coverage.
#[test]
fn checked_ih_fresh_result_live_routes_require_positive_classification() {
    use ken_runtime::CheckedIhFreshResultRouteObservationMutation as Mutation;
    in_generated_entry_stack_thread("rt-parity-fresh-result-route-seal", || {
        let run = |mutation| {
            ken_runtime::with_checked_ih_fresh_result_route_emission_observations(mutation, || {
                differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
            })
        };
        let classes = |row: &FreshRow| [
            row.is_forward_and_paired(),
            row.is_sealed_binder_field(),
            row.is_returned_binder_field(),
        ];
        let (result, exact) = run(Mutation::Exact);
        assert!(exact.iter().all(|row| classes(row).iter().filter(|c| **c).count() == 1),
            "every selected route must pair, positively seal, or positively return: {exact:#?}");
        assert_eq!(
            (
                exact.iter().filter(|row| row.is_forward_and_paired()).count(),
                exact.iter().filter(|row| row.is_sealed_binder_field()).count(),
                exact.iter().filter(|row| row.is_returned_binder_field()).count(),
            ),
            // KERNEL-UINT8: closed Int arithmetic is kernel-computed; one route
            // is decided before native lowering (was 10). The two arms of a
            // bracket's acquire join before what follows the bracket, so a
            // route is no longer emitted once per arm (was 9). One of two
            // copies of a route stood in the `Vis` case of a match over a
            // `Ret` just built, which is not lowered (was 3). The distinct
            // routes are the same two.
            // RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP: the program is now the one
            // with the read beside a bracket.
            (0, 0, 2),
            "fs-write's governed routes must positively return through the host route"
        );
        let (controlled_result, suppressed) = run(Mutation::ReturnSuppressed);
        let expected_without_returns: Vec<_> = exact.into_iter().map(|mut row| {
            row.returned_binder_field = None;
            row.returned_order = None;
            row
        }).collect();
        assert_eq!(suppressed, expected_without_returns,
            "return suppression must preserve each selected row's other observations");
        assert!(suppressed.iter().all(|row| classes(row) == [false, false, false]),
            "absence of a jump does not prove a return: {suppressed:#?}");
        assert_eq!(result.native.effect_trace, controlled_result.native.effect_trace);
        assert_eq!(result.native.terminal_error, controlled_result.native.terminal_error);
    });
}

macro_rules! fresh_result_pairing_leg_tests {
    ($(($name:ident, $leg:ident)),+ $(,)?) => {
        const FRESH_RESULT_PAIRING_TEST_LEGS: &[FreshResultPairingLeg] = &[
            $(FreshResultPairingLeg::$leg),+
        ];
        $(
            #[test]
            fn $name() {
                fresh_result_route_pairing_control(Some(FreshResultPairingLeg::$leg));
            }
        )+
    };
}

#[test]
fn checked_ih_fresh_result_pairing_leg_roster_covers_all() {
    let covered = FRESH_RESULT_PAIRING_TEST_LEGS
        .iter()
        .map(|leg| fresh_result_leg_arm(*leg))
        .collect::<std::collections::BTreeSet<_>>();
    let all = FreshResultPairingLeg::ALL
        .iter()
        .map(|leg| fresh_result_leg_arm(*leg))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        FRESH_RESULT_PAIRING_TEST_LEGS.len(),
        FreshResultPairingLeg::ALL.len()
    );
    assert_eq!(covered, all);
    for leg in FreshResultPairingLeg::ALL {
        assert!(!fresh_result_leg_arm(*leg).is_empty());
    }
}

#[test]
fn checked_ih_fresh_result_coemission_only_is_not_paired() {
    fresh_result_route_pairing_control(None);
}

fresh_result_pairing_leg_tests!(
    (
        checked_ih_fresh_result_source_to_active_edge_is_paired,
        SourceToActiveEdge
    ),
    (
        checked_ih_fresh_result_active_answer_route_is_paired,
        ActiveAnswerRoute
    ),
    (
        checked_ih_fresh_result_header_to_ret_input_is_paired,
        HeaderToRetInput
    ),
    (
        checked_ih_fresh_result_ret_case_body_origin_is_paired,
        RetCaseBodyOrigin
    ),
    (
        checked_ih_fresh_result_forward_emission_order_is_paired,
        ForwardEmissionOrder
    ),
);

#[test]
fn checked_ih_generated_entry_admission_population_is_total() {
    in_generated_entry_stack_thread("rt-parity-generated-entry-admissions", || {
        let (read_result, read) =
            ken_runtime::with_checked_ih_generated_entry_admission_observations(|| {
                differential("fs-read-at-offset-single", "rt_read_offset_beside_a_bracket_stage")
            });
        let (write_result, write) =
            ken_runtime::with_checked_ih_generated_entry_admission_observations(|| {
                differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
            });
        let read_groups =
            assert_checked_ih_admission_partition("read", &read, &[vec![true, false, true, false, false]]);
        let write_groups = assert_checked_ih_admission_partition(
            "write",
            &write,
            &[
                vec![true, false, true, false, false],
                vec![true, false, false, false, false, false, false],
            ],
        );
        assert!(
            write_groups[0]
                .keys()
                .all(|coordinate| write_groups[1].get(coordinate) == Some(&false)),
            "the inner-worker write calls must be a non-governed subset of the outer worker"
        );
        let write_coordinates = write_groups
            .iter()
            .flat_map(|group| group.keys().copied())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            read_groups[0]
                .keys()
                .all(|coordinate| !write_coordinates.contains(coordinate)),
            "read and write admission coordinates must remain disjoint"
        );
        for row in read.iter().chain(&write) {
            assert!(row.installed);
            assert_eq!(row.installation_count, 1);
            assert_eq!(
                row.raw_arrival_count, row.admission_outcome_count,
                "every raw arrival performs exactly one total-map lookup: {row:?}"
            );
            if row.governed {
                // SUBSUMES three retired arrival controls (Architect
                // evt_3zba50hydkpdb; "power transfers, never vanishes"). The read's
                // governed E now transits the forward edge, so seam-level arrival
                // mutations went INERT on the read; their power moved HERE (+ the
                // HS3 sealed closure's exactly-once total-match discharge, a
                // compile-time member-skip guard):
                //  - the `raw_arrival == governed_validation` equality below
                //    subsumes generated_entry_arrival_skip_validation (governed_
                //    validation < raw_arrival) and _duplicate_validation (>);
                //  - the `ordinary_continuation == 0` below (+ raw_arrival > 0 + the
                //    governed gate aggregates.rs:7565-7577) subsumes generated_entry_
                //    arrival_governed_through_non_governed.
                // Weakening these (e.g. governed_validation back to `> 0`) silently
                // re-opens those retired controls -- restore them if you do.
                assert!(
                    row.raw_arrival_count > 0,
                    "every governed key is reached: {row:?}"
                );
                assert_eq!(
                    row.raw_arrival_count, row.governed_validation_count,
                    "every governed arrival completes one full validation: {row:?}"
                );
                assert_eq!(row.ordinary_continuation_count, 0);
            } else {
                assert_eq!(row.governed_validation_count, 0);
                assert_eq!(
                    row.raw_arrival_count, row.ordinary_continuation_count,
                    "every NonGoverned arrival continues ordinary dispatch once: {row:?}"
                );
            }
        }
        // READ half: inc1's BUILT deliverable -- the forward-Ret edge forms the
        // ResourceBodyResult, so InvalidOffset reaches exit CLEANLY (exit 0), not
        // the old PatternMatchFailure fail-closed trap. exit 0 iff the expected
        // InvalidOffset variant = the SPECIFIC clean outcome (a regressed read
        // traps and fails); the same read half the 3 read narrows prove correct.
        // Recalibrated per Architect evt_1z33cmjvapw99 (same shape as inc1's
        // fs-read-at-offset-provenance read-expectation change).
        assert_eq!(
            read_result.native.exit_status, 0,
            "read: the built read half returns clean InvalidOffset (exit 0): {:?}",
            read_result.native
        );
        assert_eq!(
            read_result.native.terminal_error, None,
            "read: the built read half does not trap"
        );
        // WRITE half: the transport-source response owners now execute and
        // resume the nested chain, so the same exact InvalidOffset product exits
        // cleanly.
        assert_eq!(write_result.native.exit_status, 0);
        assert_eq!(write_result.native.terminal_error, None);
    });
}

/// **Promise class: durable invariant.**
///
/// **MEASURED:** substituting the Tail producer source for the final
/// generated-entry arrival at `checked_ih_generated_entry_row` preserves the
/// closed call-coordinate population but complements every governed bit in the
/// non-degenerate read fixture.
/// **CLAIMED:** producer source `S` cannot replace generated-entry arrival `E`
/// as the P/G/N access discriminator.
/// **THE GAP:** the mutation moves the production-side row key and arrival,
/// while the exact comparison comes from a separately compiled unmutated plan;
/// requiring identical key populations and opposite classifications proves the
/// control reached this regression rather than an unrelated build failure.
#[test]
fn checked_ih_generated_entry_arrival_cannot_be_replaced_by_producer_source() {
    in_generated_entry_stack_thread("rt-parity-generated-entry-e-from-s", || {
        use ken_runtime::CheckedIhGeneratedEntryConfluenceMutation as Mutation;

        let observe = |label: &str, mutation: Mutation| {
            let source = parity_source("rt_read_offset_stage");
            let root = output_dir(&format!("generated-entry-e-from-s-{label}"));
            let (result, rows) =
                ken_runtime::with_checked_ih_generated_entry_confluence_mutation(mutation, || {
                    ken_runtime::with_checked_ih_generated_entry_admission_observations(|| {
                        ken_cli::build_native_program_with_roots(
                            &source,
                            ken_cli::SourceFormat::Ken,
                            &checked_catalog_roots(),
                            &format!("rt_parity_generated_entry_e_from_s_{label}"),
                            root.path(),
                            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                        )
                    })
                });
            result.expect("the compile-preserving E-from-S control must build");
            rows.into_iter()
                .map(|row| {
                    (
                        (
                            row.enclosing_specialization,
                            row.worker_body_origin,
                            row.binding_frame_origin,
                            row.binding_recursive_position,
                            row.invocation_origin,
                            row.call_origin,
                            row.callee_origin,
                        ),
                        row.governed,
                    )
                })
                .collect::<std::collections::BTreeMap<_, _>>()
        };

        let exact = observe("exact", Mutation::Exact);
        let substituted = observe("substituted", Mutation::EntryFromRouteSource);
        assert!(
            exact.len() > 1,
            "the control fixture must be non-degenerate"
        );
        assert_eq!(
            exact.keys().collect::<Vec<_>>(),
            substituted.keys().collect::<Vec<_>>(),
            "E-from-S must preserve P while changing its governed partition"
        );
        assert!(
            exact
                .iter()
                .all(|(key, governed)| substituted.get(key) == Some(&!*governed)),
            "E-from-S did not reproduce the admission-classification inversion"
        );
        assert!(ken_runtime::checked_ih_generated_entry_confluence_mutation_is_exact());
    });
}

const GENERATED_ENTRY_ARRIVAL_MUTATION_CHILD: &str =
    "KEN_RT_CHECKED_IH_GENERATED_ENTRY_ARRIVAL_MUTATION_CHILD";

fn assert_generated_entry_arrival_mutation_child() {
    use ken_runtime::CheckedIhGeneratedEntryArrivalMutation as Mutation;

    let mode = std::env::var(GENERATED_ENTRY_ARRIVAL_MUTATION_CHILD)
        .expect("generated-entry arrival mutation child mode");
    let mutation = match mode.as_str() {
        "duplicate-lookup" => Mutation::DuplicateLookup,
        "skip-lookup" => Mutation::SkipLookup,
        "duplicate-validation" => Mutation::DuplicateGovernedValidation,
        "skip-validation" => Mutation::SkipGovernedValidation,
        "governed-through-non-governed" => Mutation::GovernedThroughNonGoverned,
        "non-governed-through-governed" => Mutation::NonGovernedThroughGoverned,
        other => panic!("unknown generated-entry arrival mutation: {other}"),
    };
    let root = output_dir(&format!("generated-entry-arrival-{mode}"));
    let source = parity_source("rt_read_offset_stage");
    let (build, rows) = ken_runtime::with_checked_ih_generated_entry_admission_observations(|| {
        ken_runtime::with_checked_ih_generated_entry_arrival_mutation(mutation, || {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                &format!(
                    "rt_parity_generated_entry_arrival_{}",
                    mode.replace('-', "_")
                ),
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        })
    });
    assert!(
        rows.iter()
            .any(|row| row.installed && row.raw_arrival_count > 0),
        "{mode}: mutation never reached the production arrival seam"
    );
    let mismatch = rows.iter().any(|row| match mode.as_str() {
        "duplicate-lookup" => row.admission_outcome_count > row.raw_arrival_count,
        "skip-lookup" => row.admission_outcome_count < row.raw_arrival_count,
        "duplicate-validation" => {
            row.governed && row.governed_validation_count > row.raw_arrival_count
        }
        "skip-validation" => row.governed && row.governed_validation_count < row.raw_arrival_count,
        "governed-through-non-governed" => {
            row.governed
                && row.ordinary_continuation_count > 0
                && row.governed_validation_count < row.raw_arrival_count
        }
        "non-governed-through-governed" => {
            !row.governed && row.ordinary_continuation_count < row.raw_arrival_count
        }
        _ => unreachable!(),
    });
    assert!(
        mismatch,
        "{mode}: operation-path mutation did not break the per-key equality; build_ok={} rows={rows:#?}",
        build.is_ok()
    );
    assert!(
        ken_runtime::checked_ih_generated_entry_arrival_mutation_is_exact(),
        "{mode}: scoped arrival mutation state did not restore"
    );
}

/// **Promise class: durable invariant.** Intended extensions may change how
/// many times a static call arrives, but must keep one lookup and one sealed
/// continuation action paired with every arrival.
///
/// **MEASURED:** independently incremented raw-arrival, map-lookup outcome,
/// governed-validation, and ordinary-continuation counts per installed key.
/// **CLAIMED:** operation count, not today's arrival magnitude, is exactly one
/// per arrival for both sealed variants.
/// **THE GAP:** each control therefore mutates the real operation/control path,
/// never the observation counters, and must make the corresponding relation
/// unequal.

macro_rules! generated_entry_case {
    ($name:ident, $env:ident, $runner:ident, $child:ident, $mode:literal) => {
        #[test]
        fn $name() {
            if std::env::var_os($env).is_some() {
                $runner(concat!("rt-parity-", stringify!($name), "-child"), $child);
                return;
            }
            let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
                .arg("--exact")
                .arg(stringify!($name))
                .arg("--nocapture")
                .env($env, $mode)
                .env_remove("RUST_MIN_STACK")
                .output()
                .expect("spawn isolated mutation child");
            assert!(
                output.status.success(),
                "{}: mutation child failed\nstdout:\n{}\nstderr:\n{}",
                $mode,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    };
}

macro_rules! generated_entry_checked_case {
    ($(#[$attr:meta])* $name:ident, $env:ident, $runner:ident, $child:ident, $mode:literal, $expected:literal) => {
        $(#[$attr])*
        #[test]
        fn $name() {
            if std::env::var_os($env).is_some() {
                $runner(concat!("rt-parity-", stringify!($name), "-child"), $child);
                return;
            }
            let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
                .arg("--exact").arg(stringify!($name)).arg("--nocapture")
                .env($env, $mode).env_remove("RUST_MIN_STACK").output()
                .expect("spawn isolated mutation child");
            assert!(output.status.success(), "{}: mutation child failed\nstdout:\n{}\nstderr:\n{}", $mode, String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains($expected), "{}: mutation missed intended arm; stderr:\n{}", $mode, stderr);
        }
    };
}

macro_rules! generated_entry_split_checked_case {
    ($name:ident, $mode:literal, $expected:literal, $reached:literal, $target:literal) => {
        #[test]
        fn $name() {
            if std::env::var_os(GENERATED_ENTRY_CAPSULE_MUTATION_CHILD).is_some() {
                in_generated_entry_stack_thread(
                    concat!("rt-parity-", stringify!($name), "-child"),
                    assert_generated_entry_capsule_mutation_child,
                );
                return;
            }
            let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
                .arg("--exact")
                .arg(stringify!($name))
                .arg("--nocapture")
                .env(GENERATED_ENTRY_CAPSULE_MUTATION_CHILD, $mode)
                .env_remove("RUST_MIN_STACK")
                .output()
                .expect("spawn isolated projection-control child");
            assert!(
                output.status.success(),
                "{}: mutation child failed\nstdout:\n{}\nstderr:\n{}",
                $mode,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                stderr.contains($expected),
                "{}: mutation missed intended arm; stderr:\n{}",
                $mode,
                stderr
            );
            assert!(
                stderr.contains($reached),
                "{}: mutation did not reach its selected semantic layer; stderr:\n{}",
                $mode,
                stderr
            );
            let restored = format!(
                "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_RESTORED_GREEN target={} mode={}",
                $target, $mode
            );
            assert!(
                stderr.contains(&restored),
                "{}: restored target did not report GREEN; stderr:\n{}",
                $mode,
                stderr
            );
        }
    };
}

#[derive(Clone, Copy)]
enum D1ControlSite {
    AppliedInitial,
    AppliedActive,
}

impl D1ControlSite {
    fn marker(self, control: &str) -> String {
        match self {
            Self::AppliedInitial => {
                format!("RT_ITREE_D1_CONTROL_APPLIED mode={control} frame=1 edge=initial")
            }
            Self::AppliedActive => {
                format!("RT_ITREE_D1_CONTROL_APPLIED mode={control} frame=1 edge=active")
            }
        }
    }
}

const D1_APPLIED_PREFIX: &str = "RT_ITREE_D1_CONTROL_APPLIED ";
const D1_SEALED_PREFIX: &str = "RT_ITREE_D1_CONTROL_SEALED ";
/// How often the outer settlement's tail is lowered. The arms of the inner
/// bracket's acquire join before it, so there is no copy per arm (was 16).
const D1_SETTLEMENT_TAILS: usize = 1;

// Promise class: transition sentinel. MEASURED: the complete D1 marker population
// in the child's complete settlement-delimited log. CLAIMED: only authenticated
// the checked read-route release accounts for the temporarily reached producers. THE GAP:
// these are compile-time producer events, not executed cross-engine semantics;
// the child's separate differential test guards denotation. The settlement
// forward edge retires this base-path footprint, not the ordinary D1 controls.
fn assert_d1_settlement_footprint(
    stderr: &str,
    mode: &str,
    control_marker: Option<&str>,
    recursor: Option<&str>,
) {
    use std::collections::BTreeMap;

    const CONSUMED_PREFIX: &str = "RT_BRACKET_SETTLEMENT_CONSUMED_TAIL ";
    const RECURSOR_PREFIX: &str = "RT_ITREE_D1_RECURSOR_APPLIED ";
    let authenticated = stderr.lines()
        .filter_map(|line| line.strip_prefix("RT_D1_AUTHENTICATED_SETTLEMENT_VIS="))
        .map(|value| value.parse::<u32>().expect("numeric checked read-release origin"))
        .collect::<Vec<_>>();
    assert_eq!(authenticated.len(), 1,
        "{mode}: the D1 child must authenticate one checked read release: {stderr}");
    let consumed = format!("RT_BRACKET_SETTLEMENT_CONSUMED_TAIL settlement=1 construct={}",
        authenticated[0]);
    let mut footprint = BTreeMap::<String, usize>::new();
    if let Some(recursor) = recursor {
        footprint.insert(format!("RT_ITREE_D1_RECURSOR_APPLIED mode={recursor} frame=1"), D1_SETTLEMENT_TAILS);
    }
    if let Some(marker) = control_marker {
        footprint.insert(marker.to_owned(), D1_SETTLEMENT_TAILS);
    }
    let mut segments = vec![BTreeMap::<String, usize>::new()];
    let mut actual_non_consumed = BTreeMap::<String, usize>::new();
    for line in stderr.lines().filter(|line| {
        line.starts_with(CONSUMED_PREFIX)
            || line.starts_with(RECURSOR_PREFIX)
            || line.starts_with(D1_APPLIED_PREFIX)
            || line.starts_with(D1_SEALED_PREFIX)
    }) {
        if line.starts_with(CONSUMED_PREFIX) {
            assert_eq!(line, consumed, "{mode}: unauthenticated D1 settlement");
            segments.push(BTreeMap::new());
        } else {
            *actual_non_consumed.entry(line.to_owned()).or_default() += 1;
        }
        *segments.last_mut().expect("segment zero exists")
            .entry(line.to_owned()).or_default() += 1;
    }
    // (a) Consumed count + authenticated construct; (b) every complete segment.
    assert_eq!(segments.len(), D1_SETTLEMENT_TAILS + 1,
        "{mode}: each settlement tail opens one segment");
    assert!(segments[0].is_empty(), "{mode}: segment zero is ordinary d26");
    let mut expected_segment = BTreeMap::from([(consumed, 1usize)]);
    for line in footprint.keys() {
        expected_segment.insert(line.clone(), 1);
    }
    for (index, segment) in segments.iter().enumerate().skip(1) {
        assert_eq!(*segment, expected_segment,
            "{mode}: complete segment {index} does not match its measured multiset");
    }
    // (c) Subtract the full measured counterfactual delta and pin the ordinary
    // D1 population at its d26 empty multiset, not just one marker's absence.
    for (line, count) in footprint {
        assert_eq!(actual_non_consumed.remove(&line), Some(count),
            "{mode}: the counterfactual footprint member changed: {line}");
    }
    assert!(actual_non_consumed.is_empty(),
        "{mode}: non-footprint producer events changed: {actual_non_consumed:?}");
}

macro_rules! d1_route_case {
    // `$specialized_tie`: None for the unspecialized write route; check its
    // marker population directly. Some(tie) for a
    // read route whose ordinary runtime producer is ELIMINATED by D3's static
    // forward edge (evt_2427xbynt1d2e). Retired for ordinary checked IH;
    // reachable only as the base-path footprint of a settlement-consumed tail
    // until the settlement forward-edge follow-up (evt_2jmz10nnvq3zd).
    // This transition sentinel checks exact authenticated sequence attribution
    // when the recursor producer is reached, while child parity guards denotation.
    ($name:ident, $mode:literal, $control:expr, $recursor:expr, $specialized_tie:expr) => {
        #[test]
        fn $name() {
            if std::env::var_os(D1_ROUTE_CONTROL_CHILD).is_some() {
                in_large_stack_thread(concat!("rt-parity-", stringify!($name), "-child"), assert_d1_route_control_child);
                return;
            }
            let mut child = std::process::Command::new(std::env::current_exe().expect("test binary"));
            child.arg("--exact").arg(stringify!($name)).arg("--nocapture")
                .env(D1_ROUTE_CONTROL_CHILD, $mode)
                .env_remove("KEN_RT_ITREE_D1_ROUTE_CONTROL")
                .env_remove("KEN_RT_ITREE_D1_RECURSOR_ROUTE")
                .env_remove("RUST_MIN_STACK");
            let control: Option<(&str, D1ControlSite)> = $control;
            let recursor: Option<&str> = $recursor;
            if let Some((control, _)) = control { child.env("KEN_RT_ITREE_D1_ROUTE_CONTROL", control); }
            if let Some(recursor) = recursor { child.env("KEN_RT_ITREE_D1_RECURSOR_ROUTE", recursor); }
            let output = child.output().expect("spawn isolated D1 control child");
            // Denotation: the child body's specialized-route native==interpreter parity
            // (or the trap-family for an unspecialized route) must pass.
            assert!(output.status.success(), "{} child failed\nstdout:\n{}\nstderr:\n{}", $mode, String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            let stderr = String::from_utf8_lossy(&output.stderr);
            let marker = control.map(|(control, site)| site.marker(control));
            let specialized_tie: Option<&str> = $specialized_tie;
            match specialized_tie {
                None => {
                    let markers: Vec<_> = stderr.lines().filter(|line| {
                        line.starts_with(D1_APPLIED_PREFIX) || line.starts_with(D1_SEALED_PREFIX)
                    }).collect();
                    // One emitted edge. A second copy stood in the `Vis` case
                    // of a match over a `Ret` just built, which is not lowered.
                    let expected: Vec<_> = marker.as_deref().into_iter().collect();
                    assert_eq!(markers, expected, "{}: route-control producer population changed", $mode);
                    if let Some(recursor) = recursor { assert!(stderr.contains(&format!("RT_ITREE_D1_RECURSOR_APPLIED mode={recursor}")), "{}: the recursor-route mutation did not reach its real producer: {}", $mode, stderr); }
                }
                Some(_tie) => {
                    assert_d1_settlement_footprint(&stderr, $mode, marker.as_deref(), recursor);
                }
            }
        }
    };
}

// KEEP -- still LIVE controls: these inject a detectable fault at the seam for
// populations that do NOT transit the read forward edge (the lookup dimension and
// the non-governed keys), so they still redden and retain their power.
generated_entry_case!(
    generated_entry_arrival_duplicate_lookup,
    GENERATED_ENTRY_ARRIVAL_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_arrival_mutation_child,
    "duplicate-lookup"
);
generated_entry_case!(
    generated_entry_arrival_skip_lookup,
    GENERATED_ENTRY_ARRIVAL_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_arrival_mutation_child,
    "skip-lookup"
);
generated_entry_case!(
    generated_entry_arrival_non_governed_through_governed,
    GENERATED_ENTRY_ARRIVAL_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_arrival_mutation_child,
    "non-governed-through-governed"
);
// RETIRED -- SUBSUMED, not deferred (Architect evt_5kpshvbx32gnr group-2(i) /
// evt_3zba50hydkpdb). The read's governed E now transits the forward edge, so
// these three governed-validation-dimension seam mutations went INERT on the read
// (verified in isolation: each "did not break the per-key equality"). Their power
// is UPGRADED, not lost -- the HS3 sealed closure discharges governed_validation
// as a total-match member (a skipped member is a COMPILE error; discharged exactly
// once), and it is asserted by checked_ih_generated_entry_admission_population_is_total:
//  - generated_entry_arrival_skip_validation  (governed_validation < raw_arrival)
//  - generated_entry_arrival_duplicate_validation (governed_validation > raw_arrival)
//      => both subsumed by the `raw_arrival == governed_validation` equality
//         (admission_population_is_total, the governed-branch assert) + the sealed
//         closure's exactly-once total-match discharge.
//  - generated_entry_arrival_governed_through_non_governed
//      => subsumed by the governed `ordinary_continuation == 0` assert + `raw_arrival
//         > 0` + the governed gate (aggregates.rs:7565-7577; a mis-route drops the
//         closeout => E's counters go 0 => the reach assert fails).
// The bidirectional tie is at admission_population_is_total's governed branch; a
// re-key of this seam power lives in the inc2 unified edge-control migration
// (RT-COMPOSED-RETURN-FORWARD-RET-EDGE / AC-EDGE-CONTROL-REKEY).

const GENERATED_ENTRY_ADMISSION_MUTATION_CHILD: &str =
    "KEN_RT_CHECKED_IH_GENERATED_ENTRY_ADMISSION_MUTATION_CHILD";

fn assert_generated_entry_admission_mutation_child() {
    use ken_runtime::CheckedIhGeneratedEntryAdmissionMutation as Mutation;

    let mode = std::env::var(GENERATED_ENTRY_ADMISSION_MUTATION_CHILD)
        .expect("generated-entry admission mutation child mode");
    let mutation = match mode.as_str() {
        "drop-governed" => Mutation::DropGoverned,
        "drop-non-governed" => Mutation::DropNonGoverned,
        "duplicate-governed" => Mutation::DuplicateGoverned,
        "duplicate-non-governed" => Mutation::DuplicateNonGoverned,
        "governed-to-non-governed" => Mutation::GovernedToNonGoverned,
        "non-governed-to-governed" => Mutation::NonGovernedToGoverned,
        "governed-key-collision" => Mutation::GovernedProjectedCollision,
        "non-governed-key-collision" => Mutation::NonGovernedProjectedCollision,
        other => panic!("unknown generated-entry admission mutation: {other}"),
    };
    let red = ken_runtime::with_checked_ih_generated_entry_admission_mutation(mutation, || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
        }))
    });
    assert!(
        red.is_err(),
        "{mode}: admission population mutation did not redden"
    );
    assert!(
        ken_runtime::checked_ih_generated_entry_admission_mutation_is_exact(),
        "{mode}: scoped admission mutation state did not restore"
    );
}

// **Promise class: durable invariant.** Intended planner extensions may grow
// P, but every row must still have one explicit, disjoint Governed/NonGoverned
// classification and governed call-key projection must remain functional.
//
// **MEASURED:** drop, duplicate, cross-variant reclassification, and projected
// collision mutations applied to the real admission population.
// **CLAIMED:** the six closed-partition laws reject both variants at their
// named planner-validation arms.
// **THE GAP:** the child asserts the exact error text for each arm, so an
// earlier unrelated rejection cannot masquerade as admission validation.
generated_entry_checked_case!(
    generated_entry_admission_drop_governed,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "drop-governed",
    "total generated-entry admission keys are not equal to the closed call population"
);
generated_entry_checked_case!(
    generated_entry_admission_drop_non_governed,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "drop-non-governed",
    "total generated-entry admission keys are not equal to the closed call population"
);
generated_entry_checked_case!(
    generated_entry_admission_duplicate_governed,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "duplicate-governed",
    "one Governed generated-entry admission key was inserted twice"
);
generated_entry_checked_case!(
    generated_entry_admission_duplicate_non_governed,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "duplicate-non-governed",
    "one NonGoverned generated-entry admission key was inserted twice"
);
generated_entry_checked_case!(
    generated_entry_admission_governed_to_non_governed,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "governed-to-non-governed",
    "governed generated-entry admission keys are not equal to the projected governed set"
);
generated_entry_checked_case!(
    generated_entry_admission_non_governed_to_governed,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "non-governed-to-governed",
    "governed generated-entry admission keys are not equal to the projected governed set"
);
generated_entry_checked_case!(
    generated_entry_admission_governed_key_collision,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "governed-key-collision",
    "two governed coordinates project one call key to different typed projections"
);
generated_entry_checked_case!(
    generated_entry_admission_non_governed_key_collision,
    GENERATED_ENTRY_ADMISSION_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_admission_mutation_child,
    "non-governed-key-collision",
    "one NonGoverned generated-entry admission key was inserted twice or overlapped Governed"
);

const GENERATED_ENTRY_MUTATION_CHILD: &str = "KEN_RT_CHECKED_IH_GENERATED_ENTRY_MUTATION_CHILD";

fn assert_generated_entry_mutation_child() {
    use ken_runtime::CheckedIhGeneratedEntryConfluenceMutation as Mutation;

    let mode =
        std::env::var(GENERATED_ENTRY_MUTATION_CHILD).expect("generated-entry mutation child mode");
    let mutation = match mode.as_str() {
        "context-key" => Mutation::ContextOnlyKey,
        "identity-key" => Mutation::SourceIdentityInKey,
        "projection-key" => Mutation::ProjectionInKey,
        "destination-owner" => Mutation::DestinationOwner,
        "destination-body" => Mutation::DestinationBody,
        "binding-frame" => Mutation::BindingFrame,
        "binding-position" => Mutation::BindingPosition,
        "locator-invocation" => Mutation::LocatorInvocation,
        "locator-callee" => Mutation::LocatorCallee,
        "locator-domain" => Mutation::LocatorDomain,
        "locator-index" => Mutation::LocatorIndex,
        "fresh-active-frame" => Mutation::FreshActiveFrame,
        "fresh-ret-body" => Mutation::FreshRetBody,
        "fresh-constructor-role" => Mutation::FreshConstructorRole,
        "fresh-constructor-coordinate" => Mutation::FreshConstructorCoordinate,
        "fresh-closure-record" => Mutation::FreshClosureRecord,
        "fresh-closure-origin" => Mutation::FreshClosureOrigin,
        "fresh-closure-body" => Mutation::FreshClosureBody,
        "fresh-closure-parameters" => Mutation::FreshClosureParameterCount,
        "fresh-capture-ordinal" => Mutation::FreshCaptureOrdinal,
        "fresh-capture-occurrence" => Mutation::FreshCaptureOccurrence,
        "fresh-body-reads" => Mutation::FreshBodyReadMembership,
        "route-removal" => Mutation::RouteRemoval,
        "route-duplication" => Mutation::RouteDuplication,
        "route-cross-variant" => Mutation::RouteCrossVariant,
        "route-wrong-active-frame" => Mutation::RouteWrongActiveFrame,
        "route-wrong-selected-case" => Mutation::RouteWrongSelectedCase,
        "route-wrong-direct-edge" => Mutation::RouteWrongDirectEdge,
        "route-wrong-ret-input-body" => Mutation::RouteWrongRetInputBody,
        "route-wrong-ret-input-binder" => Mutation::RouteWrongRetInputBinder,
        "route-wrong-governed-key" => Mutation::RouteWrongGovernedKey,
        "route-wrong-delivery" => Mutation::RouteWrongDelivery,
        "route-reversed" => Mutation::RouteReversed,
        "route-disagreement" => Mutation::RouteDisagreement,
        "tail-member-source" => Mutation::TailMemberSource,
        "tail-member-ret-body" => Mutation::TailMemberRetBody,
        "tail-member-capture-ordinal" => Mutation::TailMemberCaptureOrdinal,
        "remove-member" => Mutation::RemoveFirstMember,
        "duplicate-member" => Mutation::DuplicateFirstMember,
        "filter-member" => Mutation::FilterCollidingMember,
        other => panic!("unknown generated-entry mutation: {other}"),
    };
    let red = ken_runtime::with_checked_ih_generated_entry_confluence_mutation(mutation, || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
        }))
    });
    assert!(red.is_err(), "{mode}: mutation did not redden");
    assert!(
        ken_runtime::checked_ih_generated_entry_confluence_mutation_is_exact(),
        "{mode}: scoped mutation state did not restore"
    );
}

// **Promise class: durable invariant.** Every quotient-key weakening,
// projection disagreement, route corruption, and set-membership corruption
// must reject before a certificate can be published.
//
// **MEASURED:** each population-side mutation changes one real route relation,
// membership operation, declared-body transport selector, or legal neighboring
// case/frame/binder/key and reaches its named planner refusal.
// **CLAIMED:** the governed projection carries exactly one directed route; its
// Direct arm preserves the body-refined transport, and its Tail arm composes
// source, selected case, active frame, and producer-result-direct Ret sink.
// **THE GAP:** both same-variant positives live in
// `checked_ih_generated_entry_confluence_reaches_exact_capsules`; these
// mutation children establish rejection, not positive reach. Neighboring
// bodies, frames, binders, and keys are drawn from validated planner rows.
generated_entry_checked_case!(
    generated_entry_confluence_context_key,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "context-key",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_identity_key,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "identity-key",
    "not equal as sets"
);
generated_entry_checked_case!(
    generated_entry_confluence_projection_key,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "projection-key",
    "not equal as sets"
);
generated_entry_checked_case!(
    generated_entry_confluence_destination_owner,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "destination-owner",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_destination_body,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "destination-body",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_binding_frame,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "binding-frame",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_binding_position,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "binding-position",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_locator_invocation,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "locator-invocation",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_locator_callee,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "locator-callee",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_locator_domain,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "locator-domain",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_locator_index,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "locator-index",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_active_frame,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-active-frame",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_ret_body,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-ret-body",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_constructor_role,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-constructor-role",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_constructor_coordinate,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-constructor-coordinate",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_closure_record,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-closure-record",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_closure_origin,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-closure-origin",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_closure_body,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-closure-body",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_closure_parameters,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-closure-parameters",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_capture_ordinal,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-capture-ordinal",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_capture_occurrence,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-capture-occurrence",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_fresh_body_reads,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "fresh-body-reads",
    "disagree on their typed consumer projection"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_removal,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-removal",
    "governed fresh-result route population is absent"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_duplication,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-duplication",
    "governed fresh-result route population is ambiguous"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_cross_variant,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-cross-variant",
    "route variant contradicts its exact direct-transport partition"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_active_frame,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-active-frame",
    "route active frame is not the exact governed frame"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_selected_case,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-selected-case",
    "disconnected from its selected recursive case"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_direct_edge,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-direct-edge",
    "direct fresh-result route's declared recursive-unit body has no exact typed invocation transport"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_ret_input_body,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-ret-input-body",
    "route does not name the exact Ret-input body"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_ret_input_binder,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-ret-input-binder",
    "route does not name the exact logical Ret-input binder"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_governed_key,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-governed-key",
    "route does not name its governed call key"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_wrong_delivery,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-wrong-delivery",
    "does not deliver the selected producer result directly"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_reversed,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-reversed",
    "reverses the governed source and Ret-input sink"
);
generated_entry_checked_case!(
    generated_entry_confluence_route_disagreement,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "route-disagreement",
    "disagree on their typed consumer projection"
);
// Promise class: durable invariant. These three producer-member mutations
// change stored Tail facts after the class-common entry is formed, while the
// independent canonical-transport derivation is unchanged. The exact refusal
// proves a member cannot borrow another source, Ret body, or capture ordinal.
// MEASURED: each field's own mutation reaches the post-selection derivation
// check. CLAIMED: source-specific Tail coordinates remain selected-member
// authority. THE GAP: these are rejection controls, not parity for the
// marker-bearing Ret-body cases, which remain ignored above.
generated_entry_checked_case!(
    generated_entry_confluence_tail_member_source,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "tail-member-source",
    "a member's Tail plan disagrees with its transport's own derivation"
);
generated_entry_checked_case!(
    generated_entry_confluence_tail_member_ret_body,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "tail-member-ret-body",
    "a member's Tail plan disagrees with its transport's own derivation"
);
generated_entry_checked_case!(
    generated_entry_confluence_tail_member_capture_ordinal,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "tail-member-capture-ordinal",
    "a member's Tail plan disagrees with its transport's own derivation"
);
generated_entry_checked_case!(
    generated_entry_confluence_remove_member,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "remove-member",
    "not equal as sets"
);
generated_entry_checked_case!(
    generated_entry_confluence_duplicate_member,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "duplicate-member",
    "inserted twice"
);
generated_entry_checked_case!(
    generated_entry_confluence_filter_member,
    GENERATED_ENTRY_MUTATION_CHILD,
    in_generated_entry_stack_thread,
    assert_generated_entry_mutation_child,
    "filter-member",
    "not equal as sets"
);

const GENERATED_ENTRY_CAPSULE_MUTATION_CHILD: &str =
    "KEN_RT_CHECKED_IH_GENERATED_ENTRY_CAPSULE_MUTATION_CHILD";

fn assert_generated_entry_capsule_mutation_child() {
    use ken_runtime::CheckedIhGeneratedEntryCapsuleMutation as Mutation;
    let mode = std::env::var(GENERATED_ENTRY_CAPSULE_MUTATION_CHILD)
        .expect("generated-entry capsule mutation child mode");
    let mutation = match mode.as_str() {
        "outer-carried" => Mutation::OuterCarried,
        "specialized-sibling" => Mutation::SpecializedSibling,
        "static-worker" => Mutation::StaticWorker,
        "wrong-frame" => Mutation::WrongFrame,
        "wrong-slot" => Mutation::WrongSlot,
        "wrong-invocation" => Mutation::WrongInvocation,
        "non-carried-residual" => Mutation::NonCarriedResidual,
        "provenance-index" => Mutation::ProvenanceIndex,
        "wrong-destination-owner" => Mutation::WrongDestinationOwner,
        "wrong-destination-body" => Mutation::WrongDestinationBody,
        "wrong-binding" => Mutation::WrongBinding,
        "wrong-locator-invocation" => Mutation::WrongLocatorInvocation,
        "wrong-locator-callee" => Mutation::WrongLocatorCallee,
        "wrong-locator-domain" => Mutation::WrongLocatorDomain,
        "wrong-locator-index" => Mutation::WrongLocatorIndex,
        "retained-access-wrong-destination-owner" => Mutation::RetainedAccessWrongDestinationOwner,
        "retained-access-wrong-destination-body" => Mutation::RetainedAccessWrongDestinationBody,
        "retained-access-wrong-binding" => Mutation::RetainedAccessWrongBinding,
        "retained-access-wrong-locator-invocation" => {
            Mutation::RetainedAccessWrongLocatorInvocation
        }
        "retained-access-wrong-locator-callee" => Mutation::RetainedAccessWrongLocatorCallee,
        "retained-access-wrong-locator-domain" => Mutation::RetainedAccessWrongLocatorDomain,
        "retained-access-wrong-locator-index" => Mutation::RetainedAccessWrongLocatorIndex,
        other => panic!("unknown generated-entry capsule mutation: {other}"),
    };
    let direct_control = matches!(
        mutation,
        Mutation::WrongDestinationOwner
            | Mutation::WrongDestinationBody
            | Mutation::WrongBinding
            | Mutation::WrongLocatorInvocation
            | Mutation::WrongLocatorCallee
            | Mutation::WrongLocatorDomain
            | Mutation::WrongLocatorIndex
    );
    let retained_access_control = matches!(
        mutation,
        Mutation::RetainedAccessWrongDestinationOwner
            | Mutation::RetainedAccessWrongDestinationBody
            | Mutation::RetainedAccessWrongBinding
            | Mutation::RetainedAccessWrongLocatorInvocation
            | Mutation::RetainedAccessWrongLocatorCallee
            | Mutation::RetainedAccessWrongLocatorDomain
            | Mutation::RetainedAccessWrongLocatorIndex
    );
    let (target, stage) = if direct_control {
        ("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
    } else {
        ("fs-read-at-offset-single", "rt_read_offset_stage")
    };
    let red = ken_runtime::with_checked_ih_generated_entry_capsule_mutation(mutation, || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| differential(target, stage)))
    });
    assert!(red.is_err(), "{mode}: capsule mutation did not redden");
    assert!(
        ken_runtime::checked_ih_generated_entry_capsule_mutation_is_exact(),
        "{mode}: scoped capsule mutation state did not restore"
    );
    if direct_control || retained_access_control {
        differential(target, stage);
        let target = if direct_control { "write" } else { "read" };
        eprintln!(
            "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_RESTORED_GREEN \
             target={target} mode={mode}"
        );
    }
}

// The planner's BufferAllocate route refusal when neither materialization
// authority selects the performing owner. The source ordinal is not an oracle.
const MATERIALIZATION_SUPPRESSED_RELAY_REFUSAL: &str =
    "relay: forwarded host op BufferAllocate from source StaticOriginId(";
const EXECUTE_THEN_RESUME_REKEY_CHILD: &str = "KEN_RT_EXECUTE_THEN_RESUME_REKEY_CHILD";

// Build only: suppressing ETR can leave a mixed response-owner plane that
// refuses during native execution. That raw terminal is not an oracle here.
fn build_write_stage_for_materialization_control() -> Result<
    ken_elaborator::compiler_driver::NativeProgramBuildOutput,
    ken_elaborator::compiler_driver::NativeProgramBuildError,
> {
    let root = output_dir("fs-write-at-offset-single");
    std::fs::write(root.path().join("source"), b"ab").unwrap();
    let source = parity_source("rt_write_writable_beside_a_bracket_stage");
    ken_cli::build_native_program_with_roots(
        &source,
        ken_cli::SourceFormat::Ken,
        &checked_catalog_roots(),
        "rt_parity_fs_write_at_offset_single",
        root.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
}

fn assert_execute_then_resume_rekey_child() {
    use ken_runtime::StaticResponseOwnerBodyMutation as OwnerMutation;

    let mode = std::env::var(EXECUTE_THEN_RESUME_REKEY_CHILD)
        .expect("execute-then-resume rekey child mode");
    if mode == "outer-carried" {
        let (((built, residual_counters), diagnostics), sequence) =
            ken_runtime::with_settlement_footprint_sequence(|| {
                ken_runtime::with_static_response_feasibility_diagnostics(|| {
                    ken_runtime::with_residual_lowering_counters(|| {
                        ken_runtime::with_suppressed_execute_then_resume_response(
                            build_write_stage_for_materialization_control,
                        )
                    })
                })
            });
        built.expect("ETR-only suppression still lowers the residual");
        assert_eq!(diagnostics.len(), 1, "one write response plan authenticates the Tail");
        use ken_runtime::SettlementFootprintEvent as Event;
        use std::collections::BTreeMap;
        let authenticated = &diagnostics[0].bracket_settlement_vis_origins;
        if std::env::var_os("RT_FOOTPRINT_DETERMINISM").is_some() {
            eprintln!("RT_SETTLEMENT_FOOTPRINT_SEQUENCE {sequence:?}");
        }
        let checked_release = diagnostics[0].bracket_response_rows.iter()
            .filter(|row| row.operation == "ResourceRelease"
                && row.k_identity.contains("emission_owner: Predeclared("))
            .map(|row| row.vis_origin)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(checked_release.len(), 2, "two checked predeclared releases: the one that \
            owns the capsule Tail, and that of the bracket in the other arm of the choice");
        let consumed = sequence.iter().filter_map(|event| match event {
            Event::Consumed { construct, .. } => Some(*construct),
            _ => None,
        }).collect::<Vec<_>>();
        let [consumed_origin] = consumed[..] else {
            panic!("one capsule Tail is consumed: {consumed:?}")
        };
        assert!(checked_release.contains(&consumed_origin),
            "a checked predeclared release owns the capsule Tail");
        assert!(authenticated.contains(&consumed_origin),
            "the checked release must belong to an authenticated bracket");
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        enum Role { Consumed, Arrival(usize), Route(usize) }
        let mut arrival_sources = BTreeMap::<u32, usize>::new();
        let mut route_sources = BTreeMap::<u32, usize>::new();
        let mut segments = vec![BTreeMap::<Role, usize>::new()];
        let mut non_consumed = BTreeMap::<Role, usize>::new();
        let mut arrivals = 0;
        for &event in &sequence {
            let role = match event {
                Event::Consumed { settlement: 2, construct } if construct == consumed_origin => {
                    segments.push(BTreeMap::new());
                    Role::Consumed
                }
                Event::ResidualArrival { origin } => {
                    let next = arrival_sources.len();
                    let name = *arrival_sources.entry(origin).or_insert(next);
                    arrivals += 1;
                    Role::Arrival(name)
                }
                Event::Route1 { origin, route1: true } => {
                    let next = route_sources.len();
                    Role::Route(*route_sources.entry(origin).or_insert(next))
                }
                _ => panic!("unclassified capsule Tail event: {event:?}"),
            };
            if role != Role::Consumed {
                *non_consumed.entry(role).or_default() += 1;
            }
            *segments.last_mut().expect("segment zero exists").entry(role).or_default() += 1;
        }
        assert_eq!(arrival_sources.len(), 3, "three distinct constructor sites produce arrivals");
        assert_eq!(route_sources.len(), 5, "five distinct checked source sites produce routes");
        assert!(arrival_sources.keys().all(|origin| *origin != consumed_origin
            && !route_sources.contains_key(origin)),
            "residual, route and settled sources remain distinct");
        assert!(!route_sources.contains_key(&consumed_origin));
        // Promise class: transition sentinel. MEASURED: the complete source-
        // lowering sequence canonicalized by first appearance only for residual
        // and route node ordinals.
        // CLAIMED: the consumed Tail matches an
        // independently checked release; the other sources preserve alias
        // relationships, segment multisets and the ordinary remainder.
        // THE GAP: a consistent source-origin substitution preserving all
        // aliases is not discriminated; runtime behavior is tested separately.
        // LIFECYCLE: when an intended lowering change moves or removes events,
        // remeasure against the ordinary control, and compare the set of
        // distinct events: a source that is gone is not a copy that is gone.
        // The arms of an acquire join before what follows the bracket, so the
        // Tail and the sources around it are lowered once where they were
        // lowered seven times. The distinct events did not change. The second
        // copies of Arrival(2) and Route(3) stood in the `Vis` case of a match
        // over a `Ret` just built, which is not lowered. Again no distinct
        // event is gone: three arrival sources and the four route sources of
        // that time.
        // A fifth route source came with LANG-NATIVE-ARGUMENT-EVALUATED-ONCE:
        // `offset + 1` is bound once, and the search for the recursive unit
        // body ends at that `let`, where it used to reach the `Vis` behind it.
        // The other events kept their partners one by one.
        // RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP: the program is now the one with
        // the read beside a bracket. What follows its choice is lowered for each
        // arm, so Route(0) and Route(1) come twice as often. The arrival that stood
        // before the capsule Tail comes last, in the arm that opens the bracket.
        assert_eq!(segments.len(), 2, "one authenticated capsule Tail consumption");
        assert_eq!(segments[0], BTreeMap::from([
            (Role::Route(0), 4), (Role::Route(1), 2), (Role::Route(2), 1),
        ]), "what is lowered before the capsule Tail changed");
        assert_eq!(segments[1], BTreeMap::from([
            (Role::Consumed, 1), (Role::Arrival(0), 1), (Role::Route(3), 1),
            (Role::Arrival(1), 1), (Role::Route(4), 1), (Role::Arrival(2), 1),
        ]), "the capsule Tail's segment changed from its full measured multiset");
        // F is the whole measured counterfactual delta, not only site A.
        for footprint in [Role::Arrival(0), Role::Route(3)] {
            assert_eq!(non_consumed.remove(&footprint), Some(1),
                "capsule measured footprint member changed: {footprint:?}");
        }
        let ordinary = BTreeMap::from([
            (Role::Arrival(1), 1), (Role::Arrival(2), 1),
            (Role::Route(0), 4), (Role::Route(1), 2), (Role::Route(2), 1),
            (Role::Route(4), 1),
        ]);
        assert_eq!(non_consumed, ordinary,
            "all non-footprint capsule entries must equal the complete ordinary population");
        let ordinary_site_a = non_consumed.iter().filter_map(|(event, count)| {
            if let Role::Arrival(origin) = event { Some((*origin, *count)) }
            else { None }
        }).collect::<BTreeMap<_, _>>();
        assert_eq!(ordinary_site_a, BTreeMap::from([(1, 1), (2, 1)]),
            "ordinary site-A arrivals must independently reproduce the control");
        eprintln!("RT_RESIDUAL_LOWERING_COUNTERS {residual_counters:?}");
        assert_eq!(arrivals, residual_counters.site_a_none_arrivals,
            "the sequence must include every counter arrival");
        assert!(
            ken_runtime::suppressed_execute_then_resume_response_is_exact(),
            "materialization suppression did not restore"
        );
    } else {
        let mutation = match mode.as_str() {
            "specialized-sibling" => OwnerMutation::SubstituteContextZero,
            "static-worker" => OwnerMutation::CallRawWorker,
            "wrong-frame" => OwnerMutation::OmitKCall,
            "wrong-slot" => OwnerMutation::RawHostResultEscape,
            "wrong-invocation" => OwnerMutation::CallAfterAnswerCollapse,
            "non-carried-residual" => OwnerMutation::BypassTrapBeforeResult,
            "provenance-index" => OwnerMutation::VaryRet,
            other => panic!("unknown execute-then-resume rekey mode: {other}"),
        };
        let (red, applications) =
            ken_runtime::with_static_response_owner_body_mutation(mutation, || {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
                }))
            });
        assert_eq!(applications, 1, "{mode}: mutation did not reach one owner");
        assert!(
            red.is_err(),
            "{mode}: malformed response edge compiled and ran"
        );
        assert!(
            ken_runtime::static_response_owner_body_mutation_is_exact(),
            "{mode}: response-owner mutation did not restore"
        );
    }
    eprintln!("RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode={mode}");
}

// **Promise class: durable invariant.** The D2 post-selection authority must
// refuse any selected Tail entry whose published sanitized access projection
// differs from its retained confluence projection.
//
// **MEASURED:** each control mutates one named projection field only on the
// semantic Tail route population, observes the exact mutated entry selected by
// the real read fixture, asserts the retained whole-projection refusal, and
// reruns the same unmutated read target GREEN.
// **CLAIMED:** no `(C,I,E,S)` authority forms from a Tail certificate whose E
// access projection disagrees with its retained confluence class.
// **THE GAP:** the paired Direct/write controls below independently prove the
// older terminal consumer-boundary checks; neither layer borrows the other's
// refusal.

generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_destination_owner_disagreement,
    "retained-access-wrong-destination-owner",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=DestinationOwner direct_applied=false tail_applied=true",
    "read"
);
generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_destination_body_disagreement,
    "retained-access-wrong-destination-body",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=DestinationBody direct_applied=false tail_applied=true",
    "read"
);
generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_binding_disagreement,
    "retained-access-wrong-binding",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=BindingFrame direct_applied=false tail_applied=true",
    "read"
);
generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_locator_invocation_disagreement,
    "retained-access-wrong-locator-invocation",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=LocatorInvocation direct_applied=false tail_applied=true",
    "read"
);
generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_locator_callee_disagreement,
    "retained-access-wrong-locator-callee",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=LocatorCallee direct_applied=false tail_applied=true",
    "read"
);
generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_locator_domain_disagreement,
    "retained-access-wrong-locator-domain",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=LocatorDomain direct_applied=false tail_applied=true",
    "read"
);
generated_entry_split_checked_case!(
    generated_entry_forward_ret_access_locator_index_disagreement,
    "retained-access-wrong-locator-index",
    "the retained forward Ret confluence projection disagrees with the published access projection",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_SELECTED layer=Tail mutation=LocatorIndex direct_applied=false tail_applied=true",
    "read"
);

// **Promise class: durable invariant.** Only the exact computational-recursor
// capsule satisfying every governed fact may pass the pre-dispatch guard; each
// independently varied sibling/fact must reject at its named arm.
//
// **MEASURED:** the seven published-projection controls select only the
// GovernedDirect route population on the real write fixture, observe both
// mutation application and entry into terminal validation, assert that
// consumer's exact refusal, and rerun the same unmutated write target GREEN.
// The remaining capsule controls mutate the real forwarding value consumed by
// their named guard on the read fixture.
// **CLAIMED:** every terminal projection conjunct, including locator domain
// and index, is independently load-bearing at the consumer seat.
// **THE GAP:** the Tail/read controls above separately prove retained D2
// access/confluence equality and prove that these Direct controls mutate zero
// Tail projections.
// AC-EDGE-CONTROL-REKEY complete. The old read-capsule value source is no
// longer on the executed route, so each historical dimension is transferred to
// one independently mutated fact of the execute-then-resume response edge:
// materialization, exact K context, no raw-worker substitution, exactly-one K,
// K-Result identity, tail order, Trap-before-Result, and exact Ret identity.
// Outer-carried ETR-only suppression is a build-only residual transition
// sentinel. It no longer asserts the retired pre-effect runtime relay trap:
// the exact-edge planner refusal requires suppressing relay promotion too.
//
// MEASURED: outer-carried compiles and records three residual arrivals; the
// other modes mutate finished response-owner instruction/value relations and
// the unchanged write fixture turns red. CLAIMED: the unified response edge
// retains those independently varied dimensions of mutation power. THE GAP:
// the positive write pair and owner-body exact-error controls separately pin
// denotation and the specific verifier arms; the outer-carried count is only
// a labelled transition sentinel, not proof of native runtime parity.
generated_entry_checked_case!(
    generated_entry_capsule_outer_carried,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "outer-carried",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=outer-carried"
);
generated_entry_checked_case!(
    generated_entry_capsule_specialized_sibling,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "specialized-sibling",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=specialized-sibling"
);
generated_entry_checked_case!(
    generated_entry_capsule_static_worker,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "static-worker",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=static-worker"
);
generated_entry_checked_case!(
    generated_entry_capsule_wrong_frame,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "wrong-frame",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=wrong-frame"
);
generated_entry_checked_case!(
    generated_entry_capsule_wrong_slot,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "wrong-slot",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=wrong-slot"
);
generated_entry_checked_case!(
    generated_entry_capsule_wrong_invocation,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "wrong-invocation",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=wrong-invocation"
);
generated_entry_checked_case!(
    generated_entry_capsule_non_carried_residual,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "non-carried-residual",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=non-carried-residual"
);
generated_entry_checked_case!(
    generated_entry_capsule_provenance_index,
    EXECUTE_THEN_RESUME_REKEY_CHILD,
    in_generated_entry_stack_thread,
    assert_execute_then_resume_rekey_child,
    "provenance-index",
    "RT_EXECUTE_THEN_RESUME_REKEY_APPLIED mode=provenance-index"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_destination_owner,
    "wrong-destination-owner",
    "a governed generated-entry projection disagrees with its current function, binding, or call coordinate",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=DestinationOwner direct_applied=true tail_applied=false",
    "write"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_destination_body,
    "wrong-destination-body",
    "a governed generated-entry projection disagrees with its current function, binding, or call coordinate",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=DestinationBody direct_applied=true tail_applied=false",
    "write"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_binding,
    "wrong-binding",
    "a governed generated-entry projection disagrees with its current function, binding, or call coordinate",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=BindingFrame direct_applied=true tail_applied=false",
    "write"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_locator_invocation,
    "wrong-locator-invocation",
    "a governed generated-entry projection disagrees with its current function, binding, or call coordinate",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=LocatorInvocation direct_applied=true tail_applied=false",
    "write"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_locator_callee,
    "wrong-locator-callee",
    "a governed generated-entry projection disagrees with its current function, binding, or call coordinate",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=LocatorCallee direct_applied=true tail_applied=false",
    "write"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_locator_domain,
    "wrong-locator-domain",
    "the governed immediate K locator has the wrong domain or is outside the current environment",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=LocatorDomain direct_applied=true tail_applied=false",
    "write"
);
generated_entry_split_checked_case!(
    generated_entry_capsule_wrong_locator_index,
    "wrong-locator-index",
    "the governed immediate K locator has the wrong domain or is outside the current environment",
    "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_VALIDATION layer=Direct mutation=LocatorIndex direct_applied=true tail_applied=false",
    "write"
);

/// **Promise class: durable invariant.** Dense numbering may move, but planner
/// iteration and context-interning order must not change class/member/caller
/// association or the product observation.
#[test]
fn checked_ih_generated_entry_confluence_is_interning_and_inheritance_order_independent() {
    in_generated_entry_stack_thread("rt-parity-generated-entry-permute", || {
        let (exact_result, exact) =
            ken_runtime::with_checked_ih_generated_entry_observations(|| {
                differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
            });
        let (permuted_result, permuted) =
            ken_runtime::with_checked_ih_generated_entry_confluence_mutation(
                ken_runtime::CheckedIhGeneratedEntryConfluenceMutation::PermuteInheritanceOrder,
                || {
                    ken_runtime::with_checked_ih_generated_entry_observations(|| {
                        differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
                    })
                },
            );
        let (context_result, context_permuted) =
            ken_runtime::with_checked_ih_generated_entry_confluence_mutation(
                ken_runtime::CheckedIhGeneratedEntryConfluenceMutation::PermuteContextInterningOrder,
                || {
                    ken_runtime::with_checked_ih_generated_entry_observations(|| {
                        differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
                    })
                },
            );
        assert_eq!(exact, permuted, "association must not depend on row order");
        let normalize = |mut rows: Vec<ken_runtime::CheckedIhGeneratedEntryObservation>| {
            for row in &mut rows {
                row.context = 0;
            }
            rows.sort_by_key(|row| {
                (
                    row.enclosing_specialization,
                    row.worker_body_origin,
                    row.binding_frame_origin,
                    row.invocation_origin,
                    row.call_origin,
                    row.callee_origin,
                )
            });
            rows
        };
        assert_eq!(
            normalize(exact.clone()),
            normalize(context_permuted),
            "dense context numbering may move, but key/member/caller association must not"
        );
        assert_eq!(
            exact_result.native.effect_trace,
            permuted_result.native.effect_trace
        );
        assert_eq!(
            exact_result.native.effect_trace,
            context_result.native.effect_trace
        );
        assert_eq!(
            exact_result.native.terminal_error,
            permuted_result.native.terminal_error
        );
        assert_eq!(
            exact_result.native.terminal_error,
            context_result.native.terminal_error
        );
        assert!(ken_runtime::checked_ih_generated_entry_confluence_mutation_is_exact());
    });
}

/// **Promise class: durable invariant.** Dense semantic-plane numbering and
/// per-function copies may move, but each fixed fixture retains a non-degenerate
/// semantic sink cardinality, ordered frame-to-Ret relationships, and per-entry
/// uniqueness.
///
/// **MEASURED:** every strict-`Ret` block created while compiling the two fixed
/// products installs one compiler-only sink and completes one exact lookup.
/// **CLAIMED:** D1 covers the real carried strict-`Ret` population and each
/// emitted function's active stack entry owns one sink.
/// **THE GAP:** the fixed products instantiate multiple frames independently;
/// the mutation controls below vary the installation and lookup operations at
/// the production block-creation seam.
#[test]
fn composed_return_ret_sink_population_is_unique() {
    in_large_stack_thread("rt-parity-composed-return-ret-sink-population", || {
        let compile = |case: &str, entry: &str, label: &str| {
            let source = parity_source(entry);
            let root = output_dir(&format!("composed-return-ret-sink-{label}"));
            let (((artifact, plan_rows), diagnostics), observations, applications) =
                ken_runtime::with_composed_return_ret_sink_mutation(
                    ken_runtime::ComposedReturnRetSinkMutation::Exact,
                    || {
                        ken_runtime::with_static_response_feasibility_diagnostics(|| {
                            ken_runtime::with_checked_ih_generated_entry_observations(|| {
                                ken_cli::build_native_program_with_roots(
                                    &source,
                                    ken_cli::SourceFormat::Ken,
                                    &checked_catalog_roots(),
                                    &format!("rt_parity_composed_return_ret_sink_{label}"),
                                    root.path(),
                                    ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                                )
                            })
                        })
                    },
                );
            artifact.expect("the exact D1 sink population compiles");
            assert_eq!(
                applications,
                observations.len(),
                "{case}: every reached strict-Ret seam installs one sink"
            );
            assert!(
                observations.len() > 1,
                "{case}: the fixture must instantiate more than one sink: {observations:#?}"
            );
            (observations, plan_rows, diagnostics)
        };

        let read = compile("fs-read-at-offset-single", "rt_read_offset_beside_a_bracket_stage", "read");
        let write = compile(
            "fs-write-at-offset-single",
            "rt_write_writable_beside_a_bracket_stage",
            "write",
        );
        // The fixture's sink population is local to its checked read/write
        // source, not to the size of the shared prelude. The settled member is
        // keyed through the separate bracket-response operation plane.
        for (label, (observations, plan_rows, diagnostics), expected_count) in [
            ("read", read, 6usize), ("write", write, 8usize),
        ] {
            let checked_releases = diagnostics.iter()
                .flat_map(|plan| plan.bracket_response_rows.iter())
                .filter(|row| row.operation == "ResourceRelease")
                .map(|row| row.vis_origin)
                .collect::<std::collections::BTreeSet<_>>();
            let settled = plan_rows.iter()
                .flat_map(|row| row.forward_ret_coordinates.iter())
                .filter(|coordinate| checked_releases.contains(
                    &forward_ret_source_construct(&coordinate.source_call_identity)))
                .collect::<Vec<_>>();
            assert_eq!(settled.len(), 1,
                "{label}: one checked release must own the settled Ret sink");
            let coordinate = settled[0];
            let vis = forward_ret_source_construct(&coordinate.source_call_identity);
            assert!(diagnostics.iter().any(|plan|
                plan.bracket_settlement_vis_origins.contains(&vis)),
                "{label}: the checked release was not authenticated");
            let entry_frame = coordinate.entry_binding
                .split_once("frame_origin: StaticOriginId(")
                .and_then(|(_, tail)| tail.split_once(')'))
                .map(|(number, _)| number.parse::<u32>().expect("numeric entry-frame origin"))
                .expect("checked source coordinate carries its entry frame");
            let settled_sinks = diagnostics.iter()
                .flat_map(|plan| plan.bracket_response_rows.iter())
                .filter(|source| source.operation == "ResourceRelease"
                    && source.k_identity.contains("emission_owner: Specialization("))
                .filter(|source| observations.iter().any(|sink|
                    parse_static_origin_id(&sink.active_frame_origin) == entry_frame
                        && parse_static_origin_id(&sink.ret_case_body_origin)
                            == source.vis_origin))
                .collect::<Vec<_>>();
            assert_eq!(settled_sinks.len(), 1,
                "{label}: the checked release and independently emitted sink must meet at the selected entry frame");
            let semantic_coordinates = observations
                .iter()
                .map(|row| {
                    (
                        parse_static_origin_id(&row.active_frame_origin),
                        parse_static_origin_id(&row.ret_case_body_origin),
                        row.ret_input_field_position,
                    )
                })
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(semantic_coordinates.len(), expected_count,
                "{label}: the checked fixture's ordinary and settled Ret sink count changed");
            let expected_semantic_count = expected_count;
            assert!(
                semantic_coordinates
                    .iter()
                    .all(|(active_frame, ret_body, field)| active_frame < ret_body && *field == 0),
                "{label}: each sink must flow from its active frame to a later Ret body field zero"
            );
            assert_eq!(
                semantic_coordinates
                    .iter()
                    .map(|(active_frame, _, _)| *active_frame)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                expected_semantic_count,
                "{label}: active frames must remain distinct"
            );
            assert_eq!(
                semantic_coordinates
                    .iter()
                    .map(|(_, ret_body, _)| *ret_body)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                expected_semantic_count,
                "{label}: Ret bodies must remain distinct"
            );
            let function_local_keys = observations
                .iter()
                .map(|row| {
                    (
                        row.defining_function,
                        row.active_frame_origin.as_str(),
                        row.header_block.as_str(),
                        row.ret_case_body_origin.as_str(),
                        row.ret_input_field_position,
                        row.return_body_block.as_str(),
                    )
                })
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                function_local_keys.len(),
                observations.len(),
                "{label}: each function-local active stack entry must own one sink: {observations:#?}"
            );
            assert!(observations.iter().all(|row| {
                row.ret_input_field_position == 0
                    && row.installation_count == 1
                    && row.exact_lookup_count == 1
            }));
        }
        assert!(ken_runtime::composed_return_ret_sink_mutation_is_exact());
    });
}

/// **Promise class: durable invariant.** Extensions may add strict-`Ret`
/// frames, but missing, duplicate, and mismatched coordinates must still refuse
/// at the D1 seam before any result consumer exists.
///
/// **MEASURED:** each control mutates the real installation or exact lookup at
/// shared-block creation and the build returns the named sink-seam error.
/// **CLAIMED:** absence, duplication, wrong active frame, wrong body, and wrong
/// binder cannot yield a usable compiler-local block.
/// **THE GAP:** mutation application count proves production reach; the exact
/// error text distinguishes the intended arm from unrelated build failure.
#[test]
fn composed_return_ret_sink_lookup_controls_refuse() {
    in_large_stack_thread("rt-parity-composed-return-ret-sink-controls", || {
        use ken_runtime::ComposedReturnRetSinkMutation as Mutation;

        let source = parity_source("rt_write_writable_beside_a_bracket_stage");
        for (label, mutation, expected) in [
            (
                "missing",
                Mutation::Missing,
                "active carried frame has no installed strict Ret sink",
            ),
            (
                "duplicate-installation",
                Mutation::DuplicateInstallation,
                "received more than one strict Ret sink",
            ),
            (
                "duplicate-active-frame",
                Mutation::DuplicateActiveFrame,
                "lookup found more than one active carried frame",
            ),
            (
                "wrong-frame",
                Mutation::WrongActiveFrame,
                "lookup names a different active carried frame",
            ),
            (
                "wrong-body",
                Mutation::WrongRetBody,
                "belongs to a different Ret case body",
            ),
            (
                "wrong-binder",
                Mutation::WrongBinder,
                "belongs to a different Ret input binder",
            ),
        ] {
            let root = output_dir(&format!("composed-return-ret-sink-control-{label}"));
            let (result, observations, applications) =
                ken_runtime::with_composed_return_ret_sink_mutation(mutation, || {
                    ken_cli::build_native_program_with_roots(
                        &source,
                        ken_cli::SourceFormat::Ken,
                        &checked_catalog_roots(),
                        &format!(
                            "rt_parity_composed_return_ret_sink_control_{}",
                            label.replace('-', "_")
                        ),
                        root.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                });
            assert!(
                applications > 0,
                "{label}: control missed the production seam"
            );
            let error = result.expect_err("a malformed D1 sink operation must refuse");
            let rendered = format!("{error:?}");
            assert!(
                rendered.contains(expected),
                "{label}: wrong refusal arm; error={rendered}; observations={observations:#?}"
            );
            assert!(ken_runtime::composed_return_ret_sink_mutation_is_exact());
        }
    });
}

/// **Promise class: durable invariant.**
///
/// **MEASURED:** exact D1 sink installation and complete seam suppression emit
/// identical semantic hashes, executable hashes, and executable bytes.
/// **CLAIMED:** the compiler-only sink record changes no ABI, call, value,
/// result route, or emitted behavior before D3 activates a consumer.
/// **THE GAP:** suppression removes both the install and its internal lookup;
/// D2 authority formation is suppressed in both arms so this differential
/// still isolates D1. The population and refusal controls above independently
/// establish that the exact seam is present and fail-closed.
#[test]
fn composed_return_ret_sink_is_byte_inert() {
    in_large_stack_thread("rt-parity-composed-return-ret-sink-inert", || {
        let source = parity_source("rt_read_offset_stage");
        let exact_root = output_dir("composed-return-ret-sink-inert-exact");
        let suppressed_root = output_dir("composed-return-ret-sink-inert-suppressed");
        let (exact, exact_rows, exact_applications) =
            ken_runtime::with_composed_return_ret_sink_mutation(
                ken_runtime::ComposedReturnRetSinkMutation::Exact,
                || {
                    let (artifact, _d2_rows, _d2_applications) =
                        ken_runtime::with_composed_return_forward_ret_authority_mutation(
                            ken_runtime::ComposedReturnForwardRetAuthorityMutation::SuppressForInertness,
                            || {
                                ken_cli::build_native_program_with_roots(
                                    &source,
                                    ken_cli::SourceFormat::Ken,
                                    &checked_catalog_roots(),
                                    "rt_parity_composed_return_ret_sink_inert",
                                    exact_root.path(),
                                    ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                                )
                            },
                        );
                    artifact
                },
            );
        let exact = exact.expect("exact composed-return Ret-sink artifact");
        let (suppressed, suppressed_rows, suppressed_applications) =
            ken_runtime::with_composed_return_ret_sink_mutation(
                ken_runtime::ComposedReturnRetSinkMutation::SuppressForInertness,
                || {
                    let (artifact, _d2_rows, _d2_applications) =
                        ken_runtime::with_composed_return_forward_ret_authority_mutation(
                            ken_runtime::ComposedReturnForwardRetAuthorityMutation::SuppressForInertness,
                            || {
                                ken_cli::build_native_program_with_roots(
                                    &source,
                                    ken_cli::SourceFormat::Ken,
                                    &checked_catalog_roots(),
                                    "rt_parity_composed_return_ret_sink_inert",
                                    suppressed_root.path(),
                                    ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                                )
                            },
                        );
                    artifact
                },
            );
        let suppressed = suppressed.expect("suppressed composed-return Ret-sink artifact");

        assert!(!exact_rows.is_empty());
        assert!(suppressed_rows.is_empty());
        assert_eq!(exact_applications, exact_rows.len());
        assert_eq!(suppressed_applications, exact_applications);
        assert_eq!(exact.plan_transport_hash, suppressed.plan_transport_hash);
        assert_eq!(
            exact.runtime_program.core_semantic_hash,
            suppressed.runtime_program.core_semantic_hash
        );
        assert_eq!(
            exact.runtime_program.artifact_hash,
            suppressed.runtime_program.artifact_hash
        );
        assert_eq!(
            exact.artifact.executable_hash,
            suppressed.artifact.executable_hash
        );
        assert_eq!(
            std::fs::read(&exact.artifact.executable_path).expect("exact executable bytes"),
            std::fs::read(&suppressed.artifact.executable_path)
                .expect("suppressed executable bytes"),
            "the D1 sink seam must change no emitted byte"
        );
        assert!(ken_runtime::composed_return_ret_sink_mutation_is_exact());
    });
}

fn forward_ret_source_construct(identity: &str) -> u32 {
    identity.split_once("producer_construct_origin: StaticOriginId(")
        .and_then(|(_, tail)| tail.split_once(')'))
        .unwrap_or_else(|| panic!("forward-Ret proof lacks a construct: {identity}"))
        .0.parse().expect("numeric forward-Ret source construct")
}

/// Select expected forward-Ret sources by their checked host operation on a
/// separate static-response plane, never by planner allocation ordinal. The
/// ordinary ones are the step of the stage and, for the read, the buffer that the
/// other arm of its choice opens; the last is the release that settles a bracket.
fn checked_forward_ret_sources(
    planned: &std::collections::BTreeSet<u32>,
    diagnostics: &[ken_runtime::StaticResponseFeasibilityDiagnostic],
    label: &str,
) -> (std::collections::BTreeSet<u32>, u32) {
    let ordinary_operations: &[&str] = if label.contains("read") { &["BufferAllocate", "FsReadAt"] }
        else if label.contains("write") { &["BufferAllocate"] }
        else { panic!("unregistered forward-Ret source fixture {label}") };
    let rows = diagnostics.iter()
        .flat_map(|plan| plan.all_static_response_rows.iter())
        .filter(|row| planned.contains(&row.vis_origin))
        .map(|row| (row.vis_origin, row.operation.as_str()))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut operations = rows.values().copied().collect::<Vec<_>>();
    operations.sort_unstable();
    assert_eq!(operations, ordinary_operations,
        "{label}: the ordinary sources must be the checked operations of the stage");
    let ordinary = rows.into_keys().collect::<std::collections::BTreeSet<_>>();
    let bracket = diagnostics.iter()
        .flat_map(|plan| plan.bracket_response_rows.iter())
        .filter(|row| row.operation == "ResourceRelease")
        .map(|row| row.vis_origin)
        .collect::<std::collections::BTreeSet<_>>();
    let consumed = planned.intersection(&bracket).copied()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(consumed.len(), 1,
        "{label}: one planned source must be a checked bracket ResourceRelease");
    assert_eq!(*planned, ordinary.union(&consumed).copied().collect(),
        "{label}: all planned sources must be the checked ordinary or release operations");
    let consumed_origin = *consumed.iter().next().unwrap();
    assert!(diagnostics.iter().any(|plan|
        plan.bracket_settlement_vis_origins.contains(&consumed_origin)),
        "{label}: the checked release must be authenticated by its bracket");
    (ordinary, consumed_origin)
}

fn assert_forward_ret_consumption_partition(
    planned_coordinates: impl IntoIterator<Item = ken_runtime::ComposedReturnForwardRetCoordinateObservation>,
    planned_reaches: usize,
    formed: impl IntoIterator<Item = ken_runtime::ComposedReturnForwardRetCoordinateObservation>,
    settled: impl IntoIterator<Item = ken_runtime::ComposedReturnForwardRetCoordinateObservation>,
    edge_authorities: impl IntoIterator<Item = ken_runtime::ComposedReturnForwardRetCoordinateObservation>,
    diagnostics: &[ken_runtime::StaticResponseFeasibilityDiagnostic],
    label: &str,
) {
    let planned = planned_coordinates
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    let formed = formed.into_iter().collect::<Vec<_>>();
    let settled = settled.into_iter().collect::<Vec<_>>();
    let edges = edge_authorities.into_iter().collect::<Vec<_>>();
    let formed_set = formed
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let settled_set = settled
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let edge_set = edges
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let constructs = |coordinates: &std::collections::BTreeSet<_>| {
        coordinates.iter().map(|coordinate: &ken_runtime::ComposedReturnForwardRetCoordinateObservation|
            forward_ret_source_construct(&coordinate.source_call_identity))
            .collect::<std::collections::BTreeSet<_>>()
    };
    let (ordinary, consumed) = checked_forward_ret_sources(
        &constructs(&planned), diagnostics, label);
    assert_eq!(constructs(&planned), ordinary.iter().copied().chain([consumed]).collect(),
        "{label}: exact checked ordinary and settled planned source members changed");
    assert_eq!(constructs(&formed_set), ordinary,
        "{label}: exactly the ordinary planned sources may form a forward edge");
    assert_eq!(constructs(&settled_set), [consumed].into_iter().collect(),
        "{label}: the moved read/write Vis must be consumed by settlement");

    assert!(!formed.is_empty(), "{label}: no formed forward-Ret edge");
    assert_eq!(
        formed.len(),
        edges.len(),
        "{label}: formed outcome multiplicity changed"
    );
    assert_eq!(
        formed_set, edge_set,
        "{label}: formed outcomes and edge authorities differ"
    );
    assert!(
        formed_set.is_disjoint(&settled_set),
        "{label}: one planned proof has both Formed and ConsumedBySettlement outcomes"
    );
    assert_eq!(
        formed.len() + settled.len(),
        planned_reaches,
        "{label}: each reached plan proof must yield exactly one consumer outcome"
    );
    assert_eq!(
        planned,
        formed_set.union(&settled_set).cloned().collect(),
        "{label}: every reached plan proof must be consumed as Formed or ConsumedBySettlement"
    );
}

/// **Promise class: durable invariant.**
///
/// **MEASURED:** the exact read fixture's planned forward-Ret proofs partition
/// into emitted `Formed` edge authorities and `ConsumedBySettlement` outcomes;
/// every formed edge observation names forward, producer-result-direct delivery
/// to field zero of one compiler-local Ret block. Suppressing the emitted edge
/// preserves the upstream plan and core semantic hash but changes executable
/// bytes.
/// **CLAIMED:** each planned proof is accounted for exactly once, and forming
/// versus suppressing the one emitted edge changes codegen output without a
/// spec, kernel, ABI, wire, or semantic-plan change.
/// **THE GAP:** this build-only differential establishes emission and the
/// proof-consumption partition, not runtime reachability of an emitted edge.
#[test]
fn composed_return_forward_ret_proof_consumption_partition_is_exact() {
    in_large_stack_thread("rt-parity-forward-ret-proof-partition", || {
        use ken_runtime::ComposedReturnForwardRetAuthorityMutation as Mutation;

        let source = parity_source("rt_read_offset_beside_a_bracket_stage");
        let exact_root = output_dir("forward-ret-proof-partition-exact");
        let suppressed_root = output_dir("forward-ret-proof-partition-suppressed");
        let ((((exact, exact_plan_rows), diagnostics), exact_role_rows), exact_rows, exact_applications) =
            ken_runtime::with_composed_return_forward_ret_authority_mutation(
                Mutation::Exact,
                || {
                    ken_runtime::with_composed_return_forward_ret_role_witnesses(|| {
                        ken_runtime::with_static_response_feasibility_diagnostics(|| {
                            ken_runtime::with_checked_ih_generated_entry_observations(|| {
                                ken_cli::build_native_program_with_roots(
                                    &source,
                                    ken_cli::SourceFormat::Ken,
                                    &checked_catalog_roots(),
                                    "rt_parity_forward_ret_proof_partition",
                                    exact_root.path(),
                                    ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                                )
                            })
                        })
                    })
                },
            );
        let exact = exact.expect("exact D3 forward-Ret partition artifact");
        let (suppressed, suppressed_rows, suppressed_applications) =
            ken_runtime::with_composed_return_forward_ret_authority_mutation(
                Mutation::SuppressForInertness,
                || {
                    ken_cli::build_native_program_with_roots(
                        &source,
                        ken_cli::SourceFormat::Ken,
                        &checked_catalog_roots(),
                        "rt_parity_forward_ret_proof_partition",
                        suppressed_root.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                },
            );
        let suppressed = suppressed.expect("suppressed D3 forward-Ret partition artifact");

        assert!(
            !exact_rows.is_empty(),
            "the real forward-Ret proof population must reach"
        );
        assert!(suppressed_rows.is_empty());
        assert!(
            exact_role_rows
                .iter()
                .all(|row| match row.outcome.as_str() {
                    "Formed" | "ConsumedBySettlement" => row.formed_coordinate.is_some(),
                    _ => row.formed_coordinate.is_none(),
                }),
            "the exact read fixture must classify every proof-bearing role row"
        );
        assert!(
            exact_role_rows
                .iter()
                .any(|row| row.outcome == "ConsumedBySettlement"),
            "the exact read fixture must reach the bracket-settlement consumer"
        );
        let exact_planned_rows = exact_plan_rows
            .iter()
            .filter(|row| {
                row.installed && row.reached_count > 0 && !row.forward_ret_coordinates.is_empty()
            })
            .collect::<Vec<_>>();
        let exact_planned_reaches = exact_planned_rows
            .iter()
            .map(|row| row.reached_count)
            .sum::<usize>();
        assert_forward_ret_consumption_partition(
            exact_planned_rows
                .iter()
                .flat_map(|row| row.forward_ret_coordinates.iter().cloned()),
            exact_planned_reaches,
            exact_role_rows
                .iter()
                .filter(|row| row.outcome == "Formed")
                .map(|row| {
                    row.formed_coordinate
                        .clone()
                        .expect("a Formed outcome must carry its proof coordinate")
                }),
            exact_role_rows
                .iter()
                .filter(|row| row.outcome == "ConsumedBySettlement")
                .map(|row| {
                    row.formed_coordinate
                        .clone()
                        .expect("a settlement outcome must carry its proof coordinate")
                }),
            exact_rows.iter().map(|row| row.coordinate.clone()),
            &diagnostics,
            "exact read fixture",
        );
        // What follows the choice is lowered once for each way to it, so a
        // planned proof is applied at each reach of its row, whether or not the
        // ordinary one forms its edge. This is a compiler-build observation, not
        // evidence that an emitted edge is dynamically reached.
        assert_eq!(
            exact_applications,
            exact_planned_reaches,
            "the exact build must apply a planned proof at each reach"
        );
        assert_eq!(
            suppressed_applications, exact_applications,
            "suppression must not add or remove a plan-proof application"
        );
        assert!(exact_rows.iter().all(|row| {
            row.coordinate
                .ret_input_binder
                .ends_with("field_position: 0 }")
                && row.coordinate.direction == "Forward"
                && row.coordinate.delivery == "ProducerResultDirect"
                && !row.coordinate.source_call_identity.is_empty()
                && !row.return_body_block.is_empty()
        }));
        // Codegen-only: the upstream plan and the core semantic program are
        // unchanged by taking the edge -- the edge is a Cranelift lowering
        // choice, never a spec/ABI/wire/semantic change.
        assert_eq!(exact.plan_transport_hash, suppressed.plan_transport_hash);
        assert_eq!(
            exact.runtime_program.core_semantic_hash,
            suppressed.runtime_program.core_semantic_hash
        );
        // Load-bearing at codegen: consuming the authority (the forward edge)
        // emits different machine code than the suppressed collapse path.
        assert_ne!(
            exact.artifact.executable_hash, suppressed.artifact.executable_hash,
            "consuming the forward-Ret authority must change the emitted code"
        );
        assert_ne!(
            std::fs::read(&exact.artifact.executable_path).expect("exact executable bytes"),
            std::fs::read(&suppressed.artifact.executable_path)
                .expect("suppressed executable bytes"),
            "the forward SSA edge must change emitted bytes vs the collapse path"
        );
        assert!(ken_runtime::composed_return_forward_ret_authority_mutation_is_exact());
    });
}

/// **Promise class: durable invariant.**
///
/// **MEASURED:** every planned forward-Ret proof has exactly one
/// `Formed`-edge or `ConsumedBySettlement` outcome. Each formed authority pairs
/// the current C/admission and selected I with the same `(I,E,S)` coordinate
/// that the independent planner reports; E's capsule row is installed and
/// reached, and at least one real row has C != E.
/// **CLAIMED:** no planned proof is dropped or consumed twice, while each
/// formed authority keeps the distinct roles of consumer call C, selected I,
/// and certificate entry E.
/// **THE GAP:** the role witness is observation-only and cannot license
/// authority; existing production equality/member/source/projection/sink gates
/// remain the enforcement.
#[test]
fn composed_return_forward_ret_role_witness_pairs_c_and_certificate() {
    in_large_stack_thread("rt-parity-forward-ret-role-witness", || {
        use ken_runtime::ComposedReturnForwardRetAuthorityMutation as Mutation;

        let compile = |label: &str, entry: &str| {
            let source = parity_source(entry);
            let root = output_dir(&format!("forward-ret-role-witness-{label}"));
            let ((((result, plan_rows), diagnostics), role_rows), authorities, _applications) =
                ken_runtime::with_composed_return_forward_ret_authority_mutation(
                    Mutation::Exact,
                    || {
                        ken_runtime::with_composed_return_forward_ret_role_witnesses(|| {
                            ken_runtime::with_static_response_feasibility_diagnostics(|| {
                                ken_runtime::with_checked_ih_generated_entry_observations(|| {
                                    ken_cli::build_native_program_with_roots(
                                        &source,
                                        ken_cli::SourceFormat::Ken,
                                        &checked_catalog_roots(),
                                        &format!("rt_parity_forward_ret_role_witness_{label}"),
                                        root.path(),
                                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                                    )
                                })
                            })
                        })
                    },
                );
            result.expect("the exact C/I/E/S role witness fixture must compile");
            assert!(!authorities.is_empty(), "{label}: no authority formed");

            let formed = authorities
                .iter()
                .map(|row| row.coordinate.clone())
                .collect::<std::collections::BTreeSet<_>>();
            let paired = role_rows
                .iter()
                .filter(|row| row.outcome == "Formed")
                .map(|row| {
                    let coordinate = row
                        .formed_coordinate
                        .clone()
                        .expect("a Formed role witness must carry E/S proof coordinates");
                    assert_eq!(
                        row.selected_source_call_identity, coordinate.source_call_identity,
                        "{label}: paired row's selected I differs from its proof I"
                    );
                    assert!(
                        plan_rows.iter().any(|plan| {
                            plan.installed
                                && plan.reached_count > 0
                                && plan.forward_ret_coordinates.contains(&coordinate)
                        }),
                        "{label}: formed E has no installed and reached capsule row: {coordinate:#?}"
                    );
                    coordinate
                })
                .collect::<std::collections::BTreeSet<_>>();
            assert!(
                role_rows.iter().all(|row| match row.outcome.as_str() {
                    "Formed" | "ConsumedBySettlement" => row.formed_coordinate.is_some(),
                    _ => row.formed_coordinate.is_none(),
                }),
                "{label}: every proof-bearing role row must be Formed or ConsumedBySettlement"
            );
            let reached_plan_rows = plan_rows
                .iter()
                .filter(|row| {
                    row.installed
                        && row.reached_count > 0
                        && !row.forward_ret_coordinates.is_empty()
                })
                .collect::<Vec<_>>();
            let planned_reaches = reached_plan_rows
                .iter()
                .map(|row| row.reached_count)
                .sum::<usize>();
            assert_forward_ret_consumption_partition(
                reached_plan_rows
                    .iter()
                    .flat_map(|row| row.forward_ret_coordinates.iter().cloned()),
                planned_reaches,
                role_rows
                    .iter()
                    .filter(|row| row.outcome == "Formed")
                    .map(|row| {
                        row.formed_coordinate
                            .clone()
                            .expect("a Formed outcome must carry its proof coordinate")
                    }),
                role_rows
                    .iter()
                    .filter(|row| row.outcome == "ConsumedBySettlement")
                    .map(|row| {
                        row.formed_coordinate
                            .clone()
                            .expect("a settlement outcome must carry its proof coordinate")
                    }),
                authorities.iter().map(|row| row.coordinate.clone()),
                &diagnostics,
                label,
            );
            assert_eq!(
                formed, paired,
                "{label}: formed authority lacks one C/I/E/S row"
            );
            assert!(
                role_rows.iter().any(|row| {
                    row.outcome == "Formed"
                        && row.formed_coordinate.as_ref().is_some_and(|coordinate| {
                            (
                                &row.current_invocation_origin,
                                &row.current_call_origin,
                                &row.current_callee_origin,
                            ) != (
                                &coordinate.entry_invocation_origin,
                                &coordinate.entry_call_origin,
                                &coordinate.entry_callee_origin,
                            )
                        })
                }),
                "{label}: fixture did not prove a real current C distinct from certificate E"
            );
            assert!(
                role_rows.iter().all(|row| {
                    !row.current_admission.is_empty()
                        && !row.selected_source_call_identity.is_empty()
                        && (row.outcome != "Formed" || row.formed_coordinate.is_some())
                }),
                "{label}: a role-witness row is incomplete"
            );
            assert!(ken_runtime::composed_return_forward_ret_authority_mutation_is_exact());
        };

        compile("read", "rt_read_offset_beside_a_bracket_stage");
        compile("write", "rt_write_writable_beside_a_bracket_stage");
    });
}

/// inc2 (A) preventive collapsibility guard -- (b) determination pin (Architect
/// evt_1qf2wn2sfbq7x / runtime-qa evt_6vhnvcxpp1fx1). The guard
/// (`checked_ih_forward_edge_route_collapsible`) is the load-bearing output of
/// the HS3/HS4 arc, yet it flips no consumption arm on today's programs: the
/// effect tail is already excluded by `tail_worker_body_is_ret_kmatch`
/// before the guard is consulted, so read-collapses and no-regression bracket the
/// seat's behavior but leave the discriminator ITSELF unpinned -- a hard-coded
/// `false` would pass every other fixture identically. This pin observes the
/// discriminator's own determination directly (recorded independent of the
/// `is_ret_kmatch` short-circuit) and asserts the non-degenerate pair: a
/// collapsible route AND a non-collapsible route classified oppositely.
///
/// Durable invariant (not a snapshot): asserts the RELATION -- the read-then-write
/// program has exactly one non-collapsible (effect) tail and at least one
/// collapsible one; the pure read program has none non-collapsible -- keyed on the
/// determination, never on specific origin ids. It reddens if a future change
/// mis-classifies the effect tail as collapsible (the exact drift that would let
/// inc3's effect-continuation mechanism wrongly keep the forward edge on it).
#[test]
fn forward_edge_collapsibility_discriminates_value_and_effect_tails() {
    in_large_stack_thread("rt-parity-forward-edge-collapsibility", || {
        let determine = |label: &str,
                         entry: &str|
         -> std::collections::BTreeMap<String, (bool, Vec<bool>)> {
            let source = parity_source(entry);
            let root = output_dir(&format!("forward-edge-collapsibility-{label}"));
            let (result, observations) =
                ken_runtime::with_composed_return_forward_edge_collapsibility_observations(|| {
                    ken_cli::build_native_program_with_roots(
                        &source,
                        ken_cli::SourceFormat::Ken,
                        &checked_catalog_roots(),
                        &format!("rt_parity_forward_edge_collapsibility_{label}"),
                        root.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                });
            result.expect("the collapsibility fixture must compile");
            assert!(
                !observations.is_empty(),
                "{label}: no collapsibility determination was recorded (guard never consulted)"
            );
            // Dedup per route (the seat consumes each formed authority multiple
            // times); the determination is deterministic per route.
            let mut by_route = std::collections::BTreeMap::new();
            for observation in observations {
                let determination = (
                    observation.collapsible,
                    observation.candidate_body_purities.clone(),
                );
                if let Some(previous) = by_route.insert(
                    observation.active_frame_origin.clone(),
                    determination.clone(),
                ) {
                    assert_eq!(
                        previous, determination,
                        "{label}: unstable collapsibility/body-purity determination for {}",
                        observation.active_frame_origin
                    );
                }
            }
            by_route
        };

        // The pure read narrowing: every formed Tail route is a value-returning
        // tail -> collapsible (the guard's positive arm). The retired edge-mutation
        // rows did not establish runtime reachability.
        let read = determine("read", "rt_read_offset_stage");
        assert!(
            read.values().all(|(collapsible, body_purities)| {
                *collapsible && !body_purities.is_empty() && body_purities.iter().all(|pure| *pure)
            }),
            "read: a value-returning tail was not backed by a singleton pure body: {read:?}"
        );

        // The read-then-write effect program: the non-degenerate pair. Exactly one
        // route is non-collapsible -- the outer read-then-write effect tail whose
        // producer resumes into a divergent recursor (the guard's Err/impure negative
        // arm) -- and at least one is collapsible (the inner writeAt narrowing, a pure
        // value-returning tail). Classified oppositely in
        // one program is exactly what a preventive guard with no arm-flip needs.
        // This program is lowered in two attempts. The map holds each tail once.
        let write = determine("write", "rt_write_writable_stage");
        assert!(
            write.values().any(|(collapsible, body_purities)| {
                *collapsible && body_purities.len() == 1 && body_purities.iter().all(|pure| *pure)
            }),
            "write: expected a collapsible tail backed by one pure body: {write:?}"
        );
        assert_eq!(
            write
                .values()
                .filter(|(collapsible, _)| !*collapsible)
                .count(),
            1,
            "write: expected exactly one non-collapsible (effect) tail: {write:?}"
        );
        assert!(
            write.values().any(|(collapsible, body_purities)| {
                !*collapsible && body_purities.iter().any(|pure| !*pure)
            }),
            "write: the effect tail exposed no rejected candidate body: {write:?}"
        );
    });
}

/// **Promise class: durable invariant.**
///
/// **MEASURED:** each fixed fixture has exact planned source members: one
/// ordinary formed edge and one authenticated settlement-consumed Tail. The
/// formed-source removal at index 0 and duplicate mutation both refuse; index
/// 1 is inert because the consumed Tail bypasses their hook.
/// **CLAIMED:** no planned Tail proof disappears or forms a second edge into a
/// bracket settlement; an ordinary missing or duplicate authority fails closed.
/// **THE GAP:** plan and authority observations come from independent sides of
/// the consumer join. Removal probes only the ordinary reached source, while
/// role-witness and the M-2' counterfactual establish the settled arm; the
/// remaining historical stripes must not be counted as mutation witnesses.
// K=4 was selected from the current baseline: local stripe runs measured
// 43.3-89.7s against the post-split indivisible-test floor of about 280s.
const FORWARD_RET_REMOVAL_STRIPES: usize = 4;
const FORWARD_RET_EXPECTED_STRIPES: [usize; FORWARD_RET_REMOVAL_STRIPES] = [0, 1, 2, 3];

#[derive(Clone, Copy)]
enum ForwardRetPopulationArm {
    Population,
    ReadRemoval(usize),
    WriteRemoval(usize),
}

fn composed_return_forward_ret_population_control(arm: ForwardRetPopulationArm) {
    use ken_runtime::ComposedReturnForwardRetAuthorityMutation as Mutation;
    let compile = |label: &str, mutation: Mutation, entry: &str| {
        let source = parity_source(entry);
        let root = output_dir(&format!("forward-ret-authority-population-{label}"));
        let (((result, plan_rows), diagnostics), formed, applications) =
            ken_runtime::with_composed_return_forward_ret_authority_mutation(mutation, || {
                ken_runtime::with_static_response_feasibility_diagnostics(|| {
                    ken_runtime::with_checked_ih_generated_entry_observations(|| {
                        ken_cli::build_native_program_with_roots(
                            &source,
                            ken_cli::SourceFormat::Ken,
                            &checked_catalog_roots(),
                            &format!("rt_parity_forward_ret_authority_population_{label}"),
                            root.path(),
                            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                        )
                    })
                })
            });
        let expected = plan_rows
            .into_iter()
            .flat_map(|row| row.forward_ret_coordinates)
            .collect::<Vec<_>>();
        let actual = formed
            .iter()
            .map(|row| row.coordinate.clone())
            .collect::<Vec<_>>();
        let sources = if mutation == Mutation::Exact && result.is_ok() {
            let planned = expected.iter().map(|row|
                forward_ret_source_construct(&row.source_call_identity))
                .collect::<std::collections::BTreeSet<_>>();
            let formed = actual.iter().map(|row|
                forward_ret_source_construct(&row.source_call_identity))
                .collect::<std::collections::BTreeSet<_>>();
            let (ordinary, consumed) = checked_forward_ret_sources(
                &planned, &diagnostics, label);
            assert_eq!(planned, ordinary.iter().copied().chain([consumed]).collect(),
                "{label}: exact planned ordinary and settled forward-Ret members changed");
            assert_eq!(formed, ordinary,
                "{label}: exactly the ordinary proofs may form an edge");
            Some((ordinary, consumed))
        } else { None };
        (root, result, expected, actual, applications, sources)
    };
    macro_rules! validate_removal {
        ($side:literal, $target:expr, $expected:expr, $actual:expr, $applications:expr, $entry:literal) => {{
            let target = $target;
            let (_root, result, removed_expected, removed_actual, applications, _) = compile(
                &format!("{}-remove-{target}", $side),
                Mutation::RemoveTailAuthorityAt(target),
                $entry,
            );
            assert_eq!(removed_expected.as_slice(), $expected.as_slice());
            let formed = $actual.iter().map(|row| &row.source_call_identity)
                .collect::<std::collections::BTreeSet<_>>();
            if target < formed.len() {
                // The mutation indexes *reachable formed* sources, each once,
                // however many edges it forms. The settled proof is consumed before its hook and has no index.
                let error = result.expect_err("one missing ordinary Tail authority must refuse");
                assert!(format!("{error:?}").contains(
                    "validated Tail producer-to-Ret route has no exact post-selection authority"),
                    "{} removal {target} reached the wrong refusal: {error:?}", $side);
                // The refusal comes at the first reach of the ordinary source.
                // That may be the last proof the build applies, so the count
                // need not be smaller. Only the sources before it have formed.
                assert!(applications > 0 && applications <= $applications,
                    "{} removal added a proof application", $side);
                assert!(removed_actual.len() == target
                    && removed_actual.iter().all(|row| $actual.contains(row)),
                    "{} removal {target} did not take that ordinary authority", $side);
            } else {
                // The other planned member is settlement-consumed ahead of the
                // formed-source mutation hook. Its index must remain inert, not
                // be falsely counted as a tested missing-authority refusal.
                result.expect("the settled-only index cannot remove a formed authority");
                assert_eq!(removed_actual.as_slice(), $actual.as_slice(),
                    "{}: index {target} unexpectedly mutated a formed authority", $side);
                assert_eq!(applications, $applications,
                    "{}: settled-only index changed proof consumption", $side);
            }
            assert!(ken_runtime::composed_return_forward_ret_authority_mutation_is_exact(),
                "{} removal {target} did not restore its scoped mutation", $side);
        }};
    }

    match arm {
        ForwardRetPopulationArm::Population => {
            let (_root, exact, expected, actual, exact_applications, read_sources) =
                compile("read-exact", Mutation::Exact, "rt_read_offset_beside_a_bracket_stage");
            exact.expect("the exact Tail authority population must compile");
            let expected_set = expected
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            let actual_set = actual
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            assert!(
                expected_set.len() > 1,
                "the fixture must instantiate a non-degenerate Tail population"
            );
            assert_eq!(
                expected.len(),
                expected_set.len(),
                "the real planned Tail population must be unique"
            );
            assert_eq!(actual_set.iter().map(|row|
                forward_ret_source_construct(&row.source_call_identity))
                .collect::<std::collections::BTreeSet<_>>(),
                read_sources.expect("checked read sources").0,
                "read: the checked release must not form an ordinary edge");
            assert!(exact_applications > actual.len(),
                "read: settlement-consumed reaches remain in the plan count");
            assert!(
                expected.iter().all(|coordinate| (
                    &coordinate.entry_binding,
                    &coordinate.entry_invocation_origin,
                    &coordinate.entry_call_origin,
                    &coordinate.entry_callee_origin
                ) != (
                    &coordinate.binding,
                    &coordinate.invocation_origin,
                    &coordinate.call_origin,
                    &coordinate.callee_origin
                ) && !coordinate
                    .entry_immediate_k_locator
                    .is_empty()),
                "every planned Tail member must pair distinct generated-entry E and producer-source S coordinates"
            );

            let (_write_root, write_exact, write_expected, write_actual, write_applications, write_sources) =
                compile("write-exact", Mutation::Exact, "rt_write_writable_beside_a_bracket_stage");
            write_exact.expect("the exact write-side Tail authority population must compile");
            let write_expected_set = write_expected
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            let write_actual_set = write_actual
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            assert!(write_expected_set.len() > 1);
            assert_eq!(write_expected.len(), write_expected_set.len());
            assert_eq!(write_actual_set.iter().map(|row|
                forward_ret_source_construct(&row.source_call_identity))
                .collect::<std::collections::BTreeSet<_>>(),
                write_sources.expect("checked write sources").0,
                "write: the checked release must not form an ordinary edge");
            assert!(write_applications > write_actual.len(),
                "write: settlement-consumed reaches remain in the plan count");
            assert_eq!(
                expected_set.union(&write_expected_set).count(),
                expected_set.len() + write_expected_set.len(),
                "read and write fixtures must cover disjoint Tail coordinates"
            );

            let duplicate_target = 0; // the first reached formed-source index
            let (_duplicate_root, result, duplicate_expected, duplicated, applications, _) = compile(
                "read-duplicate",
                Mutation::DuplicateTailAuthorityAt(duplicate_target),
                "rt_read_offset_beside_a_bracket_stage",
            );
            let error = result.expect_err("one duplicated Tail authority must refuse");
            assert!(format!("{error:?}").contains("validated Tail producer-to-Ret route formed more than one post-selection authority"), "duplication reached the wrong refusal: {error:?}");
            assert_eq!(duplicate_expected, expected);
            // The ordinary source is lowered before the settlement, so the
            // refusal can come before any settled reach is counted.
            assert!(applications >= duplicated.len(),
                "every authority formed before the refusal is a counted application");
            let [.., penultimate, last] = duplicated.as_slice() else {
                panic!("the duplication control formed fewer than two authorities");
            };
            assert_eq!(
                penultimate, last,
                "the duplication control did not duplicate one real authority coordinate"
            );
            assert!(ken_runtime::composed_return_forward_ret_authority_mutation_is_exact());
        }
        ForwardRetPopulationArm::ReadRemoval(stripe) => {
            let (_root, exact, expected, actual, exact_applications, _) =
                compile("read-exact", Mutation::Exact, "rt_read_offset_beside_a_bracket_stage");
            exact.expect("the exact read-side Tail population must compile");
            let expected_set = expected
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            assert!(expected_set.len() > 1);
            for target in
                (0..expected.len()).filter(|target| target % FORWARD_RET_REMOVAL_STRIPES == stripe)
            {
                validate_removal!(
                    "read", target, &expected, &actual, exact_applications,
                    "rt_read_offset_beside_a_bracket_stage"
                );
            }
        }
        ForwardRetPopulationArm::WriteRemoval(stripe) => {
            let (_root, exact, expected, actual, exact_applications, _) =
                compile("write-exact", Mutation::Exact, "rt_write_writable_beside_a_bracket_stage");
            exact.expect("the exact write-side Tail population must compile");
            let expected_set = expected
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            assert!(expected_set.len() > 1);
            for target in
                (0..expected.len()).filter(|target| target % FORWARD_RET_REMOVAL_STRIPES == stripe)
            {
                validate_removal!(
                    "write", target, &expected, &actual, exact_applications,
                    "rt_write_writable_beside_a_bracket_stage"
                );
            }
        }
    }
}

macro_rules! forward_ret_population_test {
    ($name:ident, $arm:expr) => {
        #[test]
        fn $name() {
            in_large_stack_thread("rt-parity-forward-ret-authority-population", || {
                composed_return_forward_ret_population_control($arm)
            });
        }
    };
}

forward_ret_population_test!(
    composed_return_forward_ret_authority_population_is_exact,
    ForwardRetPopulationArm::Population
);
macro_rules! read_forward_ret_removal_tests {
    ($(($name:ident, $stripe:literal)),+ $(,)?) => {
        const FORWARD_RET_READ_REMOVAL_STRIPES: &[usize] = &[$($stripe),+];
        $(forward_ret_population_test!($name, ForwardRetPopulationArm::ReadRemoval($stripe));)+
    };
}

macro_rules! write_forward_ret_removal_tests {
    ($(($name:ident, $stripe:literal)),+ $(,)?) => {
        const FORWARD_RET_WRITE_REMOVAL_STRIPES: &[usize] = &[$($stripe),+];
        $(forward_ret_population_test!($name, ForwardRetPopulationArm::WriteRemoval($stripe));)+
    };
}

read_forward_ret_removal_tests!(
    (
        composed_return_forward_ret_authority_read_removal_stripe_0,
        0
    ),
    (
        composed_return_forward_ret_authority_read_removal_stripe_1,
        1
    ),
    (
        composed_return_forward_ret_authority_read_removal_stripe_2,
        2
    ),
    (
        composed_return_forward_ret_authority_read_removal_stripe_3,
        3
    ),
);
write_forward_ret_removal_tests!(
    (
        composed_return_forward_ret_authority_write_removal_stripe_0,
        0
    ),
    (
        composed_return_forward_ret_authority_write_removal_stripe_1,
        1
    ),
    (
        composed_return_forward_ret_authority_write_removal_stripe_2,
        2
    ),
    (
        composed_return_forward_ret_authority_write_removal_stripe_3,
        3
    ),
);

#[test]
fn composed_return_forward_ret_authority_removal_stripes_cover_all() {
    assert_eq!(
        FORWARD_RET_READ_REMOVAL_STRIPES,
        &FORWARD_RET_EXPECTED_STRIPES
    );
    assert_eq!(
        FORWARD_RET_WRITE_REMOVAL_STRIPES,
        &FORWARD_RET_EXPECTED_STRIPES
    );
}

/// **Promise class: durable invariant.**
///
/// **MEASURED:** each control changes one operand after exact generated-entry
/// validation and transport selection, reaches the D2 join, and returns its
/// specific member, projection, selected identity, producer source, or sink
/// refusal.
/// **CLAIMED:** no other confluence member, projection, source identity, or
/// function-local Ret sink can yield usable forward authority.
/// **THE GAP:** applications prove reach and exact messages distinguish the
/// intended arms; the exact byte-inert positive above supplies the passing
/// configuration each negative control needs.
fn composed_return_forward_ret_authority_refusal_control(
    label: &str,
    mutation: ken_runtime::ComposedReturnForwardRetAuthorityMutation,
    expected: &str,
) {
    let source = parity_source("rt_write_writable_beside_a_bracket_stage");
    let root = output_dir(&format!("forward-ret-authority-control-{label}"));
    let (result, observations, applications) =
        ken_runtime::with_composed_return_forward_ret_authority_mutation(mutation, || {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                &format!(
                    "rt_parity_forward_ret_authority_control_{}",
                    label.replace('-', "_")
                ),
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        });
    assert!(
        applications > 0,
        "{label}: control missed the post-selection D2 join"
    );
    let error = result.expect_err("a mismatched D2 authority operand must refuse");
    let rendered = format!("{error:?}");
    assert!(
        rendered.contains(expected),
        "{label}: wrong refusal arm; error={rendered}; observations={observations:#?}"
    );
    assert!(
        ken_runtime::composed_return_forward_ret_authority_mutation_is_exact(),
        "{label}: scoped D2 authority mutation did not restore"
    );
}

macro_rules! forward_ret_authority_refusal_test {
    ($name:ident, $label:literal, $mutation:ident, $expected:literal) => {
        #[test]
        fn $name() {
            in_large_stack_thread("rt-parity-forward-ret-authority-controls", || {
                composed_return_forward_ret_authority_refusal_control(
                    $label,
                    ken_runtime::ComposedReturnForwardRetAuthorityMutation::$mutation,
                    $expected,
                )
            });
        }
    };
}

forward_ret_authority_refusal_test!(
    composed_return_forward_ret_wrong_member_refuses,
    "wrong-member",
    WrongMember,
    "source-call identity is not a member of the exact forward Ret confluence class"
);
forward_ret_authority_refusal_test!(
    composed_return_forward_ret_projection_disagreement_refuses,
    "projection-disagreement",
    ProjectionDisagreement,
    "projection disagrees with its exact access-coordinate projection"
);
forward_ret_authority_refusal_test!(
    composed_return_forward_ret_wrong_source_refuses,
    "wrong-source",
    WrongSource,
    "proof source is not the selected transport's own source-call identity"
);
forward_ret_authority_refusal_test!(
    composed_return_forward_ret_producer_source_from_entry_refuses,
    "producer-source-from-entry",
    ProducerSourceFromEntry,
    "Tail producer source disagrees with the selected member's planner-derived producer step"
);
forward_ret_authority_refusal_test!(
    composed_return_forward_ret_wrong_sink_refuses,
    "wrong-sink",
    WrongSink,
    "does not match the unique emission sink"
);

/// **Promise class: durable invariant.**
///
/// **MEASURED:** the exact inheritance-to-producer planner chain and the
/// upstream-suppressed chain emit identical semantic hashes, executable hashes,
/// and executable bytes.
/// **CLAIMED:** adding the fresh-result route proof changes no ABI, call, or
/// emitted behavior.
/// **THE GAP:** suppression removes the route with its upstream inheritance;
/// the production-use review separately establishes that the route's only
/// production consumer is the pre-dispatch validation guard.
#[test]
fn checked_ih_inheritance_and_fresh_result_route_are_byte_inert() {
    in_large_stack_thread("rt-parity-continuation-inheritance-inert", || {
        // Architect C ruling (evt_70qj45jjt8sqm): the forward-Ret closeout's route
        // DECISION and every proof value must be a function of INERT structure only.
        // The continuation-inheritance CERTIFICATE is a planning-time well-formedness
        // assertion (validate_checked_ih_continuation_inheritances) that gates neither
        // codegen nor any emitted artifact, so suppressing it must change NO emitted
        // byte -- at ALL FOUR hash levels -- for the READ and the valid-WRITE, which
        // both consume the shape-gated forward edge (B-scope: the gate is
        // Ret{Match}-vs-effect, not operation-kind).
        for entry in ["rt_read_offset_stage", "rt_write_writable_stage"] {
            let source = parity_source(entry);
            let exact_root = output_dir(&format!("continuation-inheritance-inert-exact-{entry}"));
            let suppressed_root = output_dir(&format!(
                "continuation-inheritance-inert-suppressed-{entry}"
            ));
            let exact = ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                "rt_parity_continuation_inheritance_inert",
                exact_root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
            .expect("exact continuation-inheritance artifact");
            let suppressed = ken_runtime::with_checked_ih_continuation_inheritance_mutation(
                ken_runtime::CheckedIhContinuationInheritanceMutation::SuppressForInertness,
                || {
                    ken_cli::build_native_program_with_roots(
                        &source,
                        ken_cli::SourceFormat::Ken,
                        &checked_catalog_roots(),
                        "rt_parity_continuation_inheritance_inert",
                        suppressed_root.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                },
            )
            .expect("suppressed continuation-inheritance artifact");

            assert_eq!(
                exact.plan_transport_hash, suppressed.plan_transport_hash,
                "{entry}: plan_transport_hash must be inert to inheritance suppression"
            );
            assert_eq!(
                exact.runtime_program.core_semantic_hash,
                suppressed.runtime_program.core_semantic_hash,
                "{entry}: core_semantic_hash must be inert to inheritance suppression"
            );
            assert_eq!(
                exact.runtime_program.artifact_hash, suppressed.runtime_program.artifact_hash,
                "{entry}: artifact_hash must be inert to inheritance suppression"
            );
            assert_eq!(
                exact.artifact.executable_hash, suppressed.artifact.executable_hash,
                "{entry}: executable_hash must be inert to inheritance suppression"
            );
            assert_eq!(
                std::fs::read(&exact.artifact.executable_path).expect("exact executable bytes"),
                std::fs::read(&suppressed.artifact.executable_path)
                    .expect("suppressed executable bytes"),
                "{entry}: planner-only inheritance and fresh-result route proofs must change no emitted ABI, call, or artifact byte"
            );
        }
        assert!(ken_runtime::checked_ih_continuation_inheritance_mutation_is_exact());
    });
}

const CONTINUATION_INHERITANCE_MUTATION_CHILD: &str =
    "KEN_RT_ITREE_CONTINUATION_INHERITANCE_MUTATION_CHILD";

fn assert_continuation_inheritance_mutation_child() {
    use ken_runtime::CheckedIhContinuationInheritanceMutation as Mutation;

    let mode = std::env::var(CONTINUATION_INHERITANCE_MUTATION_CHILD)
        .expect("continuation-inheritance mutation child mode");
    let mutation = match mode.as_str() {
        "remove" => Mutation::RemoveInheritedCapability,
        "duplicate" => Mutation::DuplicateInheritedCapability,
        "swap" => Mutation::SwapInheritedEndpoints,
        "break-step" => Mutation::BreakSelfResumptionStep,
        "remove-k-locator" => Mutation::RemoveImmediateKLocator,
        "duplicate-k-locator" => Mutation::DuplicateImmediateKLocator,
        "wrong-k-domain" => Mutation::SubstituteWrongKLocatorDomain,
        "wrong-k-consumer" => Mutation::SubstituteWrongKLocatorConsumer,
        "wrong-k-index" => Mutation::SubstituteWrongKLocatorIndex,
        "source-slot-k-locator" => Mutation::SubstituteSourceRecursiveSlotLocator,
        "final-residual-k-locator" => Mutation::SubstituteFinalRecursorResidualLocator,
        "reclassify-ret" => Mutation::ReclassifyRetChildAsIh,
        "descriptor-only" => Mutation::SubstituteDescriptorOnlyAuthority,
        "earlier-result" | "earlier-result-p2" => Mutation::SubstituteEarlierResult,
        "later-capture-parameters-p2" => Mutation::SubstituteLaterCaptureParameterCount,
        "read-write-swap" => Mutation::SwapReadWriteEndpoints,
        other => panic!("unknown continuation-inheritance mutation: {other}"),
    };
    let red = ken_runtime::with_checked_ih_continuation_inheritance_mutation(mutation, || {
        if mutation == Mutation::SwapReadWriteEndpoints {
            differential("fs-read-at-offset-single", "rt_read_offset_stage");
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                differential("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage")
            }))
        } else if matches!(
            mode.as_str(),
            "earlier-result-p2" | "later-capture-parameters-p2"
        ) {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                fresh_population_differential("fresh-population-p2-mutation", FRESH_POPULATION_P2)
            }))
        } else {
            // An exchange takes two inherited endpoints in one product.
            let stage = if mutation == Mutation::SwapInheritedEndpoints {
                "rt_read_offset_beside_a_bracket_stage"
            } else {
                "rt_read_offset_stage"
            };
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                differential("fs-read-at-offset-single", stage)
            }))
        }
    });
    assert!(
        red.is_err(),
        "{mode}: mutation did not redden its validator arm"
    );
    assert!(
        ken_runtime::checked_ih_continuation_inheritance_mutation_is_exact(),
        "{mode}: scoped mutation state did not restore exactly"
    );
}

generated_entry_checked_case!(
    continuation_inheritance_remove,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "remove",
    "not the exact closed forward derivation"
);
generated_entry_checked_case!(
    continuation_inheritance_duplicate,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "duplicate",
    "resolve more than one continuation inheritance"
);
generated_entry_checked_case!(
    continuation_inheritance_swap,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "swap",
    "does not reference one exact existing transport endpoint"
);
generated_entry_checked_case!(
    continuation_inheritance_break_step,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "break-step",
    "self-resumption step is disconnected"
);
generated_entry_checked_case!(
    continuation_inheritance_remove_k_locator,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "remove-k-locator",
    "does not have exactly one immediate K locator"
);
generated_entry_checked_case!(
    continuation_inheritance_duplicate_k_locator,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "duplicate-k-locator",
    "does not have exactly one immediate K locator"
);
generated_entry_checked_case!(
    continuation_inheritance_wrong_k_domain,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "wrong-k-domain",
    "wrong runtime environment domain"
);
generated_entry_checked_case!(
    continuation_inheritance_wrong_k_consumer,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "wrong-k-consumer",
    "different descendant invocation or callee"
);
generated_entry_checked_case!(
    continuation_inheritance_wrong_k_index,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "wrong-k-index",
    "does not equal its forward binder re-derivation"
);
generated_entry_checked_case!(
    continuation_inheritance_source_slot_k_locator,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "source-slot-k-locator",
    "wrong runtime environment domain"
);
generated_entry_checked_case!(
    continuation_inheritance_final_residual_k_locator,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "final-residual-k-locator",
    "wrong runtime environment domain"
);
generated_entry_checked_case!(
    continuation_inheritance_reclassify_ret,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "reclassify-ret",
    "reclassified as an induction hypothesis"
);
generated_entry_checked_case!(
    continuation_inheritance_descriptor_only,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "descriptor-only",
    "descriptor-only closure was substituted"
);
generated_entry_checked_case!(
    continuation_inheritance_earlier_result,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "earlier-result",
    "earlier transport source result was substituted"
);
generated_entry_checked_case!(
    continuation_inheritance_read_write_swap,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "read-write-swap",
    "does not reference one exact existing transport endpoint"
);

const D1_ROUTE_CONTROL_CHILD: &str = "KEN_RT_ITREE_D1_ROUTE_CONTROL_CHILD";

fn assert_d1_route_control_child() {
    let mode = std::env::var(D1_ROUTE_CONTROL_CHILD).expect("D1 child mode");
    let (case, entry, expected_family, expected_effects) = match mode.as_str() {
        "drop-read" | "unknown-read" | "direct-read" => (
            "fs-read-at-offset-single",
            "rt_read_offset_stage",
            "ITree",
            vec![
                ken_runtime::HostOpV1::FsOpen,
                ken_runtime::HostOpV1::BufferAllocate,
                ken_runtime::HostOpV1::ResourceRelease,
                ken_runtime::HostOpV1::ResourceRelease,
            ],
        ),
        "drop-write" => (
            "fs-write-at-offset-single",
            "rt_write_writable_beside_a_bracket_stage",
            "ITree",
            vec![
                ken_runtime::HostOpV1::FsOpen,
                ken_runtime::HostOpV1::FsOpen,
                ken_runtime::HostOpV1::ResourceRelease,
                ken_runtime::HostOpV1::ResourceRelease,
            ],
        ),
        "ordinary-read" | "misroute-direct-read" => (
            "fs-read-at-offset-single",
            "rt_read_offset_stage",
            "ResourceBodyResult",
            vec![
                ken_runtime::HostOpV1::FsOpen,
                ken_runtime::HostOpV1::BufferAllocate,
                ken_runtime::HostOpV1::ResourceRelease,
                ken_runtime::HostOpV1::ResourceRelease,
            ],
        ),
        other => panic!("unknown D1 route-control child mode: {other}"),
    };
    let (Differential {
        native,
        interpreted,
    }, diagnostics) = ken_runtime::with_static_response_feasibility_diagnostics(|| {
        differential(case, entry)
    });
    if matches!(mode.as_str(),
        "drop-read" | "unknown-read" | "ordinary-read" | "direct-read" | "misroute-direct-read")
    {
        let checked_read_release = diagnostics.iter()
            .flat_map(|plan| plan.bracket_response_rows.iter())
            .filter(|row| row.operation == "ResourceRelease"
                && row.k_identity.contains("emission_owner: Predeclared("))
            .map(|row| row.vis_origin).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(checked_read_release.len(), 1,
            "the read route must identify one predeclared ResourceRelease continuation");
        let vis = *checked_read_release.iter().next().unwrap();
        assert!(diagnostics.iter().any(|plan|
            plan.bracket_settlement_vis_origins.contains(&vis)),
            "the D1 child's checked read release must be authenticated");
        eprintln!("RT_D1_AUTHENTICATED_SETTLEMENT_VIS={vis}");
    }
    // Relocation (Architect re-rule evt_2427xbynt1d2e, Q2). SSA response
    // specialization statically supersedes the runtime route control for the
    // routes it specializes, so a runtime route-control perturbation of a
    // specialized route is INERT rather than reaching the ITree frontier. The
    // property therefore relocates onto native's actual outcome versus the
    // interpreter oracle, per-mode, with no assertion of an outcome that mode no
    // longer produces:
    //   - native traps  => the runtime route-control guard is still live for this
    //     (unspecialized) route; assert the exact fail-closed frontier family and
    //     pre-dispatch effect prefix, unchanged.
    //   - native returns => the route is statically specialized, so the
    //     perturbation is inert; native must then agree with the interpreter
    //     oracle EXACTLY. A native NormalReturn that diverged from a trapping
    //     interpreter would be arm (a) fail-open and fails here.
    match native.terminal_error.as_ref() {
        Some(ken_runtime::TerminalErrorV1::RuntimeTrap(provenance)) => {
            assert_eq!(
                provenance.trap.code,
                ken_runtime::RuntimeTrapCode::PatternMatchFailure
            );
            assert!(
                provenance
                    .trap
                    .message
                    .ends_with(&format!("::{expected_family}")),
                "{mode}: expected {expected_family} frontier, got {}",
                provenance.trap.message
            );
            assert_eq!(
                native
                    .effect_trace
                    .iter()
                    .map(|event| event.operation)
                    .collect::<Vec<_>>(),
                expected_effects,
                "{mode}: route perturbation must preserve the pre-dispatch effect prefix"
            );
        }
        _ => {
            assert_eq!(
                native.terminal_error, interpreted.terminal_error,
                "{mode}: a specialized route's inert perturbation must match the \
                 interpreter oracle's terminal outcome (a divergent NormalReturn is \
                 arm (a) fail-open)"
            );
            assert_eq!(
                native.exit_status, interpreted.exit_status,
                "{mode}: specialized-route native/interpreter exit parity"
            );
            assert_eq!(
                native.effect_trace, interpreted.effect_trace,
                "{mode}: specialized-route native/interpreter complete ordered effects",
            );
        }
    }
}

// Durable invariant. MEASURED: isolated mutation children replace each named
// active checked edge's control with Direct and return to
// the exact ITree default; an unknown active control also defaults; malformed
// initial Direct control cannot shadow an ordinary case; and a real
// recursor-layer Direct producer defaults unless that same edge is misrouted
// Checked. CLAIMED: both header edges consume only their exact route control,
// ordinary cases precede fallback, and all out-of-domain controls fail closed.
// THE GAP: these are test-support mutations at frame 1, not production route
// authority; the durable read/write InvalidOffset products below own the
// unmutated behavior.
//
// RETIRE-WITH-TIE (Architect evt_2tfjhm4ybxgkk; RT-COMPOSED-RETURN-FORWARD-RET-EDGE
// b2 inc1). The D3 static forward-edge specialization (evt_2427xbynt1d2e) decides
// the READ route STATICALLY, so the runtime frame-1 route-control word these read
// modes perturb is ELIMINATED -- there is no runtime producer left to reach, and the
// wrong-runtime-route failure they guarded CANNOT OCCUR. Each read mode's producer-
// reached assertion is a transition sentinel: retired for ordinary checked IH;
// reachable only as the base-path footprint of a settlement-consumed tail until
// the settlement forward-edge follow-up. The sequence checker re-reddens for
// ordinary applications or when that planned edge retires this footprint.
// Per-mode coverage transfer (nothing silently vanished):
//   - DENOTATION, every mode: the child body's specialized-route native==interpreter
//     parity (assert_d1_route_control_child `_` arm), asserted via child success.
//   - STATIC ROUTE FORMATION fail-closed, replacing each perturbed runtime word:
//       drop-read (active checked->direct word)      -> composed_return_forward_ret_projection_disagreement_refuses + composed_return_forward_ret_wrong_member_refuses
//                                                        ProjectionDisagreement + WrongMember
//       unknown-read (active checked->unknown word)  -> WrongMember + WrongSource
//       ordinary-read (initial direct->unknown word) -> WrongMember + WrongSource
//       direct-read (drop recursor frame-1)          -> ProducerSourceFromEntry
//       misroute-read (direct->checked + drop recursor) -> WrongSource + ProducerSourceFromEntry
//     plus composed_return_forward_ret_authority_population_is_exact / role_witness
//     (planned==formed: the static route exists and is unique).
//   - drop_write claims only that the edge is EMITTED with the changed word (the
//     WRITE route is unspecialized -- live producer, None below -- so its
//     producer-reached assertion is kept). Its run never takes that edge. That a
//     wrong word stops the program is shown by
//     `a_wrong_control_word_stops_the_program_in_the_planned_trap` in ken-runtime,
//     which runs one.
// Frame-1 binder-field edges are member returning edges since BC; the control
// reaches them. The active marker records emission, not runtime application.
d1_route_case!(
    d1_route_control_drop_read,
    "drop-read",
    Some(("active-checked-to-direct", D1ControlSite::AppliedActive)),
    None,
    Some(
        "D3-specialized read: runtime active checked->direct word eliminated; static route fail-closed by forward_ret ProjectionDisagreement+WrongMember; denotation by child-body parity; the emission of a changed word by drop_write"
    )
);
d1_route_case!(
    d1_route_control_drop_write,
    "drop-write",
    Some(("active-checked-to-direct", D1ControlSite::AppliedActive)),
    None,
    None
);
d1_route_case!(
    d1_route_control_unknown_read,
    "unknown-read",
    Some(("active-checked-to-unknown", D1ControlSite::AppliedActive)),
    None,
    Some(
        "D3-specialized read: runtime active checked->unknown word eliminated; static route fail-closed by forward_ret WrongMember+WrongSource; denotation by child-body parity"
    )
);
d1_route_case!(
    d1_route_control_ordinary_read,
    "ordinary-read",
    Some(("initial-direct-to-unknown", D1ControlSite::AppliedInitial)),
    None,
    Some(
        "D3-specialized read: runtime initial direct->unknown word eliminated; static route fail-closed by forward_ret WrongMember+WrongSource; denotation by child-body parity"
    )
);
d1_route_case!(
    d1_route_control_direct_read,
    "direct-read",
    None,
    Some("drop-checked-frame-1"),
    Some(
        "D3-specialized read: runtime recursor drop-checked-frame-1 route eliminated; static producer covered by forward_ret ProducerSourceFromEntry; denotation by child-body parity"
    )
);
d1_route_case!(
    d1_route_control_misroute_direct_read,
    "misroute-direct-read",
    Some(("active-direct-to-checked", D1ControlSite::AppliedActive)),
    Some("drop-checked-frame-1"),
    Some(
        "D3-specialized read: runtime active direct->checked word + recursor drop eliminated; static route fail-closed by forward_ret WrongSource+ProducerSourceFromEntry; denotation by child-body parity"
    )
);

/// Durable invariant: a statically specialized read response preserves the
/// complete ordered effect/provenance trace and exposes exact InvalidOffset
/// without dispatching the malformed FsReadAt request.
// D3-RECUT (durable product): the governed Tail composed return now takes the
// forward SSA edge to the shared Ret block, so native observes exact
// InvalidOffset instead of the malformed ExitCode::Failure trap.
#[test]
fn fs_read_at_malformed_offset_narrows_to_invalid_offset() {
    in_large_stack_thread("rt-parity-read-offset", || {
        assert_narrowed_alike(
            "fs-read-at-offset-single",
            "rt_read_offset_stage",
            ken_runtime::HostOpV1::FsReadAt,
            "InvalidOffset",
        )
    });
}

// D3-RECUT (AC-SWEEP-INVALIDBOUNDS): rides the same Int narrow-failure lane and
// the same governed Tail forward SSA edge; native observes exact InvalidBounds.
#[test]
fn fs_read_at_malformed_window_narrows_to_invalid_bounds() {
    in_large_stack_thread("rt-parity-read-window", || {
        assert_narrowed_alike(
            "fs-read-at-window-single",
            "rt_read_window_stage",
            ken_runtime::HostOpV1::FsReadAt,
            "InvalidBounds",
        )
    });
}

/// Overlapping fault: the same malformed offset as
/// `fs_read_at_malformed_offset_narrows_to_invalid_offset`, against a handle
/// opened write-only so the *read* right is not held. The two cases are a
/// non-degenerate pair -- identical program and identical malformed offset,
/// differing only in whether the coincident resource fault exists -- so a
/// narrowing that ran in the wrong order would fail exactly one of them.
///
/// Before the repair the sentinel entered dispatch and rights won, surfacing
/// `RightNotHeld`; native synthesised `InvalidOffset`.
///
/// The coincident fault here is a *rights* fault rather than a liveness one
/// because the liveness shape is not compilable: constructing a closed-but-
/// referenced resource requires escaping it from its bracket, and escaping a
/// second `Resource` through a bracket currently fails native lowering with
/// `OrientedSubcontinuationPlanV1: checked Runtime frame marker was consumed
/// more than once`. That is a pre-existing native lowering limitation, not an
/// RT-PARITY regression, and is reported rather than worked around; the
/// rights fault discriminates the same narrowing-order property.
// D3-RECUT (durable product): the governed Tail composed return now takes the
// forward SSA edge to the shared Ret block, so native observes exact
// InvalidOffset instead of the malformed ExitCode::Failure trap.
#[test]
fn fs_read_at_malformed_offset_without_read_right_narrows_to_invalid_offset() {
    in_large_stack_thread("rt-parity-read-norights", || {
        assert_narrowed_alike(
            "fs-read-at-offset-overlap",
            "rt_read_norights_stage",
            ken_runtime::HostOpV1::FsReadAt,
            "InvalidOffset",
        )
    });
}

// -- FsWriteAt -----------------------------------------------------------
//
// Only `file_offset` is source-controllable. `writeAt` takes a `BufferSpan`,
// and no malformed span is constructible from checked source **at the landed
// surface**, so the `buffer_start`/`length` narrowings are not reachable here.
//
// That rests on the same empirical seal as the `BufferFreeze` case below --
// **not** on the privacy of `BufferSpan`'s constructor, which does not by
// itself establish that no public producer exists. The same qualifications
// carry over: the landed oracle's evidence is bounded and known
// enumeration-incomplete, `SEAL-2` owns the durable producer-enumeration gate,
// and if the seal or its future gate fails these narrowings owe executable
// coverage too. See
// `buffer_freeze_malformed_span_is_unconstructible_at_the_landed_surface`
// for the full statement of what that evidence does and does not support.
//
// Their coverage is the interpreter-level dispatch test, not this differential.

/// Durable invariant: a statically specialized write response preserves the
/// complete ordered effect/provenance trace and exposes exact InvalidOffset
/// without dispatching the malformed FsWriteAt request.
// D3-RECUT (durable product): the write-side governed Tail composed return takes
// the same forward SSA edge; native observes exact InvalidOffset. The prior
// RT-CLOSURE-BOUNDARY-LANE blocker (base 21fd46dc, pre-RT-SSA) is superseded --
// RT-SSA's response-owner specialization supplies the durable lane and the
// population control builds this write entry with a formed Tail authority.
#[test]
fn fs_write_at_malformed_offset_narrows_to_invalid_offset() {
    in_large_stack_thread("rt-parity-write-offset", || {
        assert_narrowed_alike(
            "fs-write-at-offset-single",
            "rt_write_writable_stage",
            ken_runtime::HostOpV1::FsWriteAt,
            "InvalidOffset",
        )
    });
}

/// Durable invariant: the programs of the population and mutation rows, with no
/// mutation, give the interpreter's answer and complete trace. Unlike the write
/// stage above, they are lowered in one attempt, so a count is that of the linked
/// program and a mutation cannot land in an attempt that is thrown away.
#[test]
fn stages_beside_a_bracket_narrow_to_invalid_offset() {
    in_large_stack_thread("rt-parity-beside-a-bracket", || {
        for (case, stage, operation) in [
            ("fs-read-at-offset-single", "rt_read_offset_beside_a_bracket_stage", ken_runtime::HostOpV1::FsReadAt),
            ("fs-write-at-offset-single", "rt_write_writable_beside_a_bracket_stage", ken_runtime::HostOpV1::FsWriteAt),
        ] {
            let ((), plans) = ken_runtime::with_static_response_feasibility_diagnostics(|| {
                assert_narrowed_alike(case, stage, operation, "InvalidOffset");
            });
            assert_eq!(plans.len(), 1, "{stage}: one attempt");
        }
    });
}

/// Overlapping fault: the same malformed offset against a file opened
/// read-only, so the write right is not held. Before the repair the sentinel
/// entered dispatch and rights won, surfacing `RightNotHeld`; native
/// synthesised `InvalidOffset`.
// D3-RECUT (durable product): the governed Tail composed return now takes the
// forward SSA edge to the shared Ret block, so native observes exact
// InvalidOffset instead of the malformed ExitCode::Failure trap.
#[test]
fn fs_write_at_malformed_offset_without_write_right_narrows_to_invalid_offset() {
    in_large_stack_thread("rt-parity-write-readonly", || {
        assert_narrowed_alike(
            "fs-write-at-offset-overlap",
            "rt_write_readonly_stage",
            ken_runtime::HostOpV1::FsWriteAt,
            "InvalidOffset",
        )
    });
}

/// Promise class: durable invariant. The two response-owner materialization
/// authorities must not fabricate a performing route when both are suppressed.
///
/// MEASURED: on the same checked write fixture, ETR-only and relay-only each
/// build, while suppressing both reaches one relay-promotion site and refuses
/// before artifact emission at the exact BufferAllocate edge with typed planner
/// cause. CLAIMED: route C requires an installed performing owner at that edge.
/// THE GAP: the adjacent unsuppressed parity test pins the positive execution;
/// these build-only controls assert the refusal, not effect execution or an
/// unclassified native runtime terminal under ETR-only suppression.
#[test]
fn suppressing_both_materialization_authorities_refuses_at_the_relay_edge() {
    in_large_stack_thread("rt-parity-write-both-suppressed", || {
        let (relay_only, relay_only_applications) = ken_runtime::with_suppressed_relay_promotion(
            build_write_stage_for_materialization_control,
        );
        assert_eq!(
            relay_only_applications, 0,
            "an unsuppressed ETR plane has no relay-only promotion to suppress"
        );
        relay_only.expect("relay-only suppression must still build the write stage");

        let etr_only = ken_runtime::with_suppressed_execute_then_resume_response(
            build_write_stage_for_materialization_control,
        );
        etr_only.expect("ETR-only suppression must still build the write stage");
        assert!(ken_runtime::suppressed_execute_then_resume_response_is_exact());

        let (both, relay_applications) = ken_runtime::with_suppressed_relay_promotion(|| {
            ken_runtime::with_suppressed_execute_then_resume_response(
                build_write_stage_for_materialization_control,
            )
        });
        assert_eq!(
            relay_applications, 1,
            "one source requires independent relay promotion under ETR suppression"
        );
        let error = both.expect_err("both authorities suppressed must refuse before emission");
        assert_eq!(error.code().as_str(), "N0003");
        let ken_elaborator::compiler_driver::NativeProgramBuildError::Packaging(packaging) = error
        else {
            panic!("both suppressed must refuse in the native planner")
        };
        assert_eq!(
            packaging.stage,
            ken_runtime::ObjectLinkerPackagingStage::ObjectEmission
        );
        assert_eq!(
            packaging.source_cause,
            Some(ken_runtime::LoweringCause::PlannerInvariant)
        );
        assert!(packaging.reason.contains(MATERIALIZATION_SUPPRESSED_RELAY_REFUSAL)
            && packaging.reason.contains("has no performing route"),
            "wrong checked BufferAllocate-route refusal: {}", packaging.reason);
        assert!(ken_runtime::suppressed_execute_then_resume_response_is_exact());
    });
}

// -- D3 forward-SSA-edge mutation controls retired -----------------------
//
// The former `forward_ret_edge_*` rows could mutate only a formed forward edge.
// A's bracket settlement is live (the user96 trap) but returns before those
// edge mutations; B's emitted edge has no observed live consumer on these
// fixtures. These controls therefore have no live edge-consumer discriminator.
// Do not retarget them to B or count a settlement hit as an edge mutation.

// -- BufferFreeze --------------------------------------------------------

const SPAN_PROBE: &str = r#"program capabilities FS FullAccess
const rt_probe_span : BufferSpan = __RT_PARITY_SPAN__

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
ProgramCaps.MkProgramCaps cap |-> host_pure FullAccess ExitCode ExitCode.Success
  }
"#;

fn elaborates(
    span_expression: &str,
    result_type: &str,
    imports: &str,
) -> Result<(), ken_cli::RunError> {
    let source = SPAN_PROBE
        .replace("__RT_PARITY_SPAN__", span_expression)
        .replace(": BufferSpan", &format!(": {result_type}"))
        .replacen(
            "program capabilities FS FullAccess\n",
            &format!("program capabilities FS FullAccess\n{imports}"),
            1,
        );
    ken_cli::run_program_effect_observation(
        &source,
        ken_cli::SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/packages")],
        &[],
        &[],
        b".",
        &mut ken_interp::CaptureHost::new(Vec::new()),
    )
    .map(|_| ())
}

/// `BufferFreeze` has no executable *narrowing* case, because no malformed span
/// is constructible from checked source **at the landed surface**.
///
/// That is an **empirical finding about the code as it stands**, not a derived
/// closure result. The distinction is load-bearing, and it is spelled out
/// because two earlier revisions of this comment claimed more than the evidence
/// supports: the first inferred it from constructor-name privacy, and the
/// second inferred it from an empty oracle result. Both were blocked.
///
/// **What is established.** Source-level span forgery is rejected today:
/// `PrivateBufferSpan` and the now-sealed `write_all_advance_span` are both
/// unnameable from checked source, pinned below. An independent adversary sweep
/// (SPAN-SEAL) separately found the seal holds, including a wrapped-inclusive
/// search and direct forgery attempts.
///
/// **What the landed oracle does and does not give.** `px8f_buffer_io_surface`
/// asserts that the set of public globals whose result type is `BufferSpan` is
/// empty, along three axes: modulo definitional equality
/// (`buffer_span_producer_closure_reduces_transparent_type_aliases`); over
/// declarations **and** constructors
/// (`buffer_span_producer_closure_resolves_public_constructors`); and with a
/// loud failure for any public id in neither category
/// (`buffer_span_producer_closure_rejects_unknown_public_ids`).
///
/// That evidence is **bounded and known enumeration-incomplete**. The walk is
/// head-only; it considers only ids already present in `env.globals`; and it
/// loads only the prelude plus the `Buffer` and `IO` catalog packages. It
/// therefore does not see wrapped result positions, class fields -- which are
/// source-reachable producers outside `env.globals` -- or producers in other
/// catalog packages, and its loud-failure arm totalizes classification only
/// *within* that partial enumeration.
///
/// **So an empty result from that oracle does not entail that every span
/// reaching `freeze` is host-minted, and nothing here makes that inference.**
/// Labelling the oracle "test-derived rather than proof" would not repair the
/// implication; it would only describe an insufficient test. The oracle is
/// corroborating evidence over the fragment it covers, and no more.
///
/// **`SEAL-2` owns the durable producer-enumeration gate.** It is deliberately
/// not built here.
///
/// **If this empirical seal breaks, or its future gate fails, `BufferFreeze`
/// owes executable single-fault and overlap differential coverage.** The
/// narrowing guards remain correct defense-in-depth and stay covered at the
/// dispatch boundary by
/// `eval::px5b_effect_observation_tests::rt_parity_buffer_freeze_*` and
/// `rt_parity_malformed_freeze_bounds_precede_closed_resource`.
///
/// **On the `TransferCount` pin below -- verified but ungated.** `TransferCount`
/// has no public producer empirically at the landed surface: every public
/// declaration mentioning it consumes one, and `PrivateTransferCount` is
/// sealed. That is a grep-verified fact with **no oracle behind it** -- the
/// landed oracle covers `BufferSpan` only, so nothing would catch a future
/// public `TransferCount` producer. That gap is also `SEAL-2`'s, and the pin is
/// retained here as defense in depth rather than as a load-bearing premise.
#[test]
fn buffer_freeze_malformed_span_is_unconstructible_at_the_landed_surface() {
    // Both private span producers are unnameable from checked source. This pins
    // the empirical seal at the differential layer; it does not enumerate the
    // producer surface, which is SEAL-2's job.
    for forged in [
        "PrivateBufferSpan (sub_int 0 1) Zero",
        "PrivateBufferSpan (0 : Int) Zero",
    ] {
        let error = elaborates(forged, "BufferSpan", "")
            .err()
            .unwrap_or_else(|| panic!("a source-forged BufferSpan must not elaborate: {forged}"));
        assert!(
            matches!(error, ken_cli::RunError::Elaboration(_)),
            "PrivateBufferSpan must be absent from source scope; got {error:?}"
        );
    }
    let error = elaborates(
        "write_all_advance_span rt_seed_span rt_seed_count",
        "BufferSpan",
        "",
    )
    .err()
    .expect("the sealed span transform must not elaborate");
    assert!(
        matches!(error, ken_cli::RunError::Elaboration(_)),
        "write_all_advance_span must stay sealed: it was the public transform \
         that defeated the earlier privacy argument; got {error:?}"
    );
    // Defense in depth, verified but ungated -- see SEAL-2 in the doc comment.
    let error = elaborates("PrivateTransferCount Zero Zero", "TransferCount", "")
        .err()
        .expect("a source-forged TransferCount must not elaborate");
    assert!(
        matches!(error, ken_cli::RunError::Elaboration(_)),
        "PrivateTransferCount must be absent from source scope; got {error:?}"
    );

    // Control: a public constructor of the same shape does elaborate, so the
    // rejections above are about scope and not about the probe's own form.
    elaborates(
        "MkBufferWindow (sub_int 0 1) (1 : Int)",
        "BufferWindow",
        "import Capability.Process.Exit (host_pure)\n\
         import Capability.System.Buffer (BufferWindow, MkBufferWindow)\n",
    )
        .expect("control: the public window constructor elaborates from source");
}

#[cfg(target_os = "linux")]
/// Promise class: durable invariant. Recut option-2 coverage
/// (Architect evt_55jt2yydg0661). The concrete "real-but-unrelated owner
/// substituted" arm of the SubstituteUnrelatedOwnerRoot mutation lost its only
/// exerciser under the recut: its sole prior host (the px8f writeAll fixture)
/// degraded to the empty-traversal 0-owner case (writeAll's responses are now all
/// Deferred), so every writeAll unrelated-owner-root run duplicates
/// suppress-graph-claims and the distinct real-owner substitution went uncovered.
/// This drives the SAME existing mutation against a program that carries real
/// specialization owners (the rt_parity READ stage), so a concrete unrelated legal
/// static-body owner is substituted as the retained-unit traversal root and the
/// retained body reaches its "has no graph-derived call target in this unit"
/// rejection from a genuine unrelated root, not the degenerate empty one.
#[cfg(target_os = "linux")]
const OPTION2_UNRELATED_OWNER_CHILD: &str = "KEN_RT_OPTION2_UNRELATED_OWNER_CHILD";

#[cfg(target_os = "linux")]
fn assert_option2_unrelated_owner_child() {
    let source = parity_source("rt_read_offset_stage");
    // HS7 fallback RETIREMENT (Architect evt_28ga3szctktee). The CONCRETE
    // SubstituteUnrelatedOwnerRoot "must not compile" arm is UNREACHABLE under the
    // reverted single-read fixture family. It needs an UNRELATED legal static-body
    // owner as the substitution SOURCE -- effectively >= 2 distinct legal
    // static-body owners, the SAME population ruled non-constructible for the
    // retarget >= 2-owner arm (sequencing captures cap -> not Specialized; a 2-arm
    // branch's recursion-bearing arm-frames collide in one oriented segment via
    // shared-parent inheritance -> checked endpoints do not compose,
    // erasure.rs:1252-1296). Counting Specialized owners (the retired >= 1
    // precondition) guarded the WRONG population: with no unrelated owner the
    // mutation degenerates to the empty traversal and forms NO illegal program, so it
    // CORRECTLY compiles (the mechanism did not fail to reject -- no illegal program
    // was constructed). Retire the arm as a diagnosed guard on the unrelated-owner
    // population, cited to the reachability finding: assert the degenerate is reached
    // (never a vacuous pass). The parent asserts the empty-traversal provenance line.
    let root = output_dir("option2-unrelated-owner-root");
    let result = ken_runtime::with_retained_unit_call_target_mutation(
        ken_runtime::RetainedUnitCallTargetMutation::SubstituteUnrelatedOwnerRoot,
        || {
            ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &checked_catalog_roots(),
                "rt_parity_option2_unrelated_owner",
                root.path(),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
        },
    );
    result.expect(
        "with no unrelated legal static-body owner under the single-read family, \
         SubstituteUnrelatedOwnerRoot degenerates to the empty traversal and forms no \
         illegal program -- it must compile (unreachable-retirement, cited to the \
         >= 2-distinct-legal-owner reachability finding)",
    );
}

#[cfg(target_os = "linux")]
/// Promise class: durable invariant -- HS7 unreachable-retirement (Architect
/// evt_28ga3szctktee). The CONCRETE "real-but-unrelated owner substituted" arm of
/// SubstituteUnrelatedOwnerRoot is UNREACHABLE under the reverted single-read
/// fixture family: it needs an unrelated legal static-body owner as the substitution
/// SOURCE -- effectively >= 2 distinct legal static-body owners, the same population
/// ruled non-constructible for the retarget >= 2-owner arm. With none, the mutation
/// degenerates to the empty traversal and forms no illegal program, so it correctly
/// compiles (the mechanism did not fail to reject; no illegal program was formed).
///
/// The CHILD (spawned with the mutation active on the rt_parity READ stage) asserts
/// that compile-success; the PARENT captures the child's stderr and asserts the
/// empty-traversal provenance ("no unrelated legal static-body owner exists"),
/// documenting the non-constructibility rather than a concrete substitution that
/// cannot occur -- a diagnosed guard on the unrelated-owner population, cited to the
/// reachability finding, never a vacuous pass. It reds again if the mechanism ever
/// makes an unrelated owner constructible for this family.
#[test]
fn substitute_unrelated_owner_root_reds_on_a_specialized_owner_program() {
    if std::env::var_os(OPTION2_UNRELATED_OWNER_CHILD).is_some() {
        in_generated_entry_stack_thread(
            "rt-parity-option2-unrelated-owner-child",
            assert_option2_unrelated_owner_child,
        );
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "substitute_unrelated_owner_root_reds_on_a_specialized_owner_program",
            "--nocapture",
        ])
        .env(OPTION2_UNRELATED_OWNER_CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("spawn option-2 unrelated-owner child");
    assert!(
        output.status.success(),
        "option-2 child failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no unrelated legal static-body owner exists"),
        "option-2 RETIRED (unreachable): under the reverted single-read family the \
         unrelated-owner substitution SOURCE is non-constructible, so the mutation must \
         degenerate to the empty traversal ('no unrelated legal static-body owner \
         exists') and compile -- it must NOT reach a concrete substitution that cannot \
         occur under this family; stderr:\n{stderr}"
    );
}

/// Promise class: durable Process execution differential. MEASURED: the
/// checked native and fresh interpreter smoke agree on the ordered canonical
/// (operation, request, outcome) pairs and on terminal status. CLAIMED:
/// B2's promoted Process host operations preserve the reference evaluator's
/// effects rather than merely emitting an object. THE GAP: argv, null and
/// live-child programs have separate F parity rows with full bindings.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn px10_native_process_operation_pairs_match_fresh_interpreter() {
    const SOURCE: &str = include_str!("fixtures/px10_child_wait_smoke.ken");
    // The same smoke's native path completed on the stated 16 MiB worker in
    // px10_spawn_plan_wait; this independent binary provisions it explicitly.
    std::thread::Builder::new()
        .name("rt-parity-px10-smoke".to_owned())
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let root = tempfile::tempdir().expect("isolated Process root");
            let source = SOURCE.replacen(
                "program capabilities FS FullAccess, Process\n",
                "program capabilities FS FullAccess, Process, RootExecution Allow\n",
                1,
            );
            assert_ne!(source, SOURCE, "the smoke capability header moved");
            let roots = checked_catalog_roots();
            let mut host = ken_interp::PosixHost::new_at(root.path());
            let reference = ken_cli::run_program_effect_observation(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots,
                &[],
                &[],
                root.path().as_os_str().as_encoded_bytes(),
                &mut host,
            )
            .expect("fresh checked interpreter Process smoke");
            let built = ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots,
                "rt_parity_px10_smoke",
                root.path().join("native"),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
            .expect("native Process smoke builds");
            let native = ken_runtime::run_bound_process_effect_observation(
                &built.artifact,
                &ken_runtime::NativeEffectRunOptionsV1 {
                    arguments: Vec::new(),
                    environment: Vec::new(),
                    cwd: root.path().to_owned(),
                    plan_hash: built.plan_transport_hash,
                },
            )
            .expect("native Process smoke executes");
            let pairs = |observation: &ken_runtime::EffectObservation| {
                observation
                    .effect_trace
                    .iter()
                    .map(|event| {
                        (
                            event.operation,
                            event.request.clone(),
                            event.outcome.clone(),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(native.exit_status, reference.exit_status);
            assert_eq!(native.terminal_exit, reference.terminal_exit);
            assert_eq!(native.terminal_error, reference.terminal_error);
            assert_eq!(pairs(&native), pairs(&reference));
            assert!(pairs(&reference)
                .iter()
                .any(|(operation, _, _)| *operation == ken_runtime::HostOpV1::ProcessWait));
        })
        .expect("stated Process parity worker")
        .join()
        .expect("Process parity worker completed");
}

const FRESH_POPULATION_P1: &str =
    include_str!("fixtures/rt_checked_ih_fresh_result_population_p1.ken");
const FRESH_POPULATION_P2: &str =
    include_str!("fixtures/rt_checked_ih_fresh_result_population_p2.ken");

fn fresh_population_differential(case: &str, source: &str) -> Differential {
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    // Use the nested pipe-read fixture budget to test captures, not capacity.
    profile.invocation.nodes = 80;
    profile.invocation.words = 64 * 8;
    differential_source(case, source, profile)
}

/// Promise class: durable invariant. Two sibling closures can consume the
/// same fresh Ret child without choosing one of the closures.
#[test]
fn checked_ih_fresh_result_capture_population() {
    use ken_runtime::CheckedIhContinuationInheritanceObservation as Row;

    fn final_frame(rows: &[Row]) -> Vec<&Row> {
        // The pipe cleanup is the last active frame in each fixture's
        // occurrence order. Resolve that frame separately in each build. The
        // read stands beside a bracket, and each way to its answer resumes there.
        let frame = rows.iter().map(|row| row.active_frame_origin).max();
        let selected: Vec<_> = rows
            .iter()
            .filter(|row| Some(row.active_frame_origin) == frame)
            .collect();
        assert!(selected.len() > 1, "each way to the answer inherits the pipe cleanup");
        assert!(
            selected.iter().all(|row| row.fresh_result_captures == selected[0].fresh_result_captures),
            "every way to the final frame reaches the same closures: {selected:?}"
        );
        selected
    }

    fn assert_ret_child(row: &Row) {
        assert_eq!(
            row.fresh_result_capture_count,
            row.fresh_result_captures.len()
        );
        assert_eq!(
            row.fresh_result_constructor_child,
            format!(
                "ConstructorChild {{ frame_origin: StaticOriginId({}), field_position: 0 }}",
                row.active_frame_origin
            )
        );
    }

    in_large_stack_thread("rt-fresh-population", || {
        let (p2, p2_rows) =
            ken_runtime::with_checked_ih_continuation_inheritance_observations(|| {
                fresh_population_differential("fresh-population-p2", FRESH_POPULATION_P2)
            });
        assert_eq!(p2.native, p2.interpreted);
        assert_eq!(p2.native.exit_status, 0);
        let p2_final = final_frame(&p2_rows);
        let p2_row = p2_final[0];
        assert_eq!(p2_row.fresh_result_capture_count, 2);
        assert_eq!(
            p2_rows
                .iter()
                .filter(|r| r.fresh_result_capture_count == 2)
                .count(),
            p2_final.len(),
            "only the final frame has two closures"
        );
        for row in p2_final {
            assert_ret_child(row);
        }
        let [(first, _), (second, _)] = p2_row.fresh_result_captures.as_slice() else {
            unreachable!("P2 has two members");
        };
        assert!(first < second, "P2 names two distinct, ordered closures");

        let (p1, p1_rows) =
            ken_runtime::with_checked_ih_continuation_inheritance_observations(|| {
                fresh_population_differential("fresh-population-p1", FRESH_POPULATION_P1)
            });
        assert_eq!(p1.native, p1.interpreted);
        assert_eq!(p1.native.exit_status, 0);
        for row in final_frame(&p1_rows) {
            assert_eq!(row.fresh_result_capture_count, 1);
            assert_ret_child(row);
        }
    });
}

generated_entry_checked_case!(
    continuation_inheritance_earlier_result_p2,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "earlier-result-p2",
    "an earlier transport source result was substituted into the fresh-result destination"
);
generated_entry_checked_case!(
    continuation_inheritance_later_capture_parameter_count_p2,
    CONTINUATION_INHERITANCE_MUTATION_CHILD,
    in_large_stack_thread,
    assert_continuation_inheritance_mutation_child,
    "later-capture-parameters-p2",
    "the fresh-result destination does not reference its exact existing boundary-closure environment record"
);
