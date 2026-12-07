---
id: RT-NATIVE-BRACKET-RESIDUAL-CHILD-ARITY
title: "Inside a resource bracket body, a host response of one family followed by a host operation of another family, with the clock second, builds natively but its executable exits -1 (malformed borrowed process input) where ken run exits 0. The bracket body's continuation decodes its residual child with the wrong arity. Fix residual slot and variant issuance so that exec equals run"
status: closed
owner: runtime
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_42yd6556hf261 §4 (W6) on PX12-NATIVE-READINESS-PARITY checkpoint a4e8aa9dc, MEASURED on main 6674ea6de with no readiness operation. PX12's EXPIRY native exec row waits on this repair. Steward-filed per COORDINATION section 2."
---

# A bracket body's residual decodes with its planned arity

Folded into RT-NATIVE-RELAY-IH-RESUME-ENTRY (Architect `evt_709pma26zmktm`).
Its three planner fixes are parked at `ce9bf8056` and land with that WP.

## Objective

The Architect's b3 program builds natively, and its executable exits 0, as
`ken run` does. So does every bracket body that receives a host response of
one family and then performs a host operation of another.

## Settled inputs (main `698a7d2b7`; anchors re-checked at release)

- **The reproduction, b3, measured on `6674ea6de`.** In
  `withBuffer AFull Unit Unit (7 : Int) (body cap)`, the body does a
  `readFile` of a missing file, then on `Err` a `monotonic_now`, then
  returns `ResourceBodyOk`. Native-build rc 0; exec -1; run 0. The full
  source is in evt_42yd6556hf261 §4.
- **Controls that pass on main.** `readFile` then `readFile` in the same
  body gives 0 = 0. `readFile` then clock at top level, with no bracket,
  gives 0 = 0.
- **The failing check.** `decode_residual_variant_child`
  (`crates/ken-runtime/src/cranelift_backend/lowering/residual.rs:264`,
  called at `:243`). The residual record's field count matches, and its
  Child field is a Constructor, but `child_count == variant.child_arity`
  fails. Fail-closed probes name this site; strace shows the fault after
  the host operation returns and before release.
- **Downstream witness.** PX12-NATIVE-READINESS-PARITY's EXPIRY row builds
  natively with W1-W5 and fails here.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

AC-0 (evt_6f2ccxwnws2qz) rules four fixes, all inside `crates/ken-runtime`'s
planner and lowering, each a closure over the declared structure rather than
a case for one family:

1. Issue each CheckedIhForce Child's variant arity from its declared record
   length. Both decodes stay unchanged.
2. Close the relay arm set over every leaf of the one agreeing Vis dispatch.
3. Dispatch the relay through each leaf's Coproduct injection chain. A fixed
   peel count is refused.
4. Repair the relay resume, after measuring which of AC-0's discriminators
   (a) or (b) holds.

The base is PX12 W1-W5 at `5177699420`, so this WP's diff is the four fixes
alone. Rows and status lines as below. No kernel, surface, catalog, host or
wire change.

## Acceptance

- **AC-0 (Architect, before code).** Rules the cause: why the issued child
  arity differs from the planned one for this shape, and which side, issue
  or decode, is wrong. It also names the sibling shapes the fix must
  cover, swept over the response families a bracket body can mix.
- **AC-1.** b3 native exec equals run (0), and b3e equals run (51), on the
  candidate; b3's twin fails on main. Add AC-0's sibling rows: FS then
  Console, FS then Entropy, Clock then FS, each with its main twin.
- **AC-2.** The two controls and the existing bracket and residual native
  rows pass by name.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- The fix needs a kernel or surface change, or a change to a host
  operation's wire shape.
- A row passes only by skipping the arity check or by weakening it.
- Wall 4's discriminator lands on neither (a) nor (b), or its fix needs a
  change to the K ABI, the residual layout or the Vis wire shape.
- Exec and run differ on any row.

Checks: 4 fired. The decode site and its call are at `residual.rs:264`
and `:243` on `698a7d2b7`. 8 fired. b3 has a main twin measured at -1,
and the two controls separate the bracket and family mix from either
factor alone.
