---
id: LANG-MODULE-TEMPORAL-NESTING-DEPTH
title: "A source with 32 nested modules aborts in expand_scope (about 59 KiB of stack per level), and a not chain aborts at depth 6655 in TemporalExpr::clone. Make both walks iterate"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Findings from LANG-RESOLVE-ELAB-NESTING-DEPTH AC-0 (evt_2ybkbbenbvfzw), routed out of scope to the Steward by the Architect (evt_5vfnbkqrqk125). L1b language. Steward-framed 2026-12-17."
---

# Nested modules and long not chains load, never abort

## Objective

On the default test thread (2 MiB, `RUST_MIN_STACK` unset), a source with
nested `module` blocks at depth 4096 and a `not` chain at depth 65536 each
loads or returns its ordinary diagnostic, and never aborts.

## Settled inputs

- **Module.** Nested `module` aborts at depth 32 in `expand_scope`
  (modules.rs:6103), about 59 KiB of stack per level. Depth 32 is within
  reach of ordinary code.
- **Not chain.** A `not` chain aborts at 6655 in `TemporalExpr::clone`.
- Both walks are outside the kernel and outside the K1/K0 fork.

## Acceptance

- **AC-1.** A nested-module row at 4096 and a `not`-chain row at 65536 on
  the default thread; each completes, and each is red at `7edb15065` with a
  named stack overflow.
- **AC-2.** Restoring each recursion reddens its row. Name each row and
  assertion.
- **AC-3.** Every repository read a new test performs has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stops

Hand back if the fix raises a stack or adds a depth bound (see
`stated-stacks`), if a reached walk is in the kernel, or if the overflow
moves to a walk other than these two (report its name instead of widening).

Checks: 6 fired: the two sites are taken from the AC-0 backtraces, not
inferred. 9 fired: rows pin `RUST_MIN_STACK` unset.
