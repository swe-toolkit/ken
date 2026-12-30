---
id: APP-COREUTILS-CP-INTO-A-LINK-TO-ITS-FOLDER
title: "cp -b into a link that leads to its own folder fails halfway, and leaves the copy under a name nobody knows"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS]
blocks: [APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES]
github: null
origin: "ergo-implementer 2026-12-30, evt_10sv9s85sh0pq, beside the same fault of install (Adversary evt_3h16yzxtatt1d). AC-6: Adversary, evt_79d0wxvsqmzrr. Steward measured GNU 9.7 and Ken's cp and mv here and framed it the same day. L3b."
---

# cp into a link to its own folder

## Objective

`cp` finds the target folder once, before the first file, and works from there. Then
a target that is a link which `cp` itself renames or replaces does no harm.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

A folder with `new/cur`, a file `f`, and `cur`, a link to `.`. Ten GNU commands are
in `/workspaces/ken/tmp/stw-cplink.Ec8m/out.txt`, Ken's answers of UNION-59 in
`k/*.txt`.

| Command | GNU | Ken |
|---|---|---|
| `cp -bv new/cur cur` | `'new/cur' -> 'cur/cur' (backup: 'cur/cur~')`, exit 0; `cur` is the file, `cur~` the link | says the same, then `cannot create regular file 'cur/cur'` and `cannot un-backup 'cur/cur'`, exit 1; `cur` is gone and the copy stays as `.cp-` and 16 letters |
| `cp -v --backup=numbered new/cur cur` | the same with `cur.~1~` | not run |
| `cp -bv new/cur f cur` | copies the first, then `'f' and 'cur/f' are the same file`, exit 1 | not run |
| `cp -v --remove-destination new/cur cur` | `removed 'cur/cur'`, then the line of the copy, exit 0 | the same files; the two lines stand in the other order |

- **The full record** of GNU is
  `/workspaces/ken/tmp/ergo-implementer-scratch/lnk/gnu-cp-mv.txt` (31 commands of
  `cp`, 15 of `mv`; the commands are in `cases.txt`). `cp` differs in 22: 19 with a
  backup, 2 with a later source after `--remove-destination`, and
  `cp -vT --remove-destination new/cur cur/cur`.
- **That last one stays.** GNU fails and leaves no `cur`; Ken makes the copy. State
  it with a row.
- **`cp -bvT new/cur cur/cur` fails with GNU too,** and leaves no `cur`.
- **`cp -abv` of a folder** onto the link copies everything and then fails with GNU:
  `preserving permissions for 'cur/cur': No such file or directory`, exit 1. If the
  copy holds an entry `cur`, that one gets the folder's mode: a private file of 600
  ends with 755. Ken gives the folder its own mode and exit 0 (stated divergence,
  rows for both forms, `evt_1b6gxftptqxwe`).
- **`install` has the repair** on the base: the resolver of the catalog gives the
  path of the folder without links. No host operation is needed.
- **`mv` is not touched:** it refuses a link as its target folder and changes
  nothing.
- **Two small things beside it** (Adversary 2026-12-30, `evt_79d0wxvsqmzrr`; repro
  with controls
  `/workspaces/ken/tmp/adversary-scratch/patterns-the-page-does-not-name/`). The page
  of `Data.Text.ShellPattern` promises the C library's answers for well formed
  patterns and lists where others differ. Three kinds are not in that list:
  `[[.a.]-]` (well formed; the C library loses the `a`), an unknown kind or symbol
  behind a member that fits (`[a[:foo:]]`), and a range that ends in `[:` behind one
  (`[a!-[:space:]]`). And `dircolors --=` names `'--sh'` and `'--c'` among the
  possibilities; GNU names neither.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The 31 `cp` commands of the full record match GNU in exit, both streams
  and what is there afterwards, but for the one named above and differences that the
  page states already.
- **AC-2.** No command of the package leaves a `.cp-` name behind.
- **AC-3.** The messages name the path as the user wrote it, not the resolved one.
- **AC-4.** The order of the lines of `--remove-destination -v` is GNU's, unless the
  page states the other order already.
- **AC-5.** The other rows of `cp` stay as they are. Mutation: look the folder up
  again for each file; a row is red. CI is green.
- **AC-6.** The page of `ShellPattern` names the three kinds, its first paragraph is
  true, and each kind has a row that shows both answers. Ken's answers stay.
  `dircolors --=` lists the seven names that GNU lists.

## Stop

- The resolved path loses the right that the operand gave.

Checks: 7 fired: four commands were run with Ken's `cp` and `mv` of UNION-59; `cp -b`
fails as reported. 6 fired: `mv` was run on three of its commands; it refuses each
and changes nothing.
