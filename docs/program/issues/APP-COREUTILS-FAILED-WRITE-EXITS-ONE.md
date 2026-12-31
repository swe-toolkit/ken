---
id: APP-COREUTILS-FAILED-WRITE-EXITS-ONE
title: "Seven tools end with 3 where GNU ends with 1 when their output cannot be written, and two of them say nothing"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: [APP-COREUTILS-ONE-BASE-CODEC]
github: null
origin: "Operator 2026-12-31: \"dispatch an agent to review the extant coreutils examples for similar direct implementations that can be uses of catalog packages, either packages we have already implemented or ones that we should implement.\" From that review, /workspaces/ken/tmp/stw-reuse-review/REPORT.md. L3b."
---

# A failed write ends with 1

## Objective

`base32`, `base64`, `date`, `expand`, `numfmt`, `seq` and `unexpand` end with 1
when standard output cannot be written, and say why, as GNU does.

## Fixed inputs

- **Measured 2026-12-31** with standard output on `/dev/full`: GNU ends with 1
  in all seven, Ken's tools with 3. `expand` and `unexpand` print no message;
  `date` and `numfmt` leave out the reason; `seq` says `cannot write output`
  without its name.
- **The pages state the 3 on purpose,** and `base64` gives as its reason that
  `head` does so. `head` ends with 1 today.
- **`expand` can name the wrong failure:** the bodies of its brackets answer
  with success. If closing the file fails too, a failed write is reported as a
  failed read. Its siblings use `resource_as_error`.
- **`Capability.Process.Report`** keeps a failed write and ends with 1.
- The message for a pipe whose reader has gone stays a stated divergence.

## Acceptance

- **AC-1.** For each of the seven: the exit code and the message for `/dev/full`
  equal GNU's, with a row whose expected text is recorded.
- **AC-2.** `expand` names the write if the write failed, also when the close
  fails.
- **AC-3.** The sentences on the code 3 are gone from the pages. All other
  recorded rows stay.
- **`date`** also reads its options itself; that is not part of this.
- **Mutation.** The old code in one tool turns its row red. CI is green.

## Stop

- GNU's text differs between versions for one of them: record it as a
  divergence, do not guess.

Checks: 8 fired: all seven were run against GNU by the Steward; the codes above
are measured.
