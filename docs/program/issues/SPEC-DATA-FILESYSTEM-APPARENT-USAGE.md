---
id: SPEC-DATA-FILESYSTEM-APPARENT-USAGE
title: "No catalog function totals a directory walk the way du --apparent-size does. Contract GNU du's apparent-size aggregation (directories count zero, first visit owns a shared identity, postorder lines) as one checked package"
status: ready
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
- **First visit owns a shared identity.** In readdir order `c` came
  before `a`: `du -b` gave `5 c`, `1500 a/b`, `1502 a`, `1510 .`, so the
  hard link was counted under `c` and not under `a`. The seen set spans
  operands: `du -b a c` gave `1507 a` then `0 c`. A non-directory
  operand already seen prints no line at all (`du -b a/f5 c/hard5`
  printed only `5 a/f5`).
- **`-l` counts every link.** `du -lb` gave `1507 a` and `1515 .`.
- **Postorder, children in walk order.** Each directory line follows the
  lines of its descendants. Sibling order is the order the walk delivers,
  which is the filesystem's readdir order: tmpfs listed `top3, c, a`.
  The contract takes the order as input and does not sort.
- **Line forms.** Without `-a`, only directories and operands get a line;
  `-a` adds one per non-directory entry. `-s` gives one line per operand.
  `-c` adds a final `N total` line equal to the sum of operand totals.
  The separator is a tab.
- **Symlinks are not followed.** `a/sym` counts as its own length, 2.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it. Rows not
measured above (identity absent, `-a` with dedup, `-c` with dedup) are
the author's to measure and record.

## Carrier

Sizes and totals use the canonical binary natural that the HUMAN-SIZE
package uses (Architect `evt_6np8kreaa6p0d`), so a total feeds
`human_size` directly; laws keep their `Nat` meaning through
`nat_of_bin`. The identity is the pair device and inode. Inode is
`Option Int` on the host (`spec/30-surface/38-ffi-io.md`, the
`MkFileMetadata` field list): the author states what an absent identity
means and measures it if GNU has an observable answer. The shape of the
walked tree is the author's, subject to the Architect.

## Scope

New package under `catalog/packages/Data/` (the module name is the
author's), with its spec entry and seed. No `crates/` change, no new
host operation, no change to `FileMetadata`.

## Acceptance

1. The fixed inputs above, run as seed rows through the checked function
   (`ken run` or the package's test), print GNU's lines byte-for-byte,
   including `0 c` across operands and the missing line for a seen
   file operand.
2. Completion laws include at least: a directory's total is the sum of
   its children's totals, with the directory itself counted as zero; with
   `-l` off, every identity contributes to exactly one line, the first in
   walk order; with `-l` on, the root total is the plain sum. A law that
   holds when every entry is counted again, or when directories count
   their own size, fails this AC.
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
