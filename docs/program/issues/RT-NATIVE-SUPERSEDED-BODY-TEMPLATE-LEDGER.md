---
id: RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER
title: "After SPECIALIZATION-LOWERING, supervisor refuses at the template ledger: a checked recursive template carried only by a superseded body is not represented by any executable unit. Represent it"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING, RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_6x14nbkagdkqp on CASL WIP 31d2641d1 (runtime report evt_2jze1gcssn6ve, thr_7ck71nt8tgprv): slice (b). Steward-framed, 2026-12-12."
---

# Represent templates carried only by a superseded body

## Objective

`supervisor` passes the template ledger: every checked recursive
template is represented, including one whose only carriers sit in a
superseded body.

## Settled inputs (CASL WIP `31d2641d1`)

- **The wall.** The ledger (`units.rs:1991`) takes its represented set
  from `executable_units()` (`units.rs:1977`). That filters by
  `body_dispositions`, keyed on the body origin alone (D2f/D5a:
  executability is a function of the body alone), with no owner term.
- **Population.** supervisor: 1 of 6 templates. Template 24 has 11
  carriers, all in body 3237, which is superseded. Any copy of that
  body, Predeclared or CA, is dropped by the same key.
- **Not an owner re-key.** The Architect ruled that no emission-owner
  change closes this; it is a ledger-population question.

## Acceptance

- **AC-0 (Architect).** Rule where a checked template carried only by a
  superseded body is represented, before building.
- **AC-1.** supervisor: template 24 is represented, the ledger passes,
  then it builds and runs with the reference result, or its first error
  past the ledger is named with code, site and population.
- **AC-2.** Mutation: drop the new representation. The supervisor row
  goes red at the ledger, and restoring it byte-identically turns it
  green.
- **AC-3.** CI is green.

## Stop conditions

- A kernel, surface, catalog or example change is needed.
- Representing the template needs a new value representation.
- The fix changes `body_dispositions` or executability for any body
  other than a template-only superseded body.

## Re-sequenced behind C4 (Architect AC-0 `evt_s6c3ygbxw7wy`)

The ledger wall stands, but supervisor stops first at C4
(`RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION`). AC-0/D0 is ruled
against C4's installer, and the build base is the PENDING-ADMISSION
respin onto C4.
