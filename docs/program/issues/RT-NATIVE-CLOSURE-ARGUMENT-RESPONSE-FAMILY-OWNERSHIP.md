---
id: RT-NATIVE-CLOSURE-ARGUMENT-RESPONSE-FAMILY-OWNERSHIP
title: "Re-issue the response plan families of a declaration replaced by closure-argument specializations once per specialization, so line_service and supervisor no longer refuse there"
status: draft
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP]
blocks: [RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP]
github: null
origin: "Architect ruling evt_3vhr0r39fw5m (PLAN-OWNERSHIP P0 STOP upheld, recut slice 2). Steward, 2026-12-11."
---

# Closure-argument specializations own the response families

## Objective

The response plan families keyed on a replaced owner O are issued per
replacing specialization S, so `line_service` and `supervisor` refuse
next only in the aggregate families.

## Settled inputs (re-check on slice 1 landed)

- Slice 1 lands the enumerator `closure_argument_replacements(O)`, the
  owner `ContinuationEmissionOwner::ClosureArgument(S)` for both scopes,
  and the validator law (Architect `evt_3vhr0r39fw5m`).
- P0 (`evt_5mg9eqexc8e9j`) counted excluded-owner records in
  `static_response_continuations` (1 line_service, 3 supervisor) and
  `bracket_rows` (1, 1).

## Deliverable

Both families read only the enumerator and re-issue each record owned by
an excluded O once per S, owner `ClosureArgument(S)`, O as provenance.
Copies are per S, never shared. No cast to
`Predeclared(closure_argument_function(S))`.

## Acceptance

- **AC-1.** A unit-level pin per family proves the re-issue per S;
  reverting it reddens the pin. Both sentinels keep the LSCA text, now
  raised only from an aggregate family.
- **AC-2.** Touched targets pass by name; LSCA refusal rows keep their
  texts. Full CI green.

## Stop conditions

- A family needs facts that are not per S, or a durable plan byte change.
- The re-issue needs a second owner type.

Checks: 6 fired: the family populations are P0's measured counts at
`d964dc3f8`, not inferred.
