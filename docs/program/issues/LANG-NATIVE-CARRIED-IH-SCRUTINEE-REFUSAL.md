---
id: LANG-NATIVE-CARRIED-IH-SCRUTINEE-REFUSAL
title: "Refuse a carried-recursor method that evaluates a same-frame IH slot call inside a match or if scrutinee; it native-builds and traps where ken run succeeds"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CARRIED-SCRUTINEE-PENDING-EXEC-EQ-RUN, LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT]
blocks: [LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING]
github: null
origin: "Adversary evt_4cz7zh5d9k958 on SCRUTINEE-PENDING 882ad7855 (pre-existing sibling, measured on main 24a0b2dff). Architect ruling evt_3s9qpaswhvqng, option (a) refined. Steward-framed, 2026-12-12."
---

# IH slot call in a carried-recursor scrutinee: refuse it

## Objective

Every program that native-builds computes what `ken run` computes.
SCRUTINEE-PENDING refuses a re-entry of the eliminator in a scrutinee
only when it is spelled `CheckedRecursiveInvocation`. The same re-entry
spelled as a same-frame IH slot call is accepted and miscompiles. Key
the refusal on the property, under both spellings.

## Settled inputs (perishable)

- **Repro** (main `24a0b2dff`, profile from
  `rt_native_carried_recursive_scrutinee.rs`):

```
program capabilities FS AFull
import Capability.Process.Exit (host_pure)
data M : Type where { Leaf : Nat -> M; Wrap : M -> M; Node : M -> List M -> M }
fn f (m : M) : Nat = match m { Leaf n |-> n; Wrap u |-> Suc (f u);
  Node a _ks |-> match f a { Zero |-> Zero; Suc j |-> Suc (Suc j) } }
-- main exits Failure of a Nat-to-UInt8 ladder (0 -> 20 ... 4 -> 24) on
-- s10b: f (Node (Wrap (Node (Leaf (Suc Zero)) (Nil M))) (Nil M))
--   ken run 24; native trap "malformed ExitCode::Failure payload"
-- s10e: the same with Leaf Zero: ken run 22; native traps the same way
-- s15 control: Node arm `Suc (f a)`, s10b input: 24 under both
```

- The Node arm elaborates to `Match { scrutinee:
  CheckedComputationalIHInvocation }`; the planner records no scrutinee
  re-entry and `non_tail = {1}`, so the method is a carried candidate.
- Stacks on R2-prime, which also edits `carried_recursor.rs`. Start from
  the landed R2-prime tip.

## Deliverable

`carried_recursor.rs` only (Architect `evt_3s9qpaswhvqng`):

1. In `collect_non_tail_ih_slots`, replace the `Call` arm with the
   ruling's code: resolve a `Var` callee against `slots` through the
   existing slot arithmetic; insert into `non_tail` when `pending`; set
   `recursive_scrutinee` when `in_scrutinee`. Lifted-host slots are not
   in `slots` and stay out of the key. Do not key on the
   `CheckedComputationalIHInvocation` node kind.
2. `IhUses.recursive_scrutinee` doc comment names both spellings.
3. Refusal text, same `unsupported(Fragment, "CarriedSelfResumption",
   ...)` constructor: "a re-entry of this eliminator (a
   CheckedRecursiveInvocation or a same-frame IH slot call) is evaluated
   inside a match or if scrutinee of a carried-recursor method; carried
   lowering does not support that re-entry".

Change nothing else in the walker. Before changing the message, grep
`crates/*/tests`, `conformance/` and `r_layer_tests` for the old text.

## Acceptance

- **AC-1.** s10b and s10e committed as fixtures refuse before lowering
  with CarriedSelfResumption: exit 1, no artifact. s15 builds, native
  exit = `ken run` exit = 24.
- **AC-2, mutation.** Delete only the new `if in_scrutinee` block: s10b
  builds and its binary traps "malformed ExitCode::Failure payload"
  while `ken run` gives 24. "It builds" is not the observation. Restore
  byte-identically.
- **AC-3, population.** Base and candidate over every carried-recursor
  row (G3 43, NONTAIL 5, nested recursion 15, PX10,
  `rt_native_carried_recursive_scrutinee`, the Adversary's 11 sibling
  shapes); publish the flip table. `match Suc (f a)` and single-arm
  projection shapes are expected to flip to refusal.
- **AC-4.** The transition sentinel pins both spellings: one
  `CheckedRecursiveInvocation` row and one IH-slot row.
- **AC-5, fan-in probe.** A scrutinee that applies a `LexicalClosure`
  whose body calls the IH: record build and exec versus run.
- Named targets pass; Full CI green on the exact candidate.

## Stop conditions

- AC-3: a committed test asserting a successful native build or parity
  flips. Stop to the Architect with the row's source shape.
- AC-5: the closure shape builds and native differs from run. Stop to
  the Architect.

Correct lowering of every refused shape is
`LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING`.
