---
id: KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX
title: "Two index shapes still leave a valid cast stuck: an argument under two index constructors, and a later argument that depends on the changed one under a two-field index constructor. Repair the kernel's index rewrite for both"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE]
blocks: []
github: null
origin: "Architect evt_58c0e4b5gqps9 in the KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE thread; re-aimed after that package landed, from Adversary evt_w8txt6esp82f. The Language ring carries kernel repairs while the kernel ring is down. Steward-framed 2026-12-22, revised 2026-12-23."
---

# The index rewrite covers nested and multi-field index constructors

## Objective

A cast between two instances of an indexed family computes when its value is a
constructor and its type equality decomposes, whatever constructors its
indices are built from. Spec 16 section 3.2 gives the reduction.

## Fixed inputs (`ken check` with the kernel of `dc7dc701c`, 2026-12-23)

- **This package's first program now checks.** The three-index family with a
  value built from its parameters was repaired by the predecessor.
- **Two programs are still refused** with `K0004` at `goal`; the expected
  result is that they check. Both start with:

```
fn tcast (ty : Type) (ty2 : Type) (e : Eq Type ty ty2) (t : ty) : ty2 = J (λx _. x) t e
theorem rt (t : Type) : Eq Type t t = Refl
theorem rn (n : Nat) : Equal Nat n n = Refl
fn idN (n : Nat) : Nat = n
fn addZ (n : Nat) : Nat = match n { Zero ↦ Zero; Suc k ↦ Suc (addZ k) }
theorem addZ_id (n : Nat) : Equal Nat (addZ n) n = match n { Zero ↦ rn Zero; Suc k ↦ addZ_id k }
theorem same_fn : Equal (Nat → Nat) addZ idN = λn. addZ_id n
data W = MkW (Nat → Nat)
data W2 = MkW2 W
data WN = MkWN (Nat → Nat) Nat
data Dep (f : Nat → Nat) : Type where { MkDep : Dep f }
```

  (a) The argument sits under two index constructors:

```
data G : W2 → Type where { MkG : (f : Nat → Nat) → Nat → G (MkW2 (MkW f)) }
fn GG (f : Nat → Nat) : Type = G (MkW2 (MkW f))
theorem same_G : Eq Type (GG addZ) (GG idN) = J (λh _. Eq Type (GG addZ) (GG h)) (rt (GG addZ)) same_fn
fn field (w : W2) (x : G w) : Nat = match x { MkG _ i ↦ i }
theorem goal : Equal Nat (field (MkW2 (MkW idN)) (tcast (GG addZ) (GG idN) same_G (MkG addZ (Suc Zero)))) (Suc Zero) = rn (Suc Zero)
```

  (b) The index constructor has two fields, and a later argument depends on
  the changed one:

```
data G : WN → Type where { MkG : (f : Nat → Nat) → Dep f → Nat → G (MkWN f Zero) }
fn GG (f : Nat → Nat) : Type = G (MkWN f Zero)
theorem same_G : Eq Type (GG addZ) (GG idN) = J (λh _. Eq Type (GG addZ) (GG h)) (rt (GG addZ)) same_fn
fn field (w : WN) (x : G w) : Nat = match x { MkG _ _ i ↦ i }
theorem goal : Equal Nat (field (MkWN idN Zero) (tcast (GG addZ) (GG idN) same_G (MkG addZ (MkDep addZ) (Suc Zero)))) (Suc Zero) = rn (Suc Zero)
```

- **Controls:** (a) with index `MkW f` checks, and expecting `Zero` there is
  refused. The files are in `/workspaces/ken/tmp/cast-index-shapes/`.
- **Reported cause, by breakpoints; not checked by the Steward.** In
  `crates/ken-kernel/src/obs.rs`: for (a), lines 1270-1284 look for the
  constructor's variable only directly under the first index constructor. For
  (b), line 1351 projects the equality of the whole index instead of the field
  that changed.
- Nothing unsound was seen, and no catalog package is known to need either
  shape. So this package comes last in the Language queue.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

AC-0 (Architect), before the repair: confirm the two causes and rule the
repair, or rule that spec 16 asks for the refusal. In the second case the
deliverable is a refusal row and the spec sentence, and nothing in the kernel
changes.

## Acceptance

- **AC-1.** (a) and (b) check. Both are red on the base.
- **AC-2.** Each with `Zero` expected instead of `Suc Zero` is refused.
- **AC-3.** The sentinel
  `index_cast_waits_for_neutral_type_equality_at_a_lambda_index` stays green
  unchanged. CI is green.

## Stop

Hand back if the change needs a new rule, axiom or primitive, or if a landed
proof stops checking.

Checks: 7 fired: the old program, both new ones and two controls were run on
one build with main's kernel. 8 fired: the wrong-value control separates a
computed cast from an accepted anything.
