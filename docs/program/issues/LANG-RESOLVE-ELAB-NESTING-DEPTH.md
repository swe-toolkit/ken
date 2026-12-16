---
id: LANG-RESOLVE-ELAB-NESTING-DEPTH
title: "Once parsing and drop stop aborting, the resolver aborts at nesting depths from 146 to 1052 and the elaborator from 47 to 214 at the default test-thread stack. Make each named walk iterate, or refuse past a stated bound with a structured error"
status: ready
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-PARSER-ALL-FORMS-HEAP-STACK]
blocks: []
github: null
origin: "Split out of LANG-PARSER-ALL-FORMS-HEAP-STACK by the Architect (evt_7bt1nqxfsmb9m Q1), from the resolve and whole-elaborator rows measured in its AC-0 (evt_5fvdth4b00v62). L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16."
---

# A deeply nested source is checked or refused, never aborted

## Objective

Resolving and elaborating a source never abort on the default test thread
(2 MiB, `RUST_MIN_STACK` unset) for any form at nesting depth ≤ 65536.
Each walk either completes or returns a structured refusal past a stated
bound. A bound refuses only sources that abort today, so it is not a
rejected-source stop.

## Settled inputs (measured at `bb0ba8fc9`, debug, 2 MiB thread)

- **Resolver.** Deepest passing level, tree built on a large thread first:
  record 289; match 227 to 234; let 275; if 513; lambda 642; truncation
  1052; binder domain 154; type application, arrow and truncation 193; pi
  and sigma 148; refinement base 146; constructor, tuple, record and `as`
  patterns 260. Type parentheses and or-patterns pass at 65536. On a
  256 MiB thread the resolver still overflows between 16000 and 65536 for
  match, pi, arrow and record.
- **Elaborator, whole, after parsing well-typed sources.** match 47, if 59,
  arrow or pi parameter type 102, `Suc` 125, let 128, ascription 214.
- **Precedent.** `LANG-ELAB-NATIVE-STACK-DEPTH` (merged) closed the class
  for elaborator term walkers on deep goals, with the C0023 worker. If a
  walk named here is one it covered, say why its guard did not reach it.
- **Held neighbour.** The kernel `Let` substitution and the elaborator's
  let recursion belong to `LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW`, held
  on operator fork K1/K0 (`evt_7c3wvskkp3k47`). This WP does not touch
  them.

## Order of work

1. **AC-0, measurement only, at the ALL-FORMS landing.** For each row
   above, name the recursive function on the overflowing stack from a real
   backtrace and the source property it recurses on. Group rows that share
   a walk. Propose iterate or bound for each walk. The Architect rules
   before any repair.
2. Implement per the ruling.

## Acceptance

- **AC-1.** One row per resolver form and per elaborator form above (except
  the elaborator let row), at 65536 or at the walk's bound, on the default
  thread. Each completes or
  returns the structured refusal, and each is red at the AC-0 base with a
  named stack overflow.
- **AC-2.** Restoring the recursion in each repaired walk reddens its AC-1
  row. Name each row and assertion.
- **AC-3.** Every new test has its `scripts/ci-read-sets.tsv` row. CI is
  green.

## Stops

Hand back if:
- the fix only raises a stack (see the `stated-stacks` skill);
- a named walk is in the kernel, or is the elaborator let recursion held
  under `LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW`;
- the fix rejects a source that elaborates today.

Checks: 4 fired: AC-1 rows need a 65536-deep tree to parse and drop at the
default stack, which is ALL-FORMS' deliverable, so it is the declared
dependency. 6 fired: the population is the resolve and whole-elaborator
rows of evt_5fvdth4b00v62; the let row's elaborator walk is excluded by
name, not by inference.
