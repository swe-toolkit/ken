---
id: LANG-NATIVE-LET-VALUE-AROUND-A-FUNCTION-REPEATED
title: "A let value around a function is computed again at each call in a native build: a program that ken run completes ends with exit 1. Compute it once"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-ARGUMENT-EVALUATED-ONCE]
blocks: [LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED]
github: null
origin: "Architect evt_2x6hjrgn8ntv6 section 2, a finding beside LANG-NATIVE-LIBRARY-CHECKED-IMPORT. L1b (operator 2026-11-27). Steward-framed 2026-12-28."
---

# A value named before a function is computed once

## Objective

`map (let a : Int = heavy n in λb. add a b) xs` computes `heavy n` once in a
native build, as `ken run` does. This is ordinary code: a function that needs a
costly value names the value first.

## Fixed inputs (measured by the Steward on `bd6c93d03`, 65,536-node profile)

The programs are in `/workspaces/ken/tmp/stw-letlam.gkZr/`; `one.sh NAME` builds
and runs one. `heavy` takes about a million steps, and the list has 80 elements.

| Program | Form | Native, argument 1 | `ken run` |
|---|---|---|---|
| `letlam.ken` | `map (let a : Int = heavy n in λb. add a b) xs` | exit 1, no message, after 6 s | 83886245 |
| `mine.ken` | `map (mine (heavy n)) xs`, `mine a b = add a b` | 83886245 in 0.2 s | 83886245 |
| `outer.ken` | `let a : Int = heavy n in sum (map (λb. add a b) xs)` | 83886245 in 0.2 s | not run |

- With argument 0 the list has one element, and all three agree.
- **The answer is never wrong** where the program completes (Architect).
- **Not measured:** that used-up memory is the reason for exit 1.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: where the value moves under the function, and
the rule that keeps it out. Then the repair.

## Acceptance

- **AC-1.** `letlam.ken` gives the interpreter's answer for 0 and 1 on that
  profile. A control that counts the calls of `heavy` gives one, for a list of
  one element and of 80.
- **AC-2.** A value that can fault still faults for an empty list, and a value
  that no path uses behaves as in `ken run`.
- **AC-3.** `mine.ken` and `outer.ken` keep their answers. No program of `examples/`
  that builds today is refused. Reverting the repair reddens AC-1. CI is green.

## Stop

- The repair would need a closure to cross a boundary that refuses one today.
- It refuses a program that builds today.

Checks: 4 fired: the three programs were built and run on main's own compiler. 8
fired: the two other forms of the same program separate the `let` from the cost.
