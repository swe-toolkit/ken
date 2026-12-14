---
id: LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING
title: "Lower a recursive invocation inside a match or if scrutinee of a carried-recursor method so it native-builds with exec = run, replacing SCRUTINEE-PENDING's planner refusal"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CARRIED-SCRUTINEE-PENDING-EXEC-EQ-RUN, LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT, LANG-NATIVE-CARRIED-IH-SCRUTINEE-REFUSAL]
blocks: []
github: null
origin: "Architect re-ruling evt_hqmzzxm5jzwc on SCRUTINEE-PENDING stop 1: correct lowering is follow-up work. Steward-filed draft, 2026-12-12."
---

# Recursive invocation in a carried-recursor scrutinee: lower it

## Objective

SCRUTINEE-PENDING refuses, at the planner, every carried-recursor method
that evaluates a `CheckedRecursiveInvocation` inside an `If`, `Match` or
`ComputationalMatch` scrutinee. Lower that re-entry correctly instead,
so these programs native-build and match `ken run`.

## Settled inputs (perishable)

- **Recovery set:** `v1_nowrap`, `v3_fresh_leaf`, `n14_pair`. They
  matched `ken run` at base but share the miscompiling shape, so
  SCRUTINEE-PENDING refuses them. Plus its 16 F1/F2 probes, and from
  IH-SCRUTINEE-REFUSAL (`evt_3s9qpaswhvqng`): s10b, s10e,
  `match Suc (f a)` and every AC-3 flip.
- **Root-cause leads** (`evt_hqmzzxm5jzwc`): every failure is a native
  rc 1 fault, not a wrong value; `s1_w1` fails and `v3_fresh_leaf`
  passes, differing only in whether the Leaf arm returns the field
  directly; `w1_m1fresh` fails and `v3_fresh_leaf` passes, differing in
  whether the Node arm is a tail call or `Suc (f a)`.
- Builds on TRANSPORT R2's in-host lowering and activation control stack.

## Deliverable

Release after R2 lands. Architect AC-0 names the route from the R2
state; then the lowering, removing the refusal.

## Acceptance

- The recovery set and the 16 F1/F2 probes native-build with exec = run
  on both runs, or any remainder refuses by name with the Architect's
  ruling.
- SCRUTINEE-PENDING's unchanged controls and NONTAIL's rows keep
  exec = run. Full CI green on the exact candidate.

## Residuals (implementer, for the Steward)

- **Non-scalar InvocationReturn answers ride the root site.** A callable
  whose codomain head is not Int, Bool or StructuralNat mints no answer
  site of its own (Architect `evt_djhdfptrndzy`). It resolves the
  distinguished root's ExitCode site, which carries its answer as an opaque
  word. User data (`g : M -> B` in r_p0-p3, `f : M -> P` in n14_pair),
  HostIO answers (19 fixtures) and ExitCode helpers are all in this set. A
  proper answer kind for them is a successor, not this WP.
- **The closure-captured path has no source witness.** The walker refuses,
  by name, a closure that captures a same-frame IH slot and is reached
  inside a scrutinee. That covers a literal closure, a let-bound local, and
  an alias of one. Three source shapes were tried, and each erases to a
  direct IH slot call, which the lowering covers:
  - a let-bound lambda (r_ac5-let);
  - a lambda passed to a higher-order helper;
  - an applied lambda.

  The refusal is pinned by planner unit tests on constructed `RuntimeExpr`s
  in `carried_recursor.rs`.
- **Carried Int, Bool and ExitCode scalar merges were measured, not
  changed** (Architect `evt_5jyd7zc513ymk`):
  - In the 404-build census the carried Int and ExitCode arms are reached by
    no build.
  - The carried Bool arm is reached by 58 builds, through the existing
    carried Bool Match and carried Bool effect seat.
  - Only the carried StructuralNat arm moved. It now refuses the scalar pair
    and feeds back to a carrier-word join (n9_if, w3_if_twice_fresh).
