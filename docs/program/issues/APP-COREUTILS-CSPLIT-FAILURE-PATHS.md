---
id: APP-COREUTILS-CSPLIT-FAILURE-PATHS
title: "csplit -z stops when it cannot remove an empty piece, where GNU reports it and finishes the cut. Go on as GNU does, and correct two messages"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CSPLIT]
blocks: []
github: null
origin: "Adversary report evt_61jcdmy5kjns6 on 5f353a83f. GNU's side measured again by the Steward. Steward-framed 2026-12-24."
---

# csplit goes on when an empty piece stays

## Objective

`csplit` ends as GNU 9.7 does when a piece cannot be removed, is already gone, or
cannot be written.

## Fixed inputs

Measured with `LC_ALL=C`. In the first two rows the directory cannot be written,
and an old `xx00` stands in it (in the second, an old `xx01` too).

| Case | GNU | `csplit.ken.md` |
|---|---|---|
| `a`, `b`; `-z in /a/`, with or without `-k` | `xx00: Permission denied`, prints `4`, exit 0; `xx00` holds the input | same message, prints nothing, exit 1; `xx00` is empty |
| `a`; `-z in /a/ /zz/` | the message, `'/zz/': match not found`, `2`, the message again, exit 1 | not measured |
| `xx00` is deleted while the tool reads, then a pattern fails | no word about `xx00`, exit 1 | adds `xx00: No such file or directory`, exit 1 |
| 1 KiB file size limit, first piece of 4097 octets or more | `write error for 'xx00': File too large` | `xx00: File too large` |
| the same limit, first piece of about 3000 octets | `xx00: File too large` | the same |

- The first case is the arm for a failed removal in `after_piece`: it calls
  `stop_run`. GNU gives the number to the next piece and goes on.
- The third is `remove_all`. The fourth is `file_writer`; GNU's two texts are for
  a failed write and for a failure on closing the file.
- Repeat them with
  `/workspaces/ken/tmp/adversary-scratch/csplit-failure-paths/run.sh`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Each case of the table is a row and matches GNU in standard output,
  standard error, exit code and the pieces left. For the size limit, find where
  GNU changes its text and put one row on each side.
- **AC-2.** Removal errors other than "already gone" are still reported
  when the tool cleans up.
- **AC-3.** Mutations, each red on a named row: stop on a failed removal; report a
  piece that is gone; use one text for both write failures. CI is green.

## Stop

- Telling the two write failures apart needs a new host operation.

Checks: 7 fired: `-k` was measured as the sibling of the first case and GNU does
the same. 8 fired: a piece of 3001 octets agrees already, so only the larger one
separates the two texts.
