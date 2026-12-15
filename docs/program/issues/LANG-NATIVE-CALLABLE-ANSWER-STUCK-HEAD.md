---
id: LANG-NATIVE-CALLABLE-ANSWER-STUCK-HEAD
title: "A recursive callable whose codomain reduces to Nat only through a match (large elimination) still native-builds and traps with a malformed ExitCode, because the answer-head reducer reports the stuck match as Other and Other rides the root site. Refuse or resolve undecided heads instead of trapping"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CALLABLE-ANSWER-ALIAS-DEPTH-NONSCALAR]
blocks: []
github: null
origin: "Adversary evt_59768s89krkyk on LANG-NATIVE-CALLABLE-ANSWER-KIND-BY-INSTANTIATION fd03e5d33 (pre-existing trap inside that WP's Deliverable). Steward-framed, 2026-12-14."
---

# Answer kind: a stuck codomain head must not ride the root site

## Objective

A recursive callable whose codomain reaches a scalar answer head only
through a `match` either native-builds with exec equal to run or is
refused at build by name. It never builds and traps.

## Settled inputs (measured at `fd03e5d33` by the Adversary)

- **The trap.** The committed fixture `w1s_id_nat.ken` under
  `crates/ken-cli/tests/fixtures/rt_native_carried_recursive_scrutinee/`.
  Variant q1 replaces `Id` with
  `fn Ans (b : Bool) : Type = match b { True ↦ Nat; False ↦ Bool }`
  and types `f` as `Ans True`. Variant q2 is
  `const AnsN : Type = match True { True ↦ Nat; False ↦ Bool }`. On
  each, `ken run` exits 10/11 and the native binary exits 1/1 with
  "entrypoint returned a malformed ExitCode". Both trap the same way
  at `1258ae5ee`, so this is not a regression.
- **The arm.** `checked_type_whnf_head` (`checked_core.rs` near
  `:6165`) does not reduce `elim`. A stuck match returns
  `CheckedTypeWhnfHead::Other`. At `erasure.rs:2548-2549`, Other and
  Variable both return `Ok(())`, so no site is minted and `f` reads
  the root's ExitCode site.
- **Other is two cases.** Heads known to be non-scalar (Pi, sort,
  unapplied lambda) may ride the root site. A head the reducer could
  not decide may not. Variable is refused upstream with E0075 for the
  polymorphic shape, so no trap was reached through it.
- **The pin gap.** Every `rt_native_carried_recursive_scrutinee` row
  resolves to Symbol.
- **Stacking.** ALIAS-DEPTH-NONSCALAR edits the same two helpers.
  Build on its landed squash.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

Undecided codomain heads no longer ride the root site. The Architect's
AC-0 chooses between reducing a closed `match` in the head reducer and
splitting Other so that an undecided head is refused by name.

## Acceptance

- **AC-0.** The Architect rules the repair shape.
- **AC-1.** CLI rows for q1 and q2 either give exec equal to run or are
  refused at build by name, as AC-0 rules. Neither traps.
- **AC-2.** Two mutations, each reddening a reachable row and leaving
  the Symbol rows unchanged. (a) Returning the undecided case to
  `Ok(())` reddens the stuck-binder named-refusal rows (scalar and
  non-scalar). (b) Making the constructor-reference arm return
  undecided reddens the DM, q1 and q2 rows. Under amended AC-0 q1 and
  q2 resolve to Symbol, so (a) cannot reach them (ruling
  `evt_7by39t9hh5scf`).
- **AC-3.** The BY-INSTANTIATION and ALIAS-DEPTH suites stay green by
  exact name. Full CI is green on the exact candidate.

## Stop conditions

- The repair needs a kernel or `trusted_base()` change.
- A known non-scalar head that native-builds today would be refused.

Checks: 2 fired: the fan-in of the Other outcome at fd03e5d33 is the
single match at erasure.rs:2548. Variable reaches no trap because
E0075 refuses first.
