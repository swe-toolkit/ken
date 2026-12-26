---
id: LANG-ERASURE-PLAN-LET-DEFINITION
title: "ken run panics on a checked program whose let-bound value appears both by name and written out in a later type. The erasure plan enters the let without its definition"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-NATIVE-ARGUMENT-EVALUATED-ONCE]
github: null
origin: "Architect evt_1wz5xgav5bvwp on main 448705791; the panic reproduced by the Steward on an earlier main, 2026-12-24."
---

# The erasure plan knows what a let binds

## Objective

A checked program whose types depend on a `let`-bound value runs in `ken run`,
builds natively, and gives the same answer in both lanes.

## Fixed inputs

```ken
data Tagged : Int → Type where { MkT : (n : Int) → Tagged n }
data Over : (n : Int) → Tagged n → Type where { MkO : (n : Int) → (t : Tagged n) → Over n t }

fn total (n : Int) (t : Tagged n) (o : Over n t) : Int = n
fn work (z : Int) : Int =
  let n : Int = add_int 20 z in let t : Tagged n = MkT n in total (add_int 20 z) t (MkO n t)
```

- `ken check` accepts it. `ken run` panics, "checked Ω erasure failed", and
  `native-build` refuses it with `E0065`. With `total n t` it works in both.
- Whole programs: `/workspaces/ken/.scratch/arch-letdef/p/`. `o_dep.ken` and
  `o_par.ken` (a recursive function) pass `ken check` and panic in `ken run`.
- **Cause (Architect):** the kernel's `let` rules type the body knowing the
  value (`open_let_group`, `crates/ken-kernel/src/check.rs`). The erasure plan
  (`visit`, `crates/ken-elaborator/src/omega_erasure.rs`) enters the body with
  only the type.
- No wrong output is known, only the panic and the refusal.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The Architect's reference commit on `architect/let-definition-ruled`, once it
  is posted as tested, with the rows below.
- **The kernel gains one public method, `Context::define`.** It runs the two
  checks that the `Let` rules run, then records the definition. It adds no typing
  rule, no primitive and no `trusted_base()` entry, and code outside the kernel
  still cannot record a value that was not checked.

## Acceptance

- **AC-1.** The program above, `o_dep` and `o_par` give the right answers, and
  the same ones, in both lanes. Each has a control that uses the name.
- **AC-2.** `Context::define` refuses a value of the wrong type and leaves the
  context as it was; a kernel row shows both.
- **AC-3.** Mutation: enter the body with the type only; the AC-1 rows redden.
  CI is green.

## Stop

- The repair needs more from the kernel than that method.

Checks: 4 fired: `o_dep` and `o_par` were checked and run; both pass `ken check`
and panic. 7 fired: the Architect ran both on the prototype, in both lanes.
