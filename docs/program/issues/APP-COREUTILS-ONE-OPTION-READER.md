---
id: APP-COREUTILS-ONE-OPTION-READER
title: "46 coreutils read their options with code of their own. They move to the catalog's reader, in batches, and answer as before"
status: ready
owner: ergo
size: L
tier: T2
gate: architect
depends_on: [CAT-COMMAND-LINE-DESCRIBED-OPTIONS, CAT-PROCESS-REPORT-FOR-EVERY-TOOL, CAT-DATA-TEXT-COUNT-TEXT]
blocks: [APP-COREUTILS-FILE-KIND-FROM-ONE-PLACE, APP-COREUTILS-PIECES-THAT-BELONG-IN-THE-CATALOG]
github: null
origin: "Operator 2026-12-31: \"yes, schedule it ahead of the next parity tool\". Steward-framed the same day. L3b."
---

# One option reader for all tools

## Objective

No page in `examples/` has its own code for `--`, shared letters, shortened long
names or the messages for wrong options, nor for its messages, its exit code or
a number with a unit. Each tool describes its options and keeps its answers.

## Fixed inputs

- **The reader and the first tool** come from
  `CAT-COMMAND-LINE-DESCRIBED-OPTIONS`.
- **The 35 tools,** found by the text of the messages on their pages:
  `basename`, `basenc`, `chmod`, `cp`, `csplit`, `cut`, `dd`, `dirname`, `head`,
  `ln`, `mkdir`, `mktemp`, `mv`, `nproc`, `pr`, `printenv`, `pwd`, `readlink`,
  `realpath`, `rm`, `rmdir`, `shuf`, `sleep`, `sort`, `split`, `stat`, `tail`,
  `timeout`, `touch`, `tr`, `truncate`, `uname`, `uniq`, `wc`, `yes`.
- **Eleven more read options themselves** and were missed by that search:
  `base32`, `base64`, `date`, `du`, `env`, `expand`, `numfmt`, `seq`,
  `sha256sum`, `tee`, `unexpand`. So 46 tools.
- **The same lines hold more than options:** the messages, the lost output and
  the exit code (`CAT-PROCESS-REPORT-FOR-EVERY-TOOL`, 21 pages) and the numbers
  with units (`CAT-DATA-TEXT-COUNT-TEXT`, 13 pages). A page is opened once and
  takes all three.
- **Tools with a grammar of their own** keep it for that part: `dd` (`if=FILE`),
  `chmod` (`-w` as a mode), `head`, `tail` and `split` (`-5`), `sort` (`+1`),
  `uniq` (`-1`, `+1`).
- **Each tool has recorded GNU rows,** and they are the control.

## Deliverable

Batches of about six tools, each a candidate of its own. The first batch: tools
with `--help` and `--version` alone or few options (`yes`, `sleep`, `uname`,
`dirname`, `basename`, `printenv`). The nine others that use `Options` today
take the description when their page is touched.

## Acceptance

- **AC-1.** Every recorded row of each tool in the batch stays as it is.
- **AC-2.** A tool that builds natively today still does. One that is refused is
  not refused earlier than before.
- **AC-3.** The handoff gives the lines of each page before and after.
- **What does not fit** goes into the reader if two tools need it; otherwise it
  stays in the tool and its page says why.

## Stop

- A row can only be kept with a special case for one tool inside the reader.

Checks: 6 fired: 35 names from the first search, 11 more from the review of
2026-12-31 (`/workspaces/ken/tmp/stw-reuse-review/REPORT.md`); `cat` comes
before them.
