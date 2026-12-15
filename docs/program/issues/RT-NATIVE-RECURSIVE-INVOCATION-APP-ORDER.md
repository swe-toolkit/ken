---
id: RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER
title: "Recursive-invocation templates are matched to their consume site by traversal ordinal, and erasure's order differs by arm and route, so a recursive call can take another occurrence's template. Key each template by its checked node identity and refuse a template that is never consumed"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING]
blocks: []
github: null
origin: "Post-merge Adversary finding on RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING 832303f3d (evt_5wnhd8dq1w03r). Recut 2026-12-15 on Architect AC-0 ruling evt_654ywg9gn1zd1: the ordinal-order fix cannot close the class. Steward-framed."
---

# Recursive-invocation templates are keyed by checked node identity

## Objective

Erasure finds a recursive call's template by the call's checked node,
not by the order it visits nodes in. Every supplied template is
consumed exactly once, or the build refuses.

## Settled inputs (Architect `evt_654ywg9gn1zd1`, main `cbbea6c87`)

- **Why ordinals fail.** Erasure's application order depends on the
  arm that takes the node. The recursive, direct and constructor arms
  use index order. The generic `Application` arm (`erasure.rs`
  :4395-4449) lowers right to left, and a Const spine reaches it when
  its declaration is missing or its lambda-peel count differs. The
  `Term` plane the collector walks does not carry that count. The
  host route's `Vis` lowering takes the continuation before the
  operation (:5494, then :5631/:5691), and its plan-free
  `lower_body_term_inner` (:7024) never consumes a template. The
  collector also seeds type positions and erased arguments, which
  erasure never lowers.
- **The pattern to copy.** `CheckedCoreConstructorView.checked_node_id`
  (`checked_core.rs:303`, stamped :3746) is consumed by
  `(owner, node_id)` in `consume_bracket_constructor`
  (`erasure.rs:2003-2030`).
- **Reproduction** (Adversary repro c, `evt_5wnhd8dq1w03r`): ping's
  `Suc` arm becomes
  `let f = match m { Zero ↦ \h. h ; Suc k ↦ \h. host_bind … (\done. ping k) } in f (pong m)`.
  `ken run` exits 0. `native-build` refuses with E0079
  `checked_recursive_invocation_mismatch`.
- **Consume sites.** `erasure.rs:4127` is in
  `lower_body_term_with_plans`, and `:5756` is in
  `lower_checked_host_computation`.

## Acceptance

- **AC-0.** Before the refusal lands, count the native-built corpus
  programs that have a recursive call in an erased argument, a type
  position or a host operation argument. Those programs would newly
  refuse under AC-3. Post the count, and the Architect's per-route
  ruling on whether plan-free host operation lowering must consume,
  on the WP thread.
- **AC-1.** A checked preorder node id is stamped on
  `CheckedCoreRecursiveCallView` and carried in
  `CheckedRecursiveInvocationSeed` in place of `occurrence_ordinal`.
  `recursive_invocations` and `consume_recursive_invocation` (:2168)
  are keyed on `(owner, node_id)`. The existing callee, group, SCC,
  arity and duplicate checks stay.
- **AC-2.** The computational-IH call family
  (`compiler_driver.rs:2157-2166`) is re-keyed the same way, or the WP
  thread records an Architect ruling that it is out of scope.
- **AC-3.** `validate_total_computational_ih_seed_consumption` (:2130)
  refuses `checked_recursive_invocation_unconsumed` when a supplied
  template was not consumed (code in the ruling). It goes there, not
  in the infallible `finish`.
- **AC-4.** Pins in `crates/ken-cli/tests`:
  - repro c gets past `checked_recursive_invocation_mismatch`, and the
    first refusal it reaches is pinned by name;
  - a same-callee twin asserts each occurrence's bound
    `call_template_id` against the template stamped at its checked
    node. Pass or fail of the native build does not count;
  - a constructor applied to `(ping a) (pong b)` binds each template
    to its own call.
- **AC-5.** Mutations: re-keying the lookup on traversal order turns
  the twin row red, and dropping the AC-3 check turns an
  unconsumed-template row red. Both restore green. Every new test file
  has its `scripts/ci-read-sets.tsv` row. CI is green.

## Stop conditions

- AC-0 finds native-built corpus programs that would newly refuse.
  Report the count before AC-3 lands.
- The fix changes the kernel or the trusted base.

Checks: 7 fired: this recut follows the Architect's enumeration of
every arm and both routes; the earlier order-swap frame closed one
arm and broke the constructor sibling. 6 fired: the population count
is AC-0, ahead of the new refusal.
