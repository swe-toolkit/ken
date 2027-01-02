---
id: LANG-NATIVE-RECURSION-ANSWERS-DATA-WITH-A-FUNCTION
title: "Ordinary code: a recursive function that answers a data value with a function in it is refused natively, also if nobody calls the function. factor stops there"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-MATCH-IN-AN-ARM-THAT-ANSWERS-A-FUNCTION, LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME]
blocks: []
github: null
origin: "language-implementer evt_358hzbczfx2r5, 2027-01-01: the last thing between the library of factor and a native build. Operator 2026-12-31: clear the common native refusals before Linux ABI II. L1b."
---

# A recursion that hands up data with a function in it

## Objective

A recursive function whose answer is a data value with a function among its fields
builds natively and equals `ken run`. `examples/factor` builds.

## Fixed inputs

- **The smallest program** is `h_data.ken` in
  `/workspaces/ken/tmp/stw-census93.w9xg/`. `c.sh KEN STATICLIB TAG NAME` compares
  it with `ken run` for 0 to 6 operands:

```ken
data Pf (p : Nat) : Type where { MkPf : Equal Nat p p → Pf p }
data Run (n : Nat) : Type where { MkRun : List Nat → ((p : Nat) → Pf p) → Run n }
fn built (k : Nat) (n : Nat) : Run n =
  match k {
    Zero ↦ MkRun n (Nil Nat) (λp. MkPf p (rfl p));
    Suc j ↦ match built j n { MkRun xs g ↦ MkRun n (Cons Nat k xs) (λp. g p) }
  }
```

- **Nobody calls the function:** `main` reads only the list. Native: N0001, "Call:
  callee is not a closure". Measured with `ken-i4` of
  `/workspaces/ken/tmp/language-innermatch-p/bin/`.

| Program | Differs in | Native |
|---|---|---|
| `h_proof` | the field is a function into a proof itself | equals `ken run` |
| `h_num` | the field is a function into `Nat` | N0001, the same |
| `f_need` | the library behind `factor`, as it is | N0003, see below |
| `f_nofun` | that library without the one field | equals `ken run` |

- **The field of the library:** `FactorRun` in
  `catalog/packages/Algorithm/Numeric/Factor.ken.md` has
  `(p : Nat) → list_elem Nat p xs → Prime p`. Its type names an earlier field, so
  the rewrite for functions in a list, which takes closed types, leaves it out.
- **`Prime p` is data,** not a proposition, so the field is not dropped with the
  proofs.
- **The page of the catalog stays as it is.** It states what a caller may use, and
  the compiler is what falls short (`docs/PRINCIPLES.md`, 13).
- **`f_need` ends with an error of the compiler about itself:** "planner invariant
  failed … planned node has no function unit owner".

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What stands for such a field natively. Two
  leads, neither tried: a field that no part of the program reads is left out of the
  family for this build; or the recursion is compiled once for its data and once
  for the function, which
  `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION` can then build. The second one
  repeats work, and AC-0 says for whom that is acceptable. A smaller rule that
  covers only fields nobody reads is a good first step.
- **AC-0 is ruled** (`evt_5zcv50hmr9yeh`): a field of function type that no run reads
  is left out, always and not only after a refusal. A filling that can fault keeps
  its field. 47 §1 and 46 §4 are amended in the same candidate.
- **AC-1.** `h_data` builds and equals `ken run` for 0 to 6 operands. `h_num` does
  too, or the rule names it as left out.
- **AC-2.** `examples/factor` builds and equals `ken run` on its recorded rows, or
  its next refusal is quoted with a small program.
- **AC-3.** Work that stands in front of the function and faults in `ken run` faults
  natively too, also if the function is never called.
- **AC-4.** `f_need` no longer meets the planner's error, or the handoff names its
  cause.
- **Mutation.** Without the rule AC-1 is red. CI is green.

## Stop

- It needs a closure that is stored at run time.
- A field is left out although the program can observe it.

Checks: 4 fired: `h_data` and `h_proof` were built and run today; the results of
`f_need` and `f_nofun` are language-implementer's. 7 fired: `h_proof` differs from
`h_data` only in what the function gives.
