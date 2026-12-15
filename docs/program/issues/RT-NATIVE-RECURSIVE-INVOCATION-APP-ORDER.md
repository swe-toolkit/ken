---
id: RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER
title: "The recursive-invocation collector numbers an Application's function before its argument, while erasure lowers the argument first, so a recursive call in a non-Const function position takes the argument's template. Number occurrences in erasure's order and assert every supplied template is consumed once"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING]
blocks: []
github: null
origin: "Post-merge Adversary finding on RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING 832303f3d (evt_5wnhd8dq1w03r): the sibling route of the Elim order fix. Measured product defect. Steward-framed, 2026-12-15."
---

# Recursive-invocation ordinals follow erasure's Application order

## Objective

The collector assigns recursive-invocation ordinals in the order
erasure consumes them on every route. Erasure's finish refuses a
supplied template that was never consumed.

## Settled inputs (main `832303f3d`)

- **The two orders.** The collector visits `Term::App` function first,
  then argument (`crates/ken-elaborator/src/compiler_driver.rs` about
  :1675). `lower_body_term_with_plans` lowers the argument before the
  function (`crates/ken-elaborator/src/erasure.rs` about :4409-4424).
  TEMPLATE-BINDING aligned only the Elim route (scrutinee before
  branches, about :1656).
- **Reproduction** (Adversary, evt_5wnhd8dq1w03r, repro c). Take the
  ping/pong program of `rt_native_recursive_invocation_template_binding.rs`
  and change ping's `Suc` arm to
  `let f = match m { Zero ↦ \h. h ; Suc k ↦ \h. host_bind … (\done. ping k) } in f (pong m)`.
  `ken run` exits 0. `native-build` refuses with E0079
  `checked_recursive_invocation_mismatch` ("binding is stale"), because
  ordinal 0 goes to `ping k` but is consumed at `pong m`. Collecting
  argument first for an App whose spine head is not a Const removed the
  mismatch, and the probe reached the next refusal, N0001 Closure. Both
  landed suites stayed green (template_binding 2/2, tree_mirror 15/15).
- **Silent twin.** With the same callee in both positions, the ordinals
  swap and the binding check passes. Today the Closure refusal stops the
  build. Once closures lower natively, this becomes a silent template
  misbinding.
- **No consumption check.** `finish` ignores `_recursive_invocations`
  (erasure.rs about :2763), unlike the IH slot seeds.

## Acceptance

- **AC-1.** Pins in `crates/ken-cli/tests`:
  - repro c no longer refuses with `checked_recursive_invocation_mismatch`.
    The first refusal it reaches is pinned by name;
  - a same-callee twin asserts each recursive occurrence's bound template
    by ordinal, not only that the build passes the binding check.
- **AC-2.** `finish` refuses a supplied recursive template that was not
  consumed exactly once.
- **AC-3.** Mutations:
  - restoring function-first App collection turns the repro-c row red on
    its refusal-name assertion;
  - dropping the AC-2 check turns a row with an extra collector ordinal
    red.
  Both restore green. Every new test file has its
  `scripts/ci-read-sets.tsv` row. CI is green.

## Stop conditions

- Another route that reaches `consume_recursive_invocation` (erasure.rs
  about :4127 and :5756) has a third order that one collector order
  cannot match. Stop and report it for an Architect ruling.
- The fix changes the kernel or the trusted base.

Checks: 7 fired: the Elim fix's criterion was re-run on the sibling
routes. App is argument-first in erasure, which the repro confirms. Let
is zeta-reduced before collection (probes a and b match `ken run`).
QuotElim has no CheckedCoreBodyTerm form. 4 fired: the cited anchors
exist at `832303f3d`: the App arm at about :1675, the argument lowering
at about :4409 and the ignored `_recursive_invocations` in `finish`.
