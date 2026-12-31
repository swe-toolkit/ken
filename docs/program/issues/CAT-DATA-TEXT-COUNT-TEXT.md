---
id: CAT-DATA-TEXT-COUNT-TEXT
title: "Reading a number with a unit from an argument stands on 13 pages, three times with the same 80 lines. It becomes a package with its law"
status: ready
owner: foundation
size: M
tier: T1
gate: architect
depends_on: []
blocks: [APP-COREUTILS-ONE-OPTION-READER]
github: null
origin: "Operator 2026-12-31: \"dispatch an agent to review the extant coreutils examples for similar direct implementations that can be uses of catalog packages, either packages we have already implemented or ones that we should implement.\" From that review, /workspaces/ken/tmp/stw-reuse-review/REPORT.md. L3."
---

# Numbers as people write them

## Objective

`10K`, `3MB`, `+5` and `007` are read by one package. A tool names the units
that it takes and keeps its limits and its messages.

## Fixed inputs

- **The report,** finding 2: `head`, `split` and `tail` have the same 80 lines;
  `dd`, `shuf`, `sort`, `nproc` and `pr` begin in the same way; 13 pages were
  read.
- **The units differ:** `dd` refuses `m`; only `truncate` takes `g` and `t`. So
  they are an argument, a list of names, not of functions.
- **Stays in the tools:** limits, minus signs, octal and hexadecimal numbers,
  the text of the messages.

## Acceptance

- **AC-0 (Architect), before code.** The exports. A proposal: `leading_count :
  List UInt8 -> Option Counted` (number and rest), `whole_count : Bytes ->
  Option Int`, `scale_of : List Bytes -> Bytes -> Option Int`.
- **AC-1.** Laws: reading the text of a number gives the number; the rest that
  is given back is the end of the input; a unit that is not named is refused.
- **AC-2.** `head`, `split` and `tail` move to it. Their rows stay, and a number
  of 5,000 digits needs no more stack than before.
- **Mutation.** A wrong factor for one unit turns a law or a row red. CI is
  green.

## Stop

- Two of the three tools differ on some text of a number: name it, with GNU's
  answer.

Checks: 3 fired: 13 pages read in the review.
