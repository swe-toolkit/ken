---
id: CAT-FILESYSTEM-PATH-NAME
title: "The coreutils basename and dirname clients need the raw-byte last-component and parent-prefix operations that SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME contracts, and no catalog package implements them. Add Capability.Filesystem.Path.Name and prove its five Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. Catalog child of SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME (§83 landed a9b460dec, seed ddadcb8b9). Foundation ring (L3) builds the component; Ergo builds the basename/dirname client pair after it lands. Steward-framed, 2026-12-17."
---

# Last component and parent prefix in the catalog

## Objective

Implement every declaration of spec/50-stdlib/83-path-names.md exactly
as stated, and prove each of its five Completion laws at the stated
type. The clients are `examples/basename` and `examples/dirname`, one
Ergo WP framed after this lands.

## Settled inputs (main `881bff4a2`)

- **Release.** Ready now. §83 AC-1 (`a9b460dec`) and its seed
  `conformance/stdlib/filesystem/seed-path-names.md` (`ddadcb8b9`) are
  on main.
- **The contract.** It is §83 on main. Take the names, types and helper
  shapes from the landed text, not from this frame:
  - `base_name`, `dir_name` and `strip_suffix` over `Bytes`;
  - the §2 side-condition vocabulary (`name_slash_byte`, `name_slash`,
    `name_dot`, `name_is_slash`, `name_all_slash`, `name_no_slash`,
    `name_nonempty`, `name_last_non_slash`, `name_suffix_match`);
  - the five theorems `name_split`, `name_bare`, `name_root`,
    `trailing_slash_inert` and `suffix_strip`.
- **Home.** `catalog/packages/Capability/Filesystem/Path/Name.ken.md`,
  module `Capability.Filesystem.Path.Name`, beside `Path/Posix`. The
  enablers exist on main: `list_all` (`Data.Collections.Derived:115`),
  `And` (`Core.Logic.Conjunction`), `bytes_to_list`, `list_to_bytes`,
  `list_bytes_roundtrip` and `bytes_list_roundtrip` (elaborator
  built-ins), and `bytes_concat_list_view` (§37.2.6; used in
  `Capability/Parsing/Parsing.ken.md:1330`).
- **The slash classifier.** §2 says the package reuses the Posix slash
  test "when its visibility is provided". On main
  `path_byte_is_slash` (`Path/Posix.ken.md:33`) is private. AC-0 rules
  between exporting it (visibility only; no Posix signature or law
  changes) and a private test in the new module.
- **Proof route.** §83 §3 gives the case split: trailing-slash
  reduction, then exactly one of `name_bare`, `name_root` or
  `name_split`. `bytes_concat` is opaque to conversion, so every law
  goes through the list view, not `Refl`.
- **Models.** `crates/ken-elaborator/tests/cat_data_text_lines.rs` (a
  seed read verbatim through `include_str!`, with its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row) and
  `cat_cc6b_path_posix_acceptance.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package and its laws, proved in Ken, with no `Axiom`. `trusted_base()` is
unchanged as an identity set, and there is no primitive, kernel, surface or host
change. Add one test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows.

## Acceptance

- **AC-0.** Before module authoring, compile a skeleton of the three
  operations with all five law statements at the WP base, and report
  each as checked or refused. No postulate. A refused law statement is
  a stop, not a workaround. The Architect rules the slash classifier
  here.
- **AC-1.** All five laws are kernel-checked at their stated types.
- **AC-2.** Every §83 §4 row evaluates as written, through the seed if
  the harness reads it, else as evaluations in the test. That covers
  both operations on all three tables, including the empty, all-slash,
  `//usr//lib//` and `a///b//c///` operands, and the five suffix rows.
- **AC-3.** The four §4 refused twins, each red on its named row and
  green on restore:
  - a `dir_name` built from `path_parent` and `path_render`: `//usr/lib`
    is red;
  - a `strip_suffix` that strips a suffix equal to the whole name:
    `.txt` / `.txt` is red;
  - a `dir_name` that removes only the last separator slash: `a//b` is
    red;
  - a `dir_name` that treats a root-attached name as bare: `/a` is red.
- **AC-4.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if:
- a law needs a new trusted declaration, primitive or class;
- the home would change a landed `Path/Posix` signature or law;
- a law is false at its stated type: report the operand and the side
  conditions that hold to the Architect.

Checks: 4 fired: on main `881bff4a2`, `list_all` (Derived:115), `And`
(Conjunction), the four byte built-ins (`bytes.rs:233-294`) and
`bytes_concat_list_view` (consumed at Parsing:1330) exist;
`path_byte_is_slash` is private (Posix:33), so the classifier goes to
AC-0. 3 fired: the seed has no test consumer yet
(`git grep seed-path-names` over crates and scripts is empty).
