---
id: RT-NATIVE-RELAY-IH-RESUME-ENTRY
title: "Inside a resource bracket body, a host response of one family followed by a host operation of another selects its relay candidate by an any-seat match, so b3, b3e and PX12's EXPIRY fixture build natively but exec differs from run. Select candidate rows by the shared complete-seat-plan predicate in both returned-Vis planning and source-seat settlement, so exec equals run on those rows"
status: merged
owner: runtime
size: M
tier: T2
gate: architect
depends_on: [PX12-NATIVE-READINESS-PARITY]
blocks: []
github: null
origin: "Architect W6 stop 4.1 disposition evt_709pma26zmktm, re-cutting RT-NATIVE-BRACKET-RESIDUAL-CHILD-ARITY (AC-0 evt_6f2ccxwnws2qz), folded here. Narrowed by Architect evt_67dxaec8h3zcf (Arm A of evt_vx8m7afx7vme) on Runtime's measurements evt_1jmvkfp47nsyv. Steward-filed per COORDINATION section 2."
---

# Relay candidates need a complete seat plan

## Objective

The Architect's b3 program builds natively and its executable exits 0, as
`ken run` does; b3e exits 51 on both lanes; PX12's EXPIRY fixture's native
exec equals run. The change is the shared complete-seat-plan predicate.

## Settled inputs (main `d5a807141`; checkpoint `729ae05ba`)

- **The predicate is the witnessed change.** A candidate row is a native
  consumer whose planned seat-record count equals
  `usize::from(capability.is_some()) + args.len()` (AC-0 addendum
  `evt_246pkthxtpfgs`). Restoring the any-seat match, shared or
  source-only, turns b3, b3e and EXPIRY red while b5 keeps its outcome
  (MEASURED, `evt_2mk76f8vvr6w4`).
- **The relay Row is not reached.** With the relay Row's K call replaced
  by a planned trap, b3, b3e and EXPIRY keep exec equal to run (M-reach,
  `evt_1jmvkfp47nsyv`). Nothing here is evidence about relay resume.
- **No W6 fix has a witness.** Reverting all of W6, or any one of its
  three fixes, leaves b3, b3e, b5, EXPIRY and FS then Console unchanged.
- **FS then Entropy is not a relay row.** Native-build refuses it on main
  and on the checkpoint with N0003 (EntropyRandomBytes argument 0 needs
  ExactIntU64, which CarriedWord does not provide), before any artifact.
  `ken run` exits 0.

Evidence: `/workspaces/ken/tmp/rt-relay-ih-entry-evidence/measurements/`.
Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The shared predicate, called from `returned_vis.rs` and
`responses/relay_settlement.rs::source_seat_row`, with exactly one
candidate row per source Vis; the rows below; status lines. All of it
stays inside `crates/ken-runtime`'s planner and lowering. No kernel,
surface, catalog, host or Vis wire change.

Parked, not landed here:

- **The three W6 fixes** (Child arity, selected-leaf iteration, checked
  injection peel) stay on carry commit `1bdf96dc1`. A later WP transfers
  them only with a row that separates the tree with each fix from the
  tree without it.
- **The RelayResume and FrameArm entries** (AC-0 `evt_2fjetfjhhswc4`)
  stay parked design. Trigger: a native row whose exec differs from run,
  where M-reach shows the relay Row taken and the trap sits at the
  frame's post-K match.

## Acceptance

- **AC-0.** Ruled: `evt_2fjetfjhhswc4`, addendum `evt_246pkthxtpfgs`,
  narrowed by `evt_67dxaec8h3zcf` §3.
- **AC-1.** b3 exec 0 and run 0; b3e 51 and 51; EXPIRY exec equals run.
  Each has its any-seat twin red.
- **AC-2.**
  - b5, b4, FS then Console (exec 0, run 0, stdout `relay-console`), the
    top-level FS then Clock control, and the existing bracket, residual
    and relay native rows pass by name. W1's same-dispatch and
    duplicate-constructor refusals and
    `relay_handler_leaves_from_distinct_vis_dispatches_refuse` stay green.
  - FS then Entropy is a typed-refusal sentinel: native-build exits
    nonzero with no artifact, the first diagnostic carries N0003 and
    names EntropyRandomBytes, and `ken run` exits 0. Pin nothing else.
    It retires in the WP that makes that argument representable, which
    turns it into an exec-equals-run row or its next measured refusal.
  - Restoring the any-seat match, shared and source-only, turns b3, b3e
    and EXPIRY red and leaves b5 unchanged; restore byte-identically.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- The fix needs a kernel or surface change, or a host wire change.
- A row passes by a fixed peel count, by wrapping the body result by
  tag, or by lowering S outside its placement.
- Exec and run differ on any row, or a row needs a parked W6 fix or entry.
