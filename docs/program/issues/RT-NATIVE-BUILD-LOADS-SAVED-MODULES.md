---
id: RT-NATIVE-BUILD-LOADS-SAVED-MODULES
title: "ken native-build checks every imported module again from source, 20.7 of the 44 seconds of a service's build, although ken check and ken run load saved modules. Let the native build load them too"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-RUN-LOADS-SAVED-MODULES]
blocks: [CI-FEWER-BUILDS-AND-REPEATED-CHECKS, DOC-COMPILED-LIBRARIES-AND-NATIVE-BUILD]
github: null
origin: "runtime-implementer evt_614xrvhhb55g, AC-0 of RT-NATIVE-LIBRARY-LINKED-HOST-CODE. L1, operator 2026-12-29 (compiled libraries) and 2026-12-30 (saved checks in CI). Steward-framed 2026-12-31."
---

# A native build starts from saved modules

## Objective

A second `ken native-build` does not elaborate its unchanged imported modules again,
and the program that it writes is the same, octet for octet.

## Fixed inputs

Measured on `13abb8074`, release compiler, processor time:

| `examples/file_service` | |
|---|---|
| whole native build | 44.6, 44.0 s |
| of it, loading and checking modules | 20.7 s |
| `ken check`, first time | 21.1 s |
| `ken check`, from saved modules | 1.5 s |

- `check_with_saved_modules` (`crates/ken-elaborator/src/modules/saved_module/`)
  is what `ken check` and `ken run` call. The native driver does not call it. The
  folder, the key and who may write there are in
  `crates/ken-cli/src/module_folder.rs`.
- **Loading gives the environment that elaborating gives**, down to the number of
  each declaration; that is the header of `saved_module.rs`. The way `Needed` leaves
  out declarations that the program does not need; the way `Whole` leaves out none.
- **Not known:** what the driver, the package and the erasure read that a saved file
  does not hold, and whether a build needs the way `Whole`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0, short, to the Architect before the rest of the code:** what a native build
   reads of a module beyond what `ken run` reads, which way it takes, and the figures
   of a first trial on `file_service`.
2. The native build of a program uses the folder, the key and the rule for what is
   admitted that `ken run` has. No second rule for any of them.
3. **A library build** (`--library`) stays from source: its files go to other users,
   and a saved module is only for the user and the compiler that wrote it.

## Acceptance

- **AC-1.** For `file_service`, `wc`, `cat`, a program with an imported library, and
  one whose module has an instance and a proof: the object from saved modules equals
  the object from source, octet for octet. The row shows that the modules did come
  from the folder.
- **AC-2.** The second build of `file_service` takes at least 15 s of processor time
  less than on the base. The first build takes at most 5 % more.
- **AC-3.** A refused native build gives the same error, with the same place, from
  saved modules and from source.
- **AC-4.** A changed module, a changed compiler and `KEN_MODULE_CACHE=off` each lead
  to a check from source. A file that others can write to is not used.
- **AC-5.** Tests that build natively keep checking from source unless a row says
  otherwise, as they do for `ken run`. What CI may load is for
  `CI-FEWER-BUILDS-AND-REPEATED-CHECKS`.
- **Mutations.** One table that only the native build reads is not restored, and one
  needed declaration is left out without the second run: each red in its row. CI is
  green.

## Stop

- An object differs, and the cause is that saving loses something that no reader but
  the native build needs and that would make every saved file much larger.
- The gain on `file_service` is below 5 s.

Checks: 4 fired: the loader, the folder and the key are on main; only the native
driver's call is new. 8 fired: a build that loads nothing would pass AC-1 by its
objects alone, so the row also shows the loading.
