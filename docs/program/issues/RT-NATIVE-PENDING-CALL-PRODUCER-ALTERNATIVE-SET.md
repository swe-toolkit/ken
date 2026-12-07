---
id: RT-NATIVE-PENDING-CALL-PRODUCER-ALTERNATIVE-SET
title: "Three ordinary source programs (P-copy, the px10 pending-overlap fixture, px11_option_readback) reach R3's ProducerHasAlternativeSet refusal, but it is classed PlannerInvariant and surfaces as N0003 'please report this compiler bug'. Retype it as a Fragment refusal (N0001), update its four pinned rows, and re-anchor the px11 row's stale retirement promise on R3"
status: merged
owner: language
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS]
blocks: [RT-NATIVE-CLOSED-PRODUCER-STATIC-UNSELECTED]
github: null
origin: "Architect AC-0s evt_42jk2aq5vkkhv (section 4 retype ruling), evt_6ft8mdbdkb8xw, evt_36gne7zbdh7mp: admission, set resolution and transport all fail on one edge, so the run objective moves to RT-NATIVE-CLOSED-PRODUCER-STATIC-UNSELECTED and this WP keeps the ruled retype. Steward-filed per COORDINATION section 2."
---

# The R3 refusal is a typed refusal, not a compiler bug

## Objective

A program that reaches R3 gets the typed N0001 refusal the route proof
gives the same shapes, not an N0003 compiler-bug report.

## Settled inputs (main `22bbf8683`; Architect `evt_42jk2aq5vkkhv` §4-5)

- **The mapping.** `selected_pending_calls.rs:212-213` maps
  `RouteLookupFailed | ProducerHasAlternativeSet` to
  `LoweringCause::PlannerInvariant`. The ruling moves only
  `ProducerHasAlternativeSet` to `LoweringCause::Fragment`; the variant,
  the "refused pending call for producer ...: ProducerHasAlternativeSet"
  text and the R3 placement (`:374-386`) are unchanged.
- **The four pins.** `px10_pending_alternative_guard.rs` (its
  `source_cause` assertion), `px11_socket_options.rs:665-686` (its
  `error[N0003]` prefix, and a promise that retires on PX10 Increment B2,
  which landed at `0a5cf58eb` while the row still refuses),
  `rt_native_dynamic_match_nonscalar_arms.rs`
  `buffered_copy_reaches_pending_alternative_refusal` (prefix), and
  `rt_escape_second_resource_native.rs:1239` (`source_cause`; predicted,
  not measured, to keep refusing).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The one mapping arm and the four rows. No planner, lowering, kernel,
surface or spec change.

## Acceptance

- **AC-1.** All four rows still refuse at R3 and now assert N0001 /
  `Fragment`; the px11 row's promise names R3 and
  RT-NATIVE-CLOSED-PRODUCER-STATIC-UNSELECTED as its retirement trigger.
  `RouteLookupFailed` keeps `PlannerInvariant`. A mutation restoring the
  old mapping turns the four rows red; restore it byte-identically.
- **AC-2.** Touched package targets pass by name and Full CI is green on
  the exact candidate.

## Stop conditions

- A row no longer reaches R3 on the landed base.
