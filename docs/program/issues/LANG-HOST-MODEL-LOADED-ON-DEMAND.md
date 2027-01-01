---
id: LANG-HOST-MODEL-LOADED-ON-DEMAND
title: "Every start of ken checks the laws of the host model, also for a program that never names it: 0.15 to 0.20 s each time. Register the model only when its package is loaded"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-HOST-ANSWERS-DESCRIBED]
blocks: []
github: null
origin: "foundation-implementer evt_1ak5evtgtftsr (AC-4, alternative not built); Architect evt_6mh0b73f7gf5f, \"worth a package of its own\". Steward-framed 2027-01-01. L1b."
---

# The host model costs only the programs that use it

## Objective

A program that does not load `Capability.System.HostModel` starts as fast as
before the model existed.

## Fixed inputs (`5ae6cb1a2`)

- **Measured by foundation-implementer:** `ken check` of an empty program takes
  0.70 to 0.75 s instead of 0.55 s in an optimised build. One
  `ElabEnv::new()` in the dev profile takes 2.0 s instead of at most 1.5 s, and
  about 2,200 places in the tests make one. Most of it is checking the laws.
- **It grows** with every request that is described later. So this lands before
  folders or changes of files are described.
- **The model cannot be an ordinary page today:** `run_host` and its law for
  `bind` are kernel terms that the elaborator builds (K0014 as recursive Ken),
  and the definitions use private names of the prelude.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch; do not build around it.

## Deliverable

The model's definitions and laws enter the environment when its package is
loaded, directly or through another package, and not before.

**AC-0 to the Architect before code:** how a package gets names that the
elaborator makes, and whether the model can then be a saved module as other
catalog modules are (`KEN_MODULE_CACHE`, spec 33), so that a program that uses it
pays for the laws once and not at every start.

## Acceptance

- **AC-1.** `ken check` of an empty program is within 0.03 s of the time before
  the model, measured as the median of 20 runs on the same machine.
- **AC-2.** The client theorems of the model's tests check unchanged, loaded
  directly and through a second package.
- **AC-3.** `trusted_base()` is the same with and without the model. The private
  names stay refused in both states.
- **AC-4.** The homes of the 38 names, the ledger and the page agree, and a
  program with its own `settled` or `read_window` still checks.
- CI green.

## Stop

- Loading on demand would let a program see a private name of the prelude. Stop
  to the Architect.

Checks: 4 fired: the figures and the kernel-term fact are quoted from the
package's own handoff; I did not measure them again.
