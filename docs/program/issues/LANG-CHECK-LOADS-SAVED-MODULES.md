---
id: LANG-CHECK-LOADS-SAVED-MODULES
title: "ken check checks every imported catalog module again from source: 3.7 of the 4.5 seconds for wc. Load a module that was checked before, and let the kernel admit what the program needs"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [KERNEL-RECHECK-SAVED-EXPORT, SPEC-SAVED-EXPORT-FORMAT, LANG-SAVED-MODULE-IN-MEMORY]
blocks: [LANG-RUN-LOADS-SAVED-MODULES]
github: null
origin: "Operator 2026-12-23 (saved checked modules, after the Linux ABI exit, with separate library compilation). Second of three landings, by the ruling evt_5grgxa0m0t45a. Steward-framed 2026-12-27, split 2026-12-28."
---

# An imported module is checked from source once

## Objective

A second `ken check` of a program does not elaborate its unchanged imported
modules again. It loads what was saved, the kernel admits every declaration that
the program needs, and the answer is the same as from source.

## Fixed inputs

- **The ruling** `evt_5grgxa0m0t45a`: sections 2 to 5 are the contract for what
  is admitted, the key and the folder. The parts below are its short form.
- **What it costs today,** in processor time of a release build
  (`evt_76895087k08za`):

| | wc | cp | pr | date |
|---|---|---|---|---|
| `ken check` | 4.6 s | 5.1 s | 22.3 s | 21.7 s |
| admit all imported declarations | 1.70 s | 1.81 s | 14.35 s | 13.85 s |
| admit what the program needs | 0.19 s | 0.19 s | 0.18 s | 0.18 s |

- **What exit 0 then means:** the file on the command line was elaborated from
  source, and this run's kernel admitted every declaration that it depends on.
  The other imported declarations were admitted by the same `ken` executable,
  from the same source, when they were saved.
- **The file is not the `.keni` of spec 63 §2** and does not have that name. It is
  written and read by one executable of one user, and is never shipped.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**Before code, to the Architect:** the names that the elaborator looks up on its
own, and every place that goes on when an identity has no declaration, with the
reason why a left-out one cannot arrive there or how the run notices it.

Then `ken check` with saved modules:

- **Folder:** named by the executable's digest; mode 0700; opened once; at most
  1 GiB, the longest unused first. `KEN_MODULE_CACHE` is unset, `off` or an
  absolute path. Tests run with `off`, by `[env]` in `.cargo/config.toml`.
- **Key:** the module's dotted path, its source octets, and the path and key of
  each import in order.
- **A run that is refused while something was left out** is repeated with
  everything admitted, and that answer is printed.
- **A file that is refused** makes this run start again from source and write the
  files anew, without a message about it.
- **Spec text:** the meaning of exit 0, when a file holds, and who is trusted.

## Acceptance

- **AC-1.** Over all examples, `ken check` gives the same output and exit from
  saved modules as from source, and the program's own declarations are the same
  octets. The same for a program with an error in it. CI has `wc`, `cp`, `pr` and
  `date`; the rest is one run at the handoff.
- **AC-2.** A changed source, a changed import two steps away and another
  compiler each lead to a new check, one row for each. A file with one octet
  changed, and a whole file renamed to another key, are never believed.
- **AC-3.** The second `ken check` of `wc` takes no more than 1.5 s of processor
  time in a release build. The handoff gives the table above again.
- **AC-4.** A saved module cannot make the kernel admit what it refuses from
  source: a row with a false proof in a file whose digest is right, and one with a
  definition of type `Bottom` that only calls itself. The program names both
  declarations. The text beside the rows says that one which nothing needs is
  left out and not noticed.
- **AC-5.** The reader's error `SavedExportError::Names` gets its row.
- **AC-6.** A folder of another user, one that others can write and one that
  cannot be written do no harm: the check runs from source.
- **Mutation.** Each condition of AC-2 left out turns its own row red. CI is green.

## Stop

- The kernel would have to believe a declaration without checking it.
- A program is accepted with declarations left out and refused with all of them.
- The 1.5 s are not reached.

Checks: 4 fired: the reader is on main since `592dee0ee`; the loader is the
dependency. 7 fired: the first objective, that every declaration is admitted
again, could not meet AC-3 by the measured 1.70 s and was replaced.
