---
id: LANG-NATIVE-FUNCTION-BEHIND-A-MATCH-ON-AN-INDEXED-FAMILY
title: "A native build refuses a function that a match on a value with an index in its type answers"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER]
blocks: []
github: null
origin: "verify-implementer evt_19ed0pyppqgva, 2027-01-01, split from LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER because the cause is another one. L1."
---

# A function taken out of a vector's first element

## Objective

A program may make a function from what a match on an indexed value gives, and
call it more than once. Natively it equals `ken run`.

```ken
data Vec : Nat → Type where {
  VNil : Vec Zero;
  VCons : (n : Nat) → Int → Vec n → Vec (Suc n)
}
let h : Hold = match one n { VCons _ a _ ↦ MkHold (λx. add_int x a) }
in sum (map (λx. held h x) three)
```

## Fixed inputs

Programs in `/workspaces/ken/tmp/fdata/p/`, run with
`fd.py COMPILER TAG FILES`:

| Program | Native |
|---|---|
| `indexed` (above), `indexed_by_bool`, `indexed_in_one_arm` | refused, N0001, "callee is not a closure" |
| `ok_indexed_number`, `ok_indexed_taken_first` | build and are right |

- **The cause, read and measured with a prototype:** such a match is elaborated as
  a function of an equation about the index, applied to a proof of it. So
  `keep_choice` in `omega_erasure` sees an application and not a match.
- **`apply_in_arms` can't help as it is:** the type of that argument depends on the
  index.
- **The arm that cannot occur** is refuted by that same equation.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** How the normalizer sees through the
  application to the equation without losing what refutes the other arm. Erasure
  has a way of its own for it, `convoy_erased_proof_binder`; say whether the two
  become one.
- **AC-1.** The three refused programs build and equal `ken run` on both sides of
  the choice.
- **AC-2.** `rt_convoy_motive_gate`, `rt_native_refined_premise` and
  `rt_native_dependent_motive_rows` stay green, and a program that builds today
  is not refused.
- **AC-3.** A division by zero in the matched value happens once and at the same
  place as under `ken run`.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- An arm that cannot occur would get code that can run.

Checks: 9 fired: the two controls differ from `indexed` only in where the number is
taken out.
