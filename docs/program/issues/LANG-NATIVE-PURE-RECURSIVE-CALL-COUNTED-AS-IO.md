---
id: LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO
title: "native-build refuses a pure function that passes match r { Nil ↦ ...; Cons _ t ↦ itself t ... } to another recursive function, and says the argument performs a HostIO computation. printf stops there"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Authoring finding of APP-COREUTILS-PRINTF (evt_63gs72hq4qckg). Reduced by the Steward 2026-12-23. L1b. Steward-framed 2026-12-23."
---

# A pure recursive call is not I/O

## Objective

A pure recursive function builds natively when its own recursive call sits
under a match inside an argument of another recursive function.

## Fixed inputs (measured on `ab9bf8aa5` with the FUNCTION-PARAMETER-FORWARDED change)

Programs and `probe.sh` are in `/workspaces/ken/tmp/printf-native-passes/`.
`passes` is pure and returns a list; `rounds` is what it recurs on.

| Program | Body | Native |
|---|---|---|
| `b-onematch` | `list_append Bytes xs (match rounds { Nil ↦ Nil Bytes; Cons _ t ↦ passes t xs })` | E0079 |
| `b-arg1` | the same match as the first list | E0079 |
| `b-helper` | the match outside, `list_append` in its arm | builds, equal |
| `b-ctor` | the same match as an argument of `Cons`, not of a function | builds, equal |

- **The refusal:** `[host_computation_argument]`, "the call argument at
  checked path [1, 11, 2] performs a HostIO computation when the call is
  made". `passes` performs none.
- **`examples/printf` stops here**, at its own `passes`, after about 13
  minutes of processor time.
- **A second program, 2026-12-29:** `side_io.ken` in
  `/workspaces/ken/tmp/language-chosen/` (`evt_33fvzc4ndkg2b`). `map` gets the
  function `λb. add_int (heavy n) b`, and `heavy` only counts. Refused with
  `[host_computation_as_data]`. The cause is not known; if it is another one, say so.
- **The likely site:** `runtime_expression_performs_applied`
  (`crates/ken-elaborator/src/erasure.rs`) answers yes for every
  `CheckedComputationalIHInvocation` whose kind is not `OrdinaryApplication`.
  It does not look at the type the recursive call returns.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

Decide whether such an invocation performs from checked evidence: its
function's result type, or membership in the performing set. Then the repair.

## Acceptance

- **AC-1.** `b-onematch` and `b-arg1` build natively and equal `ken run`.
- **AC-1b.** `side_io` builds and equals `ken run`, or its cause is named as another
  one.
- **AC-2.** The rows that pin `host_computation_argument` in
  `rt_native_nonroot_hostio_effect_answer.rs` do not move. If none of them has
  a performing recursive call under a match, add one that is still refused.
- **AC-3.** `examples/printf` is built once and its next first refusal is
  quoted verbatim, or it builds.
- **Mutation.** Answering no for every invocation makes the AC-2 program build,
  which turns its refusal row red.

## Stop

- The evidence at the site cannot tell a pure recursive call from a
  performing one.

Checks: 9 fired: `b-onematch` and `b-helper` compute the same list and differ
only in where the match is. 8 fired: a yes for all invocations is safe but
refuses pure code, so AC-2 names the performing case that must stay refused.
