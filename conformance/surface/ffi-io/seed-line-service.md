# Line-service transition laws — conformance seed

Format: `../../README.md`.
Architect AC-0: `evt_7a9dbym16at6v` on base
`6f9c80ab1a90681ddc3fd529ad8cd182f98a68c5`.
Public contract to be encoded at
`catalog/packages/Capability/Net/LineService.ken.md`.

The package is introduced by this WP's implementation; the cases describe
its planned public API and are not current-main executable tests. These are
authored acceptance expectations for the pure public package. They do not
establish the example program, socket behavior, or native behavior. The
Architect reports that `ken check` accepted the control and
rejected both twins in the AC-0 D0; CV did not independently rerun those
checks or the official conformance runner. No CI, publication, or landing
result is claimed.

## surface/ffi-io/line-service-laws-on-two-open-connections

- promise class: durable invariant.
- spec: Architect AC-0 `evt_7a9dbym16at6v`; package contract at
  `catalog/packages/Capability/Net/LineService.ken.md`.
- given: in a fresh source importing the public LineService names used
  below and `IsTrue`, `leq_nat` from `Core.Classes.LawfulClasses`, define
  `two_open` as `MkServiceState Serving` with two
  `SlotOpen (Nil UInt8) request_limit Zero` entries. Define `after_end`
  as `step_state (service_step two_open (ConnectionEnded Zero))`, and
  `pending_only` as the one-event list `[ConnectionPending]`. Assert
  `Equal Bool (is_open Zero (state_slots after_end)) False = Proved` and
  `Equal Bool (is_open (Suc Zero) (state_slots after_end)) True = Proved`.
  Assert the public law application with type
  `IsTrue (stays_open (close_scope (ConnectionEnded Zero)) (Suc Zero)
  (state_slots two_open) (state_slots after_end))`, proved by
  `other_connections_stay_open two_open (ConnectionEnded Zero) (Suc Zero)`.
  Assert by `Proved` that
  `Equal Bool (any_accept (run_events two_open
  (Cons ServiceEvent StopRequested pending_only))) False`; assert the
  same proposition using `no_accept_after_stop two_open pending_only`.
  Finally, for an open parameter `received : List UInt8`, apply
  `responses_need_complete_requests two_open Zero received` to the
  proposition `IsTrue (leq_nat (replies_in (step_actions (service_step
  two_open (BytesReceived Zero received)))) (newline_count received))`.
- expect: the source is accepted, including the direct controls and public
  theorem applications.
- claimed: the public other-connections, stop, and complete-request laws
  are usable by a client on these inputs.
- gap: this does not establish the universal theorem bodies or run the
  interpreter loop. The response-bound application is over an open byte
  list; it does not establish a closed proposition about concrete bytes.
- why: ending connection zero closes its slot while leaving the second
  slot open. Once stopped, the service is absorbing, so the pending event
  does not accept. The open-list application checks the public response
  bound without asking the kernel to decide concrete byte framing.

## surface/ffi-io/line-service-end-preserves-other-slot

- promise class: durable invariant.
- spec: Architect AC-0 `evt_7a9dbym16at6v`; package contract at
  `catalog/packages/Capability/Net/LineService.ken.md`.
- given: use the same accepted prefix and `after_end` state as the control.
  Append `other_connection_closes_too`, asserting by `Proved` that index
  `Suc Zero` is closed in `after_end`.
- expect: the prefix is accepted; the appended false proposition is
  refused with `KernelRejected`. Do not pin a finer error variant, stage,
  span, or message.
- claimed: `ConnectionEnded Zero` does not close the other open slot.
- gap: this checks one two-slot state and one event, not every error path
  or connection index.
- why: the control asserts that this same slot remains open. A transition
  that closes every connection on `ConnectionEnded Zero` would admit this
  false twin and fail the control.

## surface/ffi-io/line-service-accepts-before-stop

- promise class: durable invariant.
- spec: Architect AC-0 `evt_7a9dbym16at6v`; package contract at
  `catalog/packages/Capability/Net/LineService.ken.md`.
- given: use the same accepted `two_open` and `pending_only` definitions.
  Append `unstopped_service_accepts_nothing`, asserting by `Proved` that
  `Equal Bool (any_accept (run_events two_open pending_only)) False`.
- expect: the prefix is accepted; the appended false proposition is
  refused with `KernelRejected`. Do not pin a finer error variant, stage,
  span, or message.
- claimed: a pending connection is accepted while the service is Serving;
  the no-accept guarantee depends on a preceding `StopRequested`.
- gap: this checks one pending event and state, not other event sequences.
- why: unlike the control, this sequence omits `StopRequested`. The
  correct transition emits `AcceptConnection`, so the no-accept claim is
  false. A transition that suppresses all accepts would admit this twin
  and fail the stopped control.

## Boundary and provenance

`Proved` cannot decide the closed byte-framing propositions described in
AC-0: `token_of` tests a `UInt8` through `uint8_to_int` and `eq_int`, which
the kernel does not reduce on a concrete byte. AC-0 reports that after a
literal newline byte, `is_open (Suc Zero)` for the untouched slot reduces
to `True` and is accepted, but `is_open Zero` for the affected slot is
refused both as `True` and as `False`. That does not establish byte framing.
The seed therefore tests framing only through the open
`responses_need_complete_requests` application. Concrete byte behavior
belongs to the interpreter rows, not these package-law cases.

Provenance: first-party Ken materials only, namely the Steward frame and
Architect AC-0 plus its D0 seed examples. No external references,
`local/refs`, or copyleft material were consulted. The D0 package is a
worked reference, not an implementation patch.