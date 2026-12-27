---
id: APP-COREUTILS-CP-NO-CLOBBER-REPEATED-CHILD
title: "cp -rn says nothing and exits 0 where GNU reports a directory that was already copied, if that directory is a child of the one named"
status: merged
owner: ergo
size: S
tier: T2
gate: qa
depends_on: [APP-COREUTILS-CP-LINK-OUT-OF-THE-SOURCE]
blocks: []
github: null
origin: "adversary evt_5j0dkb1r38fve on da3ea6a73. Steward-framed 2026-12-27."
---

# cp -n still goes down into a directory that is its own target

## Objective

`examples/cp/cp.ken.md` answers the first command below as GNU 9.7 does.

## Fixed inputs

Repro: `/workspaces/ken/tmp/adversary-scratch/cp-n-itself/run.sh KEN CP_KEN_MD`.
`t/y/e` is a directory with one file.

| Command | GNU | The tool |
|---|---|---|
| `cp -rn t/y/e t/y t` | `will not create hard link 't/y/e' to directory 't/e'`, exit 1 | no message, exit 0 |
| the same without `-n` | agrees | agrees |
| `cp -rn t/y t` | agrees | agrees |

- The files are the same in both; only the message and the exit code differ.
- **Cause:** for a directory that is its own target, `directory_problem` with `-n`
  asks `walk_problem` about that directory and then answers `Skip`. `Skip` does not
  look at the children. GNU goes down into them.
- This is what `APP-COREUTILS-CP-LINK-OUT-OF-THE-SOURCE` left of its case 2.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows for the three commands and for the repeated directory two levels
  down, with the expected text taken from GNU.
- **AC-2.** No file or directory is written, and no mode changes, in a directory
  that is its own target: a row compares it before and after.
- **AC-3.** A mutation that answers `Skip` again reddens the first row only. CI is
  green.

## Stop

- None expected.

Checks: 3 fired: no open package names this case. 7 fired: the landed repair was
run on a child in place of the directory itself, and does not cover it.
