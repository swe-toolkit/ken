---
id: APP-COREUTILS-FILE-KIND-FROM-ONE-PLACE
title: "What a name is and what it leads to is asked by eleven tools with code of their own, though the catalog has it, and three of them lose the reason of a failure"
status: ready
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-ONE-OPTION-READER]
blocks: []
github: null
origin: "Operator 2026-12-31: \"dispatch an agent to review the extant coreutils examples for similar direct implementations that can be uses of catalog packages, either packages we have already implemented or ones that we should implement.\" From that review, /workspaces/ken/tmp/stw-reuse-review/REPORT.md. L3b."
---

# One question: what is this name

## Objective

`chmod`, `cp`, `install`, `ls`, `mv`, `pr`, `rmdir`, `stat`, `test`, `touch` and
`truncate` ask the catalog what a name is and what a link leads to. About 550
lines go.

## Fixed inputs

- **The report,** findings 4, 11 and 13. `entry_metadata`, `target_metadata` and
  `file_error_cause` stand in `Capability.Filesystem.TreeWalk`; `stat` and
  `truncate` have the same code again.
- **A difference that is a fault:** `chmod`, `cp` and `install` report every
  failure after the open as "Input/output error". The package keeps the reason.
- **Two files without an inode number** count as the same in `cp`, `install`,
  `ln` and `tail`, and as different in `mv` and `TreeWalk.is_same_file`. The
  first is the safe one.
- **Smaller pieces of the same pages:** `read_folder` is private in `TreeWalk`
  and needed by `chmod`, `cp` and `rm`; `ends_in_slash` stands on ten pages.

## Acceptance

- **AC-0 (Architect), before code.** The home of these procedures. In a package
  about walks nobody looks for them.
- **AC-1.** The eleven tools use it; every recorded row stays. Three new rows
  show the real reason for `chmod`, `cp` and `install`, if a test can produce
  it; otherwise the handoff says so.
- **AC-2.** The safe answer for files without an inode number, in one place,
  with a unit row.
- **AC-3.** `read_folder` and the three functions on slashes are public, and the
  copies are gone.
- **AC-4.** Tools that build natively today still do.
- **Mutation.** The link is followed where it must not be: rows of two tools
  turn red. CI is green.

## Stop

- A tool needs an order of host operations that differs from the package's: name
  it.

Checks: 3 fired: the bodies on the eleven pages were read in the review.
