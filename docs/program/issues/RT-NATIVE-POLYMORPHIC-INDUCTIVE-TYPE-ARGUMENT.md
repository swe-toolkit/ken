---
id: RT-NATIVE-POLYMORPHIC-INDUCTIVE-TYPE-ARGUMENT
title: "A main that calls a polymorphic catalog function at an inductive type argument, such as nth at Color, checks and runs, but native-build refuses it with E0075 unsupported body term ind_former; the monomorphic twin builds. Every proved Linux ABI exit program calls a polymorphic list function, so none reaches the native effect planner. Locate the cause and lower the application with exec equal to run"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect LINUX-ABI-EXIT-SUPERVISOR AC-0 evt_7n3p9h5b40eaa §6, MEASURED on 89e15e62f: a main calling nth Color Zero (Cons Color Red (Nil Color)) refuses with E0075 ind_former; a monomorphic count over List Color builds (rc 0, 3 artifacts). The supervisor's AC-3 is a transition sentinel that retires on this repair. Operator: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# Native build of a polymorphic call at an inductive type

## Objective

A Ken program whose `main` applies a polymorphic function to an inductive
type argument, such as `nth Color` or `list_append Color`, builds natively,
and its executable's observable output and exit status equal `ken run`'s.
The monomorphic twin keeps building.

## Settled inputs (main `6674ea6de`; anchors re-checked at release)

- **The minimal pair, measured by the Architect on `89e15e62f`.** A main
  calling `nth Color Zero (Cons Color Red (Nil Color))` from the catalog
  refuses: `error[E0075] unsupported_checked_body_shape`, "unsupported body
  term ind_former", at `main`. A count over `List Color` builds, with rc 0
  and 3 artifacts.
- **Where the refusal comes from.** The checked-core lowering tags an
  inductive-former term `ind_former`
  (`crates/ken-elaborator/src/checked_core.rs:2574`) and reports
  "unsupported body term" (`:805`). The `ind_former` arms at `:4423`,
  `:4502`, `:4819`, `:5155` and `:5313` show where it is admitted elsewhere.
  Which path refuses a type argument in application position is the AC-0
  call.
- **The consumer.** LINUX-ABI-EXIT-SUPERVISOR's AC-3 pins `ken
  native-build` of `examples/supervisor` at a first error starting
  `error[E0075]`. It retires when this lowering lands and becomes the N0001
  claim row. That program also hits a second E0075,
  `body_reference_outside_selected_closure` (`checked_core.rs:749`), a
  `UInt8` reference through `bytes_deceq_eq`. Whether that is the same
  cause is an AC-0 call.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The native lowering change AC-0 rules, the rows below, and the supervisor
sentinel's transition if this change moves its first error. No kernel,
surface or catalog change, and no new host operation.

## Acceptance

- **AC-0 (Architect, before code).** Rules:
  - the refusing path and the cause, measured on the base;
  - the lowering: erase the type argument, or carry it as a runtime
    value, with the reason;
  - whether the closure-lane `UInt8` reference is the same cause, and so in
    scope or carried;
  - the supervisor sentinel's expected first error after this change.
- **AC-1.** Native rows, with exec equal to run, for:
  - `nth` at `Color`;
  - `list_append` at an inductive element type;
  - one polymorphic function applied at two different inductive types in
    one program.
  Each row's base-build twin refuses at E0075; the candidate builds.
- **AC-2.** The monomorphic twin builds unchanged, and the existing native
  rows pass by name. If the supervisor sentinel's first error moves, this
  WP moves the sentinel to the observation AC-0 ruled, in the same commit.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- The repair needs a kernel or surface change, or a change to a checked
  term's public shape.
- A row passes by monomorphizing in the test rather than lowering the
  application.
- Exec and run differ on any row.
- The change collides with L1's PX12-NATIVE-READINESS-PARITY paths in a way
  that one of the two cannot rebase onto.

Checks: 4 fired. I read the Architect's measured minimal pair and the
`ind_former` and E0075 sites in `checked_core.rs` on `6674ea6de`; the frame
does not assume the cause. 3 fired. The only stated consumer of this
refusal is the supervisor sentinel, and AC-2 carries its transition. 8
fired. Each AC-1 row has a base twin that must refuse, so a passing row
cannot be a program that already built.
