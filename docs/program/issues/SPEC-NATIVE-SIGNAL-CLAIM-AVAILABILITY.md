---
id: SPEC-NATIVE-SIGNAL-CLAIM-AVAILABILITY
title: "The spec and two conformance cases still require native builds to refuse signal claims, but native programs have supported them since PX12-NATIVE-SIGNAL-CLAIM-PARITY landed. State the supported behaviour in all three"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect finding evt_41wwvyr7716ee on PX12-NATIVE-NONBLOCKING-SOCKET-PARITY, confirming the implementer's report. Serves L1b. Steward-framed 2026-12-22."
---

# Native signal claims are supported

## Objective

The spec and the conformance corpus require what native programs do with a
signal claim. Today a correct backend fails two conformance cases.

## Settled inputs

- `SignalClaimOpen` and `SignalClaimTake` are `NativeTested` on main.
- `spec/30-surface/38-ffi-io.md`, §1.16.7 "Lane and C ABI", still says both
  are `RepresentedUnavailable`, have no native emitters, and refuse with
  `N0001`. Its C ABI table calls both rows `unavailable`.
- `signal-claim-native-refuses-by-typed-cause` in
  `conformance/surface/ffi-io/seed-signal-claim.md` expects that refusal, and
  the file's Residuals say a native artifact never holds a signal claim.
- `signal-claim-c-abi-unavailability` in `seed-readiness-wait.md` expects both
  operations to be unavailable at the C ABI.

## Deliverable

All three places state the landed native behaviour. Each conformance case is
replaced by the positive case it should now be, keeping its control. Sweep
the same two directories for any other sentence that says native programs
refuse signal claims.

## Acceptance

- **AC-1.** Every replaced statement cites the landed code or the native test
  that shows it.
- **AC-2.** The sweep's terms and hits are listed in the handoff.

## Stop conditions

- Landed native behaviour differs from the interpreter's on a signal claim:
  that is a product defect; report it, and do not specify it.

PX12 `eef07b7c4` also edits spec 38, in other sections. Whichever lands
second rebases.
