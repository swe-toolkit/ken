---
id: LANG-NATIVE-CALLABLE-ANSWER-ALIAS-DEPTH-NONSCALAR
title: "The alias-depth refusal added by THROUGH-ALIASES fires on any recursive callable whose codomain is spelled through more than eight bare aliases, even when the chain ends in an ordinary data type that never mints an answer site. Programs that native-built before the landing are now refused. Stop refusing non-scalar chains"
status: active
owner: verify
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CALLABLE-ANSWER-KIND-BY-INSTANTIATION]
blocks: []
github: null
origin: "Adversary evt_28h0xhjv1szmq on LANG-NATIVE-CALLABLE-ANSWER-KIND-THROUGH-ALIASES 1258ae5ee (regression, fails closed). Steward-framed, 2026-12-14."
---

# Answer-kind alias depth: do not refuse non-scalar chains

## Objective

A recursive callable whose codomain is a nine-alias chain ending in an
ordinary data type native-builds again, with exec equal to run, as it
did before `1258ae5ee`. Chains that end in a scalar answer head keep
their current behaviour.

## Settled inputs (measured at `1258ae5ee` by the Adversary)

- **The refusal.** `[native_join_plan_answer_alias_depth]`
  (`crates/ken-elaborator/src/erasure.rs:2527-2535`) fires when the
  codomain alias chain exceeds eight unfoldings, whatever the chain
  resolves to.
- **Only scalar heads mint a site.** `answer_kind_for_head`
  (`erasure.rs:2486-2492`) mints for Int, Bool and StructuralNat only;
  every other head mints nothing (docstring near `:2499`). A chain
  ending in data mints nothing whether or not it is unfolded.
- **The regression.** The Adversary's `p6_min_chain9_rec.ken` (data
  `D = A | B`, aliases `C1 = D` .. `C9 = C8`, recursive
  `flip : Nat -> D -> C9`) exits 8/7 natively at `9bcf3ede3` and is
  refused with E0079 at `1258ae5ee`. Through `C8` it builds at 8/7 on
  both. `p4b_chain9_nonanswer_only.ken` (w1s_alias with only `wraps`
  spelled through nine aliases to M) gives 10/11 before and the
  refusal after. A non-recursive twin still builds.
- **The pin gap.** The only chain-9 row, `w1s_alias_chain9`, resolves
  to Nat, so it cannot tell a narrow refusal from a broad one.
- **Stacking.** BY-INSTANTIATION adds `checked_type_whnf_head` with the
  same eight-step bound. Build on its landed squash.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

The depth refusal no longer withdraws chains that cannot reach a scalar
answer head. The Architect's AC-0 chooses between unbounded unfolding
of bare transparent constants (if well-founded in a checked package)
and refusing only chains whose resolved or unresolved head could still
be scalar.

## Acceptance

- **AC-0.** The Architect rules the repair shape and where the bound,
  if any, remains.
- **AC-1.** CLI rows: the nine-alias non-scalar recursive program
  (p6 shape) and the p4b shape native-build with exec equal to run.
  `w1s_alias_chain9` keeps the behaviour AC-0 rules for scalar chains.
- **AC-2.** A restoring mutation that reinstates the unconditional
  refusal reddens the non-scalar rows and leaves the chain-8 and scalar
  rows unchanged.
- **AC-3.** The THROUGH-ALIASES and BY-INSTANTIATION suites stay green
  by exact name, and full CI is green on the exact candidate.

## Stop conditions

- The repair needs a kernel or `trusted_base()` change: an operator
  question.

Checks: 8 fired: a repair that merely raises the bound passes p6 but
keeps the broad refusal at depth ten, so AC-2 mutates the head
condition, not the number.
