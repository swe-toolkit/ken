---
id: CAT-SYSTEM-IO-OPERAND-SOURCE
title: "Twelve tools open an operand, read it through one buffer and close it with code of their own, and four prove separately that it does not matter where the reads are cut"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [CAT-HOST-MODEL]
blocks: [CAT-SYSTEM-IO-FOLD-FILE-ON-THE-OPERAND-PARTS, APP-COREUTILS-CAT-IS-PROVED]
github: null
origin: "Operator 2026-12-31: \"dispatch an agent to review the extant coreutils examples for similar direct implementations that can be uses of catalog packages, either packages we have already implemented or ones that we should implement.\" From that review, /workspaces/ken/tmp/stw-reuse-review/REPORT.md. L3."
---

# An operand as a source of octets

## Objective

A tool says what it does with each piece of its input. That `-` is standard
input, the opening, the buffer, the close and what goes wrong in them stand in
the catalog, once, with the law that the cut does not show.

## Fixed inputs

- **The report,** findings 5, 7, 12, 17 and 18: `basenc`, `cat`, `csplit`,
  `cut`, `expand`, `head`, `pr`, `sort`, `split`, `tail`, `unexpand` and `uniq`.
  `foldFile` does this today for steps that are pure.
- **A function as an argument cannot be avoided** here. A bracket whose body
  goes through one more function is a shape that native code often refuses.
- **`run_in_parts` in `basenc`** proves the law for any step and any state;
  `cut`, `head` and `tr` prove it again, 540 lines together. They skip the join
  when a step writes nothing, and the general form must do so too.
- **What a tool holds, it holds in pieces.** The native `tail` turns every piece
  that it keeps into a list of octets, four nodes for each octet, so it runs out
  at about 16,000 octets of standard input (Adversary `evt_4271eejrzryab`).
- **It comes after the host model,** since a tool's theorem then uses the law of
  this one procedure and not one for each tool.

## Acceptance

- **AC-0, before anything else:** `cut` on a first version of the procedure
  builds natively and equals `ken run`. If it is refused, stop with the refusal.
- **AC-1 (Architect).** The answer is data: done with a result, not opened with
  a reason, not closed with a result and a reason. The messages stay in the
  tool.
- **AC-2.** The law on the cut of the input, and the law of the procedure
  against the host model.
- **AC-3.** `cut`, `head` and `tr` move; rows stay, time and native size within
  5 percent.
- **AC-4.** `tail` holds the pieces as they were read: `seq 200000 | tail -n
  150000` is right natively with the standard profile, and its nodes grow with
  the number of pieces.
- **Mutation.** A piece that is dropped at a cut makes the law fail. CI is
  green.

## Stop

- AC-0 is refused.

Checks: 4 fired: no native build was tried in the review; that is AC-0. 3 fired:
nine of the twelve pages were read.
