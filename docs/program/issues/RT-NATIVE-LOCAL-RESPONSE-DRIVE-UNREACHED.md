---
id: RT-NATIVE-LOCAL-RESPONSE-DRIVE-UNREACHED
title: "No known program reaches the local response drive of the native compiler since a chosen action is performed where it stands. Remove it, with a full CI run as the measurement"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP]
blocks: [RT-MAPPING-DISPATCH-CONTROL-COVERAGE]
github: null
origin: "Architect evt_7451e27rfcfwf section 4; scans of verify-implementer evt_2y5bvm5324jgp. L1b, Verify ring. Steward-framed 2026-12-28."
---

# Remove the local response drive if nothing reaches it

## Objective

The native compiler loses a mechanism that no program uses, or it gets the test
that shows which program needs it.

## Fixed inputs

- `SuppressLocalContinuationDrive` is asked for at two places in
  `lowering/core.rs`: `lower_computational_producer_construct`, and a `Vis` that
  is itself the answer of the function being emitted.
- With RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP's rule on, none of 351 programs
  and none of 686 complete programs among the `ken-cli` fixtures reaches either.
  With the rule off, 64 reach the first place and none reaches the second.
- **Not covered:** programs that a test puts together from strings. CI runs them.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. AC-0, to the Architect before code: what goes (both drive places,
   `bounded_deferred_response_suffix`, its owner question, the enum variant), and
   the refusal that a program would meet there instead.
2. One candidate that removes this code. **Its CI run is the measurement:** no
   scratch run before it.

## Acceptance

- **AC-1.** A program that would have needed the drive meets a named refusal at
  build, never a wrong answer. The handoff shows the arm that gives it.
- **AC-2.** CI is green. If a test is red because its program meets the refusal,
  the drive comes back and that program gets a row that fails when the drive is
  suppressed. The package then ends with that row.

## Stop

- The removal changes the code that is built for a program that builds today.

Checks: 6 fired: "no program" covers 1,037 programs, and the ones made from
strings are named as not covered. 8 fired: with the drive removed, a program that
needs it is refused, so a green run and a needed drive cannot occur together.
