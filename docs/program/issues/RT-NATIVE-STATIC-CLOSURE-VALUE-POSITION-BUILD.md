---
id: RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD
title: "A closure in value position that captures a static capture run is refused with N0001. Make it build: expand the boundary schema slot into its run and let the closure value name its worker"
status: closed
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-CAPTURE, RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect carry evt_2hhsd2dmb3g8r, after the VALUE-POSITION-CAPTURE stop (evt_yd00e3fp3hp8) and fallback ruling (evt_7vvb04jn6qsrj), thr_166bcz201b2gk. Steward-framed, 2026-12-11. Released 2026-12-14 on the FIXED-WIDTH stop ruling evt_2j92bd3ejnv3m (thr_29gezg5z4wr0h): both §6 rows now stop at this refusal, so it blocks the §6 exit."
---

# Build value-position closures over static capture runs

## Objective

The witness that VALUE-POSITION-CAPTURE refuses with N0001 now compiles
and runs natively, and supervisor and line_service get past the same
refusal and pass `close`.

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
- **The §6 wall (FIXED-WIDTH, evt_3y79d6eg068h1).** With the fixed-width
  primitives native, supervisor and line_service both refuse inside
  `define_unit_bodies`, before close, in unit fn69
  (`ClosureArgumentSpecialization`), with N0001 `ClosureArgument: a
  closure capturing a static closure argument is not admitted`. The
  probe attributes it to `Lowering::refuse_unspliced_capturing_worker`
  on a `LexicalClosure` site (closure_origin 4015 on line_service, 3525
  on supervisor). The planner arm with the same text
  (closure_arguments.rs:702) did not fire. The FIXED-WIDTH handoff gives
  the per-row producer and the Ken symbols. Read it first.
- **Base.** Stack on the exact FIXED-WIDTH candidate tip; the rows reach
  this wall only with its primitives.

## Acceptance

- **AC-0 (Architect).** From the FIXED-WIDTH item-3 probe data, rule
  whether r19 and the fn69 sites are one defect, the schema expansion,
  and the representation of the worker identity on the closure value,
  including which aggregate family changes.
- **AC-1.** r19 runs natively and matches the reference result. The N0001
  refusal row from VALUE-POSITION-CAPTURE is removed or flipped to an
  execution row.
- **AC-2.** Mutations:
  - Revert the schema expansion. r19 must fail at the boundary schema.
  - Revert the worker identity. r19 must call the raw body worker and
    fail.
  Each restore must turn it green.
- **AC-1b.** supervisor and line_service get past the fn69 refusal.
- **Carried (verbatim from FIXED-WIDTH, evt_2j92bd3ejnv3m item 4), owned
  here only if this WP first reaches `close`:** AC-2b, AC-2c, AC-2d, the
  close pass (supervisor 9 keys, line_service 22), the native-parity
  rows, and the re-pin of the three static-closure-value-capture pins to
  the measured outcome.
- **AC-3.** CI is green.

## Stop conditions

- Another wall sits before `close` on supervisor or line_service. Stop
  and report it; the carried items ride on the WP that first reaches
  `close`.
- Expanding the schema changes the layout of a closure that has no static
  capture run.
- The worker identity needs a new kernel-visible term or a change to the
  TCB.

## Hard-stop inventory

§1a count 3 (Architect evt_4arqpm925jchd, evt_4y4whvj1hxfa5,
evt_3rv694zwthzk6; all advancing). §1b: lines 1-3 share one predicate,
a value held only in the closure-argument unit S's own entry-ABI frame.

**Recut (Steward, on evt_3rv694zwthzk6).** Completed work stands: AC-0,
the run-word items and evt_4y4whvj1hxfa5 items 1-2. Repair-per-wall is
replaced by one consumer pass at the WIP tip over every consumer of an
S-frame coordinate or claim, starting from the Architect's grep set:
each site is (a) reads `defining_abi_operands` or the S entry run, (b)
reads a lexical environment or the original owner's members, or (c)
refuses (reachability and text recorded). All (b) sites are repaired in
one change, mirroring (a); AC-2 gains one mutation row per repaired
site. The repair form waits on the Architect's ruling after Research.

1. a static capture's run word has no lowering argument form
   (boundary-environment emitter aggregates.rs:4385, continuation
   envelope core.rs:12176) — keyed on a capture word with no source
   occurrence (planner child origin None).
2. the entry-frame membership verifier (closure_arguments.rs:2056)
   resolves a specialization-owned run-word coordinate among the
   original owner's entry members, keyed on a coordinate whose
   `source_owner` is the specialization's own function.
3. continuation operand assembly (core.rs:12676) wraps the
   direct-emission claim's slot as
   `CheckedIhTransportInputDestination::LexicalEnvironment` even when the
   claim is `EntryFrame{ClosureArgument(S)}`, so an S entry-ABI slot is
   read from the de Bruijn-ordered semantic environment — keyed on an
   S-frame claim reaching a DirectEmission consumer inside a
   closure-argument unit.

Checks: 4 fired: `represented_boundary_admissibility` exists at
lowering/aggregates.rs:946 and `closure_argument_worker_overrides` at
closure_arguments.rs:964 on main. The :1374 site and the refusal row are
on the CAPTURE stack only, so this node stays a draft that depends on it.
8 fired: AC-1 requires execution against the reference, not the absence
of N0001.
