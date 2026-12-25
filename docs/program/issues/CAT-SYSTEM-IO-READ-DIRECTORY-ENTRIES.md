---
id: CAT-SYSTEM-IO-READ-DIRECTORY-ENTRIES
title: "ls, du and rm each carry the same loop that reads every entry of a directory. Put one in Capability.System.IO, and use it in all three"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-RM]
blocks: []
github: null
origin: "Architect evt_620b6q5ehk9av, review of APP-COREUTILS-RM. Operator 2026-07-11: a repeated idiom should be supported. Steward-framed 2026-12-24."
---

# Reading a whole directory

## Objective

`Capability.System.IO` exports one function that reads all entries of an open
directory, and `ls`, `du` and `rm` call it in place of their own loops.

## Fixed inputs

- `readDirectoryBatch` returns the entries of one kernel read, so every caller
  must loop until `DirectoryEnd`. `examples/ls`, `examples/du` and `examples/rm`
  each do, counting down a `Nat`.
- `du` and `ls` name the count as a computed constant of 65,536. The interpreter
  builds it again for each directory, which costs `du` about 1.8 s of CPU per
  directory in a debug build. `rm` builds it once and passes it down.
- All three keep only names; `ls` also drops those that begin with a dot. They
  differ in what they report when the bound is reached or a read fails.
- `examples/tree_mirror` has its own loop. It is an exit program, so leave it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- One function beside `readDirectoryBatch`. It takes its bound from the caller
  and returns the entries in host order. The caller can tell apart: all entries,
  a failed read (with its error), and the bound reached.
- `ls`, `du` and `rm` use it and lose their loops. Their messages stay their own.

## Acceptance

- **AC-1.** The three tools' existing rows pass unchanged.
- **AC-2.** A row reads a directory that needs at least two kernel reads and gets
  every name once. Mutation: stop after the first read; the row reddens.
- **AC-3.** A failed read and a reached bound each have a row, and neither looks
  like a complete listing.
- **AC-4.** The package states and proves that the entries of the batches are
  returned in order, with none dropped, for any list of batches. CI is green.

## Stop

- One of the tools needs to act on entries before the last read, so that a
  complete list would change what it does.

Checks: 3 fired: `readDirectoryBatch` is used in `ls`, `du`, `rm` and
`tree_mirror`, and nowhere else in `examples/` or `catalog/`. 8 fired: a small
directory fits in one read, so AC-2 needs one that takes two.
