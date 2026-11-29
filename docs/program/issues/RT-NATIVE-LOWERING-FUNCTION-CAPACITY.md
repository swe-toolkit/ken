---
id: RT-NATIVE-LOWERING-FUNCTION-CAPACITY
title: "Native lowering has no capacity guard before Cranelift's per-function entity limits: Cranelift packs instruction and block indices into 24-bit fields, so a lowered function with 2^24 - 1 or more entities reaches a dependency debug_assert (cranelift-codegen 0.113.1 dfg.rs:681) instead of a typed refusal, and in a build without debug assertions the index is encoded unchecked. Refuse such a program at build time with the existing typed LoweringCause::Capacity, with a margin below the limit"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_nrx5rmsxed8x on the PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc B build-phase stop: the datagram exchange fixture's native build panicked at dfg.rs:681 after 1121 s; \"Steward: please file this as its own node, outside Inc B ... fail-closed hardening that applies to every program. Inc B neither owns it nor waits on it.\" Steward-filed per COORDINATION section 2."
---

# Refuse a lowered function that would pass Cranelift's entity limits

## Objective

A native build whose lowering would put 2^24 - 1 or more instructions,
values or blocks into one Cranelift function fails with a typed
`LoweringCause::Capacity` refusal that names the function, with no panic,
no artifact, and the same behaviour with and without debug assertions.
A program each of whose lowered functions stays below 2^23 instructions,
values and blocks lowers exactly as before. A function reaching 2^23
refuses with the same typed cause, including one that would have stayed
below Cranelift's limit: that interval is the guard's margin, not a
regression. A guard checked at seams cannot know how much code follows a
seam, so the margin is what turns a debug panic into a refusal.

## Settled inputs (main `6f8eb5e55`; anchors re-checked at release)

- **The failure.** On Inc B WIP `061f255ea`, `px11_datagram_exchange.ken`
  native-builds for 1121 s and exits 101 with `16777215 does not fit into
  24 bits` at `cranelift-codegen-0.113.1/src/ir/dfg.rs:681`, the
  `debug_assert` in `encode_narrow_field` (Architect `evt_nrx5rmsxed8x`).
- **The cause exists as a type.** `LoweringCause`
  (`cranelift_backend/surface.rs:197`) has a `Capacity` arm, used today
  for literal, record-offset and context-position exhaustion (for example
  `lowering/mod.rs:5745`, `:8163`). No site bounds a function's entity
  counts.
- **Not this node.** Why the datagram program's lowering grows past the
  limit is Inc B's, under the Architect's D0. This node does not shrink
  any lowering; it turns the overflow into a refusal.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The guard in native lowering, its refusal text, and the tests. No change
to lowering output below the limit, to the interpreter, or to spec 38.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - where the guard sits so that it fires before Cranelift encodes an
    out-of-range index (per emitted entity, per block, or a bound checked
    at a cheaper seam), and its cost on normal builds;
  - which counts it bounds and the exact threshold;
  - how a test reaches the guard without a 20-minute build, for example a
    test-only lowered threshold on the same code path. A witness that only
    exercises a separate test path does not count.
- **AC-1.** A program over the (test) threshold refuses with
  `LoweringCause::Capacity` naming the function, with empty stdout and no
  artifact. A program just under it builds and runs.
- **AC-2, mutation.** Remove the guard: the over-threshold row no longer
  refuses by typed cause. Restore byte-identically.
- **AC-2a, seam attribution (Architect `evt_5d5jrtmk94nd`).** R-over
  (64), R-boundary (S, S+1), R-under and R-seam (fixed 64, strict
  same-function and same-kind count below final) stay as they are; a fixed
  75 bound is rejected as an incidental count. Each capacity check names
  its seam (expression-entry, expression-exit, source-machine-step,
  carrier-transfer, define) in a test-support log only, and
  `r_seam_attribution` derives per seam the first new largest count of an
  unbounded build, then requires a build bounded there to refuse at that
  same seam and function with that count. Expression exit and carrier
  transfer must be witnessed. QA mutation outcomes, PREDICTED until
  measured, each restored byte-identically:
  - M1x (both expression exits removed): no expression-exit line, so
    `r_seam_attribution` reddens; R-seam at 64 stays green.
  - M4 (the carrier-transfer check removed): no carrier-transfer line, so
    `r_seam_attribution` reddens.
  - M5 (exit results discarded): a later non-exit check is the last line,
    so the seam assertion reddens.
  - M1 also reddens `r_seam_attribution`; M2 leaves it green and R-boundary's
    S row carries M2; M3 as before.
  Residuals: no closure over other value-recursive emitters or over one
  oversized segment between checks; the root result is a backstop residual;
  a seam that never sets a new maximum on the fixture is not witnessed.
- **AC-3.** Every touched target passes on the exact candidate by name
  (COORDINATION §12). Full-workspace CI is green on the exact candidate.

## Symptom inventory

1. "a fixed low bound attributed the refusal to whichever check first
   crosses it, so a seam-specific mutation was not discriminated. Keyed on
   emission layout (the order in which checks first cross a bound)."

## Stop conditions

- The guard needs a Cranelift upgrade, a fork, or a vendored patch.
- A normal-build cost the Architect judges material.
- Any change to an existing program's lowered output below 2^23.

Checks: 2 fired. I listed `LoweringCause::Capacity` sites on `6f8eb5e55`
(lowering, aggregates, calls, core, effects, joins); each bounds a value
or offset, and none bounds a function's entity count. 8 fired. The
over-threshold row separates a typed refusal from a panic, and the
just-under row separates a guard from a blanket refusal.
