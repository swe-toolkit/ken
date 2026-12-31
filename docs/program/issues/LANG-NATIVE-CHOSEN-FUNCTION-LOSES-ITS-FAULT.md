---
id: LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT
title: "A native program that hands on a choice between functions loses what a chosen function computes before its next argument: a division by zero is not reported, and the program goes on"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME]
blocks: [LANG-NATIVE-KEPT-CHOICE-HIDES-A-FAULT, LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED, LANG-AUTHORITY-LEVELS-SAY-WHAT-THEY-ALLOW]
github: null
origin: "Adversary evt_6492j2vvafrpn on UNION-78, reproduced by the Steward. Steward-framed 2026-12-31. L1b."
---

# A chosen function keeps its faults

## Objective

A program that hands on a choice between functions ends natively as under `ken run`,
or it is refused. It never answers where `ken run` faults.

## Fixed inputs

- **Programs** and `run.sh KEN LIB NAME...`:
  `/workspaces/ken/tmp/stw-idle.JwS5/`. With `late` dividing before it asks for
  its second argument, `a_choice` answers 7 on main and faults under `ken run`;
  `a_control_no_choice` is right. The Architect's 16 siblings:
  `/workspaces/ken/.scratch/arch-between/`; 7 of them are wrong on main.
- **Cause:** `handed_on` in
  `crates/ken-elaborator/src/omega_erasure/names_written_out.rs` writes a `λ`
  for each arrow of the type, so work between two arguments moves behind the
  last one.
- **The rule is made:** `evt_6kfw7628as7rv`, section 2. A choice is handed on only if
  each end is known to take all arguments of the parameter's type.
- Thread: `thr_2m1r6wes0ea85`. The commit stands alone on main, without
  PARTLY-APPLIED, which lands after it.

## Acceptance

- **AC-1.** The rows and test files of section 2 of the ruling.
- **AC-2.** No program that is right on UNION-77's compiler is refused or wrong,
  among the known programs of PASSED-BY-NAME.
- **Mutation.** Without the filter the six refused rows and the unit pairs are red.

## Stop

- One of the rows of PASSED-BY-NAME that builds today is refused.

Checks: 7 fired: `a_choice` and its control were run here on both compilers.
