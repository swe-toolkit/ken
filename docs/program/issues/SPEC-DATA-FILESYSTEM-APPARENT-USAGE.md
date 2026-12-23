---
id: SPEC-DATA-FILESYSTEM-APPARENT-USAGE
title: "No catalog function totals a directory walk the way du --apparent-size does. Contract GNU du's apparent-size aggregation (directories count zero, first visit owns a shared identity, postorder lines) as one checked package"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle runs text, filesystem, process, then depth; 2026-12-06: every package driven by a client. Cycle-4 filesystem slot: the client is examples/du (apparent size), the second caller of SPEC-DATA-HUMAN-SIZE-SCALE through du -h. Spec lane runway after HUMAN-SIZE. Steward measured GNU du 9.7 here 2026-12-21. Steward-framed 2026-12-21."
---

# Apparent disk usage

## Objective

Contract GNU du's apparent-size aggregation as a pure, total function
over a walked tree, with a `Completion laws` list, in one checked
package. Each entry carries its kind, its byte size and an optional file
identity. The result is du's report: the ordered list of `(total, path)`
lines. The client is the cycle-4 filesystem tool `examples/du`
(`du -b`, `-ab`, `-sb`, `-bc`, `-lb`, and `-h --apparent-size` through
the HUMAN-SIZE package). Building `du` is the Ergo WP that follows. The
walk, the `statx` reads and the option parsing are not part of this WP.

## Fixed inputs (main `74db7716b`, GNU coreutils 9.7, `LC_ALL=C`)

Measured on tmpfs and on ext4 with the same results. The tree: `top3` (3
bytes), `a/f5` (5 bytes), `a/sym` (a symlink to `f5`, size 2),
`a/b/g1500` (1500 bytes), and `c/hard5`, a hard link to `a/f5`.

- **Directories count zero.** A directory's own `st_size` (4096 on ext4,
  60 or 100 on tmpfs) is never added. An empty directory reports `0`.
  The whole tree reports `1510`, which is 3 + 5 + 2 + 1500.
- **A seen identity is skipped whole.** With `-l` off, an entry whose
  identity was already seen is skipped, whether it is a file, a symlink or
  a directory: no line, nothing added to any total, and nothing below it
  visited. The seen set spans operands. In readdir order `c` came before
  `a`: `du -b` gave `5 c`, `1500 a/b`, `1502 a`, `1510 .`. A new
  directory whose content was all seen still prints: `du -b a c` ends
  with `0 c`.
- **`-l` counts every link.** `du -lb` gave `1507 a` and `1515 .`.
- **Postorder, children in walk order.** Each directory line follows the
  lines of its descendants. Sibling order is the order the walk delivers,
  which is the filesystem's readdir order: tmpfs listed `top3, c, a`.
  The contract takes the order as input and does not sort.
- **Line forms.** Without `-a`, only directories and operands get a line;
  `-a` adds one per non-directory entry. `-s` gives one line per operand
  not skipped. `-c` adds a final `N total` line equal to the sum of
  operand totals. The separator is a tab.
- **Symlinks are not followed.** `a/sym` counts as its own length, 2.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it. Rows not
measured above (identity absent, `-a` with dedup, `-c` with dedup) are
the author's to measure and record.

## Contract shape

The Architect's ruling `evt_55s55e716psvt`, sections 2 to 4, fixes the
`Walk` type, `first_visits`, `walk_total` and `walk_lines`. The identity
key is device major, device minor and inode. An absent identity never
matches and is never recorded; that is Ken's choice, with no GNU row.
Sizes and totals use the binary natural of the HUMAN-SIZE package
(Architect `evt_6np8kreaa6p0d`).

## Scope

New package under `catalog/packages/Data/` (the module name is the
author's), with its spec entry and seed. No `crates/` change, no new
host operation, no change to `FileMetadata`.

## Acceptance

1. The fixed inputs above, run as seed rows through the checked function
   (`ken run` or the package's test), print GNU's lines byte-for-byte,
   with the seven directory-identity rows of `evt_5060harwxnbd3` and the
   hard-link row of `evt_25bm2q4e90er9`. `du -b a/b a` gives `1500 a/b`
   then `7 a`; an implementation that skips repeated files only fails it.
2. The completion laws are the seven in section 5 of
   `evt_55s55e716psvt`: skip, keep, distinct, fixed point, directory
   total, operand sum, and meaning.
3. CV Spec vote and Architect review at the exact SHA.

## Stop condition

Hand back if a measured row cannot be expressed as a pure function of the
walked entries and their order, for example if GNU's answer depends on a
field that `MkFileMetadata` does not carry.

## Client note (for the Ergo WP, not this one)

`file_metadata` runs `statx` on an opened file, so it follows a symlink.
The client cannot read a link's own length and must list that as a
divergence. Default `du` counts disk blocks, and `MkFileMetadata` has no
block count, so the client implements apparent size only.

Checks: 4 fired: the client's inputs exist on 74db7716b. Size, device and
inode are fields 1, 5, 6 and 7 of `MkFileMetadata` (prelude.rs:1158), the
directory listing is `DirectoryProgress` (prelude.rs:2370), and there is
no block-count field, so apparent size is the reachable mode. 8 fired:
AC-2 requires a law that a double-counting or own-size-counting
implementation violates, since the plain-sum law alone holds for both.
