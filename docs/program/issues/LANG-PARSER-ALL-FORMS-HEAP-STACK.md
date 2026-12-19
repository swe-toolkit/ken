---
id: LANG-PARSER-ALL-FORMS-HEAP-STACK
title: "Records, match, let, if, lambda, types and patterns still recurse in the parser and abort at depths from 43 to 89 at the default test-thread stack. Put every recursive expression, type and pattern form on the heap stack that LANG-PARSER-NESTED-EXPR-STACK-DEPTH introduced"
status: active
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-PARSER-NESTED-EXPR-STACK-DEPTH]
blocks: []
github: null
origin: "Successor B, ruled by the Architect in evt_66dcdzgfvj8y0 item 1. L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16."
---

# The parser never aborts on nesting

## Objective

Every recursive expression, type and pattern form descends on the
parenthesis heap stack. The moved forms carry no depth bound; the `(`
bound is unchanged. No source accepted today is rejected, and no form
aborts at the default test-thread stack.

## Settled inputs (Architect `evt_66dcdzgfvj8y0`)

- **Predecessor.** `LANG-PARSER-NESTED-EXPR-STACK-DEPTH` moved the seven
  parenthesis-opened forms onto a heap stack, with E0001 past 65536 levels.
  Use its stack. `MAX_EXPR_PAREN_DEPTH` (65536) and its `(` check stay
  exactly as they are and count only `(`; the moved forms get no bound of
  their own and do not share it (Architect `evt_qjka2tk1gg3a`, Option A:
  the release CLI accepts `if`, record, `old`, truncation and the type
  arrow above 65536 today, and `spec/` names no nesting bound).
- **Remaining forms.** Measured in debug at the 2 MiB test stack before the
  predecessor: record 43, match 72, let 76, if 82, lambda 89. Types and
  patterns were not measured. The predecessor raises these thresholds as a
  side effect, so its handoff values are the baseline.
- **Moved rows.** The predecessor re-sourced six worker-overflow rows in
  `lang_elab_native_stack_depth.rs` to nested record. This WP moves them
  again, keeping their C0023 worker claim on a form that still recurses,
  or converting each with a stated disposition.

## AC-0 result and ruling

AC-0 (`evt_5fvdth4b00v62`, on `bb0ba8fc9`) hit the frame's stop: tree drop,
the resolver and the elaborator all abort far below 65536. The Architect
narrowed the objective (`evt_7bt1nqxfsmb9m`):

> Parsing a source, and dropping its tree, never abort on the default test
> thread (2 MiB, `RUST_MIN_STACK` unset) for any form at nesting depth
> ≤ 65536, and for any iterative non-nesting chain of length ≤ 65536.

In scope: every recursive parser form in the AC-0 tables, plus temporal
formulas and nested modules; `reassociate_default_expr`; dropping `Expr`,
`Type` and `Pattern` trees, including the syntax-error path in the parser;
and the drop of application, projection, operator and type-application
chains. The double parse of `(y : T)` in `enter_arrow_expr` is in scope:
classify it once, accepting exactly today's sources. The resolver and the
elaborator are out of scope (`LANG-RESOLVE-ELAB-NESTING-DEPTH`); touch them
only where the drop change forces a mechanical edit.

**Drop mechanism (preflight `evt_ds4b998b3hah`, ruled `evt_7hrxns78c0bwc`).**
`impl Drop` with one explicit worklist on `Expr`, `Type`, `Pattern`,
`TemporalExpr` and `Decl`. Each body drains `Box` children by
`std::mem::replace` against a non-allocating leaf of the same type and
`Vec` children by `drain(..)`, pushing both onto the stack; no child drops
while it still holds children. The child-box newtype is rejected: it never
runs for `Vec`-held children. E0509 sites (7 production, all in
`parser.rs`; 20 in tests) move out by `replace`/`take` or borrow, never by
adding `Clone` or `.clone()` in production; `parser.rs` stays linear. A
nesting bound does not cap drop depth, so it is not a substitute.

**Match guards.** Leave `brace_starts_match_arms` unchanged: it decides
between the record and match-arm readings. Its quadratic lookahead is a
named residual in the handoff, framed separately; it is not a stack defect.

## Acceptance

- **AC-1.** One row per form in the AC-0 tables, at 65536, covering parse plus
  drop on the default thread; one row per chain kind at length 65536; one row
  for the error-path drop. Each row is red at `bb0ba8fc9` with a named stack
  overflow. Temporal prefix chains and nested modules have rows. The nested
  match-guard row runs at 16384 (baseline aborts at parse 176, drop 10889); one
  debug run at 65536 is recorded in the handoff with its result and wall time.
  One moved form (`old` or lambda) at **65537** parses with no depth error on
  the same thread; a shared counter would redden it. The 24-level nested
  refinement completes, and the 14, 16 and 18-level timings are reported before
  and after. The handoff includes
  `env -u RUST_MIN_STACK scripts/ken-cargo test -p ken-elaborator --no-run`,
  green: one compile-only check, approved by the language leader.
- **AC-2.** Restoring per-level recursion for each form, and recursive drop,
  reddens its AC-1 row. Name each row and assertion. The six moved
  `lang_elab_native_stack_depth.rs` rows keep their C0023 claim on a form that
  still recurses, or each gets a stated disposition. The handoff carries a
  before/after table of the million-deep rows in that file at the build head:
  path, outcome, wall time. A `check`, `run` or `native-build` row still at
  C0023 stays (that is `LANG-RESOLVE-ELAB-NESTING-DEPTH`). A row that moves from
  overflow to a parse gets a source that still exercises its path, or a
  disposition the Steward signs at handoff; no row becomes a multi-minute run.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stops

Hand back if:
- the fix only raises a stack (see the `stated-stacks` skill);
- the fix rejects a source accepted today, or touches `catalog/` or the
  kernel.

Superlinear parse time is a residual, not a gate. After the heap
conversion, rerun in release with `fmt --check` the five slow forms
(record 37 s and type arrow 15.6 s at 65537, plus those with no result in
60 s at baseline) and report the times; a cause outside `enter_arrow_expr`
is named as a residual beside the match-guard scan. Only the
`enter_arrow_expr` double parse is a time requirement here.

Out of scope: superlinear elaborator memory on nested `Suc` application
(2.0 GiB at depth 4000 in release, measured in the predecessor). That is a
separate elaborator finding, and parsing does not reach it.

Checks: 4 fired: the shared heap stack is the predecessor's
deliverable, so the dependency is declared and AC-0 runs at its landing.
8 fired: "parses" is also what a depth below threshold produces, so AC-1
sets depth at 4x a threshold re-measured at the new base, and AC-2 requires
each form's restored recursion to redden its row. Option A amendment
(`evt_qjka2tk1gg3a`): 8 fired, at 65536 a shared bound and no bound look
the same, so the 65537 row is the observation that separates them.
