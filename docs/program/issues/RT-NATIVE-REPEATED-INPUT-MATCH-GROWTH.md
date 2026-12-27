---
id: RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH
title: "A native build grows about threefold each time a bracket's body matches the program input again; at four it did not finish in 500 s. Emit one lane once an arm knows which form the input has"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP]
blocks: []
github: null
origin: "Architect ruling evt_5zhcda3dc0y9t, RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP AC-0: accepted there as a known limit, because the shape is rare. Steward-framed 2026-12-23."
---

# Matching the program input again

## Objective

The size of a native program grows in step with the number of times a
bracket's body matches the same program input, not threefold each time.

## Fixed inputs (measured by the Architect, 2026-12-23)

`.text` bytes of `ken-entrypoint.o`. The `Cons` arm matches `input` again, n
matches in all. "Repair" is the prototype of the package this depends on.

| family | n | main before the repair | repair |
|---|---|---|---|
| `r`: arms write | 1 | 836,204 | 786,156 |
| | 2 | 1,332,156 | 1,886,540 |
| | 3 | 2,350,372 | 5,222,500 |
| | 4 | 5,143,652 | stopped at 500 s |
| `p`: arms only return | 1 | 498,916 | 605,108 |
| | 2 | 690,908 | 1,445,868 |
| | 3 | 935,780 | 3,968,572 |

- Every `r` program crashed before the repair. `p` worked.
- Main grows at the same rate, only later: `r` at n = 5 is 13,912,660 bytes. So
  the second test of the form is what to repair, not the package before this.
- Nested matches on one list, whose tail each arm matches, grow
  quadratically: 3,549,132 bytes at six. That is accepted.
- Two examples match on `input` more than once: `kv_service`, `tree_mirror`.
- **Likely cause, from reading and not tested.** `input` can be held borrowed
  or represented. An arm already knows which form it has, but a second match
  on `input` tests for both again.
- **It is not only the program input** (research, `evt_1zak9txpd8bap`): every match
  on a `List` is compiled for both forms, also when the program built the list
  itself. In `env` a data type of its own for the list of paths halves the largest
  function, 2,967,465 to 1,483,655 instructions; `p/a<n>` and `p/c<n>` in
  `/workspaces/ken/tmp/research-size.GXSG/` show the same. AC-0 says whether one
  change reaches both.
- Programs and scripts: `/workspaces/ken/tmp/arch-refined/size/`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- The borrowed and represented match lowering in
  `crates/ken-runtime/src/**/lowering/`.
- Direction to try first: inside the borrowed arm, bind the matched variable to
  its borrowed form, so that a second match emits one lane.
- Out: the planner, a depth limit, and the quadratic growth of nested matches.

## Acceptance

- **AC-0 (Architect).** Confirms the cause by measurement and rules the change.
- **AC-1.** For `r` and `p` at n = 1 to 4, each step adds about the same number
  of bytes as the last. `r4` builds and agrees with `ken run`, with no argument
  and with one.
- **AC-2.** The rows of `RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP` stay green,
  and `kv_service` is no larger than before.
- **AC-3.** Undoing the change makes a size row fail. The row compares two
  lengths, not one fixed number of bytes. CI is green.

## Stop

- The arm's knowledge of the form cannot reach the second match without a
  planner change.

Checks: 8 fired: one size limit would pass or fail for unrelated reasons, so
the rows compare the steps between lengths.
