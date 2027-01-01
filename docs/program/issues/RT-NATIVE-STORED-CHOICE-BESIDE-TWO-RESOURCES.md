---
id: RT-NATIVE-STORED-CHOICE-BESIDE-TWO-RESOURCES
title: "A program that opens two resources in sequence and then stores a choice between actions is refused natively as a compiler bug; the same program that performs the choice builds"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED]
blocks: []
github: null
origin: "Architect 2027-01-01, evt_768ta9rvkdnnh, found in the review of RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED. Steward-framed the same day. L1b."
---

# A stored choice does not stop the build of what is performed

## Objective

A program that stores an action which it never performs builds natively whenever it
builds without that action.

## Fixed inputs

| Program | What it does | Native |
|---|---|---|
| `w_two` | opens two buffers in sequence | builds, right |
| `w_two_ch` | the same, then performs a choice with a buffer in one arm | builds, right |
| `w_two_sch` | the same, then only stores that choice in a list | refused, N0003 |

- **The text:** "please report this compiler bug: one response Vis selects a
  constructor with more than one host response occurrence"
  (`planning/static_transition/responses.rs`). It is the same with and without the
  rule of `RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED`.
- **The cause is not known.** `RT-RESPONSE-DESCENT-NESTED-COMPLETENESS` has the
  same message and is merged.
- **Programs:** `/workspaces/ken/.scratch/arch-early/p/`; `five.sh NAME` in the
  folder above builds them and compares them with `ken run`. Copy them first.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `w_two_sch` builds and equals `ken run` with no and with one operand.
  So do its twins with the choice stored in a record field and in a `let`.
- **AC-2.** The stored arm is performed in no run: a twin whose arm writes a line
  prints nothing of it.
- **AC-3.** A Vis that really selects two occurrences for one performed answer is
  refused as before, with its unit row.
- **Mutation.** The change switched off turns AC-1 red. CI is green.

## Stop

- The occurrences of a stored and of a performed step cannot be told apart where
  the check stands: ask the Architect before code.

Checks: 9 fired: the sequence alone and the performed choice are the two controls.
6 fired: three programs of the Architect; I did not run them again.
