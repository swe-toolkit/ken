---
id: RT-NATIVE-BYTES-AT-COMPUTED-INDEX
title: "Ordinary code is refused natively: one octet of a Bytes value at a place that the program computes. bytes_at builds only with an index known at compile time"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN]
blocks: [RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD, RT-NATIVE-ANSWER-OF-BYTES-AT-KEPT-AS-DATA]
github: null
origin: "First native refusal of examples/basenc; reduced by the Steward 2026-12-31 for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1b."
---

# One octet at a computed place

## Objective

`bytes_at b n` builds natively for any `Bytes` and any `Int`, and gives what
`ken run` gives.

## Fixed inputs

- **The refusal,** N0001: `bytes_at requires a statically known Int index`, in
  `lower_bytes_at`,
  `crates/ken-runtime/src/cranelift_backend/lowering/core/primitive.rs`.
- **Programs,** in `/workspaces/ken/tmp/stw-refused.NHY2/p/`, run with
  `V=x K=<ken> LIB=<support archive> bash c.sh NAME`, which compares the native
  program with `ken run` for no, one and two operands:

| Program | The call | Native |
|---|---|---|
| `at_const` | a literal, index counted from the operands (also -1) | refused |
| `at_cat` | joined bytes, index counted from the operands | refused |
| `at_big` | a literal, index above 2^64 | refused |
| `at_known` | an operand, index 0 | builds, equal |
| `at_slice` | `bytes_slice` at a computed place | builds, equal |

- **`bytes_slice` has this already** for operands known only at run time
  (`RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN`, `lower_dynamic_bytes_slice` in the same
  file).
- Users: `examples/basenc` (twice), `examples/dd` (once).

## Acceptance

- **AC-1.** The three refused programs build and equal `ken run`. A row exists
  for each way that bytes arrive: a literal, an operand, joined bytes, octets
  out of a buffer.
- **AC-2.** An index below zero, equal to the length, and beyond 64 bits gives
  `None`, and nothing outside the bytes is read.
- **AC-3.** An index known at compile time gives the same object as before.
- **AC-4.** `examples/basenc` is built once: it equals `ken run` on its own
  rows, or its next refusal is quoted.
- **Mutation.** The upper bound left out turns a row of AC-2 red. CI is green.

## Stop

- The answer needs a new kind of value at a function's boundary.

Checks: 4 fired: the five programs were built and run here with the compiler of
PARTLY-APPLIED. 3 fired: users of `bytes_at` searched in `catalog/` and `examples/`.
