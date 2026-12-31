---
id: CAT-PROCESS-REPORT-FOR-EVERY-TOOL
title: "The package for messages, lost output and the exit code fits every tool: its own failure code, output that is lost in pieces, and one text for an error"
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

# One place for messages and the exit code

## Objective

`Capability.Process.Report` can take the place of `complain`, `report`, `put`,
`finish`, `stop` and `finish_early` in all tools. Today 21 pages have code of
their own for exactly what it does, about 800 lines.

## Fixed inputs

- **The report,** findings 1, 6 and 10, with the places that were read. `id`,
  `whoami`, `groups`, `install` and `dircolors` use the package today; the first
  three build natively.
- **What is missing:** the failure code is always 1; `sort`, `printenv` and `ls`
  need 2, `nice`, `env` and `timeout` 125. `cut`, `head`, `tail` and `tr` keep
  output that is lost in pieces, with two texts (`write error`, `error writing
  'standard output'`) and two limits at 4,096 octets; rows pin both.
- **One text on many pages:** the text of a resource error stands on 29 pages;
  `has_errno` and `decimal` on 19 and 18. `render_decimal` prints `0` for a
  negative number.
- **No list of functions and no function in a data value,** for the native
  compiler.

## Acceptance

- **AC-0 (Architect), before code.** The exports: the failure code as a
  parameter, the form for lost pieces with text and limit as data,
  `resource_error_text`, `has_errno`, `decimal_text`.
- **AC-1.** One rule for a pipe whose reader has gone, chosen in the package:
  the tool ends without a message, as seven tools do and as a reader of GNU's
  tools sees it. The exit code stays a stated divergence.
- **AC-2.** The laws of `Report` hold for every failure code; `decimal_text` of
  a negative number is right, with its law.
- **AC-3.** Two tools move as proof: `cut` (pieces) and `printenv` (code 2).
  Their rows stay, but for AC-1; both build natively as before. The lines of
  each page before and after are in the handoff.
- **Mutation.** One for the failure code, one for the limit. CI is green.

## Stop

- A tool that builds natively today would no longer do so.

Checks: 3 fired: the users were counted by the review on 56 pages; 20 of the 21
pages were read there.
