---
id: RT-NATIVE-RELAY-RESUME-ROW-NAMES-SPECIALIZATION
title: "A recursive function with a static function parameter cannot build natively when it opens two buffers one after the other. Give a relay's resume row, and a deferred response's row, the specialization they belong to"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "AC-1 of RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT, evt_68s4mw4r0j736: datagram_probe's next first refusal. Architect rulings evt_64mpznwm6h6y6 and evt_1px780zs3hvq1. L1b, operator 2026-11-27. Steward-framed 2026-12-23."
---

# Two buffers in sequence, under a static function parameter

## Objective

`examples/datagram_probe` gets past its current refusal. A recursive function
with a static function parameter that opens one buffer after another, or that
is called with two different closures, builds natively and equals `ken run`.

## Fixed inputs (measured on NESTED-BRACKET-PLACEMENT `fbfca765f`)

- **The refusal**, for both programs below and for `datagram_probe`:
  "ClosureArgument: an occurrence in decl:native-program::stage has a plan
  owned per declaration, which a closure-argument specialization does not
  own". Only the function's name differs.
- **Two sources**, both in the checked-IH and response planning of
  `planning/static_transition/`:

| record | key today | program that shows it |
|---|---|---|
| a pending-Vis relay's resume row, `PendingVisRelayResume::Row` | the seat alone | `two_buffers_in_sequence.ken` |
| a deferred response's row | its place in the source | `nest_in_closure_two_functions.ken` |

  Both programs are in
  `crates/ken-cli/tests/fixtures/native_closure_argument_nested_bracket/`,
  with the row `records_without_a_specialization_are_refused_by_name`.
- **Two arms refuse the first:** two relays at one seat whose entry inputs
  differ, and a capturing worker at a seat with any relay.
- **Without the named refusal** `datagram_probe` ends in N0003, "two relay
  continuations at one checked-IH seat disagree on their entry inputs". So its
  relays do differ, and picking either one is wrong code.
- One build of `datagram_probe` takes about 40 minutes. Use the two small
  programs to develop, and `datagram_probe` once for the prototype and once for
  the candidate.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: what names a relay and a deferred row (the
specialization, the capturing worker, or both), who mints the name, and every
reader of the two records that must use it. Then the repair of both. If they
need different names, land the relay's first: it is the one `datagram_probe`
needs.

## Acceptance

- **AC-1.** The two programs build and equal `ken run`, and their refusal row
  is replaced by a matching row. `datagram_probe` builds, or its next first
  refusal is quoted verbatim.
- **AC-2.** Undoing each key turns its own row red. Giving one relay the other's
  row fails the build by name.
- **AC-3.** The rows of `rt_native_closure_argument_nested_bracket` and
  `rt_native_static_closure_argument` stay green. CI is green.

## Stop

- A relay's row has to be chosen at run time.

Checks: 4 fired: both programs run in the interpreter and refuse natively on
`fbfca765f`. 7 fired: `datagram_probe` gives the same refusal, and its error
without the named refusal shows that its relays differ.
