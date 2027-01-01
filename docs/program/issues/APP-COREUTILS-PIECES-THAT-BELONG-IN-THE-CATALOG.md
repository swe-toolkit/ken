---
id: APP-COREUTILS-PIECES-THAT-BELONG-IN-THE-CATALOG
title: "Five finished pieces stand on the page of one tool: reading a date, the decimal text of a large number with its proof, the text of a time, quoting in env, and random names"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-ONE-OPTION-READER]
blocks: []
github: null
origin: "Operator 2026-12-31: \"dispatch an agent to review the extant coreutils examples for similar direct implementations that can be uses of catalog packages, either packages we have already implemented or ones that we should implement.\" From that review, /workspaces/ken/tmp/stw-reuse-review/REPORT.md. L3b."
---

# Five pieces that others will want

## Objective

Five pieces move into packages, and the pages that had them use them. `date -d`
takes calendar dates by this.

## Fixed inputs

- **The report,** findings 8, 9, 14, 15 and 16, each with its places.

| Piece | Today | Then |
|---|---|---|
| reading a date, with the proof that it reads back | `touch`, 420 lines | new `Data.Time.DateText`, also for `date -d` |
| decimal text of a `BinNat`, with its law | `du`, 360 lines | `Data.Numeric.Binary`; the page of `du` says so itself |
| text of a time | `pr`, `stat` | `Data.Time.TimeFormat` exists |
| quoting a name | `env`, 55 lines | `Data.Text.OperandQuote` exists |
| a free name of random letters | `mktemp`, `cp`, `ln` | new `Data.Text.RandomName`, the even choice of `mktemp` |

- **A sixth piece** (Architect `evt_2hbbshp3qnjgd`): seven places have a private
  `starts_with` on `Bytes`: the packages Options, Word and ShellPattern, and
  `cp`, `ls`, `sort` and `touch`. One public function replaces all of them.

## Acceptance

- **AC-1.** One candidate for each piece, or two together. The code moves with
  its laws; no proof is lost.
- **AC-2.** Recorded rows stay. `date -d 2026-01-01` and three more forms get
  rows against GNU.
- **AC-3.** For `env`: 30 names with quotes, control octets and wrong UTF-8 give
  the same text before and after.
- **CI** is green, and tools that build natively still do.

## Stop

- `quote_operand_bytes` and `env` differ on some name: GNU decides, and the
  difference is reported.

Checks: 3 fired: all five read in the review; `env` was compared by reading
only, hence AC-3.
