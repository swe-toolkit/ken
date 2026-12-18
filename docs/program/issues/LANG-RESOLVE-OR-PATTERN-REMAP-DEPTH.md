---
id: LANG-RESOLVE-OR-PATTERN-REMAP-DEPTH
title: "An or-pattern over a deep subpattern aborts the resolver on the default thread: remap_pattern_occurrence_slots is natively recursive, and nested or-patterns remap their subtree once per level. Make the remap iterate and run once per or-pattern root"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_7vbwgm8xsr9sq on LANG-RESOLVE-ELAB-NESTING-DEPTH 0e2bc88ca: the residual was disclosed by the implementer (evt_mjjn4xs41vms) and QA (evt_7d10904eqexdb) but has no owner. L1b language lane, the same objective. Steward-framed, 2026-12-18."
---

# An or-pattern over a deep subpattern resolves, never aborts

## Objective

The objective of `LANG-RESOLVE-ELAB-NESTING-DEPTH` also holds for
or-patterns: the resolver never aborts at depth 65536 on the default test
thread (2 MiB, `RUST_MIN_STACK` unset). A pattern that nests or-patterns
resolves in time linear in its size.

## Settled inputs

- `merge_or_alternatives` (`crates/ken-elaborator/src/resolve.rs:3072`)
  calls `remap_pattern_occurrence_slots` (:3136). The callee recurses
  natively over every alternative's whole subtree (:3157).
- Measured by the Adversary at `0e2bc88ca`:
  - `match x { (Suc (` nested N deep around `Zero`, then `| Zero) |-> x }`
    completes at N = 20000 and overflows at N = 30000.
  - The same chain without `| Zero` (row `constructor_pattern_nests`)
    completes at 65536.
  - Replacing only the remap with a worklist makes N = 65536 complete in
    0.33 s.
- `(Zero | Suc (Zero | Suc ...))` remaps each subtree once per enclosing
  or-pattern. Resolve takes 0.18 s, 0.75 s and 2.5 s at N = 2500, 5000 and
  10000, and overflows at 20000. A worklist alone fixes the stack, not the
  time.
- The row harness is `crates/ken-elaborator/src/resolve/depth_tests.rs`
  (`pattern(...)`, `nest(...)`, `DEPTH`).

## Deliverable

`remap_pattern_occurrence_slots` iterates with no bound, and nested
or-patterns do not remap the same subtree once per level. The design of the
second part is the Architect's, for example composing the remaps and
applying them once at the outermost or-pattern.

## Acceptance

- **AC-1.** Add the row `or_pattern_alternative_nests`: `(Suc (`...`Zero`...`)
  | Zero)` at `DEPTH`. It completes on the default thread and is red with
  the current remap restored.
- **AC-2.** Add the row `nested_or_pattern_nests`: `(Zero | Suc (`... at
  `DEPTH`. Record its time. Then record the time with the per-level remap
  restored and the worklist kept. The harness has no per-row time budget,
  so the row asserts an elapsed-time bound you choose between the two
  measured times, with at least a 4x margin on each side. Restoring the
  per-level remap must turn it red.
- **AC-3.** Slots are unchanged. The existing or-pattern resolve and
  elaboration tests that read `alias_slot` or occurrence slots pass
  unchanged. Name the binaries in the handoff.
- CI green.

## Stop conditions

- The single-pass form changes a slot number that an existing test or a
  downstream consumer (erasure, the match compiler) observes.
- AC-2 needs a change outside `resolve.rs` and its tests.
