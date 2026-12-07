---
id: DOC-COMPILER-GUIDE-LIVE-ROUTES
title: "The compiler guide describes report-based native packaging and leads erasure with the generic package route, but ken native-build reaches bound-process packaging and checked-host erasure with a join plan. Trace the routes the commands actually take, with source links for match dispatch and IR, lowering, support and host ownership"
status: ready
owner: doc
size: S
tier: T2
gate: librarian
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-04: compiler architecture review (docs/COMPILER-ARCHITECTURE-REVIEW-REPORT.md, sampled at ff6f0a4ba), \"create WPs for the findings\". Report finding 2. Steward-filed per COORDINATION section 2."
---

# The compiler guide follows the live routes

## Objective

A reader starting from `ken native-build`, or from an annotated `Nat`
match, reaches the implementation each one runs through
`library/guide/compiler/`. They can tell which admission, erasure and
artifact checks that route performs.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- `library/guide/compiler/native-backend.md:11` describes report-based
  packaging (`object_linker_packaging.rs:832`). The command reaches
  bound-process packaging (`:1184`), which takes a `RuntimeProgram`,
  checked entrypoint metadata and a resource profile.
- `artifacts-and-erasure.md:26` leads with the generic package route. The
  command uses checked-host erasure with a join plan.
- Flat versus nested match dispatch is selected at `elab.rs:3881`.

## Scope

The two guide pages, with both native APIs traced by name and source
links for match dispatch and for the ownership of IR, lowering, linked
support and host services. The guide keeps its tested assurance language.
No code change.

## Acceptance

- **AC-1.** Each route claim names its function and links its source on
  the release base. The Librarian checks each link against main.
- **AC-2.** No assurance word moves from tested to proved.
