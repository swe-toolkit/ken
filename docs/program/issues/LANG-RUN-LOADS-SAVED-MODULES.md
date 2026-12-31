---
id: LANG-RUN-LOADS-SAVED-MODULES
title: "ken run checks every imported catalog module again from source before the program starts: 4.6 seconds for wc. Let it load saved modules as ken check does"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-CHECK-LOADS-SAVED-MODULES]
blocks: [RT-NATIVE-BUILD-LOADS-SAVED-MODULES]
github: null
origin: "Operator 2026-12-23 (saved checked modules). Third of three landings, by the ruling evt_5grgxa0m0t45a. Steward-framed 2026-12-28."
---

# ken run starts from saved modules

## Objective

A second `ken run` of a program does not elaborate its unchanged imported modules
again, and the program behaves the same.

## Fixed inputs

- **`ken run` takes as long as `ken check`** before the program starts: 4.6 s for
  `wc` in a release build.
- **It needs more than `ken check`:** a body for every declaration that the
  program calls, the values of literals, foreign bindings and the effect rows.
- **The resolution report** (`crates/ken-cli/tests/lang_cli_resolution_report.rs`)
  names the checked owner of each declaration. It is the other reader of the same
  tables and belongs to this part.
- **The REPL stays out.** It loads modules after the user's own declarations.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

`ken run` and the resolution report use the folder, the key and the rule for what
is admitted that `ken check` has. No second rule for either.

## Acceptance

- **AC-1.** For `wc`, `cp`, `pr` and `date`, on the operands of their own tests,
  `ken run` gives the same output, exit and files from saved modules as from
  source. One row has a program that ends in a fault.
- **AC-2.** The resolution report has the same octets from saved modules and from
  source.
- **AC-3.** The second `ken run` of `wc` on an empty input takes no more than
  1.7 s of processor time in a release build.
- **Mutations.** A called body that is left out, and a literal whose value is not
  restored: each red in its row. CI is green.

## Stop

- A program behaves differently from saved modules, and the cause lies in the
  interpreter and not in the loader.

Checks: 4 fired: the folder and the rule are the dependency's.
