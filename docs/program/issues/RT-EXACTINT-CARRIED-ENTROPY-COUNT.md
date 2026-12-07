---
id: RT-EXACTINT-CARRIED-ENTROPY-COUNT
title: "A program that asks for random bytes inside a resource bracket body, after a host response of another family, checks and runs on the interpreter but native-build refuses it with N0003: EntropyRandomBytes's byte count reaches its seat as a carried word, and the seat admits only the specialized phase. Admit the carried exact-Int observation at each exact-Int seat that a native program measurably reaches carried, so those programs build and exec equals run"
status: merged
owner: runtime
size: M
tier: T2
gate: architect
depends_on: [RT-NATIVE-RELAY-IH-RESUME-ENTRY]
blocks: []
github: null
origin: "Architect evt_67dxaec8h3zcf §2 routed the FS then Entropy N0003 gap to the Steward, measure first; Runtime measurement evt_1jmvkfp47nsyv. L1 Linux ABI lane: native and interpreter observations agree for every operation claiming both (docs/program/10-linux-abi-completion.md §6). Steward-filed per COORDINATION section 2."
---

# Carried byte counts reach Entropy natively

## Objective

The FS then Entropy program from RT-NATIVE-RELAY-IH-RESUME-ENTRY builds
natively, and its executable exits 0, as `ken run` does. So does every
program that reaches an exact-Int seat carried, wherever this WP's AC-0
measures one.

## Settled inputs (main `d5a807141`; anchors re-checked at release)

- **The refusal.** `host_effect_seat_contract`
  (`planning/static_transition/effects.rs:590`) gives
  `(EntropyRandomBytes, 0)` and `(ConsoleRead, 1)` the specialized-only
  `exact_int` contract (`:742`), as it does `(ResolveName, 1)` (`:726`) and
  `(FsChangeMode, 1)` (`:777`). The seat claim in
  `lowering/effects.rs:710` refuses a carried word there with
  "needs ExactIntU64, which it cannot observe in CarriedWord".
- **The precedent.** `carried_exact_int` (`:712`) already admits
  `(MappingAcquireFile, 1)`, `(FsSetLength, 1)` (`:788`) and the readiness
  tags, each after a real artifact reached the seat carried. The reader is
  `narrow_carried_int_u64`; `rt_exactint_carried_observe.rs` is the
  control pattern.
- **The witness.** Runtime's FS then Entropy fixture refuses identically
  on `729ae05ba` and on main: N0003 at `Argument(0)` of
  `EntropyRandomBytes`, no artifact, `ken run` exits 0 with empty output
  (`/workspaces/ken/tmp/rt-relay-ih-entry-evidence/measurements/`).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The `Avail` turn of each exact-Int seat AC-0 measures reaching carried,
read through the existing carried decoder; the rows; status lines. A
seat with no carried witness stays specialized-only. Inside
`crates/ken-runtime`'s planner and lowering only. No kernel, surface,
catalog, host or wire change.

## Acceptance

- **AC-0 (D0, then Architect, before code).** On the landed base,
  measure for each specialized-only exact-Int seat (Entropy 0, Console
  read 1, resolver 1, change-mode 1) whether a checked program reaches it
  carried, both inside a bracket body and outside one. Rule which seats
  turn, and the out-of-range carried count's lane.
- **AC-1.** The FS then Entropy row: native exec equals run (0), and an
  out-of-range or zero count takes the same result on both lanes. The
  RESUME-ENTRY typed-refusal sentinel turns into this row in the same
  candidate.
- **AC-2.** One exec-equals-run row per other seat AC-0 turns. Reverting
  each seat's `Avail` turn brings back its N0003, observed; restore
  byte-identically. Each touched package test target passes by name, and
  full-workspace CI is green on the exact candidate.

## Stop conditions

- A seat needs a new decoder, a new host operation shape or a wire change.
- A seat turns without a measured carried reach.
- Exec and run differ on any row.
