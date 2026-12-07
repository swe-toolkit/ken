---
id: RT-NATIVE-NESTED-CONSTRUCTOR-SUBPATTERN
title: "A match arm whose constructor has several binders, with a nested constructor sub-pattern in one binder position, checks and runs on the interpreter but refuses native-build in erasure with E0079 match_branch_arity_mismatch (\"ReceivedDatagram missing binder 3 of 4\"); the same program written as successive one-level matches builds. Lower nested constructor sub-patterns inside multi-binder arms natively, so both spellings build and exec equals run"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect PX12-NATIVE-REARM-NONBLOCKING-PARITY AC-0 evt_12gsqf4axqjqa point 6: MEASURED generic refusal, reproduced on a blocking twin of px11_datagram_receipt; filed as its own node at the Architect's request. Native lowering must not depend on how a client spells a pattern. Steward-filed per COORDINATION section 2."
---

# Nested constructor sub-patterns lower natively

## Objective

A match arm such as
`Nonblocking.Completed (DatagramReceipt.ReceivedDatagram span _
DatagramFit.WholeDatagram (Some _))` native-builds, and its exec equals
`ken run`. Native admission does not depend on whether a client nests a
constructor sub-pattern or splits it into successive one-level matches.

## Settled inputs (main `b3b298915`; anchors re-checked at release)

- **The refusal.** `peel_match_branch_method`
  (`crates/ken-elaborator/src/erasure.rs:7801`) expects one `Lambda` per
  constructor binder, and raises `match_branch_arity_mismatch` when the
  branch method has fewer. The same reason code is raised from
  `checked_match_uses_computational_recursive_hypothesis` (`:7830`).
- **The measurement.** The Architect measured this in the REARM D0 on
  8ae73c5c1:
  - `px12_nonblocking_datagram.ken` (`:105`) refuses with E0079
    `match_branch_arity_mismatch` "ReceivedDatagram missing binder 3 of 4"
    (243 s);
  - a blocking twin of `px11_datagram_receipt.ken` with the same nested
    pattern refuses identically (54 s);
  - the unchanged `px11_datagram_receipt.ken` builds rc 0 (67 s).
- **The workaround in flight.** REARM-NONBLOCKING Inc 2 uses a one-level
  twin fixture for its native datagram row. This WP's row is the nested
  spelling of that fixture.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Erasure lowering of nested constructor sub-patterns in multi-binder arms,
a minimal row pair, and the nested datagram row. There is no kernel,
surface or spec change, and the interpreter is unchanged.

## Acceptance

- **AC-0 (D0, Architect, before code).** On the landed base, reduce the
  refusal to a minimal source with no host effects. Rule:
  - what the checked core delivers for the nested arm (a nested `Elim` in
    the method body, fewer `Lambda`s, or a let-bound projection) and why
    the peel sees fewer binders;
  - the extension, keyed on checked structure rather than surface
    spelling, and which malformed shapes must keep refusing;
  - the consumer census, including the second raise site at `:7830`.
- **AC-1.** The minimal row and the nested blocking datagram twin build,
  with exec equal to run. Each base twin refuses with
  `match_branch_arity_mismatch`. A mutation that reverts the extension
  makes both refuse again; it is restored byte-identically.
- **AC-2.** The existing erasure unit rows and `px11_datagram_receipt`
  pass by name. A genuinely malformed branch (a method with too few
  binders and no nested pattern) still refuses on the same reason code.
- **AC-3.** Each touched package test target passes on the exact candidate
  by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The fix needs a kernel, surface or elaborator checking change rather
  than an erasure change.
- AC-0 finds that the checked core loses information the native lane
  needs, so the nested arm cannot be lowered without re-elaboration.
