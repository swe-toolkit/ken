---
id: RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER
title: "Recursive-invocation templates are matched to their consume site by traversal ordinal, and erasure's order differs by arm and route, so a recursive call can take another occurrence's template. Key each template by its checked node identity"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING]
blocks: []
github: null
origin: "Post-merge Adversary finding on RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING 832303f3d (evt_5wnhd8dq1w03r). Recut 2026-12-15 on Architect AC-0 ruling evt_654ywg9gn1zd1: the ordinal-order fix cannot close the class. Steward-framed. AC-3 withdrawn on Architect AC-0 route ruling evt_5ztzqfkrfmt2m."
---

# Recursive-invocation templates are keyed by checked node identity

## Objective

Erasure finds a recursive call's template by the call's checked node,
not by the order it visits nodes in. A consuming arm that misses its
template refuses; plan-free routes do not consume templates.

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

- **AC-0.** Done (`evt_2t1msefebk3kn`, base `48c04e1b2`): 134
  programs that build today carry 218 unconsumed seeds, dominated by
  plan-free whole declarations (`lower_top_level_body` :6590 →
  `lower_body_term_inner` :7034). Architect ruling
  `evt_5ztzqfkrfmt2m`: plan-free lowering (whole declarations and
  host-operation arguments) stays outside the template population.
  The only consume sites are :4127 and :5756, and their miss,
  mismatch and duplicate arms already fail closed.
- **AC-1.** A checked preorder node id is stamped on
  `CheckedCoreRecursiveCallView` and carried in
  `CheckedRecursiveInvocationSeed` in place of `occurrence_ordinal`.
  `recursive_invocations` and `consume_recursive_invocation` (:2168)
  are keyed on `(owner, node_id)`. The existing callee, group, SCC,
  arity and duplicate checks stay.
- **AC-2.** The computational-IH call family is re-keyed by checked
  node identity (Architect `evt_27kb0sk48st7a`, in scope: the generic
  `Application` arm lowers `g (ih a) (ih b)` argument first, so the
  ordinal key swaps same-slot seeds silently). `Variable` gains
  `checked_node_id: Option<u32>`, stamped from the Ω-plan index by
  `decode_body_var`. `CheckedComputationalIHCallSeed` carries it in
  place of `occurrence_ordinal`. `computational_ih_calls` and
  `consume_computational_ih_call` are keyed on `(owner, node_id)`
  through all three consume sites (:4058, :4923, :5530). A missing id
  or seed refuses `checked_computational_ih_call_missing`; a slot or
  arity difference refuses `checked_computational_ih_call_mismatch`.
  Slot seeds keep their match-position key.
- **AC-3.** Withdrawn (`evt_5ztzqfkrfmt2m`). Do not add
  `checked_recursive_invocation_unconsumed`. The existing slot and
  call totality checks in
  `validate_total_computational_ih_seed_consumption` (:2131/:2148)
  stay as they are.
- **AC-4.** Pins in `crates/ken-cli/tests`:
  - repro c gets past `checked_recursive_invocation_mismatch`, and the
    first refusal it reaches is pinned by name;
  - a same-callee twin asserts each occurrence's bound
    `call_template_id` against the template stamped at its checked
    node. Pass or fail of the native build does not count;
  - a constructor applied to `(ping a) (pong b)` binds each template
    to its own call;
  - with one node's seed removed from the supplied map, the native
    build refuses `checked_recursive_invocation_missing` at that node;
  - (i) a same-slot IH twin behind the generic `Application` arm
    (`g (ih a) (ih b)`, `g` a local function) asserts each
    occurrence's bound `call_template_id` against the template seeded
    at its node. It must fail at `48c04e1b2` with the ids swapped and
    pass after the re-key;
  - (ii) with one IH call seed removed, the build refuses
    `checked_computational_ih_call_missing`.

  Rows (i) and (ii) may be `ken-elaborator` unit rows on the checked
  body (Steward, on `evt_11bfk50tn1j6r`): the twin is not expressible
  in Ken source on the probed shapes. The handoff names those shapes.
  Row (i) must still be red at `48c04e1b2` with the ids swapped, and
  the (iii) mutation must still turn it red. QA runs the
  two-`host_bind`-arm `finish` panic at the base: if the base does not
  panic, that is a stop.
- **AC-5.** Mutations: re-keying the lookup on traversal order turns
  the twin row red, and making `consume_recursive_invocation` (:2168)
  return the owner's first seed instead of the `(owner, node_id)`
  lookup turns the constructor row red, and (iii) a per-slot ordinal
  IH lookup turns row (i) red. All restore green. Every new test file
  has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop conditions

- The fix changes the kernel or the trusted base.
- Row (i) passes at the base: report the arm that intercepts
  `g (ih a) (ih b)`, with no IH re-key.
- The Ω plan is absent when the collector or erasure body view is
  built for an owner with a computational IH: report the call path.
- A new first refusal on an existing native row.

Checks: 7 fired: this recut follows the Architect's enumeration of
every arm and both routes; the earlier order-swap frame closed one
arm and broke the constructor sibling. 6 fired: AC-0 measured 134
building programs with unconsumed seeds, so the totality refusal is
withdrawn rather than landed. 8 fired: the AC-5 mutation names the
constructor row, which a wrong per-node binding reddens.
