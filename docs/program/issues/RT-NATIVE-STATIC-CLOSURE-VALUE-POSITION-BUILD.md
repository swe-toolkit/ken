---
id: RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD
title: "A closure in value position that captures a static capture run is refused with N0001. Make it build: expand the boundary schema slot into its run and let the closure value name its worker"
status: draft
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-CAPTURE]
blocks: []
github: null
origin: "Architect carry evt_2hhsd2dmb3g8r, after the VALUE-POSITION-CAPTURE stop (evt_yd00e3fp3hp8) and fallback ruling (evt_7vvb04jn6qsrj), thr_166bcz201b2gk. Steward-framed, 2026-12-11. Does not block the Linux ABI §6 exit."
---

# Build value-position closures over static capture runs

## Objective

The witness that VALUE-POSITION-CAPTURE refuses with N0001 now compiles
and runs natively.

## Settled inputs

- **The witness.** r19 is the Adversary's curried
  `\a. \b. go s (add_int a b) k`, with exec = run (25).
  VALUE-POSITION-CAPTURE lands it as a refusal row. This WP turns that
  row into an execution row.
- **Obligation 1: schema.** The boundary closure environment schema
  (`represented_boundary_admissibility`, lowering/aggregates.rs:946) has
  one positional slot per source capture origin. It must expand a static
  capture slot into its capture run. The implementer measured 5 slots
  against 11 spliced words at seat 23.
- **Obligation 2: worker identity.** A closure value must name its
  specialization worker, not only its body origin. Then a receiving
  emission whose override table lacks (S0, seat 23) still reaches the
  capturing worker. The override table is built by
  `closure_argument_worker_overrides` (closure_arguments.rs:964 on main).
  The measured miss is at closure_arguments.rs:1374 on the slice-1 tip.
  Today, run's emission would call body 17's raw worker.
- **Why this is a draft.** The refusal row and its lowering arm exist only
  on VALUE-POSITION-CAPTURE, which is still in the ring.

## Acceptance

- **AC-0 (Architect).** Rule the schema expansion and the representation
  of the worker identity on the closure value, including which aggregate
  family changes.
- **AC-1.** r19 runs natively and matches the reference result. The N0001
  refusal row from VALUE-POSITION-CAPTURE is removed or flipped to an
  execution row.
- **AC-2.** Mutations:
  - Revert the schema expansion. r19 must fail at the boundary schema.
  - Revert the worker identity. r19 must call the raw body worker and
    fail.
  Each restore must turn it green.
- **AC-3.** CI is green.

## Stop conditions

- Expanding the schema changes the layout of a closure that has no static
  capture run.
- The worker identity needs a new kernel-visible term or a change to the
  TCB.

Checks: 4 fired: `represented_boundary_admissibility` exists at
lowering/aggregates.rs:946 and `closure_argument_worker_overrides` at
closure_arguments.rs:964 on main. The :1374 site and the refusal row are
on the CAPTURE stack only, so this node stays a draft that depends on it.
8 fired: AC-1 requires execution against the reference, not the absence
of N0001.
