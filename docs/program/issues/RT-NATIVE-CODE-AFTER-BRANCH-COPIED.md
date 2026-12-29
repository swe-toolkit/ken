---
id: RT-NATIVE-CODE-AFTER-BRANCH-COPIED
title: "The code after a bracket whose body performs a step is compiled once for each way the bracket can end, so brackets one after another multiply the size of a native program. Compile it once"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH, RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND]
blocks: []
github: null
origin: "Architect evt_42vm5wv1stdhx section 4: the general form of the defect that RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH repairs for a bracket's acquire."
---

# Code after a run-time branch, compiled once

## Objective

The size of a native program grows in step with the number of run-time branches it
takes one after another, inside bracket bodies and outside them.

## Fixed inputs (Architect, 2026-12-24)

Each program asks `is_terminal` n times and branches on each answer.

| n | plain branches (`P`) | brackets whose bodies branch (`D`) |
|---|---|---|
| 1 | | 758 KB |
| 2 | 297 KB | 1,671 KB |
| 3 | 474 KB | 2,878 KB |
| 4 | 723 KB | 4,579 KB |

- **The package this depends on does not help `D`.** There the settlement is
  placed in another function, so the join it adds never happens.
- **Joining needs planner work first.** Each arm's effect is planned to continue in
  the code that would move behind the join.
- `RT-NATIVE-CONTINUATION-DUPLICATION-BUDGET` (merged) shares the code after a
  match on a carried value. It does not reach these programs.
- `lowering/joins.rs`, `join_once_suffix`, is where lowering decides today.
- **`env` may be a case of it** (ergo-implementer, `evt_t9jqdcsm1p97`, compiler
  `35d461575`): after 861 s of processor time its build is refused, N0002,
  "function u2:81 is too large for Cranelift register allocation". research measured
  it (`evt_1zak9txpd8bap`): this package takes away one factor of 4 there, and
  `RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL` most of the rest.
- **So may `mv`** (language-implementer, `evt_1fxsc36djzmyg`, compiler
  `61423d3d1`): the same refusal for "function u2:89" after 2,737 s.
  There it is the main cause: the work after each match is compiled 1, 2, 4, 8, 12
  and 24 times along one path of `main`. A second function, `u2:415`, the loop over
  the sources, is as large.
- **It multiplies by itself:** n writes one after another, each answer sorted by a
  13-way match, give 16,668, 195,660 and 2,164,572 instructions for n = 1 to 3
  (`p/m<n>.ken` in `/workspaces/ken/tmp/research-size.GXSG/`).
- Programs: `P2` to `P5` and `D1` to `D5` in `/workspaces/ken/.scratch/arch-seq/`.
  Copy them.

If a fixed input is false on the landed base, stop and report the mismatch.

## Rescoped in place, 2026-12-29 (`evt_76cepqw4nw09a`, `evt_7a6qhht8je2pf`)

- **The package is the bracket form alone.** `RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND`
  repairs the plain form `P`, and this package is built on it.
- **The branch is not the cause of `D`:** `S`, with a step and no branch in the body,
  grows in the same way. The copies start at the acquire's own match.
- **`env` and `mv` build** with the compiler of `622b0699e`, in 88 s and 91 s, so
  what is said of them above no longer holds.
- **AC-1 reads:** for `S` and `D` at n = 1 to 5 the step from one length to the next
  stays about the same, and all agree with `ken run` on both answers. `P` keeps its
  size of the package before it. A program with a single bracket grows by 40 KB at
  most.
- Programs and notes: `/workspaces/ken/tmp/branchonce/`.

## Acceptance

- **AC-0 (Architect), before code.** Name what the planner must know for the arms
  to join, with a trace of `P2` and `D2`. Say whether one change serves both. If
  not, the Architect splits the package and the plain form goes first.
- **AC-1.** For `P` and `D` at n = 1 to 5, the step from one length to the next
  grows by about the same amount each time, not by a factor. All agree with
  `ken run` on both answers of the branch.
- **Limits for the form with a bracket** (`evt_3gaxa7cdbreyp`, `evt_1vcsz7cfw1003`):
  one bracket adds at most 45 KB of object code, of which about 38 KB is one helper
  for each answer type. The step from the third to the fourth bracket is at most 1.2
  times the step from the first to the second.
- **AC-2.** Rows for an arm that writes before it joins, one that fails, and one
  that ends the program early, with the effects of both lanes compared.
- **AC-3.** Undoing the change makes a size row fail. The row compares steps, not
  totals. CI is green.

## Stop

- A program that builds today is refused, or an effect moves to another place in
  the trace.

Checks: 3 fired: `docs/program/issues/` was searched for the mechanism; the budget
package is the nearest and is merged. 8 fired: totals fall when any copy goes, so
AC-1 compares steps.
