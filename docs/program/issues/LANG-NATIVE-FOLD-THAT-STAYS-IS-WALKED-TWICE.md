---
id: LANG-NATIVE-FOLD-THAT-STAYS-IS-WALKED-TWICE
title: "A native build doubles its work with each fold that stays where it is inside another one"
status: merged
owner: runtime
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER, LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK]
blocks: []
github: null
origin: "Adversary evt_3m7wfew2y9ct9 (UNION-89-B), 2027-01-01. Steward-framed the same day. L1."
---

# Each fold is walked once

## Objective

The time to build a chain of nested folds grows with its length and does not
double with each level.

## Fixed inputs

- **Programs:** `gen.py N K` and `run.sh` in
  `/workspaces/ken/tmp/adversary-scratch/fold-that-stays-is-walked-twice/`. Each
  fold reads the next one in its leaf arm, and gives `total` a function that
  reads its own result in the other. Processor time in seconds, one run each:

| Folds | UNION-88 | UNION-89 |
|---|---|---|
| 6 | 2.3 | 3.0 |
| 9 | 3.4 | 7.4 |
| 11 | 4.2 | 19.1 |
| 12 | 4.8 | 34.8 |
| 11, without the function in the other arm | 1.9 | 2.3 |

- **The objects are right,** and the same as those of UNION-88.
- **Cause, by reading:** `define` in
  `crates/ken-elaborator/src/omega_erasure/folds_as_functions.rs` walks the whole
  body of a fold and can fail only at its end. What it made is dropped, and
  `staying` or `define_around` walks the same arms again.
- **No program in the repository** has such a chain of ten, so this comes after
  the refusals.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1** (`evt_3dy389hg4bc8g`). Twice as many folds need at most four times as many
  walks, counted with 6, 12 and 24 folds. With 12 folds the whole build takes at most
  a second more than UNION-88 took, both measured on the same machine in the same
  hour.
- **AC-2.** No object changes: the rows of `rt_native_folds_decided_one_by_one`, the
  chains, and three programs in which the same fold stands twice. A unit row beside
  `folds_as_functions` counts the walks with 6 and 12 folds.
- **Mutation.** The second walk put back turns that row red. CI is green.

## Stop

- The repair would decide a fold differently from today.

Checks: 9 fired: the control differs only in the arm that makes the fold stay. 6
fired: the cause is by reading.
