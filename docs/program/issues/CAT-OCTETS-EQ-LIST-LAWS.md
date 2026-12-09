---
id: CAT-OCTETS-EQ-LIST-LAWS
title: "Three catalog packages each carry a private copy of the list-level octet-equality law octets_eq_self (RecordLog, Route, and JsonMembers after SPEC-DATA-JSON-BODY-DECODE AC-2). Promote it, with Route's octets_eq_sound if the spec-author pairs them, to Varint's public law roster in spec 73 and migrate the three copies onto it"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [SPEC-DATA-JSON-BODY-DECODE]
blocks: []
github: null
origin: "Architect ruling evt_51kf7bfvs5x71 (thr_1j3gxk9y4e58q): the AC-0 promotion is narrowed out of JSON AC-2 and becomes its own follow-up. Steward-framed."
---

# Public list-level octet equality laws

## Objective

One public `octets_eq_self` (and `octets_eq_sound` if paired) beside
Varint's `octet_eq_self`. RecordLog, Route and JsonMembers use it, and no
package keeps a private copy.

## Settled inputs (main `91a21c3c6`; anchors perishable)

- **Varint today:** `pub theorem octet_eq_self` at
  `catalog/packages/Protocol/Encoding/Varint.ken.md:204`. Spec
  `50-stdlib/73-protocol-encoding.md` states Varint's exact public law
  roster: `octet_eq_self` and `octet_eq_sound`, with no list-level law.
- **Private copies:** `RecordLog.ken.md:270` (`octets_eq_self`) and
  `Route.ken.md:1424` (`octets_eq_self`, with `octets_eq_sound`). The
  third copy lands in JsonMembers with JSON-BODY-DECODE AC-2. The
  Architect's spelling is in `evt_51kf7bfvs5x71`.
- Kernel and TCB delta: zero (Architect).

## Deliverable

1. Spec: add the list-level law(s) to the §73 Varint roster (spec-author,
   CV review).
2. Catalog: export them from Varint. Delete the three private copies and
   point each use at the import.

## Acceptance

- **A1:** `git grep -n 'theorem octets_eq_s'` over `catalog/`, `examples/`,
  `crates/` and `conformance/` finds exactly the Varint definitions.
- **A2:** RecordLog, Route and JsonMembers check, and their existing
  tests are green with no edits to the tests themselves.
- **A3:** the §73 roster and Varint's `pub` exports name the same laws.

## Out of scope

Any other law, any rename of the existing octet-level laws, and any
behaviour change in the three consumers.

## Stop

Hand back if a consumer's copy differs in statement from the promoted law
in a way that needs a proof change beyond replacing the reference.
