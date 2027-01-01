---
id: LANG-AUTHORITY-LEVELS-SAY-WHAT-THEY-ALLOW
title: "The levels of file authority are called ANone, APartial and AFull, which does not tell a reader that the second one means read only. They become NoAccess, ReadOnly and FullAccess"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT, RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED]
blocks: [CAT-COMMAND-LINE-DESCRIBED-OPTIONS]
github: null
origin: "Operator 2026-12-31, reviewing examples/cat: \"This does not convey to the reader what it means\". Then: \"yes, do the rename with those names after UNION-80\"."
---

# Names for file authority that a reader understands

## Objective

`program capabilities FS ReadOnly "/"` stands where `FS APartial "/"` stood, and
a reader sees what the program may do. No old name is left in the language, the
specification, the catalog, the examples or the tests.

## Fixed inputs

- **The names are the operator's:** `ANone` becomes `NoAccess`, `APartial`
  becomes `ReadOnly`, `AFull` becomes `FullAccess`. No alias, no second
  spelling.
- **What they allow stays as it is** (`rights_for_authority` in
  `crates/ken-host/src/capability.rs`): nothing; read, list and metadata; every
  right but to execute.
- **Uses on `3f5268cbf`:** `crates/` 19,594 in 1,005 files, `examples/` 5,191 in
  111, `conformance/` 289 in 36, `catalog/` 114 in 13, `spec/` 79 in 7,
  `library/` 31 in 9, `docs/adr` 9 in 2, `tooling/highlight-js/sample.ken`. The
  two new names `NoAccess` and `FullAccess` occur nowhere.
- **The compiler finds the names by text** in `prelude.rs`, `parser.rs`,
  `program_admission.rs`, `compiler_driver.rs` (all in `ken-elaborator`),
  `ken-cli/src/lib.rs` and `ken-interp/src/eval.rs`.
- **`ReadOnly` exists already** as a constructor of `MappingProt`, reached only
  as `MappingProt.ReadOnly`; `prelude.rs` looks it up by that text too
  (`mapping_read_only`). The bare name must mean the authority, and the
  qualified one the mapping, each by its checked identity.
- **`docs/program/`, `agent/` and commit texts** keep the old names: they are
  history.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **A script** that replaces the three names as whole words in the folders
above, then runs `ken fmt` on the changed Ken pages. `AFull` grows by five
letters, so lines are laid out anew. It stays in the ring's folder under
`/workspaces/ken/tmp/`; its path is in the handoff. 2. **Two commits:** the
changes made by hand first, the output of the script second. The second is
reviewed as a script and not line by line. 3. **The Rust names** `AUTH_NONE`,
`AUTH_PARTIAL`, `AUTH_FULL` and `authority_none`, `authority_partial`,
`authority_full` follow: `no_access`, `read_only`, `full_access`.

## Acceptance

- **AC-0 (Architect), before the script runs.** How the bare `ReadOnly` and
  `MappingProt.ReadOnly` stand side by side. If they cannot, stop: the operator
  was told `ReadFiles` as the other name.
- **AC-1.** A search for the three old names in the folders above finds nothing.
- **AC-2.** One row where a program that declares `FS ReadOnly` also maps a file
  with `MappingProt.ReadOnly`, in `ken run` and natively. Exchanging the two
  identities in the lookup turns it red.
- **AC-3.** A program that writes `FS APartial` is refused, and the message
  names the three levels that exist.
- **AC-4.** No recorded output of a tool changes. Apart from names and layout
  the diff is empty: the script, run again on the base, gives the same tree.
- CI is green. It tests the rest; no population runs locally.

## Landing

It lands alone in its run, when no other candidate is in CI. Every open branch
then gets the script: its owner runs it on the branch's own files and restacks
on the new main. The Steward names the branches in the kick.

## Stop

- A saved check, a companion file or another stored form holds the old names and
  would be read wrongly instead of being refused.

Checks: 3 fired: uses counted per folder with `git grep` on `origin/main`. 10
fired: `ReadOnly` is the one new name that exists, and AC-0 and AC-2 are about
it.
