---
id: RT-NATIVE-EFFECT-TRACE-KEPT-WITHOUT-OBSERVER
title: "A native program keeps a copy of every host request and answer until it exits, although nobody asked for the record. Keep the record only when an observation was asked for"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "ergo-implementer evt_4ghrnpx3xwtn0, the Stop of APP-COREUTILS-YES. L3b, operator 2026-12-11. Steward-framed and measured for reads 2026-12-26."
---

# No record that nobody reads

## Objective

A native program records its host calls only when `KEN_HOST_OBSERVATION_PATH`
asks for the record. Without it, a program that writes for a day does not grow
by what it wrote.

## Fixed inputs

- `crates/ken-host/src/abi_v1.rs:3463` appends every request and its outcome to
  `context.effect_trace`. The end of the run reads the record only when
  `context.observation` holds a file. `record_resource_settlements` appends too.
- **Writes:** a native `yes` grows by one block for each block it writes. It
  held 404 MB after 5,830 turns, which took 10 seconds.
- **Reads:** `/workspaces/ken/tmp/stw-hostkeep.WDwR/rd.ken` reads blocks of 64
  KiB and drops them. Its peak grows by about 135 KiB for each block: two
  copies. The record is one of them.
- The other copy is not this package's. It is the answer itself, which ADR 0018
  keeps until the program ends: `RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT`.
- `ken run` records only when its caller asks for it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A native row runs one program that writes 64 KiB blocks, for 50
  turns and for 500, without an observation. The peak resident size differs by
  less than 8 MiB. A second row does the same for a program that reads, with a
  bound of one copy for each block.
- **AC-2.** With an observation, the file is the same as before, octet for
  octet, for one program that writes, one that reads, and one that leaves a
  resource to be released at the end.
- **AC-3.** Mutations, each red in a named row: record always; record never;
  leave out the releases at the end of the run. CI is green.
- **AC-4.** If `yes` has landed, its text no longer says that the native program
  grows by what it writes. The handoff gives its new growth for each turn.

## Stop

- Something other than the observation reads the record during a run. Report
  what.

Checks: 2 fired: the appending calls were listed, two in `abi_v1.rs`. 6 fired:
reads and writes were both measured. 8 fired: a program of ten blocks passes
with the defect, so AC-1 compares two lengths.
