---
id: LANG-NATIVE-LIBRARY-OPERATOR-FIXITY
title: "A program that imports an operator from a compiled library groups it as infixl 9 instead of as declared, and answers wrongly without a message. Carry the fixity with the export"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT]
blocks: [LANG-NATIVE-LIBRARY-DATA-VALUES]
github: null
origin: "Adversary evt_799z148250zgh on UNION-35, repeated by the Steward the same hour. Compiled libraries (operator 2026-12-27). Steward-framed 2026-12-28."
---

# An operator keeps its fixity across a compiled library

## Objective

A program built against a compiled library groups the library's operators as it does
when it is built with the library's source.

## Fixed inputs (measured on `1308ca565`)

`/workspaces/ken/tmp/stw-libfix/run.sh` builds both programs both ways in about
40 s, and runs them with 10.

| Declared | Expression | With the library | From source, and `ken run` |
|---|---|---|---|
| `infixl 6 <+>`, `infixl 7 <*>` | `n <+> 2 <*> 3` | 36 | 16 |
| `infixr 5 <->` | `n <-> 5 <-> 3` | 2 | 8 |

- With the brackets written out the library's answer is right too (Adversary).
- **Cause:** `install_library_unit` (`modules.rs`) gives an export its name, number
  and effect row, and no entry in `elab.fixities`. Neither the companion nor the
  saved export holds a fixity, so nothing on the program's side can miss one.
- `spec/30-surface/33-declarations.md` section 6: a fixity travels with import and
  re-export.
- **What else a module brings:** `File` in `modules/saved_module.rs` lists all that
  `ken check` restores for a loaded module, among it `preconditions` and `fixities`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- **AC-0, to the Architect before code:** which of the two files holds the fixity,
  and how a program meets a file that was written without it. An old file may not
  give a wrong grouping.
- **For each field of `File`:** one line in the handoff that says whether an export
  that a library can have today needs it, and what the program gets instead.
- The repair, with the normative text that names the new part of the file. The CV
  has the vote on it.

## Acceptance

- **AC-1.** Both programs give 16 and 8 with the library.
- **AC-2.** An operator declared `infix N` is refused in a chain without brackets,
  with the same message as from source. An operator without a declaration keeps
  `infixl 9`.
- **AC-3.** A file without the entry, or with another fixity than the library
  declares, is refused as any changed file is.
- **AC-4.** Without the repair AC-1 is red. CI is green.

## Stop

- Another field of `File` turns out to change an answer: report it at once, and
  repair the fixity first.

Checks: 3 fired: no other package names it. 4 fired: both programs were built and run
by the Steward on a compiler of the landed commit.
