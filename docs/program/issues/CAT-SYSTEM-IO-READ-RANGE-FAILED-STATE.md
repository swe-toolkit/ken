---
id: CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE
title: "A host read failure part way through readRange drops the offset and the state the step has built. Make ReadRangeFailed carry both, as ReadRangeEof and ReadRangeShort already do, and migrate every consumer"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: []
blocks: [APP-COREUTILS-CAT]
github: null
origin: "Architect design ruling evt_46ryesx487kje on APP-COREUTILS-CAT 093d0b6a5 (item 1, the only loss site with no client-side fix). Requested by ergo-leader evt_1jxd4mfjc0jjn. L3 foundation. Steward-framed 2026-12-18."
---

# ReadRangeFailed carries where it stopped and the state so far

## Objective

When a host read fails after earlier chunks have been stepped, the
`readRange` client receives the offset of the failed read and the state the
last step returned. A client that carries state across files, such as
`examples/cat`, can then continue from that state, not from the file's
starting state.

## Fixed inputs

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

- Base `3be541d2f`. `catalog/packages/Capability/System/IO.ken.md`:
  `ReadRangeError (failure : Type)` at :420; `read_range_chunk` at :510
  builds `ReadRangeFailed failure error` at :539 with `offset` and `acc`
  already bound; the prose at :389 names the arm.
- The Architect's ruling `evt_46ryesx487kje` fixes the new shape:
  `ReadRangeError (state : Type) (failure : Type)`, with
  `ReadRangeFailed : Int → state → ResourceError → ReadRangeError state failure`.
  `ReadRangeStepFailed` is unchanged. The `Err error` arm becomes
  `ReadRangeFailed state failure offset acc error`.
- No spec, conformance or `crates/` source names the type. `readRange` has
  no native-backend special case (no `ReadRange*` match outside
  `crates/ken-cli/tests`).

## Scope

- The IO package: the type, `readRange` and its helpers' result types, and
  the :389 prose (the failure arm carries the offset of the failed read and
  the state the last step returned).
- Every consumer on main at handoff migrates in this WP. At `3be541d2f` that
  is `crates/ken-cli/tests/fixtures/read_range_window.ken`,
  `crates/ken-cli/tests/cat_system_io_read_range.rs` if it needs it, and
  the examples cksum, comm, cut, head, kv_service, od, paste, sort, tac,
  tail, tr, tree_mirror, uniq and wc. Consumers queued for publishing (FOLD
  `7551b4cff`, SUM `0fe97a128`, JOIN, NL) are migrated by rebasing onto
  them if they have landed by handoff; the Steward sequences this WP after
  them.
- Boundaries: no change to `ReadRangeStepFailed`, `ReadRangeEnd`, or any
  client's observable output when no read fails.

## Deliverable

The new `ReadRangeError` shape in the IO package, with every consumer on
main migrated and building.

## Acceptance

- **AC-1.** A named row in `cat_system_io_read_range.rs`: a read that fails
  after at least one stepped chunk returns `ReadRangeFailed` with the offset
  of the failed read and the accumulated state. It is red if the arm passes
  the initial state or offset 0. Use the fault QA used for the CAT repro
  (thread of `evt_46ryesx487kje`), or record why another fault is needed.
- **AC-2.** The `cat_system_io_read_range.rs` rows pass unchanged. Every
  migrated example passes `ken check`. The example test binaries run in CI,
  unchanged in expected output; name the ones you also ran locally. A full
  local sweep of them is not required (amended 2026-12-22,
  `evt_2vgaec9ntr7vw`).
- CI green.

## Stop conditions

- A consumer cannot migrate without changing its output on a run with no
  read failure.
- A native-backend row for `tree_mirror` or `kv_service` reds on the new
  constructor arity.
