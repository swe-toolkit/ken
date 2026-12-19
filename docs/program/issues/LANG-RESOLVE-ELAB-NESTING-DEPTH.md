---
id: LANG-RESOLVE-ELAB-NESTING-DEPTH
title: "Once parsing and drop stop aborting, the resolver aborts at nesting depths from 146 to 1052 at the default test-thread stack. Make each resolver walk, and each clone and drop it reaches, iterate with no bound"
status: active
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-PARSER-ALL-FORMS-HEAP-STACK]
blocks: []
github: null
origin: "Split out of LANG-PARSER-ALL-FORMS-HEAP-STACK by the Architect (evt_7bt1nqxfsmb9m Q1), from the resolve and whole-elaborator rows measured in its AC-0 (evt_5fvdth4b00v62). L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16; scope amended to the Architect AC-0 rulings evt_5vfnbkqrqk125 and evt_25tfjp8qzh710, 2026-12-17."
---

# A deeply nested source resolves, never aborts

## Objective

The resolver never aborts on the default test thread (2 MiB,
`RUST_MIN_STACK` unset) at nesting depth 65536, and neither do the clones
and drops its rows reach. Every in-scope walk iterates with no bound, so the
result is the same at 2 MiB and at the CLI's 256 MiB worker, and no source
that elaborates today is refused.

## Settled inputs

- **AC-0 measured** (`evt_2ybkbbenbvfzw`, base `7edb15065`) and **ruled**
  (Architect `evt_5vfnbkqrqk125`, ascription amendment `evt_25tfjp8qzh710`).
  A walk is in scope only if repairing it lets an AC-1 row complete on the
  default thread without the `check`/`infer` family or the kernel.
- **In scope, all iterated, no bound:** `resolve_expr_ctx`, `resolve_type`,
  `resolve_pattern_inner` and their per-form helpers; every `Clone` and
  `Drop` of `Expr`, `RExpr`, `RType` and `RPattern` that an in-scope row
  reaches (including `RPattern` drop when a pattern row drops its result).
- **Kept or moved per census.** `rewrite_rexpr`/`rewrite_rtype`
  (modules.rs), the scanners (`rexpr_mentions_name_in`,
  `rtype_mentions_name_in`, `written_expr_row`, `written_type_row`,
  `infer_expr_row_type`) and the AST clones stay only if an in-scope row
  reaches them. Before building, the implementer lists each as kept or
  moved, from the census.
- **Out of this WP.** Kernel walks (check, infer, classify, infer_elim,
  shift, sct, `Term` clone, equality and drop) are attached to operator
  fork K1/K0 (`evt_7c3wvskkp3k47`). The ascription row and the elaborator
  rows for match, `Suc`, `if`, match scrutinee, arrow and pi, with the
  whole `check`/`infer` family, are `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH`,
  held on that fork. Nested `module` and `not` chains are
  `LANG-MODULE-TEMPORAL-NESTING-DEPTH`.
- **No C0023 cover.** The C0023 guard reaches only the CLI worker
  (`ken-cli/src/main.rs`); library callers on a default thread bypass it.

## Acceptance

- **AC-1.** At 65536 on the default thread, each completes and **drops the
  tree it produces**, and each is red at `7edb15065` with a named stack
  overflow: every resolver row of the measured set (record, match, let,
  if, lambda, truncation, binder domain, type application, arrow, pi,
  sigma, refinement base, constructor, tuple, record and `as` patterns).
  The 194-argument type application and the 646-argument application chain
  are AC-1 rows only if their census does not reach the `check`/`infer`
  family; otherwise they move to the follow-on. The candidate names each
  row's outcome.
- **AC-2.** Restoring the recursion in each repaired walk reddens its AC-1
  row. Name each row and assertion.
- **AC-3.** Every repository read a new test performs has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row (an empty read set owes none). CI is
  green.

## Stops

Hand back if:
- the fix raises a stack or adds a depth bound (see `stated-stacks`);
- a reached walk is in the kernel, or in the split-out `check`/`infer`,
  `elab_type`, `zonk_term_with` or `finalize_refined_body` families, or is
  the elaborator let recursion;
- the fix rejects a source that elaborates today.

Checks: 2 fired: C0023 covers only the CLI worker, so it cannot cover these
rows. 6 fired: scope is placed row by row from the census (Architect); the
two application rows stay only on a census result the frame names. 7
fired: ascription moves whole with its family rather than a one-spelling
loop. 8 fired: a row that leaks its tree passes under recursive Drop too, so
each row drops its result.
