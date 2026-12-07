---
id: RT-NATIVE-PARTIAL-RECURSIVE-INVOCATION
title: "A recursive function passed partially applied as a higher-order argument, such as update_directory_edge segment (insert_directory rest) edges in Capability.Filesystem.TreeMirror, runs on the interpreter but refuses native-build with E0074 (missing complete checked recursive invocation arity metadata). Lower an unsaturated recursive invocation natively, so tree_mirror builds past it and exec = run"
status: in-review
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Measured on the LINUX-ABI-EXIT-TREE-MIRROR candidate (foundation-implementer evt_5h2ryhzn0ycg6): the final app/catalog bytes refuse native-build at this cause for insert_directory after 344 s. N5 of the tree_mirror native path. Steward-filed per COORDINATION section 2."
---

# Unsaturated recursive invocations lower natively

## Objective

A self-recursive function applied to fewer arguments than its arity and
passed as a closure argument native-builds, and its exec equals
`ken run`. tree_mirror's `insert_directory` is the consumer.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The refusal.** `RecursiveInvocationTemplateCollector::visit`
  (`compiler_driver.rs`, the `section: "complete checked recursive
  invocation arity"` arm near :1529) counts the callee's normalized Pi
  arity and refuses any in-group call whose spine length differs. An
  unsaturated call is refused before erasure.
- **The consumer.** `insert_directory (path) (index)` in
  `catalog/packages/Capability/Filesystem/TreeMirror.ken.md` (landed with
  TREE-MIRROR, `61801cd34`) recurses as
  `update_directory_edge segment (insert_directory rest) edges`: one
  argument of two, passed as a function. The function is pure. The landed
  sentinel `tree_mirror_native_refuses_missing_recursive_invocation_arity`
  pins this cause.
- **The existing pin.** `rt_native_nonroot_hostio_effect_answer.rs`
  pins the same cause for the over-applied `o1_overapplied_*` rows
  (`walko`). Its header lists partial application as unpinned.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native admission of an unsaturated self-recursive invocation in the
checked recursive-invocation templates, erasure and lowering, with rows.
No kernel, surface or catalog change. Rewriting the catalog source to
dodge the refusal is not this WP: native admission must not depend on
spelling.

## Acceptance

- **AC-0 (D0, Architect).** Rule how an unsaturated in-group call is
  represented (eta-expansion at template collection, a closure over the
  recursive entry, or another form), whether over-application is
  admitted in the same change or keeps refusing, and which shapes keep
  refusing. Sweep the consumers of the template seam, and state whether
  tree_mirror then stops at a further producer.
- **AC-0 ruled (Architect `evt_5e2553k7nktst`, adopted
  `evt_dkx11xzempcz`).** Eta-expansion to the callee's normalized Pi
  arity at the collector and erasure seams. Over-application, the :1550
  arm and the computational-IH arity arm keep refusing.
- **Seam ruled (Architect `evt_74aqgfqzdnfee`, adopted
  `evt_2tvqdxgjdmpz4`; D1 `evt_1vqx65884rnzk`).** The eta seam also
  covers the unplanned recursive-call arm in `lower_body_term_inner`
  (the `direct_application_spine` copies). The o1 rows never reach the
  host arm: they pin the measured N0001 "callee is not a closure" as the
  named residual; o1e stays N0003.
- **AC-1.** A pure row with the partial argument flowing into a recursive
  higher-order helper (the p2 shape; a non-recursive helper builds on base
  and proves nothing) builds with exec = run. Reverting the eta-wrap
  returns E0074; restore it byte-identically. A bare `Call` mutation in
  the unplanned arm returns ClosureArgument N0001. The `o1_overapplied_*`
  rows pin N0001 with corrected row docs; p2e and o1e are the controls. The
  tree_mirror sentinel retargets to the measured next first error
  (RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL). The nested-inductive row is
  out of scope (RT-NATIVE-NESTED-INDUCTIVE-RECURSION-TRAP).
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The representation needs a runtime support or kernel change.
- AC-0 measures tree_mirror stopping at a further producer. It returns
  to the Steward with that line.
