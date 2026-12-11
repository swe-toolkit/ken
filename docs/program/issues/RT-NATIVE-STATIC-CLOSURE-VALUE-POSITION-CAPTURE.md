---
id: RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-CAPTURE
title: "A capturing closure over a static closure argument that is built in value position fails native-build with an internal N0003 (a product N0001 before LSCA). Refuse the shape by name with the product N0001 at every capture-as-value LexicalClosure site (Architect fallback); building it is RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT]
blocks: []
github: null
origin: "Adversary evt_b9j13nq92hzt on LSCA r3 d964dc3f8; Architect ruling evt_5vy01tn4r9zxh (separate L1 WP, ahead of the let-RHS duplication candidate; design: extend the splice). Stop condition met; Architect fallback evt_7vvb04jn6qsrj, Steward direction evt_grp83m9m6nq9. Steward L1 runway, 2026-12-11."
---

# Named refusal at every value-position closure site

## Objective

A closure that captures a static closure argument and is constructed in
value position refuses native-build by name with the product N0001 text
"a closure capturing a static closure argument is not admitted", not the
internal N0003. The Adversary's shape is a curried argument
`\a. \b. go s (add_int a b) k`, where `\b` captures the static formal `k`
through `\a`; `ken run` exits 25. Building the shape with exec equal to
`ken run` is `RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD`.

**Scope amended.** The original splice deliverable (exec = run) hit its
stop condition (`evt_yd00e3fp3hp8`). The Architect ruled the fallback, a
named refusal (`evt_7vvb04jn6qsrj`); this frame now states it.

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

Factor the capture loop of the `lower_binder` splice into one helper,
called from `lower_binder` only. Every LexicalClosure site that would
lower captures as values while `constructs_capturing_worker` is true
refuses with the N0001 text above before lowering. The guard and the
helper both read `constructs_capturing_worker`; it stays the only source
of the admission fact.

## Acceptance

- **AC-1.** The Adversary's row r19, as a `check_row` in
  `rt_native_static_closure_argument.rs`, asserts interpreter exit 25,
  the exact N0001 first-error text, empty stdout and no artifact.
  Deleting the `lower_expr` guard call returns the row to the N0003
  StaticWorkerBinding text. Restore byte-identically.
- **AC-2.** Every LexicalClosure site is classified in the handoff. A
  capture-as-value site is guarded; no site falls through to `value_at`.
- **AC-3.** The LSCA rows and sentinels are unchanged. Touched targets
  pass by name. Full CI is green.

## Hard stops

§1a count 1: the splice stop `evt_yd00e3fp3hp8` (Architect).

Checks: 2 fired: besides the splice, `core.rs` matches
`RuntimeExpr::LexicalClosure` at the eight sites the Architect enumerated
plus the or-pattern arm at :16097, so AC-2 covers nine sites. 4 fired:
the predicate (`core.rs:14209`), the `lower_expr` arm (`:18322`) and the
N0001 text (`closure_arguments.rs:349`) exist at `d964dc3f8`.
