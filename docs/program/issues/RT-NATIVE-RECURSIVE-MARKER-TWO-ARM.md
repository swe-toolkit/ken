---
id: RT-NATIVE-RECURSIVE-MARKER-TWO-ARM
title: "A recursive proc whose host_bind continuation matches the answer and recurses from two arms refuses native-build with N0003 'recursive invocation occurrence marker was consumed twice'. Let each arm's recursive invocation consume its own marker, so m5 and f17 build with exec = run"
status: active
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY]
blocks: [RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE, LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect SELF-RECURSIVE AC-0 (evt_7w7hhbcefn17z) section 4: the two-arm N0003 is its own WP, sequenced before layer A because per-arm continuation duplication may reach the same guard. Steward recut evt_1napc70dcdwaw."
---

# Two recursive arms each consume their own marker

## Objective

`m5` and `f17` native-build and run with the interpreter's observations.

## Settled inputs (main `82739fc79`; anchors re-checked at release)

- **The refusal.** `OrientedSubcontinuationPlanV1: recursive invocation
  occurrence marker was consumed twice`, guarded at
  `lowering/mod.rs:13074-13082` on the compiler-wide
  `consumed_recursive_call_templates` set keyed `(defining_unit,
  call_template_id)`.
- **Rows.** Repro `/workspaces/ken/.scratch/folded/m5_thaw_two_sites.ken`;
  `readAt` twins f17-f19 refuse; one-arm twins m6 and f20 and the
  `host_pure` twin m4 build with exec = run. Identical under base and the
  SELF-RECURSIVE arm (Architect, measured).

## Acceptance

- **AC-0 (D0, Architect).** Rule why the two arms share one key, the
  minimal change, and which owner's code it touches.
- **AC-1.** m5 and f17 build with exec = run; m4, m6 and f20 keep
  parity. A mutation reverting the change returns m5 to the N0003 line;
  restore it byte-identically.
- **AC-2.** The host_bind corpus identity sweep shows every base-building
  program's artifacts unchanged. Touched targets pass by name; Full CI is
  green on the exact candidate.

## Stop conditions

- The change needs a runtime representation change.
