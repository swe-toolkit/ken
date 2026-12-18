---
id: LANG-RESOLVE-OR-PATTERN-WILDCARD-BINDING-GROWTH
title: "Nested or-patterns whose alternatives bind a wildcard or literal resolve in quadratic time, and since 83d56e7e7 in quadratic memory: every level re-passes its descendants' \"_\" bindings and holds its composed slot maps until the outermost or-pattern closes"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5881m3755b2ta on LANG-RESOLVE-OR-PATTERN-REMAP-DEPTH (landed 83d56e7e7): the AC-2 row nested_or_pattern_nests binds nothing, so it cannot see map size; the wildcard shape breaks the promise it states. L1b language lane, the same objective. Steward-framed, 2026-12-18."
---

# Nested or-patterns resolve in linear time and memory, wildcards included

## Objective

The promise `LANG-RESOLVE-OR-PATTERN-REMAP-DEPTH` stated at `within_bound`
(`crates/ken-elaborator/src/resolve/depth_tests.rs:103`) holds for every
or-pattern shape, not only the shape whose alternatives bind nothing: a
pattern that nests or-patterns resolves in time and memory linear in its
size.

## Settled inputs

- `merge_or_alternatives` (`crates/ken-elaborator/src/resolve.rs:3082`)
  pushes every `"_"` binding of every alternative into the merged binding
  list (around :3152 and :3165). Each enclosing or-pattern therefore
  re-walks, and adds a map entry for, every wildcard or literal below it.
- Since `83d56e7e7` each level's slot maps are kept in `pending_remaps`
  (:2882, pushed at :2931) and as composed copies until the outermost
  or-pattern closes, so a chain `d` deep holds O(d^2) map entries at once.
- Measured by the Adversary on the debug test binary, resolution only,
  shape `match x { (Suc (Suc ... Zero | Suc _) ... | Suc _) |-> x }`:

  | alternative | d | before 83d56e7e7 | at 83d56e7e7 |
  |---|---|---|---|
  | `\| Suc _` | 2000 | 1.48 s, 23 MB | 1.72 s, 91 MB |
  | `\| Suc _` | 8000 | 28.6 s, 36 MB | 29.0 s, 1018 MB |
  | `\| 7` | 8000 | n/a | 31.1 s, 1013 MB |
  | `\| Zero` | 8000 | 1.88 s, 29 MB | 0.028 s, 29 MB |

  Time is quadratic both before and after; memory became quadratic with the
  change. The `| Zero` row is the landed AC-2 shape and is linear.
- Row harness: `depth_tests.rs` (`pattern(...)`, `nest(...)`, `DEPTH` =
  65536, `within_bound`, `NESTED_OR_BOUND`).

## Deliverable

Resolving a nested or-pattern no longer re-passes descendants' `"_"`
bindings through every level and no longer holds every level's composed
maps at once. The design is the Architect's: for example, carry wildcard
bindings once instead of per level, and free each composed map once its
subtree is applied. Slot numbering and the existing rows stay as they are.

## Acceptance

- **AC-1.** Add the row `nested_or_pattern_wildcard_nests`: the chain above
  with `| Suc _` at `DEPTH`, under `within_bound`. It passes, and restoring
  the per-level `"_"` pass-up turns it red. If 16 s does not separate the
  two with a 4x margin each side, give this row its own bound, measured the
  same way as `NESTED_OR_BOUND`.
- **AC-2.** The same row with a literal alternative (`| 7`) passes.
- **AC-3.** In the handoff, report peak RSS (VmHWM) for the `| Suc _` shape at
  d = 8000, at the base and at the candidate. The candidate must stay
  within 2x of the pre-`83d56e7e7` 36 MB. This is a measured result, not
  a new pin.
- All existing `depth_tests` rows stay green.

## Stop

Stop and return to the Architect if wildcard bindings cannot stop being
passed up without changing the slot each binding receives, or if any
existing row reddens.
