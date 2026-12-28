---
id: LANG-SAVED-MODULE-IN-MEMORY
title: "A checked catalog module can be written and loaded again, and the loaded environment equals the one from source: the first part of saved modules, in memory, with nothing visible to the user"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [KERNEL-RECHECK-SAVED-EXPORT, SPEC-SAVED-EXPORT-FORMAT]
blocks: [LANG-CHECK-LOADS-SAVED-MODULES]
github: null
origin: "Operator 2026-12-23 (saved checked modules). First of three landings, by AC-0 evt_76895087k08za and the ruling evt_5grgxa0m0t45a. Steward-framed 2026-12-28."
---

# A saved module gives the environment that its source gives

## Objective

A module that was checked can be written as octets and loaded again. The
environment after loading equals the one after checking the source.

## Fixed inputs

- **The ruling** `evt_5grgxa0m0t45a`, section 6, "Part 1", with the
  implementer's list of what an importer reads and where each fact is made
  (`evt_76895087k08za`, section 1).
- **Declaration numbers are visible** in messages and in the output of accepted
  programs. A loaded declaration has the number that it has from source.
- **A verdict can depend on the order of imports.** A module that uses an
  instance is refused or accepted by what was loaded before it. The file lists
  each such use, and the loader asks the same rule again.
- **Measured for `wc`:** the prelude takes 0.65 s; the kernel admits all 1,215
  imported declarations in 1.70 s and the needed ones in 0.19 s.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The writer and the loader, in memory. Everything is admitted. All modules load
into one environment, each once. No folder, no option and no change that a user
sees.

## Acceptance

- **AC-1.** The loaded environment equals the one from source, declaration
  numbers and tables included, for the imports of `wc`, `cp`, `pr` and `date` in
  CI. The whole catalog is one run of a script at the handoff.
- **AC-2.** The octets of a file do not depend on what else was loaded: `M`
  written after `M` alone equals `M` written after other modules.
- **AC-3.** The program of `ctx/` gives in both orders of its imports the answer
  that it gives from source.
- **AC-4.** The handoff gives the time to read the file and restore the tables
  for `wc`.
- **Mutations.** One table left out, and the numbers not kept: each red in its
  row. CI is green.

## Stop

- A module's octets depend on what was loaded. This goes to the Architect with
  the reason.
- For `wc`, the prelude, parsing, reading and the needed admission together take
  more than 1.5 s.

Checks: 4 fired: the reader and writer of a saved export are on main since
`592dee0ee`. 9 fired: the admission was measured for four programs; `wc` alone
would have hidden 14 s for `pr` and `date`.
