---
id: LANG-NATIVE-CALLABLE-ANSWER-APPLIED-ALIAS-DEPTH
title: "A recursive callable whose non-scalar codomain is spelled through nine applied aliases (A9 Nat with A_i (a : Type) : Type = A_(i-1) a) native-built before BY-INSTANTIATION and is now refused with E0079 alias depth, because the applied-unfolding cap returns None and None is refused head-blind. Decide the head instead of withdrawing the program"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CALLABLE-ANSWER-STUCK-HEAD]
blocks: []
github: null
origin: "Adversary evt_1y4s5ez6we9vh on LANG-NATIVE-CALLABLE-ANSWER-ALIAS-DEPTH-NONSCALAR 85084111d: the repair closed the bare-alias arm only. Violates that WP's Deliverable (the depth refusal no longer withdraws chains that cannot reach a scalar answer head). Verify successor to STUCK-HEAD, which edits the same arm. Steward-framed, 2026-12-14."
---

# Answer kind: applied alias chains decide their head

## Objective

A recursive callable whose codomain reaches a non-scalar head through
any number of applied aliases native-builds with exec equal to run, as
it did before BY-INSTANTIATION. A chain that reaches a scalar head is
still sited correctly or refused by name, never miscompiled.

## Settled inputs (measured by the Adversary; anchors perishable)

- **The withdrawal.** `d_applied_chain9.ken` with its chain replaced by
  `const A1 (a : Type) : Type = D`, `const A_i (a : Type) : Type =
  A_(i-1) a` up to A9, and `fn flip (n : Nat) (d : D) : A9 Nat`. At
  `1258ae5ee` and `67a293064`: interp and native both `[8,7]`. At
  `fd03e5d33` and `85084111d`: interp `[8,7]`, native-build E0079
  `native_join_plan_answer_alias_depth`. Eight applied aliases build on
  every binary.
- **The arm.** `checked_type_whnf_head` (`checked_core.rs:6171`) returns
  None when applied constant unfoldings exceed eight. erasure.rs
  (near `:2547`) refuses None without looking at the head. Here the
  head is data `D`; `answer_kind_for_head` gives None and the producer
  would mint no site.
- **The scalar sibling must stay refused or correct.** Nine applied
  aliases to Nat (`r1_w1s_applied9`) miscompiled before `fd03e5d33`
  (native `[1,1]` against interp `[10,11]`) and is refused by name
  since. A repair that builds it must give exec equal to run.
- **AC-1 gap in the landed WP.** Both `*_applied_chain9` fixtures apply
  one alias over a bare chain, so no row reaches this arm.

If a settled input is false on the landed base, stop and report it.

## Deliverable

The applied-unfolding limit no longer withdraws a program whose head is
non-scalar. AC-0 chooses the shape, for example dropping the cap with a
termination argument for checked types, or continuing past it to a
decided head.

## Acceptance

- **AC-0.** The Architect rules the repair shape.
- **AC-1.** CLI rows: nine (and a larger count) applied aliases to data
  `D` give native exec equal to run; nine applied aliases to Nat give
  exec equal to run or a named refusal, never a mismatch.
- **AC-2.** Reinstating the head-blind refusal at the applied limit
  reddens the D rows and leaves the Nat row's verdict unchanged.
- **AC-3.** The BY-INSTANTIATION, ALIAS-DEPTH and STUCK-HEAD suites stay
  green by exact name; full CI green on the exact candidate.

## Stop conditions

- The repair needs a kernel or `trusted_base()` change.
- A scalar chain would build with exec different from run.

Checks: 7 fired: the Adversary ran ALIAS-DEPTH's criterion on the
sibling applied arm; the D9 row is refused at 85084111d, so AC-1 adds
rows that reach the applied limit itself. 2 fired: the applied None and
the bare-cycle None meet the same refusal near erasure.rs:2547; the
bare arm was repaired, the applied arm was not.
