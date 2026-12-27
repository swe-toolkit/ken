---
id: APP-COREUTILS-CP-REPEATED-LINK-WARNING
title: "cp -rn says nothing about a link or a pipe that is named twice, gives another reason than GNU for a directory that is its own target, and tail -f writes no header for an emptied file"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-TAIL-PLUS-STAYS, CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK]
blocks: []
github: null
origin: "Adversary evt_437snp7ww3fk2 on UNION-23 (e83cf08a1). Steward-framed 2026-12-27."
---

# Three small differences from GNU in `cp -rn` and `tail -f`

Merged as `c0167dec38ed725eeea77b3506871e0c7b263eb9` (PR #6508).

## Objective

`cp -rn` gives GNU's messages in the two cases below, and the page of `tail` says
what it does with a file that is emptied while it is followed.

## Fixed inputs

Measured against GNU 9.7 with
`/workspaces/ken/tmp/adversary-scratch/u23/three-small-differences/run.sh KEN`;
the output on `e83cf08a1` is `u23.txt` beside it.

- **A link or a pipe named twice:** `cp -rn d/l d/l d`, with `d/l` a symbolic
  link. GNU warns `source file 'd/l' specified more than once` and exits 0. The
  tool says nothing. For a regular file it warns. `cp_source` in
  `examples/cp/cp.ken.md` sends what it does not copy to `not_made` before the
  test for a repeated source.
- **A directory that is its own target,** after one of its children was named:
  `cp -rn d/z d/. d`. GNU: `cannot copy a directory, 'd/.', into itself, 'd/.'`.
  The tool: `will not create hard link 'd/./z' to directory 'd/z'`. Both exit 1.
- **`tail -f f g`,** then `f` is emptied, then `g` grows. GNU under
  `---disable-inotify`, which the page compares with, writes an empty `==> f <==`
  and a new header before the line of `g`. The tool writes neither, and GNU
  without that option agrees with the tool.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The commands of the first two cases, with a link, a pipe, a file and a
  directory, equal GNU in output, messages, exit code and the tree left behind.
- **AC-2.** The page of `tail` states the third case under "Divergences", with a
  row that shows it.
- **AC-3.** The landed rows of `cp` and `tail` stay green. Each repair undone
  turns its row red. CI is green.

## Stop

- The first case needs the tool to remember every source that it does not copy, at
  a cost that a large tree would notice.

Checks: 9 fired: each case has a neighbour on which both programs agree.
