---
id: KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE
title: "Kernel incompleteness: the nested-inductive field-domain classifier runs in an empty context, so a field domain that mentions a parameter or an earlier field fails with VarOutOfScope (fail-closed). Classify each domain in its real telescope"
status: merged
owner: language
size: S
gate: architect
tier: T1
depends_on: [KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS]
blocks: []
github: null
origin: "Architect A5 ruling evt_ccg49k2d9jf on KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS (thr_gkfy85pwxav5): the implementer's probes falsified the closed-domain premise at the two classify sites. The kernel ring is down (operator 2026-12-06), so the Language ring holds it under the Architect gate. Steward-framed."
---

# Field domains classified in their telescope

## Objective

The nested-inductive support sort is chosen from each field domain
classified in the context where that domain is in scope. Today the two
`classify` sites in `crates/ken-kernel/src/inductive.rs` run in
`Context::new()`. A domain that mentions a parameter or an earlier field
then fails with `VarOutOfScope`. Every caller propagates the Err with `?`
(:940, :1533, :2131), and it ends as a refused declaration, a refused
elimination, a stuck reduction, or an interpreter Neutral. The defect is
an incompleteness, not a soundness hole; the kernel accepts nothing new.

## Fixed inputs (KERNEL-NESTED-IOTA WIP 7322ccc3b; anchors perishable)

- **:748.** `carrier_shape_sort` classifies in the empty context, though
  `carrier_lift_type` already holds the support-constructor telescope at
  :925. Probe: index 3, depth 0.
- **:673.** Classifies the declaration skeleton, which needs the shape's
  domains instantiated with the parameters. Probe: index 0, depth 0.
- Probe receipts: `a5-base.log` and `a5-probe.log` from the
  KERNEL-NESTED-IOTA implementer.

## Deliverable (Architect `evt_ccg49k2d9jf`)

- **:748.** `carrier_shape_sort` gains `ctx: &Context` from
  `carrier_lift_type`, and classifies domain i in that ctx extended by
  `domains[..i]`.
- **:673.** Classify the instantiated field domains, peeled from the
  argument's actual type as the term side does, not the declaration
  skeleton.

## Acceptance

- **A1.** Both A5 probes from KERNEL-NESTED-IOTA turn green. Reverting
  each site reddens its own probe.
- **A2.** A closed-domain control stays green.
- **A3.** Named kernel targets pass and Full CI is green.
- **A4.** A closed level-polymorphic nested eliminator at a concrete level
  (PolyTree[0]) is accepted. Base rejected it because the :673 skeleton leaked
  the declaration's level parameter (Architect, evt_33zh10xr8pfzx).

## Stop conditions

- The fix changes what the kernel accepts beyond these open-domain shapes,
  or adds a trusted fact: return it to the Architect.
- :673 needs an instantiation the term side does not already perform.

Checks: 6 fired. The Architect counted the non-whnf `Context::new()` sites
outside tests at WIP: seven, of which only :673 and :748 are `classify`.
This node is bounded to those two.
