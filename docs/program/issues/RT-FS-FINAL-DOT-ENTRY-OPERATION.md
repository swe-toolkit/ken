---
id: RT-FS-FINAL-DOT-ENTRY-OPERATION
title: "A path whose final component is \".\" is folded into the trailing-slash directory_leaf flag, so remove_directory, rename and create_directory on \"d/.\" act on the entry \"d\" (d deleted, moved or created) where Linux refuses. Refuse a final \".\" on the entry-naming operations before any host call, in both lanes"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_3wv5pakvz07nk on RT-FS-TRAILING-SLASH-DIRECTORY-LEAF 8d2eb015e: eight wrong-success rows in both lanes, pre-existing on the base and pinned by that landing's d/. equivalence rows. Steward confirmed both splitters at main 8d2eb015e. L1 runtime lane, Linux ABI program. Steward-framed, 2026-12-18."
---

# A final dot names no entry to remove, rename or create

## Objective

`create_directory`, `remove_directory` (recursive or not) and
`rename_file` (source or destination) on a path whose final component is
`.` return `IOError.InvalidInput` before any host call, in the interpreter
and natively. No entry is created, removed or moved. Reads, writes and
every target without a final `.` behave exactly as on main `8d2eb015e`,
including the landed rule that a trailing `/` requires a directory leaf.

## Settled inputs (main `8d2eb015e`)

- **Measured** (Adversary, both lanes, scratch cwd with `d/sub/f`):
  recursive `remove_directory d/.` exits 0 and deletes `d` (GNU `rm -r`
  refuses, exit 1); `remove_directory d/.` on an empty `d` deletes it
  (`rmdir(2)`: `EINVAL`); `rename d/. moved` moves `d` (`rename(2)`:
  `EBUSY`); `create_directory new/.` creates `new` (`mkdir(2)`: `ENOENT`).
- **The rule.** ADR 0017 §4: resolve component by component, "never by
  string concatenation/normalization"; `d/.` names `d`'s self entry, not
  the parent's entry `d`. Spec 38 §1.13 already makes a final-dot socket
  name `IOError.InvalidInput` (`spec/30-surface/38-ffi-io.md:1777`,
  `:1981`); this WP applies the same kind to the FS entry-naming
  operations. `create_directory` creates "the final component of `path`"
  (`38-ffi-io.md:238`), which `.` cannot be. `IOError.InvalidInput` exists
  (`spec/30-surface/30-intrinsic-ledger.md:228`).
- **The fold.** The native splitter `components`
  (`crates/ken-host/src/abi_v1.rs:645`, flag set at `:655`) and the
  interpreter splitter `fs_target_components`
  (`crates/ken-interp/src/eval.rs:5400`, flag at `:5408`) set one
  `directory_leaf` bit for both a trailing empty piece and a trailing `.`
  and drop the piece. The parent-resolving operations then act on the bare
  leaf: `fs_create_directory` (`abi_v1.rs:928`), `fs_remove_directory`
  (`:951`), `fs_rename` (`:969`), and the interpreter walks'
  `resolves_parent` arms (`eval.rs:3924`, `:4738`).
- **The pin that hides it.** The landed rows `remove_directory_row(b"d/.",
  false)` (`abi_v1.rs:5490`, `eval.rs:12413`) record `d/.` as equivalent
  to `d` and expect `NotEmpty`, which the defect also produces.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Carry which suffix the splitter saw (none, `/`, final `.`) instead of one
bit, so the entry-naming operations can refuse a final `.` while reads and
writes keep the landed directory-leaf behaviour. Replace the two `d/.`
equivalence rows with refusal rows. A `.` in the middle of a path and a
trailing `/` are unchanged.

## Acceptance

- **AC-1, refusal.** In both lanes, each of: recursive and non-recursive
  `remove_directory d/.` (with `d` non-empty and empty), `rename_file d/.
  e`, `rename_file e d/.`, and `create_directory new/.`, returns
  `InvalidInput`. Record the scope directory's entries and file bytes
  before and after each row; they are identical.
- **AC-2, unchanged neighbours.** In both lanes, `remove_directory d/`,
  `rename_file d/ e`, `create_directory new/`, and a read of `d/.` keep
  main's results; a read of `one/.` (regular file) stays `NotDirectory`.
- **AC-3, mutation.** In each splitter in turn, map a final `.` back to the
  trailing-slash case. The AC-1 recursive-remove row of that lane must go
  red. Then restore the code.
- CI green.

## Stop conditions

- Spec 38 names a different result for a final-dot FS entry operation.
  Stop and report the line; the contract then belongs to the Spec enclave.
- The repair needs a change to the capability grant, the wire request
  shape, or `ken-host`'s `open_at` signature.

Checks: 2 fired: the fan-in is the two splitters into three native
entry operations and two interpreter `resolves_parent` arms; the grant-root
walk (`ken-host/src/lib.rs`) resolves roots only. 4 fired: `InvalidInput`
is in the ledger and is spec 38's existing final-dot result. 8 fired: the
landed `d/.` rows cannot discriminate (NotEmpty with or without the
defect), so AC-1 records entry state rather than the error alone.
