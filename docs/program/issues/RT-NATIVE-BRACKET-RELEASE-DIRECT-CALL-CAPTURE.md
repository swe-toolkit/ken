---
id: RT-NATIVE-BRACKET-RELEASE-DIRECT-CALL-CAPTURE
title: "A self-recursive call lowered direct-style inside a bracket body fails the static response planner: the ResourceRelease continuation captures the call's result, whose source is not a closed static coordinate, so phase A is SsaInfeasible. Admit a K capture sourced from a direct-style call result, so b1 builds with exec = run"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect SELF-RECURSIVE AC-0 (evt_7w7hhbcefn17z) sections 3 and 6, layer B. Steward recut evt_1napc70dcdwaw."
---

# A bracket release continuation captures a direct-style call result

## Objective

The b1 fixture (`withBuffer AFull Unit Unit 16 (λbuffer. nest m)`, then a
match on the bracket answer) native-builds and runs with the
interpreter's observations.

## Settled inputs (main `82739fc79`; anchors re-checked at release)

- **The infeasibility.** `install_static_response_context_plan`
  (`responses.rs:3929`) phase A returns `SsaInfeasible { operation:
  ResourceRelease, reason: "a K capture has no closed static source
  coordinate" }`: `exact_capture_source` (`:2418`) admits only
  `ContinuationValueSourceAuthority::Closed`.
- **The predecessor's typed refusal.** SELF-RECURSIVE lands b1 as a typed
  refusal carrying that reason; this WP turns it into a build.
- **Representation.** Captures already travel in K-context frame slots
  (Architect, PREDICTED no runtime change).

## Acceptance

- **AC-0 (D0, Architect).** b1 to exec = run: the new value-source
  authority in `exact_capture_source` and
  `walk_continuation_value_environment`, and which shapes keep refusing.
- **AC-1.** b1 builds with exec = run. A mutation reverting the authority
  returns b1 to the typed refusal.
- **AC-2.** Base-building programs' artifacts unchanged; touched targets
  pass by name; Full CI green.

## Stop conditions

- A runtime representation change is needed.
