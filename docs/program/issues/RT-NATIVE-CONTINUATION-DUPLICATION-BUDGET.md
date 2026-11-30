---
id: RT-NATIVE-CONTINUATION-DUPLICATION-BUDGET
title: "Native lowering emits the continuation after a carried match once per arm, with no join point, so a body under N enclosing match paths is emitted N times: PX11 Inc2's exchange lowers the bracket body under ComputationalMatch 706 18 times inside one function, and the copies compound with nesting. Share a continuation across carried-match arms as a join point that takes the arm-specific facts in carried form, and duplicate only below a size budget"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: []
blocks: [PX11-NATIVE-DATAGRAM-OPTION-PARITY]
github: null
origin: "Architect shape ruling evt_18xe7x3rjaqj5 (Ruling 4) on RT-NATIVE-AGGREGATE-DATA-NOT-CODE, after AC-0 evt_2ry7fef3x4b9r measured the 18 path copies and research advisory evt_5x0v73wpgth68 (join points). Architect closure ruling evt_3sexdz0zsvhqj on PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc B: the same duplication, keyed on arm count, is Inc B's blocker. L1 Linux ABI program, native parity. Steward-filed per COORDINATION section 2."
---

# A continuation is shared across match arms

## Objective

The continuation after a carried match is emitted once, as a join point
that takes the arm-specific facts in carried form. It is duplicated into
an arm only when the duplicate is below a stated size budget. So the code
for a body under N enclosing match paths does not grow as N copies.

## Settled inputs (Architect AC-0 and shape ruling; anchors re-checked at release)

- **The measurement.** ComputationalMatch 706, the bracket in main's
  `withResource` body, is lowered 18 times inside F = `u2:59` on PX11 Inc2
  WIP `34cc2134f`, all at nesting depth 0. The 18 copies have distinct
  Rust call chains that differ only in the enclosing `lower_carried_match`,
  `lower_carried_constructor_match` and `lower_carried_bool_match` frames.
  Each copy is 53,528 to 54,028 values.
- **The seats.** `lowering/joins.rs`: `lower_carried_match` (`:511`),
  `lower_carried_bool_match` (`:1029`) and
  `lower_carried_constructor_match` (`:1143`) on main.
- **Relation to the sibling.** `RT-NATIVE-AGGREGATE-DATA-NOT-CODE` moves the
  transfers out of each copy. The Architect's arithmetic puts each copy at
  about 16k values afterwards and F at about 290k, under that WP's 400,000
  bound. Duplication still compounds with nesting, which is why this node
  exists.
- **The datagram reproducers (Architect `evt_3sexdz0zsvhqj`).** On PX11
  Inc B WIP `061f255ea`, the continuation after a runtime match whose arms
  yield static values, in a value or scrutinee position, is lowered once
  per arm, and the copies compound over sequential matches. The datagram
  program's two four-arm `select_address` matches take one function past
  2^24 instructions. The key is the arm count, not the arm values:
  `mx_sel44`, whose four arms return the same address, still runs away
  (8,476,459 instructions at 600 s). With the receiver address chosen by
  a runtime match over identical constants, the largest function rises
  one power-of-two bracket per added leaf (none: 131k to 262k; two arms:
  262k to 524k; three nested: 524k to 1M). Replacing both matches with a
  constant, or with a call, stops the growth. Probes and logs:
  `/workspaces/ken/.scratch/arch-geo-out/incb-unroll`.
- **The closure (same ruling).** Once the arms of a value-position match
  disagree in control, the continuation is lowered once, behind a join
  that takes the arm's value as a parameter. A static value that reaches
  the join is carried, not specialized, even when every arm yields the same
  value; equality of arm values is not detected and must not be relied on.
  The predicate is FNSPLIT's: dynamic activation identity must not create
  code identity. The seat is the shared source-machine continuation
  lowering in `crates/ken-runtime/src/cranelift_backend`, the round the
  stream lane also lowers.
- **The second defect behind it.** Every terminating variant then fails
  with `error[N0003]` ObjectEmission/checked_process_object: "Match source
  join StaticOriginId(...) (Match { scrutinee: PrimitiveCall leq_int ...".
  It is not localized.
- **Prior art.** Research `evt_5x0v73wpgth68`: join points (Maurer et al.,
  PLDI 2017) share a continuation across arms, and tail duplication runs
  under a size budget.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The carried-match lowering in `joins.rs`, the source-machine continuation
lowering in `cranelift_backend`, and the continuation each emits per arm.
Out of scope: the transfer seat (the sibling WP), the function partition,
and the FNSPLIT activation-identity closure, which stays as proved.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - which arm-specific static facts, such as the selected constructor or a
    refined type, flow into a shared continuation, and their carried form;
  - the duplication budget and the unit it is measured in;
  - the invariant that keeps ownership and region obligations from
    crossing the join point unannounced;
  - the base: whether this waits on the sibling;
  - where the N0003 Match source join defect sits, and whether it is fixed
    here or carried by a sibling node before Inc B resumes.
- **AC-1, size.** On the exchange's native build, ComputationalMatch 706's
  body is emitted once, or at most as many times as the budget admits, and
  the report gives the count.
- **AC-2, behavior.** Paired rows built and run natively and run in the
  interpreter, through a match whose arms carry different static facts
  into the shared continuation. The rows differ only in the selected arm,
  and the two lanes agree on each.
- **AC-1b, datagram size.** On the datagram reproducers, the arm-count
  series stays in one bracket rather than rising with each leaf, `mx_sel44`
  terminates, and the stream exchange's largest function does not grow.
- **AC-3, mutation.** Force per-arm duplication. AC-1's count returns to the
  per-path figure, and the arm-count series rises again.
- **AC-3b, preservation.** Every existing native row's output is
  byte-identical on the candidate.
- **AC-4.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- A fact the continuation needs cannot be passed in carried form.
- The join point would carry an ownership or region obligation across the
  arm boundary that AC-0 did not rule.
- The repair needs a change to the function partition or the FNSPLIT
  closure.

Checks: 4 fired. I read the three carried-match lowerings on main. 6
fired. AC-0 measured 18 copies of one body in F, which is the population
this node addresses. 8 fired. AC-3 restores per-arm duplication, so AC-1's
count separates a shared continuation from the current lowering.

## Symptom inventory

1. The join-once continuation's call temporaries grew two recursive
   lowering frames in the debug build, by about 2.2 KiB each and 22,368 B
   on the px4b raw-argv path, overflowing the 2 MiB test stack (Architect
   `evt_6wkpd3d7p29x8`). Keyed on: the frame size of functions on the
   lowering recursion path.
2. The join-once sites' second arm-lowering call and owned local join plan
   grew four recursive lowering frames, by 336 to 2,768 B, in the debug
   build (Architect `evt_mpxc7p59dksq`). Keyed on: the frame size of
   functions on the lowering recursion path.
3. Join-once arms routed into the continuation-carrying producer entry with
   an empty stack refuse N0003 "nested computational producer has no
   eliminator" at four sites (Architect `evt_2322etn1b6gj1`). Keyed on: the
   arm route at a changed site.

Entries 1 to 3 share a predicate: join-once is edited into each of ten
recursive sites in place, so each site re-derives its frame size and arm
route. The closure is one shared out-of-line arm-routing seam (Research
`evt_16s6z7c9696jh`, Architect `evt_30bgpnvwss2tb`).
