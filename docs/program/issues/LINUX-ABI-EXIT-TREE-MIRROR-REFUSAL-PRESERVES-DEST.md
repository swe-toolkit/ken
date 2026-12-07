---
id: LINUX-ABI-EXIT-TREE-MIRROR-REFUSAL-PRESERVES-DEST
title: "tree_mirror deletes the destination subtree at a path whose source entry it refuses (a symlink, FIFO or socket), then reports the same path as refused. A refusal must leave the destination at that path, and everything beneath it, unchanged; restate the mirror theorem over that view"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [LINUX-ABI-EXIT-TREE-MIRROR]
blocks: []
github: null
origin: "Measured on main 61801cd34 (Adversary report evt_4crd3ypkfn13g, anchors re-checked by the Steward). Product requirement chosen by the Steward: the package's own statement that refusals leave the model unchanged, and the example README's exit-1 contract, already promise hands-off. Steward-filed per COORDINATION section 2."
---

# A refused source entry leaves the destination alone

## Objective

When `tree_mirror` refuses a source entry, the destination entry at that
path and its descendants are neither pruned nor written, and the manifest
records only the refusal.

## Settled inputs (main `61801cd34`; anchors re-checked at release)

- **The reproducer.** In a scope dir: `src/a` a regular file, `src/data` a
  symlink to `../elsewhere`, and `dst/data/important` a real directory
  holding a file. `ken run examples/tree_mirror/tree_mirror.ken -- src dst
  work </dev/null` exits 1 and prints `prune-file=1 prune-directory=1
  mkdir=0 copy=1 directory-mode=0 refuse=1`. The manifest holds
  `prune-file data/important`, `prune-directory data`, the copy of `a` and
  `refuse data`, and `dst/data` is gone. A FIFO or socket at `src/data`
  takes the same path (every non-regular kind is `EntryOther`).
- **The producer.** `prune_entry` in
  `catalog/packages/Capability/Filesystem/TreeMirror.ken.md` (about :434)
  keeps a target entry only when `kept_by (accepted excluded source)`;
  `accepted` (about :378) rejects `EntryOther`, and `refusal_entries`
  (about :558) emits `RefuseEntry` for the same path.
- **The theorem.** `MirrorReproducesSource` (about :177) targets
  `accepted_view`, which maps a refused path to None, so the proved model
  requires the prune. The fix changes the specification, not only the
  plan.
- **No row covers it.** No test puts a destination entry under a refused
  source path.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`TreeMirror.ken.md` (plan, view and theorem), the example only if its
output contract needs a word, and rows. No host, runtime, kernel or
surface change.

## Acceptance

- **AC-0 (Architect, before code).** Rule the view a refused path
  induces (an untouchable prefix covering its descendants), how
  `MirrorReproducesSource` is restated over it, and how an exclusion
  beneath or above a refused path composes.
- **AC-1.** The reproducer row: exit 1, `refuse=1`, no prune and no write
  under `data`, and `dst/data/important` byte-identical afterwards; one
  row each for a FIFO and a symlink-to-directory source. Its failing twin
  is the current `prune_entry` keep test, which deletes the subtree.
- **AC-2.** The restated theorem checks at zero trust: no `Axiom`, and
  `trusted_base()` unchanged as an identity set across the package load.
  Every existing tree_mirror row passes unchanged in its observations.
- **AC-3.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The restatement needs an `Axiom`, a kernel change or a new host
  operation.
- AC-0 finds that a hands-off refusal contradicts another settled
  tree_mirror property. It returns to the Steward with that line.
