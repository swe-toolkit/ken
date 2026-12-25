---
id: RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION
title: "A native build refuses a function parameter that takes two arguments and changes on each recursive call. Apply all the arguments inside the select's arm, so that readRange can build"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY]
blocks: []
github: null
origin: "Architect ruling evt_64mpznwm6h6y6 section 4, on the M0 report evt_756qzvs54knzr (thr_3b8ab7e33pk2c). L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-23."
---

# Select a flow member with all its arguments

## Objective

A recursive function whose function parameter takes two or more arguments
builds natively and equals `ken run`. A plain `readRange` program is the
first consumer: `tree_mirror` calls `readRange`, and so do the file tools.

## Settled inputs (measured on `dc7dc701c`)

- **The refusal, verbatim:** "Closure: a closure cannot cross the boundary: it
  is runtime-local and live-domain only, and it has no durable lane".
- **The smallest program** (`k1`) has nothing static in it:

  ```
  fn go (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
    match fuel { Zero |-> k n (2 : Int);
      Suc smaller |-> go smaller n (\a. \b. k (add_int a (1 : Int)) b) }
  ```

- **Cause:** the select passes the first argument only, so its arm must
  return a closure, which no lane carries.
- **Direction, ruled from reading:** peel `k a b` through its `Call` nodes to
  the flow formal, evaluate all arguments once and in order before the
  switch, then apply every layer inside the arm. Only the final answer
  leaves the arm.
- **Fault order:** every layer of every member must be written directly as a
  lambda. Otherwise refuse, naming the parameter. `q1` is that case; it
  refuses today and must keep refusing.
- A partial application used as a value stays refused.
- **Programs:** `/workspaces/ken/tmp/closure-argument-followups/`
  (`k1`, `k2`, `q1`, `w_rr_plain`).

## Order of work

1. **AC-0.** Prototype the direction on `k1`, `k2` and `w_rr_plain`, on a base
   that holds `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY`. Report each
   result, or the next first refusal verbatim, to the Architect.
2. Implement what the Architect rules.

## Acceptance

- **AC-1.** `k1`, `k2`, a three-argument version of `k1`, and `w_rr_plain` build
  natively and equal `ken run`. `w_rr_plain` runs with its buffer one octet
  under, equal to and one over the range, and with a range that needs several
  reads.
- **AC-2.** `q1` refuses and names its parameter. Applying the arguments in the
  wrong order turns `k1` red. Evaluating an argument twice, or inside the arm,
  turns a row red. A faulting argument cannot show this, because arguments have
  no effects and nothing runs between the lambdas; the rows measure the cost.
- **AC-3.** Every new test file has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row.

## Stop conditions

- `w_rr_plain` needs `LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL` as well
  (Architect `evt_5nymvg6sf0vck`). `k1` and `k2` land without it, and its row
  goes with whichever package lands second.
- The answer needs a new carrier layout: stop to the Architect.

§1a count 0.

Checks: 4 fired: the direction is text only, so AC-0 prototypes it first. 8
fired: `k1` alone would pass with its arguments evaluated in the arm, so AC-2
adds rows that measure the cost.
