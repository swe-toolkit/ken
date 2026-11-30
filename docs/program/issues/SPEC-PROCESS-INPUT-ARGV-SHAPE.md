---
id: SPEC-PROCESS-INPUT-ARGV-SHAPE
title: "The spec gives main a ProcessInput but never says how the launch arguments map into its argument list, and the two lanes disagree: a native artifact receives raw argv including argv[0], while ken run f.ken -- a supplies only the post-separator list [a]. The same program reads different arguments by lane. Rule one convention, state it in the spec with a conformance row, and bring the divergent lane to it"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Spec Leader evt_33z5kxy384fax on the Architect's G0 measurement evt_773gmfx4vmmab (re-measured evt_1r4k1r197qv1m): \"If a single convention is wanted, the next move is for Steward to frame a separate spec clarification and conformance row before any repair.\" Operator 2026-11-27: L1b handles every Linux ABI campaign node that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# One argument convention for ProcessInput on both lanes

## Objective

A Ken program's `main` receives the same `ProcessInput` argument list for
the same launch on both lanes. Spec 33 states how a launch's arguments map
into that list, including whether the program name is its first element,
and a conformance row pins it. The lane that disagrees with the ruled
convention is repaired; the other lane's behaviour does not change.

## Settled inputs (main `91b0a7504`; anchors re-checked at release)

- **The contract is silent.** Spec 33 gives the entry point
  `proc main (input : ProcessInput) ...` (`33-declarations.md:245`) and
  defines no argument convention. Spec 38's `argv[0]` clause is about a
  child's `spawn_plan`, not the program's own input. The `ken run`
  grammar `[-- <args>...]` (`70-diagnostic-codes.md:167`) does not say how
  the tokens map into `ProcessInput` (Spec Leader `evt_33z5kxy384fax`).
- **The lanes differ, measured.** `ken run` passes only the tokens after
  `--` (`ken-cli/src/main.rs:504-515`, built by `process_input_value` at
  `lib.rs:614`). The native entry passes the raw argv including argv[0]
  (`ken-runtime/src/native_process_entrypoint.rs`, its argv destructuring
  near `:500-520`). Architect `evt_773gmfx4vmmab`, `evt_1r4k1r197qv1m`.
- **Neither lane is nonconforming today**, so this is a contract choice
  first and a repair second.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 33's argument convention, one conformance seed row under
`conformance/surface/ffi-io/`, the repair on the divergent lane, and its
tests. No change to the environment or cwd fields, to `spawn_plan`'s
child argv, or to any trust boundary.

## Acceptance

- **AC-0 (Architect with the Spec Leader, before spec text).** Rule:
  - the convention: whether the first element is the program name, and if
    so what `ken run` supplies for it (the source path as given, or another
    stated value);
  - which lane changes, and where its repair sits. A repair to native
    lowering goes to L1; the entry starter, `ken run` and the spec stay
    here;
  - the consumer census: every test, seed, fixture and library page that
    reads `ProcessInput` arguments by position, swept across `crates/`,
    `conformance/`, `spec/` and `library/`.
- **AC-1.** Spec 33 states the convention by the shape of the list. CV
  adds a seed row that launches one program with two arguments and checks
  the list's length and each element.
- **AC-2, both lanes.** One fixture, run by `ken run f.ken -- a b` and as a
  native artifact invoked with `a b`, prints the same argument list on
  both lanes. On the base it differs; on the candidate it matches.
- **AC-3, mutation.** Revert the repair: the AC-2 row reddens on the
  repaired lane only. Restore byte-identically.
- **AC-4.** Every touched target passes on the exact candidate by name
  (COORDINATION §12), and full-workspace CI is green.

## Stop conditions

- The ruled convention needs a change to the environment or cwd fields,
  to `ProcessInput`'s constructor, or to the trusted base.
- The census finds a consumer that relies on the divergence and cannot
  move in this candidate.
- The repair falls in native lowering: report it for an L1 node rather
  than editing lowering here.

Checks: 4 fired. I read spec 33's entry point, the `ken run` separator
handling at `main.rs:504`, and the native entry's argv destructuring on
`91b0a7504`; no spec text fixes the mapping. 8 fired. AC-2 runs one launch
on both lanes, so a repair that only edits the spec, or moves both lanes,
does not pass AC-3's single-lane reddening.
