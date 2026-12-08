---
id: LANG-NESTED-LIFTED-IH-NATIVE-USE
title: "A nested-field match inside a computational Tree match elaborates through the lifted IH, which native-build refuses with E0074 nested_lifted_ih_use (rows t0, ta, t2e, tl). Rule between runtime lowering of the lifted IH and direct elimination, and build it"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NESTED-INDUCTIVE-RECURSION-TRAP]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect O2 ruling evt_57jm659428117 on NESTED-INDUCTIVE: the follow-on is framed from tl, not on the refuted chosen-structural-argument premise. tree_mirror's directory tree is a nested inductive. Steward-filed per COORDINATION section 2."
---

# Native use of a lifted IH

## Objective

tl native-builds and exits 12, equal to `ken run`. The other
nested_lifted_ih_use refusal rows either run the same way or stay
refused by a ruled boundary.

## Settled inputs (NESTED-INDUCTIVE landed; anchors re-checked at release)

- **The witness.** tl is ta with `graft` added, and leftmost's recursive
  call is `leftmost f (graft k)`. It refuses E0074 `nested_lifted_ih_use`
  naming leftmost. Source:
  `/workspaces/ken/tmp/language-nested-recut.Z0JZNR/`; the landed
  NESTED-INDUCTIVE rows carry it.
- **Refuted premise.** The elaborator does not pick a "chosen structural
  argument" here. Do not frame the repair on that premise.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The ruled route for a lifted IH use, with rows. No kernel or surface
change.

## Acceptance

- **AC-0 (D0, Architect, before code).** Locate where the nested-field
  match inside a computational Tree match elaborates through the lifted
  IH. Rule between runtime lowering of the lifted IH and direct
  elimination, and say which of t0, ta and t2e the ruling admits.
- **AC-1.** tl and each admitted row run with exec = run at the
  interpreter's value. Rows not admitted keep E0074. Reverting the repair
  returns tl to E0074; restore it byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The route needs a kernel, surface or runtime representation change.
  Return to the Architect.

## Adopted rulings (binding over the text above)

- **Acceptance extended** (Architect `evt_z73tz6nyse9c`, Steward
  `evt_52x3t43pwsrt2`). NESTED-INDUCTIVE withdrew its lifted-IH lane and
  refuses every use. This WP owns realization:
  - r3in and r3in-swap run native at 17 and 99 with exec = run;
  - C2 (`r3_c2_source_mixed_branch.rs`) is executed, not only prepared;
  - an input-dependent R2 row runs.
  The named input is the N0001 closure-crossing refusal: a
  constant-motive match whose result type is a function.
- **Rows moved from NESTED-INDUCTIVE** (Architect `evt_2k55hwecqjkss`
  and `evt_6nmff3hqp38y2`; Steward `evt_2t3rfwmk2wev3` and
  `evt_1f8s7w0n08da2`). NESTED-INDUCTIVE pins these as refusals; this WP
  turns them into runs:
  - a8, t0, ta and t2e run native at 12 with exec = run;
  - the four nc14 rows regain their native halves: the checked-erasure
    declaration set, liftrose's plan, emission and forwarding assertions,
    and the D2 transition control, plus a native run at the interpreter's
    value.
  Two more named inputs: a nested-field match elaborated as a Match over
  the auxiliary family with the lifted binder as scrutinee (a8,
  `Tree::Node` lifted=[0]); and t0's deepen locate (`Node` direct=[]
  lifted=[1], `Match(List#1, Var(2))`).
- **Rows moved by the six-row disposition** (Architect
  `evt_42z3f6haqcgc3`, adopted by the Steward). NESTED-INDUCTIVE's CI
  repair pins these as refusals or partial controls; this WP completes
  them:
  - d1b role-b on the liftSize target, with the executable set exactly
    {liftAdd, liftSize}, plus its halves 2 and 3;
  - the D5 package's single StructuralNat carried-arm arrival;
  - the D4 ABI vector [(1,2,true),(1,2,true)], with the D5
    SourceMachineSelector / ComputationalRecursorClosure refusal and
    the Match "scrutinee is not a constructor value" emission refusal
    turned into runs or ruled boundaries;
  - C1 relation 6 and the IH-marker sentinel, under both selections.
