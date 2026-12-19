---
id: LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT
title: "datagram_probe native-build stops at E0079 idle_events [host_computation_argument]: a HostIO computation passed as a call argument is refused because native code would run it at the call. Lower it so it runs only where the callee uses it, as the interpreter does"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-HOST-CLOSURE-PARTIAL-APPLICATION]
blocks: [LINUX-ABI-EXIT-DATAGRAM-PROBE]
github: null
origin: "Next datagram refusal after HOST-CLOSURE AC-1 a417d3312, measured by language-qa evt_5rt159418ct03 and accepted as a residual by the Architect evt_23h8sk79q1kax. L1b language, operator 2026-11-27. Steward-framed 2026-12-17."
---

# A HostIO argument runs where the callee uses it

## Objective

`ken native-build examples/datagram_probe/datagram_probe.ken` gets past
`idle_events`: a call argument that is a HostIO computation lowers to
native code that performs it only where, and as often as, the callee runs
it. This matches the interpreter's behaviour, and no other refusal is
weakened.

## Settled inputs

- **Refusal.** `refuse_performing_argument` (`erasure.rs` ~:1102-1127) raises
  `host_computation_argument` when
  `runtime_expression_performs(argument, performing)` holds under a
  performed-member authority. Its comment states the hazard: native code would
  run the computation at the call, but the interpreter runs it never, once or
  many times.
- **Measured at `a417d3312`** (language-qa `evt_5rt159418ct03`): release
  native-build exits 1 with
  `E0079 ... idle_events [host_computation_argument] ... performs a HostIO computation when the call is made`.
  QA mapped it to `server_datagrams`'s `next (responder_next ...)` from the
  source only. In `idle_events` itself,
  `checked (Nonblocking Signal) Unit (signal_claim_take AFull claim) 28 (λsignal. ...)`
  passes a HostIO computation by position. Neither mapping is measured.
- **Existing pins.** `rt_native_nonroot_hostio_effect_answer.rs` pins
  `host_computation_argument` on `h1`, `h2`, `h3`, `j1` and `l1`. Each pin
  either flips with a stated reason or keeps the refusal because its argument
  stays unsound to defer.

## Acceptance

- **AC-0.** At the build head (HOST-CLOSURE landed or stacked), log the exact
  checked path, callee, formal and argument for the `idle_events` refusal, and
  for each of the five pinned rows. Classify each one: the callee uses the
  formal exactly once in tail position, or uses it zero times, many times, or
  under a binder. Bring the classification and a lowering proposal to the
  Architect before building. The design ruling sets AC-1's shape.
- **AC-1.** The datagram row moves past `idle_events`. Report the next refusal,
  or the artifact hashes if the build completes. A fixture where the callee runs
  the argument zero times, and one where it runs it twice, gives the same native
  and interpreter output streams. A test is red at the base with
  `host_computation_argument`.
- **AC-2.** Reverting the lowering reddens the AC-1 rows, and each of the five
  pinned rows is accounted for. Name each row and assertion.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stops

Hand back if:
- the fix performs the argument at the call site in any case where the
  interpreter would not (the zero-use fixture must not perform);
- it needs a kernel change, a new HostIO primitive, or a `catalog/` edit.

Checks: 4 fired: the obligation is the measured E0079 line at
`a417d3312`; the argument path is unmeasured, so AC-0 logs it before any
design. 8 fired: "the build gets past `idle_events`" is also what a
deleted guard produces, so AC-1 requires zero-use and two-use stream
parity, and the first stop forbids eager performance.
