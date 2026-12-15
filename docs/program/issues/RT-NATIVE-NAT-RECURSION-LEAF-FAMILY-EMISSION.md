---
id: RT-NATIVE-NAT-RECURSION-LEAF-FAMILY-EMISSION
title: "A Nat-recursive proc that performs a Clock or Entropy operation inside a let checks and runs, but native-build fails with N0003 PlannerInvariant (a planned source join neither emitted nor statically unselected). Before HOSTIO-COPRODUCT it was a typed E0079 refusal. Make the Clock and Entropy rows build with exec equal to run"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NAT-RECURSION-HOSTIO-COPRODUCT]
blocks: []
github: null
origin: "Adversary evt_55n3hbg6kep7t on RT-NATIVE-NAT-RECURSION-HOSTIO-COPRODUCT d3f012055 (typed refusal became a backend invariant failure). Steward-framed, 2026-12-14."
---

# Nat recursion: Clock and Entropy leaves emit

## Objective

The s23 shape from HOSTIO-COPRODUCT, with its Console leaf replaced by
a Clock perform (`let p = wall_now in MkUnit`) or an Entropy perform
(`let p = random_bytes 3 in MkUnit`), native-builds. Its native exec
stdout equals its `ken run` stdout, `b\n`.

## Settled inputs (measured at `d3f012055` by the Adversary)

- **The failure.** `ken native-build` exits 1 with N0003, "function
  left planned source join StaticOriginId(126) neither emitted nor
  statically unselected", from `LoweringCause::PlannerInvariant` at
  `crates/ken-runtime/src/cranelift_backend/lowering/joins.rs:2846`.
  Entropy gives the same failure with StaticOriginId(127). `ken run`
  prints `b`, exit 0.
- **The cause is the landing.** With `erasure.rs` from `d3f012055^`
  swapped in, all three rows (Console, Clock, Entropy) refuse with
  typed E0079 `host_coproduct_shape`. After the landing, Console builds
  and matches; Clock and Entropy fail with N0003.
- **The trigger.** Nat recursion plus a non-Console leaf perform.
  Clock without recursion, Clock under a two-constructor non-recursive
  match, and the HostIO-typed twins (`host_clock`, `host_entropy`) are
  byte-equal to the interpreter.
- **The landing's claim.** The `Leaf` entry built near `erasure.rs:5828`
  and dispatched near `erasure.rs:6180` is claimed to cover the four
  leaf families. The test near `erasure.rs:11854` records a GAP: no
  source program reached a non-Console leaf. These programs do.

Repro program (the Adversary's `clk_zero.ken`):

    program capabilities FS APartial
    import Capability.Console.Text (print_line)
    import Capability.Process.Exit (host_program)
    import Capability.Time.WallClock (wall_now)
    proc cntn (n : Nat) : Unit visits [Clock] = match n {
      Zero ↦ let p = wall_now in MkUnit ;
      Suc m ↦ cntn m }
    proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
      : HostIO APartial ExitCode visits [Console, Clock, Entropy] =
      let u = cntn Zero in host_program APartial (print_line "b")

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The Clock and Entropy leaf rows are emitted, so both programs build
natively and match `ken run`. The Architect's AC-0 names where the
unemitted join comes from and which layer owns the repair.

## Acceptance

- **AC-0.** The Architect names the site that leaves the join planned
  but unemitted, and the repair layer.
- **AC-1.** CLI rows for the Clock and Entropy programs, each at
  `cntn Zero` and `cntn (Suc Zero)`: native-build succeeds and exec
  stdout equals run stdout. The landed Console rows stay green.
- **AC-2.** A restoring mutation that removes the repair reddens the
  Clock and Entropy rows at the N0003 build failure; the Console rows
  stay green.
- **AC-3.** The HOSTIO-COPRODUCT AC-3 suites stay green by exact name,
  and full CI is green on the exact candidate.

## Stop conditions

- The repair needs a planner restructure beyond the leaf path: report
  to the Architect before building.
- A kernel or `trusted_base()` change: an operator question.

Checks: 8 fired: a repair that refuses these programs also removes the
N0003, so AC-1 compares exec bytes with run bytes, not build success
or the absence of N0003.
