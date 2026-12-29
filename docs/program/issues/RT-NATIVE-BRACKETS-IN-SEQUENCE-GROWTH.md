---
id: RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH
title: "A native program with resource brackets one after another grows by about 1.6 times per bracket: six make an 8 MB object and take over two minutes to build. Compile the code after a bracket once"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-CODE-AFTER-BRANCH-COPIED]
github: null
origin: "Architect evt_3as0ghp1wsxme, found while ruling RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET. Steward-framed 2026-12-24 and remeasured the same day."
---

# Brackets one after another

## Objective

The size of a native program grows in step with the number of resource brackets
it opens one after another, not by a constant factor for each.

## Fixed inputs

Each program runs n `withBuffer` brackets in sequence, right-nested, then writes
one line. No body branches. Bytes of `ken-entrypoint.o`, on main `35176fbb4`:

| n | results dropped | each body uses the last result | left-nested (`T`) |
|---|---|---|---|
| 1 | 370,136 | 379,176 | |
| 2 | 875,576 | 905,920 | 815,040 |
| 3 | 1,624,144 | 1,685,240 | 1,299,712 |
| 4 | 2,769,080 | 2,878,272 | 1,780,400 |
| 5 | 4,623,008 | 4,815,232 | 2,266,696 |
| 6 | | 8,191,016 | 2,757,960 |

The Architect measured the last row and the left-nested column. At n = 6 the
right-nested form took 133 s to build and the left-nested one 21 s.

- **Passing a result on is not the cause:** the first two columns grow alike.
- **The left-nested form grows by a constant amount on main,** so one bracket
  does not cost this by itself. Once
  `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET` lands, that form takes the
  right-nested route and grows as the others do.
- Every program that built gave the interpreter's exit status.
- **Likely cause, not traced (Architect):** the code after a bracket appears once
  in the erased program, so native lowering makes the copies.
- Programs: `/workspaces/ken/tmp/stw-seq.qtgu/` (`V1` to `V5`, `X1` to `X5`),
  `/workspaces/ken/.scratch/arch-lnb/` (`U2` to `U6`, `T2` to `T6`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- The native lowering of what follows a bracket, in
  `crates/ken-runtime/src/**/lowering/`.
- Out: growth from matching the program input again, which is
  `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH`; brackets inside one another.

## Acceptance

- **AC-0 (Architect).** Name what is copied, by counting it in the `V` programs,
  and where; the Architect rules the change.
- **AC-1.** For `V` and `U` at n = 2 to 6, the step from one length to the
  next grows by about the same amount each time, not by a factor. The candidate
  states that amount as a limit (about 48 KB per step). All of them build and
  agree with `ken run`.
- **AC-2.** A failure in a middle bracket, a failed acquire and a failed release
  each still skip or run the right later steps, and match the interpreter.
- **AC-3.** Undoing the change makes a size row fail. The row compares the steps
  between lengths, not a fixed number of bytes. CI is green.

## Stop

- The copies come from erasure or from the planner, not from lowering.

Checks: 8 fired: a total that shrinks would not show the defect is gone, so AC-1
compares steps. 9 fired: `V` and `X` differ only in whether a result is used,
and both grow.
