---
id: SPEC-DATA-BINARY-SUM
title: "The coreutils sum client needs the BSD and System V 16-bit checksums over a chunked stream, and no spec chapter contracts them. Contract both checksums and their block counts, with Completion laws including that chunked summing equals whole-input summing"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: breadth over new laws on completed packages. Spec-lane successor to SPEC-DATA-TEXT-UNEXPAND. Steward-framed, 2026-12-15."
---

# The `sum` checksums

## Objective

Contract the byte operations behind `sum -r` (BSD, the default) and
`sum -s` (System V), with a `Completion laws` list. The client is
`examples/sum`, which reads its input through `readRange` in chunks, so
both checksums are contracted over a carried state. The operations work on
`List UInt8`, as §77 to §81 do. The catalog child goes to Foundation on
landing, and the client goes to Ergo.

## Settled inputs (main `409e473be`)

- `Data.Binary.Checksum` (the `tree_mirror` rolling checksum) is the
  model. Its `checksum_from_append` law is the shape of a chunked law.
  §77 to §81 show how a chunk step carries a state with a stated bound.
- **GNU meaning (measured, coreutils 9.7).** The output is the checksum,
  then the block count, then the file name when one is given.
  - BSD prints a five-digit zero-padded checksum and counts 1024-byte
    blocks, rounded up.
  - System V prints the checksum unpadded and counts 512-byte blocks,
    rounded up.

  | Input | `sum -r` | `sum -s` |
  |---|---|---|
  | empty | `00000 0` | `0 0` |
  | `abc` LF | `08288 1` | `304 1` |
  | `cba` LF | `24671 1` | `304 1` |
  | 256 bytes of `z` | `65505 1` | `31232 1` |
  | 513 bytes of `q` | `00081 1` | `57969 2` |
  | 1025 bytes of `q` | `00049 2` | `50290 3` |

  `sum -s` gives the same value for `abc` LF and `cba` LF, and `sum -r` does
  not: System V is invariant under reordering the bytes, and BSD is not.
- Output formatting and option parsing belong to the client, not to this
  chapter.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (the Architect rules the final list at AC-0)

1. `bsd_sum_chunked` and `sysv_sum_chunked`: a state fed `a` then `b`
   finishes to the checksum of `a ++ b`. The state is bounded: a 16-bit
   value for BSD, and a running total plus a byte count for System V.
2. `bsd_sum_range` and `sysv_sum_range`: each checksum is below 65536.
3. `sysv_sum_permutation`: the System V checksum of a permutation of the
   input equals the checksum of the input.
4. `sum_blocks`: the block count is the least `k` with `k * B` at least the
   byte count, where `B` is 1024 for BSD and 512 for System V.

## Acceptance

- **AC-0 (Architect).** Rules the home: a new chapter (§82) and package,
  or an extension of `Data.Binary.Checksum`. Also rules the names, the
  state shapes that make law 1 hold within its bound, and whether law 3
  is stated over a permutation relation the catalog already has.
- **AC-1.** The chapter states every operation and law by public type,
  and every row above follows from it. The conformance-validator and the
  Architect review it, with a Decision.
- **AC-2.** A seed covering every row above, with 1025 bytes of `q` fed
  whole and split as 1000 then 25. Refused twins:
  - a BSD step that adds before it rotates, which gives 04144 for `abc`
    LF;
  - a System V checksum that reduces modulo 65536 instead of adding the
    carry back in, which gives 50289 for 1025 bytes of `q`.

## Stop

Hand back if law 1 needs a state that grows with the input, or if a row
above cannot be derived without a new primitive byte operation.

Checks: 4 fired: `Data.Binary.Checksum` and `checksum_from_append` exist
on main `409e473be`; every row above was run on GNU coreutils 9.7. 8
fired: the `cba` LF row separates the two algorithms (24671 against
08288 for BSD, 304 for both under System V), so a seed that confuses them
fails on it. The block rows separate 512-byte and 1024-byte counts (513
bytes gives 1 against 2). Both refused twins were computed against a
reference model that reproduces every row.
