---
id: LANG-PARSER-ALL-FORMS-HEAP-STACK
title: "Records, match, let, if, lambda, types and patterns still recurse in the parser and abort at depths from 43 to 89 at the default test-thread stack. Put every recursive expression, type and pattern form on the heap stack and bound that LANG-PARSER-NESTED-EXPR-STACK-DEPTH introduced"
status: ready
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

Every recursive expression, type and pattern form shares the parenthesis
heap stack and its 65536-level E0001 bound. No source accepted today is
rejected, and no form aborts at the default test-thread stack below the
bound.

## Settled inputs (Architect `evt_66dcdzgfvj8y0`)

- **Predecessor.** `LANG-PARSER-NESTED-EXPR-STACK-DEPTH` moved the seven
  parenthesis-opened forms onto a heap stack, with E0001 past 65536 levels.
  Use its stack and its bound; do not add a second one.
- **Remaining forms.** Measured in debug at the 2 MiB test stack before the
  predecessor: record 43, match 72, let 76, if 82, lambda 89. Types and
  patterns were not measured. The predecessor raises these thresholds as a
  side effect, so its handoff values are the baseline.
- **Moved rows.** The predecessor re-sourced six worker-overflow rows in
  `lang_elab_native_stack_depth.rs` to nested record. This WP moves them
  again, keeping their C0023 worker claim on a form that still recurses
  past the bound, or converting each with a stated disposition.

## Order of work

1. **AC-0.** At the landed predecessor, re-measure each remaining form's
   threshold, including types and patterns. Re-measure the depth at which
   the returned tree's recursive drop aborts. If a walk after parsing
   (drop, elaborator) aborts below the bound, stop to the Architect to
   rule whether it is in scope.
2. Implement on the shared stack and add the rows.

## Acceptance

- **AC-1.** Each remaining form at 4x its AC-0 threshold parses at the
  default test-thread stack with `RUST_MIN_STACK` unset. A parity row at a
  depth inside today's limit builds the same tree as the recursive parser.
- **AC-2.** Restoring per-level recursion for each form reddens its AC-1
  row. Name each row and assertion.
- **AC-3.** Every new test has its `scripts/ci-read-sets.tsv` row. CI is
  green.

## Stops

Hand back if:
- the fix only raises a stack (see the `stated-stacks` skill);
- the fix rejects a source accepted today, or touches `catalog/` or the
  kernel.

Out of scope: superlinear elaborator memory on nested `Suc` application
(2.0 GiB at depth 4000 in release, measured in the predecessor). That is a
separate elaborator finding, and parsing does not reach it.

Checks: 4 fired: the shared stack and bound are the predecessor's
deliverable, so the dependency is declared and AC-0 runs at its landing.
8 fired: "parses" is also what a depth below threshold produces, so AC-1
sets depth at 4x a threshold re-measured at the new base, and AC-2 requires
each form's restored recursion to redden its row.
