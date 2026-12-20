---
id: LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD
title: "kenfmt is exponential in the nesting depth of arrow chains inside same-head spines since f6a57456b: the arrow arm discards built spine Docs and rebuilds them. Restore near-linear formatting cost with layouts unchanged"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_38n83mm9zee3d against LANG-KENFMT-SPINE-BINDER-ARROW-CHAIN f6a57456b: depth 20 (721 bytes) takes 37 s against 70 ms before; token_same_head_spine calls grow 4x per two levels. Steward-framed 2026-12-20."
---

# Arrow-chain arm rebuilds spine Docs

## Objective

`ken fmt` cost stays near-linear in nesting depth on arrow chains inside
same-head spines, as before `f6a57456b`, with every layout unchanged.

## Settled inputs (main `f6a57456b`)

- `crates/ken-elaborator/src/layout.rs` `sub_run_spine_slice`: the
  detection loop builds every run's spine Doc through
  `token_same_head_spine`; the arrow-chain arm then discards those Docs
  and calls `rest()` on the head and each domain, which builds them again.
- Generator (depth d): `t = "Option (Option Int)"`; repeat d:
  `t = "Option (Option (" + t + " → Int)) → Int"`; file
  `fn b (f : <t>) : Int = 0`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** A unit pin counts `token_same_head_spine` calls on the
  generator at d = 4, 8, 12 and asserts growth no faster than linear
  (the adversary measured 36, 64, 92 before the arm). Reverting the fix
  reddens it.
- **AC-2.** Every existing kenfmt layout and fixed-point test passes
  unmodified.

## Stop

If linear cost needs a layout change, stop and hand back the layouts
that would move.
