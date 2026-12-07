---
id: APP-TREE-VERIFY
title: "A second filesystem tool cannot reuse tree_mirror's generic pieces, because its checksum, manifest-line text and decimal rendering are example-local copies. Build tree_verify, which checks a finished mirror against WORK/MANIFEST with read-only authority, from catalog imports, moving each piece it needs into an owning package with its law"
status: in-review
owner: ergo
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06 practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md): client pair, system-tool half; Ergo owns the workload's reuse and authoring findings. docs/program/06-catalog-campaign.md, Practical software program. Steward-filed per COORDINATION section 2."
---

# A second tool built from the first tool's reusable pieces

## Objective

`examples/tree_verify` checks a mirror that `tree_mirror` finished: for
each copy line in `WORK/MANIFEST` (`copy <path> checksum=<decimal>`) it
rereads the published file under `DEST` and compares its checksum, then
reports counts. The manifest carries no size, so none is compared. It
imports its generic pieces from catalog packages. Every piece it would
otherwise copy from `examples/tree_mirror` moves into its owning package
with a proved law.
Client: the system-tool half of the practical client pair.

## Settled inputs (main `93570cfe8`)

- **What tree_mirror writes.** `WORK/MANIFEST` has one line per plan
  action and a checksum on each copy line (`examples/tree_mirror/
  README.md`). The line is built at `tree_mirror.ken:1230` with
  `action_label`, and the checksum text at `:1231`.
- **Example-local helpers.** `checksum_bytes` (`tree_mirror.ken:686`, a
  multiply-257 sum modulo 4294967291), `decimal` (`:1104`) and `text`
  (`:95`). Across the four exit examples, `decimal`, `digit_search` and
  `nat_int` are each defined three times, and `hex_digit` and
  `decimal_from` twice. `Capability.Parsing.Numeric` already parses
  decimal digits.
- **Reusable providers.** `Capability.Filesystem.Authority`,
  `Path.Posix`, `TreeMirror`, `System.IO` (`readAt`,
  `readDirectoryBatch`), `System.Mapping`, `Process.Exit` (`host_bind`),
  `Console.Text`. `crates/ken-cli/tests/cat_linux_abi_exit_tree_mirror.rs`
  builds the fixture trees (`fresh_tree`, `incremental_tree`).
- **Native route.** `tree_mirror`'s native build refuses today
  (`tree_mirror_native_refuses_missing_recursive_invocation_arity`).
  Acceptance is on the interpreter; record the native build result as a
  finding for L1.
- **Exit examples stay frozen.** Do not edit the four exit examples until
  the Linux ABI exit lands. Their migration to the new packages is a
  later WP.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`examples/tree_verify/` (program and README), the owning catalog
packages for the moved pieces (the Architect rules the homes), and one
CLI test target. No change to `examples/tree_mirror`, the runtime or the
surface.

## Acceptance

- **AC-1 (success).** On a mirror that `tree_mirror` produced from the
  fresh fixture, `tree_verify` exits 0 and reports a count of verified
  copies equal to the manifest's copy lines.
- **AC-2 (failure whose effects matter).** After one byte of one
  published file is changed without changing its size, `tree_verify`
  names that path, exits with a documented non-zero code, and leaves the
  tree byte-identical (snapshot before and after). Its filesystem
  authority grants no write right, as stated in its signature. A manifest
  whose last line is malformed is refused with a diagnostic naming the
  line, before any verdict.
- **AC-3 (reuse).** The checksum and the manifest copy-line parser are
  public catalog operations used by `tree_verify`. The package proves
  that parsing a rendered copy line gives back every field it rendered.
  The checksum gives `tree_mirror`'s value on the fixture (AC-1 depends
  on it). `tree_verify` defines no decimal, digit or
  checksum helper of its own.

## Stop conditions

- A moved piece needs a trusted fact (for example about `UInt8`
  arithmetic) to state its law. That is TCB growth for the operator.
- Reading `MANIFEST` needs a new host operation.

Checks: 3 fired: helper duplication measured by name across
`examples/*/*.ken` on main. 4 fired: the providers above are imported by
`tree_mirror.ken` on main; the manifest line producer is `:1230-1231`.
