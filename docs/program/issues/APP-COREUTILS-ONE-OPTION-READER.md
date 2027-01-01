---
id: APP-COREUTILS-ONE-OPTION-READER
title: "46 coreutils read their options with code of their own. They move to the catalog's reader, in batches, and answer as before"
status: active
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
- **Thirteen tools are still plain `.ken` files** and end with 3 when their
  output is lost, where GNU ends with 1 and names the reason: `basename`,
  `cksum`, `comm`, `dirname`, `factor`, `fold`, `join`, `nl`, `od`, `paste`,
  `sum`, `tac`, `tsort` (`evt_6d9gf5g08phav`; `basename`, `dirname` and `tac`
  were run, the others read). Each becomes a `.ken.md` page when its batch opens
  it, and takes the report of the catalog. Those that read no options of their
  own come last.
- **Tools with a grammar of their own** keep it for that part: `dd` (`if=FILE`),
  `chmod` (`-w` as a mode), `head`, `tail` and `split` (`-5`), `sort` (`+1`),
  `uniq` (`-1`, `+1`).
- **`date` and `dircolors`** accept a short start that fits several names of one
  option (`date --u`). The reader does not yet, so it learns that before the batch
  that opens them (Architect `evt_12yzsc18r6myg`).
- **Each tool has recorded GNU rows,** and they are the control.
- **`printf` after `\c`:** the text ends there and GNU ends with 0. The page ends
  with 1 when an argument before it was no number (`evt_24t4tg1aydj84`). It gets a
  recorded row and GNU's exit code when its batch opens it.
- **A letter outside ASCII** passes the reader's checks today (Adversary
  `evt_1vxv51ze32vtv`): with `'é'` the theorem is proved and no terminal can give
  the option; with `'š'` only `--help` fails, with X0001 or a native trap. The
  first batch makes such a description impossible or refused with a clear message,
  with a row for each. The page's sentence on letters that are not described says
  what `undescribed_letter` proves: the first letter of an argument.
- **Two pages say something untrue about native builds:** `split` builds, and
  its page says that it does not; the page of `ls` quotes a refusal that is no
  longer the one that comes. Each is corrected when its page is opened.

## Deliverable

Batches of about six tools, each a candidate of its own. The first batch: tools
with `--help` and `--version` alone or few options (`yes`, `sleep`, `uname`,
`dirname`, `basename`, `printenv`). The nine others that use `Options` today
take the description when their page is touched.

`cut`, `head`, `tail` and `tr` come in a batch after
`CAT-SYSTEM-IO-OPERAND-SOURCE`, which opens the same pages.

## Acceptance

- **AC-1.** Every recorded row of each tool in the batch stays as it is, but for
  one kind: a row that pins a difference from GNU which the reader removes takes
  the answer measured with GNU coreutils 9.7. The handoff lists each of them.
- **AC-1b.** Each of the thirteen has a row with `/dev/full`: exit 1 and GNU's
  message.
- **AC-2.** A tool that builds natively today still does. One that is refused is
  not refused earlier than before.
- **AC-3.** The handoff gives the lines of each page before and after.
- **AC-4.** The pages of `nice`, `env` and `timeout` say that a signal which
  comes while the tool still watches, after the command has ended, is dropped:
  the tool ends with the code of the command (Architect `evt_2y3xyqm3v6vc4`).
- **One comment left behind:** `cat_coreutils_base32.rs` says "and exits 3"
  above a row that expects 1; it becomes "and exits 1, as GNU does"
  (`evt_6s6c8f9z7h6dh`).
- **What does not fit** goes into the reader if two tools need it; otherwise it
  stays in the tool and its page says why.

## Stop

- A row can only be kept with a special case for one tool inside the reader.

Checks: 6 fired: 35 names from the first search, 11 more from the review of
2026-12-31 (`/workspaces/ken/tmp/stw-reuse-review/REPORT.md`); `cat` comes
before them.
