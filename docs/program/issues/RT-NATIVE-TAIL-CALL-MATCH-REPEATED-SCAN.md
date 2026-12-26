---
id: RT-NATIVE-TAIL-CALL-MATCH-REPEATED-SCAN
title: "After the planner repairs, a native build still does three things again and again: it validates a plan per call, reads every instruction per call, and searches the call bindings. Do each once"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-PLANNER-REPEATED-WORK]
blocks: []
github: null
origin: "Measured by language-implementer in RT-NATIVE-PLANNER-REPEATED-WORK (evt_1hed3ejkxgfjb). Read by the Steward and framed 2026-12-26."
---

# Three repeated searches in a native build

## Objective

A native build validates a continuation plan once, reads a function's
instructions once to decide which of its calls become loops, and finds a call's
binding without a search through all of them. Object files do not change.

## Fixed inputs

- **Measured after the planner repairs** (language-implementer,
  `evt_2b26nwsebkevv`), as shares of a build's samples:

| Where | `datagram_probe` (286 s) | `wc` (134 s) | `mv` |
|---|---|---|---|
| `OrientedSubcontinuationPlanV1::validate`, again for each `install_recursor_invocation` | 15% | 8% | |
| `callee_payload` | | 14% | 82% |
| `continuation_call_binding_for` | 12% | | |

- **The second one:** `callee_payload` in
  `crates/ken-runtime/src/cranelift_backend/lowering/self_tail_call.rs`, called
  from `match_tail_call`. It walks every instruction for the stores and
  addresses of the callee's frame, and walks them again for other uses of those
  addresses. The cost is calls times instructions.
- **Its share of `mv`:** 82% of the samples of a build of
  `examples/mv/mv.ken.md` that had used 45 minutes of processor time and was not
  finished (compiler `61423d3d1`).
- **The build of `mv` does not succeed yet** (`evt_1fxsc36djzmyg`): after 2,737
  s of processor time it is refused, N0002, "function u2:89 is too large for
  Cranelift register allocation". So this package makes the refusal come sooner;
  what keeps the function small is another package.
- **A likely repair of the second, not tried:** list the instructions of each
  stack slot and the uses of each value once, in `IndexedFunction`, and let each
  call read its own entries. The implementer may choose another.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The object files of `wc`, `tree_mirror`, `datagram_probe` and three
  small programs with loops are the same, octet for octet, before and after.
- **AC-2.** The build of `mv`: processor time to its end or its refusal, before
  and after.
- **AC-2b.** Processor time of `datagram_probe` and `wc`, before and after, and
  the share of each of the three.
- **AC-3.** One row for each of the three counts its work: plans validated,
  instructions visited, bindings compared. It fails if the count grows with
  calls times what each call reads, and is red with that change undone. No row
  measures time.
- **AC-4.** If the rewrite of one call changes the function, the lists stay
  right for the next call; a row has two such calls in one function.

## Stop

- An object file differs, and the difference is not explained by the order of
  equal entries.

Checks: 6 fired: the share in `mv` is from an unfinished build; the others are
from finished ones.
