---
id: CAT-JSON-NATURAL-DIGITS-DEPTH
title: "JsonMembers.natural_digits spells a Nat by counting up from zero, so its time and interpreter depth are linear in the value: spelling 100 needs about 3.5 MiB of debug stack, and every kv_service version reply pays it. Bound the cost of spelling a large natural so a long-lived kv_service key does not overflow its stack"
status: ready
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [SPEC-DATA-JSON-BODY-ENCODE]
blocks: []
github: null
origin: "Architect residual evt_4xshfwjm47h1r on SPEC-DATA-JSON-BODY-ENCODE AC-2 (thr_1kvxf5fzeakm9): file a follow-up that bounds spelling a large n (a non-counting spelling, or a stated version ceiling). Foundation QA measured the 3.5 MiB at n = 100. Steward-framed."
---

# Bounded decimal spelling of a natural

## Objective

kv_service can reply with the version of a key that has been written many
times, on the default test-thread stack. Today the version reply grows
the interpreter stack linearly in the version.

## Settled inputs (ENCODE AC-2 `91a97530d`; anchors perishable)

- `natural_digits n = spelling (decimal_of n)` at
  `catalog/packages/Data/Serialization/JsonMembers.ken.md:2114`.
  `decimal_of` counts up from `Zero`, one decimal increment per `Suc`.
- Contract: spec `50-stdlib/71-serialization.md` §4.5 gives the spelling
  and the law `natural_digits_value`. It states no cost.
- kv_service `Entry` versions are unary `Nat`: they start at `Zero` and
  advance by `Suc`, which is AC-0's inheritance. The stale reply is
  `{"version":n}`, compared with `wire_eq expected (natural_digits current)`.
- Varint already carries a `BinNat` (`Varint.ken.md:334`).

## AC-0 (Architect, before code)

Choose one of these:

- **(a) Catalog only:** a spelling whose interpreter depth does not grow
  with `n`. The §4.5 contract and laws stay as they are.
- **(b) Contract change:** a stated version ceiling, or a different
  version carrier. The Spec ring writes a §71 (or kv_service) child first,
  with CV review, and the catalog follows it.

Record the chosen mechanism and the large-`n` row's value in the AC-0
post.

## Acceptance

- **A1:** a row spells the AC-0 large `n` (at least 10000, or the stated
  ceiling under (b)). It runs with `RUST_MIN_STACK` unset and no
  `Builder::stack_size`, and compares against literal octets.
- **A2:** with today's counting `decimal_of` restored, the A1 row goes red
  or overflows, so the row measures depth and not spelling.
- **A3:** `natural_digits_value` and `natural_fits` still check, and the
  existing JsonMembers and kv_service rows are green without edits to
  their expectations.

## Out of scope

Signed or fractional numbers, `digits_value`'s cost, and any other
counting-up helper in the catalog.

## Stop

Hand back if A1 needs a kernel or trusted-base change, or if (a) cannot
keep `natural_digits_value` as stated.
