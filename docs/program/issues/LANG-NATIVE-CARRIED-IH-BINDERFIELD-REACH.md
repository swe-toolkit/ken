---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-REACH
title: "No native run takes a converted BinderField edge: BC's fs-write run returns 10 times through converted sites but executes zero carried pushes, and the px10 rows never write through the alternative writer. Add a fixture that writes through it so a converted edge runs natively with exec = run"
status: closed
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC]
blocks: []
github: null
origin: "Named successor required by Architect BC AC-2 ruling evt_21qnes3qjyez8 (dynamic reach is a separate receipt; zero pushes records the converted pairs as dynamically unmeasured). Relayed by language-leader evt_41gnes8110c7v. Steward-filed per COORDINATION section 2."
---

# Dynamic reach for the converted BinderField edge

## Objective

One native fixture whose run executes the converted edge. At least one
`ken_activation_v1_cstack_push` executes in a Function that holds a
converted `(origin, field)` pair from BC's static T-b table, and the
native stdout, stderr and status equal `ken run` on the same input.

## Settled inputs (on BC's landed base)

- **The mechanism.** BC's BinderField `returns` arm and
  `lower_carried_resume_site`, as landed. This WP does not change them.
- **Why the existing rows do not reach.** Per evt_21qnes3qjyez8, both
  px10 rows plan the alternative writer and never write through it.
  `crates/ken-cli/tests/fixtures/px10_live_child.ken` opens
  `with_stdin ChildPipe` and never writes stdin. The
  `fs-write-at-offset-single` / `rt_write_writable_stage` differential
  returns 10 times through converted sites but executes zero pushes on BC
  WIP `9e4e598e7`.
- **The instrument.** BC's push-counting exact-object/stub relink and its
  static per-site table.

## Deliverable

One fixture under `crates/ken-cli/tests/fixtures/` and its test row.
No change to `crates/ken-runtime` lowering, `carried_recursor.rs`, or any
existing fixture.

## Acceptance

- **AC-1 (reach).** The fixture's native run executes more than zero
  pushes. Each push is attributed by Function to a row of BC's static
  table, and the run matches `ken run` byte for byte, with the same status.
- **AC-2 (mutation).** Revert BC's BinderField arm to the sealed path.
  The row reddens: either the build seals with
  `CarriedLoopBinderFieldSealed`, or the push count drops to zero. Then
  restore it byte for byte.
- **AC-3.** CI green.

## Stop

- A divergence from `ken run` is a stop. Return it verbatim.
- Stop and report to the Architect if no program written against the
  public surface writes through the alternative writer at a host-carried
  key. Do not change the mechanism to force reach.

## Closed without a fixture (Architect `evt_1kgmbe0pbtbrx`)

The stop route fired. No public-surface program both builds natively and
executes a converted pair: P1 (runtime-chosen body) is refused natively
in every spelling, and P2 (recursive body) builds with an empty static
table, 0 relocations and 0 executed pushes. The residual is recorded on
BC. P1's N0003 refusal is filed separately as
`LANG-NATIVE-N0003-FORWARDING-BIND-FROM-CHECKED-PROGRAM`.
