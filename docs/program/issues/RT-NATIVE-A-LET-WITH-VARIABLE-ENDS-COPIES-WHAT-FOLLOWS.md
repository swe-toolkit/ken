---
id: RT-NATIVE-A-LET-WITH-VARIABLE-ENDS-COPIES-WHAT-FOLLOWS
title: "What follows a let still stands behind each end of its match if every end is a variable or a recursive result"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-A-LET-COPIES-WHAT-FOLLOWS-IT]
blocks: []
github: null
origin: "Adversary evt_y2pqwnegkyra, 2027-01-02, on UNION-101; measured again and Steward-framed the same day. L1b."
---

# A let joins when its ends are variables

## Objective

A program grows by a constant with each `let` whose value is a match, also when every
end of the match is a variable or a recursive result.

## Fixed inputs

- **Octets of the object** of a fold over a container, compiler of UNION-101:

  | `let`s | 2 | 4 | 6 | 8 | 10 |
  |---|---|---|---|---|---|
  | an end is the variable `y` | 78,896 | 199,592 | 830,048 | 3,925,328 | refused, N0002 |
  | the same end is the number 4 | 64,352 | 72,552 | 80,632 | 88,440 | - |

  Measured again here for 2, 6 and 10. Two recursive results as the ends grow as
  fast: 793,288 with four.
- **Ordinary code has this form:** `let w = larger x (recursive result for a) in ..`,
  where `larger` answers one of its two parameters. It takes 74,184 with one and
  682,136 with six.
- **Cause:** `match_joins_before_let_body` (`joins_traps.rs` of the native planner,
  Cranelift backend) joins if one end shows its type. A variable and a
  recursive result show nothing. The doc of the function says that no type is at
  hand there.
- **Two things must not join:** a match that answers a function, which no word can
  carry, and one that answers a host computation or an exit code.
- **Programs:** `gen2.py KIND N` in `/workspaces/ken/tmp/stw-letvar.moJ8/`, kinds
  `plain`, `plainlit`, `results`, `larger` and others.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the type of such a `let` is known. Either
  the elaborator hands it on with the `let`, or the planner has what the variable or
  the recursive result is. Also which kinds of values then join.
- **AC-1.** `plain`, `results` and `larger` with six `let`s are less than twice as
  large as with one, and equal `ken run` without and with an operand. `plain 10`
  builds.
- **AC-2.** A `let` whose match answers a function or a host computation through a
  variable builds as today, with today's object. The order of faults stays.
- **AC-3.** The older programs: none newly refused, none that ends differently.
- **AC-4.** The header of `rt_native_let_joins_in_a_fold.rs` says what is true.
- **Mutations:** the new rule undone turns AC-1 red; always join turns AC-2 red. CI
  is green.

## Stop

- The type cannot be had without a change to the checked form that the kernel sees.

Checks: 4 fired: eight programs were built and run here with the compiler of
UNION-101. 6 fired: measured for folds that answer numbers.
