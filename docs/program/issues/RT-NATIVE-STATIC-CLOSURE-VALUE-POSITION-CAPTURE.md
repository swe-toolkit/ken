---
id: RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-CAPTURE
title: "A capturing closure over a static closure argument that is built in value position fails native-build with an internal N0003 (a product N0001 before LSCA). Splice the static capture run in every LexicalClosure construction site, so the shape builds with exec = run"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT]
blocks: []
github: null
origin: "Adversary evt_b9j13nq92hzt on LSCA r3 d964dc3f8; Architect ruling evt_5vy01tn4r9zxh (separate L1 WP, ahead of the let-RHS duplication candidate; design: extend the splice). Steward L1 runway, 2026-12-11."
---

# Static capture splice at every closure construction site

## Objective

A closure that captures a static closure argument and is constructed in
value position builds natively with exec equal to `ken run`. The
Adversary's shape is a curried argument `\a. \b. go s (add_int a b) k`,
where `\b` captures the static formal `k` through `\a`. Today `ken run`
exits 25. native-build exits 1 with the internal `error[N0003]`
StaticWorkerBinding text: "a Var in value position is a
value-producing position and a static worker binding has no value
representation". Before LSCA the same shape refused with the product
N0001 text.

## Settled inputs (main `d964dc3f8`; anchors perishable)

- The planner admits the closure and plans its worker. The admission
  predicate is `constructs_capturing_worker(unit, static_origin)`, read at
  `lowering/core.rs:14209`.
- The static-worker splice lives only on the `lower_binder` path
  (`core.rs:14187-14227`). It inserts the static run after the dynamic
  captures.
- `lower_expr`'s LexicalClosure arm (`core.rs:18322`) lowers every
  capture as a value. The capture of `k` reaches `value_at`
  (`lowering/mod.rs:5583`), a PlannerInvariant, which raises N0003.
- `RuntimeExpr::LexicalClosure` is also matched at `core.rs` :6189,
  :6738, :16061, :16069, :16097, :17527, :18631 and :19275.

## Deliverable

Factor the capture loop of the `lower_binder` splice into one helper.
That loop covers the static-worker splice and the `static_runs` appended
after the dynamic captures. Both the `lower_binder` path and the
`lower_expr` LexicalClosure arm call the helper, and
`constructs_capturing_worker` stays the only source of the admission
fact. Do not add a planner-side refusal (Architect: it would derive the
binder-versus-value seam a second time).

## Acceptance

- **AC-1.** The Adversary's row, as
  `check_row(<fixture>, 25, None)` in `rt_native_static_closure_argument.rs`,
  builds with exec = run. If the helper call in the `lower_expr` arm is
  reverted, the row returns to the N0003 StaticWorkerBinding text. Restore
  byte-identically.
- **AC-2.** Every LexicalClosure site listed above is classified in the
  handoff. A site that lowers captures as values when
  `constructs_capturing_worker` is true either calls the helper or refuses
  by name with the product N0001 text "a closure capturing a static
  closure argument is not admitted". No site falls through to `value_at`.
- **AC-3.** The LSCA rows and sentinels are unchanged. Touched targets
  pass by name. Full CI is green.

## Stop condition

If the value closure's worker ABI cannot take the spliced static run
without a runtime-representation change, stop and report. The Architect
then re-rules the fallback, a planner refusal.

## Hard stops

§1a count 0 (Architect `evt_5vy01tn4r9zxh`).

Checks: 2 fired: besides the splice, `core.rs` matches
`RuntimeExpr::LexicalClosure` at the eight sites the Architect enumerated
plus the or-pattern arm at :16097, so AC-2 covers nine sites. 4 fired:
the predicate (`core.rs:14209`), the `lower_expr` arm (`:18322`) and the
N0001 text (`closure_arguments.rs:349`) exist at `d964dc3f8`.
