---
id: LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH
title: "The elaborator aborts at nesting depth 47 to 214 for match, Suc, if, match scrutinee, arrow, pi and ascription at the default test-thread stack, and its peak memory grows quadratically with depth. Locate the growth, then make these walks complete or refuse structurally, once the kernel walks behind them are ruled"
status: ready
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-RESOLVE-ELAB-NESTING-DEPTH]
blocks: []
github: null
origin: "Split out of LANG-RESOLVE-ELAB-NESTING-DEPTH by the Architect AC-0 ruling evt_5vfnbkqrqk125 (Q2, Q3, Q4) and the ascription amendment evt_25tfjp8qzh710. Held on operator fork K1/K0 (evt_7c3wvskkp3k47). L1b language. Steward-framed 2026-12-17."
---

# A deeply nested well-typed source elaborates, never aborts

## Objective

Elaborating match, `Suc`, `if`, match scrutinee, arrow, pi domain, pi
codomain and ascription never aborts on the default test thread at a depth this WP names,
and peak memory grows no faster than linearly in depth.

## Settled inputs

- **Held.** Each row's walks run in front of kernel walks (check, infer,
  classify, infer_elim, shift, sct, `Term` clone, equality and drop).
  Iterating an elaborator walk alone only moves the overflow deeper, so
  this WP waits on the K1/K0 ruling for those kernel walks.
- **Walks.** The whole `check`/`infer` family in elab.rs, iterated once as
  one structure, including the `infer` -> `infer_ascription` -> `check` ->
  `check_inferred_without_group_transport` -> `infer` cycle (lines 15413,
  14706, 3594, 3308 at `7edb15065`), preserving result predicates,
  returned-tree mode and recursive-group transport; the `elab_type`
  family; `zonk_term_with`; `finalize_refined_body` (AC-0
  `evt_2ybkbbenbvfzw`). Also any rewrite, scanner or AST clone, and either
  application row, that `LANG-RESOLVE-ELAB-NESTING-DEPTH` records as moved.
- **Finding: quadratic memory.** Peak memory roughly quadruples per
  doubling of depth: `Suc` 145/516/1992 MB at 1000/2000/4000; `if`
  288/1085/4259 MB; match 1069/4188 MB at 1000/2000. Its cause is
  unlocated and is a defect in its own right.
- **Architect lean (Q3).** A remaining-stack probe may serve only as a
  fail-closed backstop turning an abort into a structured refusal. It is
  never the acceptance bound, since acceptance would then depend on the
  thread.

## Order of work

1. **AC-0, measurement only.** Locate the quadratic growth: name the
   allocation site and the property it grows on. Propose the depth for
   AC-1. The Architect rules.
2. Implement per the ruling and the K1/K0 outcome.

## Acceptance

- **AC-1.** One row per form above at the ruled depth on the default
  thread, including mixed ascription; each completes and drops its tree,
  and each is red at the AC-0 base.
- **AC-2.** A memory row at two depths shows linear growth, red at the
  AC-0 base. Restoring each repaired recursion reddens its AC-1 row.
- **AC-3.** Every repository read a new test performs has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stops

Hand back if the fix raises a stack, if acceptance rests on a stack probe,
or if it touches the kernel beyond what K1/K0 rules.

Checks: 8 fired: an elaborator-only repair turns no row green, so the WP
waits on the fork rather than accepting a deeper overflow. 9 fired: thread
stack size broke the earlier bound premise; the acceptance depth is ruled
after the growth is located.
