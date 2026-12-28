---
id: LANG-CHECK-LOADS-SAVED-MODULES
title: "ken check and ken run check every imported catalog module again from source: 3.7 of the 4.5 seconds for wc. Load a module that was checked before, and let the kernel admit it again"
status: active
owner: language
size: L
tier: T1
gate: architect
depends_on: [KERNEL-RECHECK-SAVED-EXPORT, SPEC-SAVED-EXPORT-FORMAT]
blocks: []
github: null
origin: "Operator 2026-12-23 (saved checked modules, after the Linux ABI exit, with separate library compilation). Second package of it. Steward-framed 2026-12-27."
---

# An imported module is checked from source once

## Objective

A second `ken check` or `ken run` of a program does not elaborate its unchanged
imported modules again. It loads what was saved, the kernel admits every
declaration again, and the answer is the same as from source.

## Fixed inputs

- **What it costs today,** in processor time of a release build
  (`/workspaces/ken/tmp/stw-checktime.IkjM/`):

| Command | Time |
|---|---|
| `ken check` of a file with one line | 0.63 s |
| `ken check` of the 16 imports of `examples/wc` alone | 4.4 s |
| `ken check examples/wc/wc.ken.md` | 4.5 s |
| `ken run` of the same | 4.6 s |

- **What loading costs:** the kernel admits the 385 declarations that `main` of
  `wc` reaches in 0.11 to 0.13 s (`evt_6r3p9g3yeszrb`, `evt_d2jet4fx8h8a`).
- **A saved export is one checked declaration and what it depends on.** It holds no
  surface facts: names in scope, notations, implicit arguments, classes and
  instances, attached laws, effect labels, visibility, spaces. An importer needs
  them to elaborate its own text.
- **It cannot be run after reading** (`evt_6r3p9g3yeszrb`), and `ken run` must run.
- **An open obligation comes back as an ordinary assumption.** `ken check` must
  still report it as open.
- **`spec/60-security/63-supply-chain.md` §2** names this file: the compiled
  interface, `.keni`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code. Answer in this order:

1. What an importer reads from a module besides its kernel declarations: list it
   from the code, with the place where each fact is made.
2. What a saved module holds, and which of those facts the reader makes again, so
   that a changed file cannot give a false one. Whatever a wrong surface fact can
   do without the kernel noticing must be named.
3. When a saved module still holds: the source, the modules it imports, the
   prelude and the compiler.
4. Where it is kept, who writes it, and what two programs that start together do.
5. The first cut: `ken check` alone, or `ken run` with it.

**If the first cut is more than one landing, propose the split.** The Steward
frames the parts.

## Acceptance

- **AC-1.** For `wc`, `cp`, `pr` and `date`, `ken check` gives the same
  output and exit from saved modules as from source: verdicts, open obligations,
  assumptions and their order. The same for a program with an error in it.
- **AC-2.** A changed source, a changed import two steps away, another prelude and
  another compiler each lead to a new check. One row for each. A file with one
  octet changed is never believed: the module is checked from source.
- **AC-3.** The second `ken check` of `wc` takes no more than 1.5 s of processor
  time in a release build. The handoff gives the table above again.
- **AC-4.** A saved module cannot make the kernel admit what it refuses from
  source: a row with a false proof in a file whose digest is right, and one with a
  definition of type `Bottom` that only calls itself.
- **AC-5.** The reader's error `SavedExportError::Names` gets its row; the other
  errors have theirs.
- **Mutation.** Each condition of AC-2 left out turns its own row red. CI is green.

## Stop

- The kernel would have to believe a declaration without checking it.
- A module from source and the same module loaded give different answers, and only
  a change to the language can repair it.

Checks: 4 fired: the reader is on main since `592dee0ee`. 9 fired: the
imports were timed without the program, and an empty file without imports. 6 fired:
the 385 declarations are what `main` reaches; the modules hold about 1,269.
