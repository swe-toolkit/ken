---
id: CAT-FILESYSTEM-PATH-POSIX-SPLIT-COST
title: "Path.Posix path_parse takes time exponential in the operand length because path_split evaluates both recursive branches at every byte. Make the split recurse once per byte, with the same result and laws"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: []
blocks: [APP-COREUTILS-MKDIR]
github: null
origin: "Measured product defect. Ergo QA on APP-COREUTILS-MKDIR ea1caf50f: a valid 35-byte operand exceeds 240 s under the checked interpreter, and the implementer's 8-16 byte timings grow about 4x per two bytes (ergo-leader evt_2vhmv12gnxsnd, thr_7ypk3jfjj26kk). Blocks the L3b filesystem slot. Steward-framed 2026-12-19."
---

# One recursive call per byte in path_split

## Objective

`path_parse` on an operand of n bytes makes one `path_split` call per
byte under the checked interpreter (ruling `evt_1vz1gm5zjg59y`), returns
the same `Path` it returns today, and keeps every law in the package
checked.

## Fixed inputs (main `0593d7406`)

- **The defect.** `path_split`
  (`catalog/packages/Capability/Filesystem/Path/Posix.ken.md:52`) passes
  both `path_split rest ...` calls as arguments to
  `path_split_cons_result`, which picks one on the slash test. Arguments
  are evaluated before the call, so each byte evaluates both subtrees:
  2^n calls.
- **Repair hypothesis.** Keep the test-result-as-argument shape, which
  the proofs rely on (`Path/Name.ken.md:1941` describes it), but select
  the next state rather than the result. Pick the next `current` and
  `segments` with the slash test and make one recursive call on them.
  The theorems that unfold `path_split_cons_result` (from
  `path_split_no_slash_cons`, line 185) then restate over the selected
  state.
- **Consumers.** `Path/Name.ken.md` imports Posix; `path_parse` is
  called by `examples/file_service/file_service.ken`,
  `examples/tree_mirror/tree_mirror.ken` and the tests
  `cat_cc6b_path_posix_acceptance.rs`, `cat_filesystem_path_name.rs`,
  `cat_map_dom_member.rs` and `r_layer_tests/cat_tier_d_posix_import.rs`.
  No consumer names `path_split` or `path_split_cons_result`.
  `Path/Name.ken.md`'s own scans make one recursive call per byte and
  are out of scope.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`catalog/packages/Capability/Filesystem/Path/Posix.ken.md`, plus one
cost row in `crates/ken-elaborator/tests/cat_cc6b_path_posix_acceptance.rs`
and its `scripts/ci-read-sets.d/<test-stem>.tsv` row if the test's read set changes.
The public names and types of the package do not change. No new trusted
declaration, primitive or kernel change.

## Acceptance

- **AC-1.** A test evaluates `path_parse` on a 256-byte operand mixing
  slashes, `.`, `..` and ordinary bytes under the checked interpreter
  and compares the segment list with the expected value. It completes
  inside the test's normal time; the current definition needs 2^256
  calls and does not finish.
- **AC-2.** Every theorem in `Path/Posix.ken.md` and `Path/Name.ken.md`
  is kernel-checked at its current public type, and the named consumer
  tests above pass unchanged. `trusted_base()` is the same identity set
  before and after.

## Stop

Hand back if a public law cannot be restated over the selected-state
shape without changing its public type, or if a consumer outside the
package depends on `path_split`'s unfolding. Report the law and the step
to the Architect.

Checks: 3 fired: grepped catalog/, crates/, examples/ at `0593d7406` for
`path_split`, `path_split_cons_result` and `path_parse`; only Posix
itself names the first two, and the `path_parse` consumers are listed
above. 8 fired: the 256-byte row finishes under a one-call-per-byte split
and does not finish under the current definition; a short row passes
under both, so the row length is the discriminator.
