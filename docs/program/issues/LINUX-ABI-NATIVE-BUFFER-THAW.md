---
id: LINUX-ABI-NATIVE-BUFFER-THAW
title: "The line service thaws reply bytes into a buffer before sending them, and BufferThaw is RepresentedUnavailable on the native lane, so the line service cannot build natively whatever else lands. Lower BufferThaw natively, so a natively built program that thaws bytes into a buffer and sends the span behaves exactly as the interpreter does"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [LINUX-ABI-BUFFER-THAW-STREAM-RELEASE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "docs/program/10-linux-abi-completion.md §6 exit: both programs run as native binaries, and every catalog operation is NativeTested or carries a runtime probe for its unavailability. examples/line_service calls thaw; spec 38 §1.7.1 keeps BufferThaw RepresentedUnavailable. Operator: \"Order the linux ABI campaign as you see fit\"; L1b runs Linux ABI nodes that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# Buffer thaw runs natively

## Objective

A natively built program that thaws immutable `Bytes` into a held buffer
and uses the returned span builds and runs. It copies the same range,
refuses the same inadmissible ranges before any host call, and reports
the same `Closed` and `InvalidBounds` outcomes as the interpreter.
`BufferThaw` becomes `NativeTested`.

## Settled inputs (main `b3b298915`; anchors re-checked at release)

- **The contract.** Spec 38 §1.7.1 (`38-ffi-io.md:660-686`) defines
  `thaw`. The checked wrapper does the range checks and mints the span,
  and the host only rechecks and copies, returning `Unit`. The paragraph
  at `:683-686` keeps it `RepresentedUnavailable` natively, refusing with
  `N0001`.
- **The host operation exists.** `BufferThaw = 0x040A`
  (`ken-host/src/effect_v1.rs:145`), and its ABI catalog row is
  `unavailable` (`effect_abi_v1.catalog:170`).
- **The rows.** `linux_abi_buffer_thaw_stream_release.rs` holds the
  interpreter rows (`:76`, `:144`). It also holds the sentinel
  `thaw_only_program_refuses_native_at_buffer_thaw` (`:215`, `FSOp.1034`),
  which retires with this node. Its fixtures are `buffer_thaw.ken`,
  `buffer_thaw_only.ken` and `buffer_thaw_send.ken`.
- **AC-0 is ruled (Architect `evt_4tc05ak376458`, D0 on `65fbdca86`).**
  The request is the attested `BufferThawRequestV1` (resource, start,
  bytes slice; offsets 0, 8, 16, 24). The ruling also gives the emitter
  arm, the host decode arm, the seat contract (seat 1 `carried_exact_int`,
  seat 2 `carried_bytes`), the reply lists, the full census and the
  §1.7.1 text. The D0 diff is at `/workspaces/ken/.scratch/
  architect-rulings/thaw-d0/d0.diff`.
- **The blocker (MEASURED, not localized).** With that emitter, every
  thaw program refuses with N0003 "RecursiveResidual: the bound
  context's worker Parameter and Capture runs disagree with the residual
  schema". That includes `buffer_thaw_only.ken`, a single valid thaw.
  Two controls build with exec equal to run: a recursive Nat count over
  `bytes_to_list`, and the same Nat captured across a native `withBuffer`
  continuation (`arch_probe_budget.ken`, `arch_probe_capture.ken` in the
  archive). So the refusal comes from thaw's own composition:
  `private_thaw_admitted`'s Vis continuation captures `buffer`, `start`
  and the recursive budget, and `private_thaw_result` mints the span.
- **The send fixture cannot build natively as written.** It applies
  `bytes_slice` to a runtime argv value, which refuses N0001 at
  `PrimitiveCall`, with or without thaw.
- **The pattern.** The native stream operations, which are
  `NativeTested`, and `close_socket_peer_eof_and_settlement_are_native`
  (`:197`) are the paired-row form.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering of `BufferThaw` as ruled, and the repair of the
RecursiveResidual refusal on thaw's composition, wherever it lives in the
Runtime lowering. Also in scope: paired rows, a native-eligible send
fixture, the sentinel's retirement, and the census sites the ruling
lists. Two children go with the candidate: the §1.7.1 status sentence
(Spec) and the `seed-buffer-thaw.md:89-108` transition case (CV). Both
land only with a passing AC-1. The line service example and its
sentinel are unchanged; HOSTIO and its follow-on own them. There is no
new operation, wire code or `IOError` constructor.

## Acceptance

- **AC-0.** Ruled; see Settled inputs.
- **AC-0b (localize, before the repair).** With the ruled emitter
  applied, reduce `buffer_thaw_only.ken`'s RecursiveResidual to the
  worker and residual schema runs that disagree. Name the producer, and
  have the Architect rule the repair before it is written. A control that
  builds today, such as the two archive probes, must still build after
  the repair.
- **AC-1.** Paired rows, exec = run with identical stdout, stderr and exit
  status:
  - `buffer_thaw.ken`, covering the exact range, the upper-bound
    equality, and an invalid admission that dispatches nothing;
  - `buffer_thaw_send.ken`, where the thawed bytes reach the stream peer.
    It thaws the argv `Bytes` directly, without `bytes_slice`, and the
    peer expects the whole argument.

  Each row's base twin refuses with `N0001` at `FSOp.1034`.
- **AC-2.** A mutation that copies one byte fewer in the native emitter
  reddens the send row; it is restored byte-identically. The existing
  stream and close rows pass by name.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Base

Build the candidate on the squash of PX12-NATIVE-REARM-NONBLOCKING-PARITY
Inc 1. That increment edits the same rosters, so the counts go 62 to 63.
The AC-0b localization may start on the current main before that squash
lands.

## Stop conditions

- `buffer_thaw.ken`'s literal invalid admissions reach the folded-branch
  N0003. That row then waits for RT-NATIVE-RESPONSE-OWNER-FOLDED-BRANCH,
  and the other rows proceed.
- The RecursiveResidual repair needs a kernel, surface, spec or prelude
  change.

- A row needs a new host facility, operation, wire code or `IOError`
  constructor.
- Native and interpreter lanes disagree on a ruled outcome, and the
  disagreement is in the host executor rather than the native lowering.
