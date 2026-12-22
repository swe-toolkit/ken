---
id: KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE
title: "The kernel leaves a cast stuck when its value is a call that returns a constructor: cast_at_inductive looks for the constructor without reducing the value first, though Eq at the same types does reduce. Reduce it, so a cast of f x computes when f x does"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "foundation-implementer evt_18rj7ejsgvvrm Q3 on RT-INTERP-FUNCTION-TYPE-CAST; Architect ruling evt_2hynfknb2qg5v: incompleteness, not unsoundness, and its own Kernel WP. The Language ring carries kernel repairs while the kernel ring is down. Steward-framed 2026-12-22."
---

# A cast reduces the value it inspects

## Objective

Casting a value between two instances of an inductive family computes whenever
the value reduces to a constructor. Spec 16 section 3.2 gives the reduction,
and spec 42 section 3.6 requires a canonical value for a closed program.

## Fixed inputs (main `4c95d16ad`)

- `cast_at_inductive` (`crates/ken-kernel/src/obs.rs`) reads the head of the
  value with `peel_app(t)` and returns `None` when it is not a constructor.
  `eq_at_inductive`, above it, calls `whnf` on both sides first.
- Casting `FZero Zero` computes. Casting a call that returns `FZero Zero` is
  stuck.
- **It needs no axiom.** Row y02, in
  `/workspaces/ken/tmp/pi-cast-ac0-4c95d16ad/`, casts `Nat → CFn addZ` to
  `Nat → CFn idN` with a proved equality. The kernel sticks and the native
  build refuses the program with `E0075`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0 (Architect), before code: where the value is reduced, which other casts
in `obs.rs` inspect a head without reducing it, and why the change keeps
conversion terminating and sound. Then the ring builds the ruling.

## Acceptance

- **AC-1.** A kernel test converts the cast of a call that returns
  `FZero Zero` to the same normal form as the cast of `FZero Zero`. It is red
  on the base.
- **AC-2.** y02 normalizes to its value in the kernel, and native builds it to
  the same output or the handoff names the next refusal.
- **AC-3.** A cast of a truly neutral value stays stuck, and a cast between
  different families is still refused.
- **AC-4.** CI is green. The handoff gives the time of `ken check` on
  `Data.Filesystem.ApparentUsage` before and after, because every conversion
  that meets a cast now does more work.

## Stop

Hand back if the change needs a new rule, axiom or primitive, or if a landed
proof stops checking.

Checks: 2 fired: read both functions on main; `eq_at_inductive` reduces and
`cast_at_inductive` does not. 7 fired: the siblings that inspect a head are
part of AC-0, so one arm is not repaired alone.
