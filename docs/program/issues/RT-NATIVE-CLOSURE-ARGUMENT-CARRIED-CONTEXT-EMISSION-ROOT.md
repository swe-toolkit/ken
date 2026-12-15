---
id: RT-NATIVE-CLOSURE-ARGUMENT-CARRIED-CONTEXT-EMISSION-ROOT
title: "Lowering resolves a carried invocation context without the emission root, so a closure-argument specialization's per-S continuation copies bind more than one context. Pass the unit's emission owner, and give a static argument run word an admitted capture identity"
status: closed
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES]
blocks: [RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY]
github: null
origin: "Architect disposition evt_1dbk6e7zg4esb of the VALUE-POSITION-BUILD stop at WIP 9ec8da6e9 (evt_48kvtwtgyzaka, evt_2cjaj3yjxhpkf), thr_5dpxqmh2x42dv. Steward-framed 2026-12-15. Supersedes VALUE-POSITION-BUILD, whose built changes ride on this branch."
---

# Pass the emission root to lowering's carried-context readers

## Objective

supervisor and line_service get past fn69 and pass `close`. r19 still
runs natively. VALUE-POSITION-BUILD's built Changes 1-5 land with this
WP.

## Settled inputs (WIP `9ec8da6e9`)

- **Base.** Stack on VALUE-POSITION-BUILD WIP `9ec8da6e9`: tree
  `5fde58099`, base FIXED-WIDTH `c17c3af95`. At that WIP r19 is 12/12,
  exit 25. Rebase onto the FIXED-WIDTH respin when the respin is routed.
- **Wall 1 (closure.rs:1870, `carried_invocation_context_under`).**
  Both fn69 ownership rows refuse here. The lookup is keyed on the per-S
  continuation copy, which is the emission root. supervisor has 9 per-S
  copies binding contexts 38-46; line_service has 11, binding 4-14. The
  planner already filters by emission root in
  `carried_invocation_context_for_unit` (closure.rs:1843-1846, used at
  closure.rs:1715 and responses.rs:5490). Lowering already holds
  `self.defining_emission_owner`.
- **The ruled change (Architect, verbatim scope).** Add a crate-visible
  `carried_invocation_context_in(reading, continuation_origin,
  recursive_position, worker_body_origin)` that forwards to `_under`.
  Switch all four coordinate-only callers to it:
  - calls.rs:865 and calls.rs:1185 pass `self.defining_emission_owner`;
  - core.rs:17503 passes `self.defining_emission_owner`;
  - bracket_emission.rs:208 passes its own `emission_owner` parameter
    (line 190).
  Then delete the coordinate-only `carried_invocation_context`. The
  more-than-one-context refusal stays as the backstop.
- **Wall 2 (units.rs:80, `admitted_capture_source`, StaticArgumentRun
  arm).** The row `selected_pending_call_is_validated_once_per_closure_argument_specialization`
  reaches it. A static argument run word has no `StaticOriginId`. The
  Architect's direction: the admitted field identity becomes an enum of
  occurrence(`StaticOriginId`) or static-argument-run{argument, word,
  slot}. `validate_admitted_matches_role_sequence` compares the enum
  pairwise, and `Seed` stays refused.
- **Carried from VALUE-POSITION-BUILD.** AC-2b/c/d, the close pass
  (supervisor 9 keys, line_service 22), native parity, and the five
  old-N0001 re-pins, which are already red at `2c24c6ed3`. The census
  results stand: -bracket is a GAP on a measured zero; mod.rs:8941 and
  core.rs:14228 are class (c), reachability unmeasured.

## Acceptance

- **D0 (implementer, before the switch).** For each of the four callers,
  record the owner value that arrives and the candidate and bound-context
  counts before and after the switch. Expect exactly one bound context
  per CA(S) reading.
- **AC-0 (Architect, Wall 2 only).** Against this WP's base, rule the
  exact types of the admitted field identity and of the pairwise check.
  Wall 1 needs no AC-0; implement it first.
- **Census.** Sweep every match on `ContinuationWorkerCaptureSource`
  across the crate, not a list of names. Record each arm as reads,
  repaired, or refuses.
- **AC-1.** Both fn69 rows get past closure.rs:1870 and units.rs:80;
  supervisor and line_service pass `close`. r19 still runs natively and
  matches the reference result.
- **AC-2.** Mutations, each red and then green on restore:
  - set any one caller back to `None`, and the fn69 row returns to the
    closure.rs:1870 text;
  - revert the enum to occurrence-only, and the reaching row returns to
    the units.rs:80 text.
- **Carried items,** owned here if this WP first reaches `close`.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.tsv` row,
  and CI is green.

## Stop conditions

- D0 measures a `None` reading with more than one candidate.
- A Predeclared reading's candidates include CA(S) copies. That would
  change the raw-target answer for the non-CA population.
- A CA reading still binds two contexts after the switch.
- Another wall sits before `close`. Stop and report it, and the carried
  items move on.

## Hard-stop inventory

§1a count 1 (Architect `evt_7xbcfwymjcykg`). Closed under stop 4: Wall 1
built at WIP `326548177`, then supervisor hit a new structural wall before
`close`. Successor: `RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY`.

1. supervisor u2:99 N0002 entity capacity after Wall 1 (1,199
   carrier-transfer seams, ~6.8k instructions apart) — keyed on per-site
   transfer/emission volume; inline-vs-outlined gate unmeasured

Before this WP: §1a count 0. VALUE-POSITION-BUILD closed at 3, with all three on one
predicate: a value held only in S's entry-ABI frame. Wall 2 is that same
predicate, class (c) reached. Wall 1 shares only the premise half, which
the closure.rs doc states: "the coordinate-only form serves lowering,
which emits no closure-argument-rooted unit yet".

Checks: 2 fired: the closure.rs:1870 guard has fan-in from four lowering
callers, and all four are in scope. 3 fired: the census is a sweep of the
variant's match arms, which is how units.rs:80 was first missed. 6 fired:
the population is the two named binaries, so unmeasured (c) rows stay
unmeasured. 8 fired: AC-1 requires `close` and execution, not only the
absence of a refusal.
