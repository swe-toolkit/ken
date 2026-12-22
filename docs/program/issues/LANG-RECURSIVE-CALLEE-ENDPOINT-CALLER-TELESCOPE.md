---
id: LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE
title: "The native build refuses a mutually recursive pair when the second procedure lists its parameters in another order, because the callee's result type is compared in each caller's own parameter numbering. Compare it independently of the caller"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT]
blocks: []
github: null
origin: "Adversary report evt_v220fv947vv2 on 8edc23ce6. Reachable from checked source; native-build gap under the Linux ABI objective (operator 2026-11-27). Steward-framed 2026-12-22."
---

# One callee endpoint for every caller

## Objective

Whether a recursive group builds natively does not depend on the parameter
order of its members.

## Settled inputs (main `8edc23ce6`; programs run by the Adversary)

Programs in `/workspaces/ken/tmp/callee-endpoint-telescope/`. They differ
only in `hop`'s parameter order and the matching call. `nest` owns an
oriented frame, and both `nest` and `hop` call `nest`.

| program | `hop` | `ken run` | `ken native-build` |
|---|---|---|---|
| `q3_mut_same.ken` | `(s : Type) (x : s) (n : Nat)` | `leaf closed end`, exit 0 | builds, same output |
| `q4_mut_reorder.ken` | `(n : Nat) (s : Type) (x : s)` | `leaf closed end`, exit 0 | refused: `recursive call templates disagree on the callee endpoint` |

- **Cause, by code read.** `compiler_driver.rs:1606-1618` writes the call's
  result type relative to the parameters of the procedure that makes the
  call. `erasure.rs:4000` compares those bytes across all callers of one
  callee. The same type parameter is then a different index per caller.
- **The other direction, not demonstrated:** two different types from two
  callers that happen to have equal bytes would be accepted as agreeing.
- `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` rewrites the comparison at
  `erasure.rs:4000` to one endpoint per alternative root. Build on it.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

**AC-0, to the Architect before code:** the form in which a callee's
endpoint is recorded so that equal types from different callers compare
equal and different types do not, and what a call at a different type
instance does. The ring builds the ruling.

## Acceptance

- **AC-1.** `q4_mut_reorder.ken` builds and prints what `ken run` prints.
  `q3_mut_same.ken` still does.
- **AC-2.** A unit row with two callers whose results are different types
  but have equal bytes in today's encoding is refused. It is accepted when
  the repair is reverted.
- **AC-3.** The existing endpoint rows in `erasure.rs` and
  `cat_rt_native_recursive_result_endpoint` keep passing. CI is green.

## Stop conditions

- The repair needs a change to the checked frame's wire layout.
- AC-2's two types cannot be produced even in a unit row. Report why; the
  Architect then rules whether AC-1 alone closes the node.

Checks: 2 fired: read the one comparison site and the one place that
writes the bytes. 8 fired: `q3` and `q4` differ only in parameter order,
so the pair separates this cause from every other refusal.
