---
id: LANG-NATIVE-NESTED-FOLD-INSIDE-TWO-BRACKETS
title: "A fold over a tree with a list of children is refused natively inside two nested buffers"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD]
blocks: [APP-KV-SERVICE-RUNS-NATIVELY, RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED]
github: null
origin: "verify-implementer 2026-12-30, evt_3bfqkvvn62dck, as the second cause behind the native key-value service. Steward reproduced it and added the controls the same day. L1b."
---

# A nested fold inside two brackets

## Objective

A program that folds over a tree with a list of children builds natively wherever the
fold stands: in the body of one `withBuffer`, or in one inside another. The answer is
that of `ken run`.

## Fixed inputs

Compiler of UNION-59, `a9080f9c9d37754cc3926c6fd23e69d833d300d9`. Programs and
`b.sh NAME...` are in `/workspaces/ken/tmp/stw-nest2.zLCH/`. The tree is
`data T = Lf Bool | Nd (List T)`; exit codes are for 0, 1 and 2 arguments.

| Program | Where the fold is | Native | `ken run` |
|---|---|---|---|
| `two` | body of a buffer, inside the body of another | **refused** (A) | |
| `front` | argument of the call that opens the inner buffer | **refused** (B) | |
| `one` | body of one buffer | 0, 7, 7 | the same |
| `before` | in front of both buffers, the answer handed in | 0, 7, 7 | the same |
| `call` | argument of the call, no outer buffer | 0, 7, 7 | the same |
| `list` | as `two`, but over a plain list | 0, 7, 7 | the same |
| `plain` | as `two`, but the tree is `Nd T T` | 7, 7, 7 | the same |

- **(A)** `native static transition planner invariant failed`: "a checked-IH
  call-population Var is not a typed induction-hypothesis binding", from
  `planning/static_transition/aggregates.rs`.
- **(B)** "conditional IH slot constructor/recursive-position binding is stale:
  checked `List#1::ctor_1` position 3, erased `ITree::Vis` position 1".
- **Not a regression:** the compiler of UNION-50 refuses both in the same words.
- `m2.ken` and `m2own.ken` in `/workspaces/ken/tmp/pairfold/p/`, cut from
  `kv_service`, end in (A) once the package before this one is in.

**Not known:** whether (A) and (B) have one cause. (B) may be the order of a call's
function and argument, which the package before this one repairs. Build `front` on
its result first.

Treat anchors as perishable. If a fixed input is false on the landed base, stop and
report the mismatch; do not build around it.

## Acceptance

- **AC-0.** The cause of (A), and of (B) if it is still refused, to the Architect
  before the code is final.
- **AC-1.** `two` and `front` build, and answer as with `ken run`. The rows use a
  tree whose fold gives a different number for each argument count, not only 0 and 7.
- **AC-2.** The same with a fold in both bodies, and with three brackets.
- **AC-3.** `m2` and `m2own` build and answer right, or the handoff names the next
  refusal with a reduced program.
- **AC-4.** The five controls keep their objects.
- **AC-5.** One mutation of the repair, red on a named row. CI is green.

- **AC-6 (added 2026-12-30, `evt_599dafbevcj6m`).** No native program performs an
  action that it only stores in a list, an option or a pair: it keeps the action as
  data or is refused with a stated text. The first repair let such a program build,
  and it ended in SIGILL; three others wrote what `ken run` never writes, on main
  too. Programs: `/workspaces/ken/tmp/stw-u68.8Mlm/`.

## Stop

- The repair needs a second population beside the one that the planner has.
- `kv_service` turns out not to need this shape.

Checks: 7 fired: seven programs, two refused and five built, on one compiler; each
control differs from `two` in one thing. 9 fired: `plain` ends with 7 for every
count, so it shows only that it builds. 4 fired: nothing but the listed package is
assumed.

**Cut in two, 2026-12-30** (Architect `evt_nsv97hjxvamd`, Steward
`evt_5ehnepr6g72rm`): the first candidate stands alone on main and stops native code
from performing a step that the program only stores. The second is the rest of this
work order on top of it.
