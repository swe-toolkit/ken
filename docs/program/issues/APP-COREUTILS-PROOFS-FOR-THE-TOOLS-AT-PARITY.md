---
id: APP-COREUTILS-PROOFS-FOR-THE-TOOLS-AT-PARITY
title: "The nine other tools at parity with GNU state and prove what they do, one after the other"
status: ready
owner: ergo
size: L
tier: T1
gate: architect
depends_on: [APP-COREUTILS-CAT-IS-PROVED, CAT-HOST-MODEL-OPENING-THAT-CHANGES-A-FILE]
blocks: []
github: null
origin: "Operator 2026-12-31: \"yes, schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence.\" Steward-framed the same day. L3b."
---

# Proofs for wc, head, uniq, tr, cut, tail, sort, cp and ls

## Objective

Every tool that has reached parity with GNU has, on its page, the theorems that
say what it does. From then on a tool is finished when it has both.

## Fixed inputs

- **`cat` gives the form:** pure theorems first, then the whole program against
  the host model, then the list of what is not proved. Definitions and
  statements stand on the page, long proofs in a file beside it, and a test
  joins the two.
- **Laws that exist already** are used and not proved again: those of
  `Data.Collections.StepThrough` and `Capability.System.OperandModel`, which
  come with `CAT-SYSTEM-IO-OPERAND-SOURCE`.
- **Some have theorems already:** `tail` 56, `ls` 30, `cut` 18, `tr` 13, `sort`
  11, `head` 6, `wc` 4, `cp` 3. They are about parts of the programs; `uniq` has
  none on its page.
- **`cp` and `ls` need folders and changes to files** in the model, so they come
  last.

## Deliverable

One candidate for each tool, in this order: `wc`, `head`, `uniq`, `tr`, `cut`,
`tail`, `sort`, `cp`, `ls`. Between two of them the ring takes a tool from the
cycle of breadth and parity, so that all three go on.

## Acceptance, for each

- **AC-1.** At most seven theorems, chosen for a reader: what comes out for what
  goes in, what happens on an error, and the exit code. For `sort`: the output
  is ordered and has the same lines as the input.
- **AC-2.** No `Axiom`; the recorded rows stay; the page says what is not
  proved.
- **Mutation.** One fault in the program that makes a proof fail to check. CI is
  green.

## Stop

- The model lacks something that a tool needs: name it; it goes to the package,
  not into the tool.

Checks: 6 fired: the theorems were counted by a search over the pages of the ten
tools at parity.
