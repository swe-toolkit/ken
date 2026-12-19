---
id: LANG-PARSER-NESTED-EXPR-STACK-DEPTH
title: "The expression parser aborts with a native stack overflow at 49 nested parentheses or a 48-deep Cons literal. Move parenthesis-opened nesting onto a heap stack so it parses at the default test-thread stack, with a structured E0001 past 65536 levels"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Split from LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW AC-0 (Architect disposition evt_5nqtehh0a2r9s item c: the parser site is its own frame, from the Architect's held parser-depth carry). L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16."
---

# Parenthesis-opened nesting parses on a heap stack

## Objective

Every expression form that re-enters the expression parser through an
opening `(` is parsed on a heap stack. Nested well past ordinary depth, it
parses at the default test-thread stack, and past 65536 levels it is
refused with a structured E0001. Records, match, let, if, lambda, types
and patterns stay recursive here and are carried to
`LANG-PARSER-ALL-FORMS-HEAP-STACK`. This WP does not claim that the parser
never aborts.

## Settled inputs (Architect `evt_5nqtehh0a2r9s` item c)

- **The measurement.** At `9ce798729`, with `RUST_MIN_STACK` unset at the
  default test-thread stack, 48 bare nested parentheses parse and 49 abort.
  A Cons literal nested 47 deep parses and one nested 48 deep aborts.
- **The site.** Each parenthesis level costs about 40 KiB through a
  nine-function descent in `crates/ken-elaborator/src/parser.rs`:
  `parse_expr` -> `parse_arrow_expr` -> `parse_infix_expr` ->
  `parse_fixed_infix_expr` -> `parse_fixed_additive_expr` ->
  `parse_fixed_multiplicative_expr` -> `parse_app_expr` ->
  `parse_atom_expr` -> `parse_atom_expr_base` -> `parse_expr`. The file is
  unchanged between `9ce798729` and the release base.
- **Independent of the kernel fork.** This site is not on the SHA256
  frontier row's path (Suc nesting 16 against 48, Cons 31 against 47), and
  it does not wait on the K1/K0 operator fork.
- **Precedent.** `LANG-ELAB-NATIVE-STACK-DEPTH` closed the class for
  elaborator term walkers. It did not reach the parser.

## Ruled shape (Architect `evt_66dcdzgfvj8y0`)

Shape A: the cross-level re-entry `parse_atom_expr_base` -> `parse_expr`
moves onto a heap stack for the seven parenthesis-opened forms the ruling
lists. The dependent-binder lookahead keeps its tree. The bound is 65536
levels, E0001, with a message naming the bound. The six landed
worker-overflow rows change source from nested `Suc` to nested record, as
the ruling sets out.

## Acceptance

The rows are those in the ruling. In summary:

- **Parity.** Each of the seven forms at depth 40 builds the same tree as the
  recursive parser.
- **AC-1.** Each of the seven forms at 4x its measured threshold (200 or more;
  220 for grouping around a user operator) parses at the default test-thread
  stack with `RUST_MIN_STACK` unset.
- **AC-2.** Restoring the per-level `parse_expr` recursion at the parenthesis
  site reddens the AC-1 rows. Name the row and assertion.
- **Bound.** 65537-deep grouping gives the E0001 on the test thread; 65536 is
  accepted through `ken check` on the worker. Report the deepest grouping whose
  tree drops at the 2 MiB debug test stack.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stops

Hand back if:
- the fix only raises a stack (`RUST_MIN_STACK`, `Builder::stack_size`);
  see the `stated-stacks` skill;
- the fix changes the accepted grammar, `catalog/`, or the kernel;
- a 4x fixture parses but then overflows in a later walk (elaborator,
  kernel). Report that frame and depth; do not repair it here.

Checks: 4 fired: the nine descent functions were read by name at
origin/main; `git diff 9ce798729 origin/main -- parser.rs` is empty, so the
carry's line anchors still hold. 8 fired: "the fixture parses" is also what
a depth below threshold produces, so AC-1 fixes the depth at 4x the measured
threshold and AC-2 requires the restored recursion to redden it.
