---
id: RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN
title: "bytes_slice builds natively only when the bytes, the start and the length are all known at compile time, so tree_mirror, wc, mv and split cannot build. Lower it for run-time operands"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-RUNTIME-STRING-FROM-CHARS]
blocks: [RT-NATIVE-BYTES-AT-COMPUTED-INDEX]
github: null
origin: "Found by the Architect in the AC-0 ruling on RT-NATIVE-WC-BUILD-DOES-NOT-FINISH (evt_thr7mzwq4a9h). Steward-framed 2026-12-23."
---

# Slicing bytes at run time

## Objective

`bytes_slice b start len` builds natively for any `Bytes` and any two `Int`s,
and gives what `ken run` gives.

## Fixed inputs (read or measured on main `bfce9195d`)

- **The refusal.** `lower_bytes_slice`
  (`crates/ken-runtime/src/cranelift_backend/lowering/core/primitive.rs`)
  accepts only `Lowered::Bytes` with two known integers. Anything else is
  refused: "bytes_slice requires Bytes and statically known Int bounds".
- **Four small programs show it**, one of them at top level:
  `/workspaces/ken/.scratch/arch-wc/p/s_top.ken`, `s_param.ken`,
  `s_width.ken`, `s_join.ken`.
- **An exit program needs it.** `examples/tree_mirror/tree_mirror.ken` calls
  it in `digit` and `hex_digit`, with literal bytes and a computed start. Other
  refusals come first there today. `wc` stops at it once its build finishes,
  and `mv`, `split` and `expr` call it with run-time operands.
- **Contract.** Spec 38 (`spec/30-surface/38-ffi-io.md`): the third argument is
  a length. The result is `None` when either number is negative or the span
  passes the end. No neutral or partial slice is ever returned.
- **Neighbours to follow.** `lower_bytes_at` and `bytes_length` in the same
  file read run-time bytes. `emit_carrier_bytes_claim`
  (`lowering/aggregates.rs`) allocates run-time bytes.
- `bytes_at` has the same limit on its index only. No exit program or tool
  calls it with a run-time index, so it is out of scope.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

**AC-0, to the Architect before code.** Whether the result copies the octets or
shares the source's storage, and what keeps a shared source alive; how a start
or length outside 64 bits is compared; and what the copy costs in the declared
memory profile.

Then the lowering, for every form of `Bytes` that `bytes_length` accepts.

## Acceptance

- **AC-1.** The four programs build and match `ken run`. A row covers literal
  bytes, an argument, bytes read from a file, and a concatenation.
- **AC-2.** Boundary rows match `ken run`: length 0 at the end, one past the
  end, a negative start, a negative length, and a start and a length of 2^64.
  Dropping any one bound check makes a named row fail.
- **AC-3.** A slice outlives the buffer it was read from: a row reuses that
  buffer before it prints the slice.
- **AC-4.** The handoff names the first native refusal of `wc` and of
  `tree_mirror` with this change, or says that it builds. No program that
  builds today is refused. CI is green.

## Stop

- The route needs a new host operation or a new trusted entry.

Checks: 3 fired: grepped `catalog/` and `examples/` for the name; the callers
are `tree_mirror`, `split`, `mv`, `wc` and `expr`. 8 fired: `s_top` with known
bounds would already build, so AC-1 uses run-time operands.
