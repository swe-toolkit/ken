---
id: LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM
title: "A native build refuses with E0074 a call that it can settle while it compiles, when the call stands in an arm that is chosen while the program runs"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [APP-KV-SERVICE-RUNS-NATIVELY]
github: null
origin: "foundation-implementer 2026-12-29, evt_6xsd0rf78wrt9 section 4, AC-0 of APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG. Rerun by the Steward 2026-12-29. L1b."
---

# A settled call inside an arm

## Objective

`z_encode.ken` builds natively and equals `ken run`. `kv_service` gets past this
refusal.

## Fixed inputs (compiler of UNION-51)

- **The program:** `encode_body` of `Data.Serialization.JsonMembers` is given two
  constants. Its result is a list of octets that `main` looks at.

| Where the call stands | Native |
|---|---|
| in an arm of a match on the arguments (`z_encode.ken`) | refused, E0074, "target closure is missing required nested_lifted_ih_use metadata for decl:native-program::main" |
| in the same place without the match (`z_outside.ken`) | builds |

- **It stops `kv_service`,** which encodes several bodies in arms.
- **Not known:** which part of `encode_body` or `render` leaves the use of a nested
  result behind in `main`, and which step loses its record.
- Both programs: `/workspaces/ken/tmp/stw-kvlog.3EwM/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Name the step that writes the use into `main`
  without its record. Then the form: the step carries the record, or it does not
  write the use out.
- **AC-1.** `z_encode.ken` and a smaller witness without the JSON packages build and
  equal `ken run`, in both arms.
- **AC-2.** `kv_service` no longer ends in E0074. The handoff names what stops it
  next.
- **AC-3.** The refusal stays for a use whose record is really missing: a unit row.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The record would have to be invented where the step does not know it.

Checks: 9 fired: the two programs differ in the match around the call and in nothing
else.
