---
id: LANG-PARSER-NESTED-EXPR-STACK-DEPTH
title: "The expression parser aborts with a native stack overflow at 49 nested parentheses or a 48-deep Cons literal. Make nested expressions parse at the default test-thread stack, or refuse past a stated bound with a structured error"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Split from LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW AC-0 (Architect disposition evt_5nqtehh0a2r9s item c: the parser site is its own frame, from the Architect's held parser-depth carry). L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16."
---

# Nested expressions parse, never abort

## Objective

A source expression nested well past ordinary depth parses at the default
test-thread stack. It returns a parse tree or a structured parse error. It
never aborts the process.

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

## Order of work

1. Choose the repair shape at the named descent: an explicit stack, a
   shallower descent (for example precedence climbing), or a structured
   depth bound. If the choice changes the grammar or the accepted language,
   stop to the Architect before coding.
2. Implement it and add the AC rows.

## Acceptance

- **AC-1.** With `RUST_MIN_STACK` unset at the default test-thread stack,
  both 196 nested parentheses and a Cons literal nested 192 deep (4x each
  threshold) parse to the same tree as the recursive parser builds at a
  depth it handles. Depth past any stated bound returns a structured parse
  error with a code, not an abort.
- **AC-2.** A mutation that restores the per-level recursion reddens the
  AC-1 row. Name the row and its assertion.
- **AC-3.** Every new test has its `scripts/ci-read-sets.tsv` row. CI is
  green.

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
