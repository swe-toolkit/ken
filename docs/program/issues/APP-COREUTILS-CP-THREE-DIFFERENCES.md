---
id: APP-COREUTILS-CP-THREE-DIFFERENCES
title: "cp lets a second source with the same last name pass with a warning when both are one file, and -v differs from GNU twice"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP]
blocks: []
github: null
origin: "Adversary evt_wt1h9xwjd4pf, hunt of 67d5a525f. Steward-framed 2026-12-25."
---

# Three places where cp is not GNU's cp

## Objective

In the three cases below `cp` writes what GNU 9.7 writes, exits as it does and leaves
the same files.

## Fixed inputs (`67d5a525f`, `examples/cp/cp.ken.md`; Adversary, `ken run`)

`/workspaces/ken/tmp/adversary-scratch/cp-existing-file/run.sh KEN REPO` runs each
beside GNU, and a fourth case that belongs to
`RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE`. No case lost a source.

1. **`cp x/a y/a e`, where `x/a` and `y/a` are one file.** GNU says `will not
   overwrite just-created 'e/a' with 'y/a'` and exits 1. The tool warns that the
   source was named twice and exits 0. `has_taken` compares the file and the name of
   the copy, and GNU also tells the two source folders apart. The same look-up
   warns about a folder whose first copy was refused, where GNU repeats the error
   (`cp -r x x .`).
2. **`cp -v a dl`, `dl` a link to nothing.** GNU prints `'a' -> 'dl'` and then the
   error; the tool prints only the error. The same with `-f`, `-n` and `-r`, and for
   `cp -v b ''`. The text says that the line is there even if the copy fails.
3. **`cp -rv h n`, with three links to one file in `h`.** The two lists are in
   opposite order. `described_children` collects the entries in reverse, and the
   sort keeps that order for equal inode numbers.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Each case is a row against recorded GNU output: streams, exit status and
  the files left. Case 1 also has the sources in one folder, where the warning with
  exit 0 is right, and `cp -r x x .`.
- **AC-2.** Case 3 compares the order exactly, in the order in which this host lists
  the folder.
- **AC-3.** Two mutations, each red: compare without the source folder in case 1;
  announce after `file_plan` in case 2. The text changes with each case. CI is green.

## Stop

- A case needs a second look at the source by name that the tool does not make now.

Checks: 7 fired: the Adversary reran all five commands from the saved script on the
landed compiler, and 500 random commands gave no other difference.
