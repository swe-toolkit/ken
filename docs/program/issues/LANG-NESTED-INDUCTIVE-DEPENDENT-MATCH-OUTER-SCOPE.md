---
id: LANG-NESTED-INDUCTIVE-DEPENDENT-MATCH-OUTER-SCOPE
title: "A theorem's dependent match on a nested inductive (JsonText, whose TextArray carries List JsonText) with any other parameter in scope is refused by the kernel with VarOutOfScope on the nested arm; the same theorem without the extra parameter, and the same match in a fn, check. Elaborate the nested arm's motive and binders under the outer context"
status: draft
owner: language
size: S
tier: T1
gate: architect
depends_on: [KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS]
blocks: []
github: null
origin: "Architect defect report evt_5chz9me59a1tr (2026-12-09), found during SPEC-DATA-JSON-BODY-DECODE AC-0. Completeness failure, not soundness: the kernel refuses a well-typed term. Steward-framed."
---

# A dependent match on a nested inductive checks under an outer context

## Objective

A `theorem` that does a dependent `match` on a value of a nested
inductive checks when other parameters are in scope, exactly as it does
when the scrutinee is the only parameter. Catalog proofs that do case
analysis on `JsonText` under a parameter stop needing a projection
workaround.

## Fixed inputs (measured by the Architect with a CLI built at `2c0027504`)

- **The repro** is in evt_5chz9me59a1tr: `tag`, `doc_rule` and theorem
  `t`, each taking `(k : Bool) (doc : JsonText)`. `ken check` gives rc 1,
  `K0001 KernelRejected VarOutOfScope { index: 3, depth: 1 }`, with the
  span on the `TextArray` arm. Dropping `(k : Bool)` from all three gives
  rc 0.
- **Varied and measured:** arm order (TextArray first still fails on
  that arm); parameter position (`k` after `doc` fails with index 2); a
  `fn` with the same match and an extra parameter passes.
- **Suspect, not bisected:** LANG-NESTED-LIFTED-IH-NATIVE-USE
  (`93718e836`, `177e2b0bf`) is the recent change in nested-match
  elaboration. No ken-elaborator or ken-kernel commit landed between
  `2c0027504` and `7d345c485`.

Treat anchors as perishable. If the repro gives rc 0 on the landed base,
stop and report.

## Scope

`crates/ken-elaborator` (dependent-match elaboration of nested-inductive
arms). The kernel's checking rules do not change: the kernel is right to
refuse an out-of-scope variable, so the repair is in the term the
elaborator emits. No surface, spec or catalog change.

## Deliverable

First, bisect the repro across the two LIFTED-IH squashes and their
parent so that the regressing change, or its absence, is named. Then
repair the elaborated motive or binder context of the nested arm so the
variable indices account for the outer parameters. Add the repro as a
named elaborator or CLI test row.

## Acceptance

- **A1.** The repro checks with rc 0 for both parameter positions (`k`
  before and after `doc`), and the single-parameter form still checks.
- **A2, the mutation.** Revert the repair: the A1 row with `k` first
  reddens with `VarOutOfScope` on the TextArray arm. Restore and observe
  green.
- **A3.** The LIFTED-IH named rows (B/D, `177e2b0bf`) and the existing
  nested-match elaborator rows stay green at the exact tip (name the test
  binaries).

## Kernel stop (Architect `evt_4s5b8yg4qct2x`, 2026-12-10)

The stop condition fired as designed: the defect is in the kernel. Both
`infer_motive_level(.., &Context::new(), ..)` sites in inductive.rs
re-infer the motive's sort in an empty context, so an open motive raises
`VarOutOfScope`. The repro fails the same way on both LIFTED-IH squashes,
so LIFTED-IH did not cause it. No Language repair is possible. This node
holds on KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS, and A1 is re-run once that
lands. §1a 0: the return is non-advancing.

## Stop condition

The kernel's own scope check is wrong (the emitted term is well-scoped
and the kernel still refuses it). That is a kernel change: return it to
the Architect, since the kernel ring is down.
