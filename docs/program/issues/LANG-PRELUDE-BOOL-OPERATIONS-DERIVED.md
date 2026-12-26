---
id: LANG-PRELUDE-BOOL-OPERATIONS-DERIVED
title: "ken run stops on and_bool, or_bool and not_bool when an operand is a written True or False. Make the three derived, as the registry has ruled, and drop them from the trusted primitives"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-NEST-WITH-A-DIRECT-HOST-CALL]
blocks: []
github: null
origin: "Adversary evt_7g03bzrtq57x on 448705791; six rows reproduced by the Steward 2026-12-24. Verdict DEMOTE→derived in spec/10-kernel/18a-primitive-registry.md §5.4."
---

# Boolean operations are matches

## Objective

`and_bool`, `or_bool` and `not_bool` give the answer of the match that defines
them, in the kernel, in `ken run` and in a native program, and are no longer
trusted.

## Fixed inputs

Programs: `/workspaces/ken/tmp/adversary-scratch/bool-primitive-literal-operand/`,
run with `ken run FILE -- aaa`.

| Program | `ken run` | native (reported) |
|---|---|---|
| `b1`: `and_bool True (eq_int 1 1)` | X0003, result `Neutral` | right |
| `c1`: `and_bool` in a fold with `Nil ↦ True` | X0003 | right |
| `c2`: `not_bool` in a recursion with `Zero ↦ True` | X0003 | right |
| `c4`, `c5`: `not_bool` of a match, `or_bool False …` | X0003 | right |
| `c3`: `c1` with `Nil ↦ eq_int 0 0` | right | not run |

- **Cause:** a computed `Bool` and a written one are two forms in the
  interpreter, and the three arms (`crates/ken-interp/src/eval.rs:2888`) read
  only the first.
- **Ruled:** the registry row (18a §5.4) says that the three are the `Bool`
  eliminator, with the verdict DEMOTE→derived. The elaborator still declares
  them as primitives (`crates/ken-elaborator/src/numbers.rs:705`).
- `Core.Classes.LawfulClasses` has `bool_and`, `bool_or` and `bool_not`, written
  as matches. In `catalog/` and `examples/`, four files name the primitives:
  `Numeric`, `LawfulClasses`, `seq` and `accumulator-factory`. In `crates/`, 22
  files do.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- **AC-0 (Architect), before code.** Keep the three names as derived prelude
  definitions, or retire them and move the users to `LawfulClasses` (operator
  2026-09-25: the prelude is the minimal set). The registry row says that the
  second operand is not evaluated when the first decides; state whether both
  lanes then agree when that operand faults.
- The primitives and their arms in the interpreter, the Runtime-IR evaluator and
  the native lowering go. The registry row says what is built.

## Acceptance

- **AC-1.** The programs above answer rightly in both lanes, with all operand
  pairs of written and computed values.
- **AC-2.** `trusted_base()` is smaller by the three, and nothing is added.
- **AC-3.** A row in which the unused operand divides by zero, in both lanes, as
  ruled. Mutation: exchange the arms of one operation; its row reddens. CI is
  green.

## Stop

- A native build that works today is refused with the derived form.

Checks: 3 fired: `catalog/`, `examples/` and `crates/` were searched for the
three names. 4 fired: six of the programs were run on a build of an earlier
main and fail there too, so the defect is not new.
