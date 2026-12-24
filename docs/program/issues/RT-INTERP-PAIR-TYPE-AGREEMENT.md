---
id: RT-INTERP-PAIR-TYPE-AGREEMENT
title: "ken run stops with \"program evaluated to an open hole\" when a match on an index returns a non-empty list of pairs of plain data. The same program runs when the pair type has a name, so the answer depends on how a type is written"
status: active
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-INTERP-PAIR-TYPE-CAST]
blocks: []
github: null
origin: "Adversary evt_41an4wtbvndgr on 899b481ea; older than that landing. Reproduced by the Steward 2026-12-23. The interpreter is the oracle for the native backend. L3 foundation. Steward-framed 2026-12-23."
---

# Two spellings of one pair type agree

## Objective

`ken run` gives the kernel's value when a value of a family over a pair type
is cast, however the pair type is written.

## Fixed inputs (`899b481ea`)

Programs in `/workspaces/ken/tmp/pair-type-agreement/`. Each passes
`ken check` with a `Refl` proof that the answer is 1.

| Program | Element type of the list | `ken run` |
|---|---|---|
| `inline.ken` | `(a : Fin n) × Nat` | open hole, `X0002` |
| `named.ken` | the same through `fn FP (n : Nat) : Type` | right |
| `unused.ken` | the same through a function with an unused function parameter | open hole |

- **Reported and not rerun:** the native build prints the right answer. A list
  of `(a : Nat) × Fin n`, a function returning a list of plain pairs, and a
  pair holding such a list fail the same way.
- **The site:** the `SigmaTy` arm of `values_agree`
  (`crates/ken-interp/src/eval.rs`) wants the second parts to be the same term
  and every captured variable to agree, used or not. A function never agrees.
  When the two list types compare unequal, `cast_push_params` returns `None`,
  because the list's tail holds the family again.
- **A narrower comparison is not known to be enough.** In
  `(a : Nat) × Fin n` the second part does mention the index.
- **The same arm is exponential** in the depth of a left-nested pair type: the
  inner type is compared once as the first part and once as a captured
  variable. Depth 25 takes 19 s of CPU by the Adversary's run.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: how two pair types are compared, or how a
recursive field's cast avoids the comparison. Then the repair.

## Acceptance

- **AC-1.** The three programs and a row for each reported shape run to the
  kernel's value.
- **AC-2.** Two pair types that differ are still not taken as equal: name a
  row whose value would be wrong if they were.
- **AC-3.** The nested comparison's work grows linearly with depth, shown by a
  count and not by time.
- **Mutation.** Restoring the comparison of unused captures turns row `r10` red:
  `FR double`, with `fn FR (h : Nat → Nat) : Type = (a : Nat) × Fam idn`. The
  other mutations are in the Architect's ruling, `evt_2rfym4hf21mt0`.

## Stop

- A repair could return a wrong value where today's answer is a refusal.

Checks: 9 fired: the three programs differ only in how the type is written.
