---
id: KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX
title: "A cast between two instances of a three-index family stays stuck when an index holds a value built from the family's own parameters, so a valid theorem is refused with K0004. Find the test that refuses it and repair that test"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE]
blocks: []
github: null
origin: "Architect evt_58c0e4b5gqps9 in the KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE thread, while ruling its AC-0. The Language ring carries kernel repairs while the kernel ring is down. Steward-framed 2026-12-22."
---

# A cast computes when an index holds a parameter's value

## Objective

A cast between two instances of an indexed family computes when its value is a
constructor and its type equality decomposes, whatever the indices hold. Spec
16 section 3.2 gives the reduction.

## Fixed inputs (measured by the Architect, 2026-12-22)

This program is refused with `K0004` at `goal`. The expected result is that it
checks.

```
fn tcast (ty : Type) (ty2 : Type) (e : Eq Type ty ty2) (t : ty) : ty2 = J (λx _. x) t e
data BF (ff : Nat → Type) : Nat → Type where { MkF : (n : Nat) → ff n → BF ff (Suc n) }
data DF (ff : Nat → Type) (g : (n : Nat) → ff n) : (n : Nat) → BF ff n → Type where { MkD : (n : Nat) → DF ff g (Suc n) (MkF ff n (g n)) }
data DP (ff : Nat → Type) (g : (n : Nat) → ff n) : (n : Nat) → (b : BF ff n) → DF ff g n b → Type where { MkP : (x : Nat) → DP ff g (Suc x) (MkF ff x (g x)) (MkD ff g x) }
fn T (ff : Nat → Type) (g : (n : Nat) → ff n) (n : Nat) : Type = DP ff g (Suc n) (MkF ff n (g n)) (MkD ff g n)
theorem same (ff : Nat → Type) (g : (n : Nat) → ff n) (n : Nat) (x : T ff g n) : Equal (T ff g n) x x = Refl
theorem goal (ff : Nat → Type) (g : (n : Nat) → ff n) (n : Nat) (m : Nat) (e : Eq Type (T ff g n) (T ff g m)) : Equal (T ff g m) (tcast (T ff g n) (T ff g m) e (MkP ff g n)) (MkP ff g m) = same ff g m (MkP ff g m)
```

- It is refused on main and on a prototype that reduces the cast's value, so
  the predecessor does not repair it.
- The same three-index shape checks when no index holds `g n`, with a `Nat`,
  `Type`, `Nat → Type`, or `ff`-and-`g` parameter.
- A kernel test with `ff` and `g` as constants, not parameters, computes.
- The cause is not known. Nothing unsound was seen, and no catalog package is
  known to need this shape.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0 (Architect), before the repair: name the function and the test in
`crates/ken-kernel/src/obs.rs` that leaves this cast stuck, the values it
compared, and whether spec 16 asks for that refusal. Then the ring builds the
ruling. If the spec asks for the refusal, the deliverable is a refusal row and
the spec sentence, and nothing in the kernel changes.

## Acceptance

- **AC-1.** The program above checks. It is red on the base.
- **AC-2.** Give `DP` a second constructor `MkQ` with the same indices as
  `MkP`. Expecting `MkQ ff g m` from the cast of `MkP ff g n` is refused. Both
  sides have the same type, so only the computed value can refuse it.
- **AC-3.** The sentinel
  `index_cast_waits_for_neutral_type_equality_at_a_lambda_index`, landed by
  the predecessor, stays green unchanged.
- **AC-4.** The header of `rt_native_cast_of_a_call.rs` no longer says that
  `ken run` cannot evaluate this cast, and the row compares it: `tick`, `end`,
  exit 0 (`evt_28q50yzh6213h`).
- **AC-5.** CI is green.

## Stop

Hand back if the change needs a new rule, axiom or primitive, or if a landed
proof stops checking.
