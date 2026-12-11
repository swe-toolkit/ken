---
id: APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL
title: "readRange builds a unary Nat as long as the requested range before its second read, so its memory grows by about 470 bytes per octet of range, not by buffer size, and a range of roughly 5x10^7 octets ends the process instead of returning a ReadRange result. Bound the loop without materializing the range length"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-SYSTEM-IO-READ-RANGE-BEYOND-BUFFER, APP-SYSTEM-IO-WRITE-BYTES-AT]
blocks: []
github: null
origin: "Adversary report evt_1e8d8ebzwrdf3 on 78305362d (F1 measured, F2 and F3 folded in). L3b successor to APP-SYSTEM-IO-WRITE-BYTES-AT; Ergo's duplicate-glue queue among non-exit clients is empty. Steward-framed, 2026-12-11."
---

# Bound readRange without materializing the range length

## Objective

`readRange`'s memory depends on its buffer, not on the length of the
range it reads. A range of any length below the documented ceiling ends
in a `ReadRange*` result, never in process death.

## Settled inputs (main `07b87aff8`; re-check at AC-0)

- **Cause.** `Capability/System/IO.ken.md:412` passes
  `bounded_nat_of_int length` as the loop's fuel, and the law at `:577`
  states the same term. The interpreter is strict, so the
  first call after the first read builds `length` `Suc` cells
  (`Data/Numeric/Nat/Arithmetic.ken.md:347`, through `add` and `mul`).
  Before READ-RANGE the fuel was bounded by the buffer.
- **Measured (Adversary, debug `ken`).** The bridge alone: N=2^20 takes
  34 s and 495 MB; N=10^7 takes 334 s and 4408 MB. `readRange` with a
  64 KiB buffer and a step that keeps nothing: 1 MiB takes 86 s and
  632 MB; 4 MiB takes 227 s and 1976 MB. That is about 470 B per octet,
  and the bridge accounts for nearly all of it.
- **Population.** `bounded_nat_of_int` has no consumer outside
  `IO.ken.md` (`:412`, `:577`). `readRange` clients are `kv_service`
  (`read_log`) and `tree_mirror` (`copy_small`, under 4096 octets).
  The pin file is `crates/ken-cli/tests/cat_system_io_read_range.rs`
  with fixture `read_range_window.ken`.
- **The doc claim does not hold.** `IO.ken.md:342-356` says the bound
  "does not depend on the buffer" and that `ReadRangeShort` is reachable
  only on a broken count premise or at 10^16. `Arithmetic.ken.md:339`
  and `IO.ken.md:350` say "claimed and measured" to 10^16. The only pin
  (`cat_system_io_read_range.rs:190`) measures at 65.

## AC-0 (Architect, read-only)

1. Name the bound's shape: it must cover at least 10^16 reads, and the
   live structure it builds must not grow with `length` beyond
   O(log length). Nested decimal fuel is one candidate. Say whether
   `bounded_nat_of_int` stays, changes, or is retired.
2. Name the termination statement that replaces the `Nat` half, and
   restate what stays claimed rather than proved, in the vocabulary the
   code delivers.

## Deliverable

1. `readRange` bounded per AC-0. The result type, the step contract and
   every existing law keep their meaning; the law at `:577` restates the
   new bound.
2. The `IO.ken.md` and `Arithmetic.ken.md` claim text matches what is
   measured and what is claimed (Adversary F2).
3. The stale comment at `kv_service.ken:601-602` (the buffer no longer
   decides a short result; `log_capacity` is fixed) says what the code
   does (F3).

## Acceptance

- **AC-1.** A new row in `cat_system_io_read_range.rs`: a 16-octet
  buffer, a 65-octet file, and a length of 10^12 return
  `ReadRangeEof` with the 65 octets within the row's normal timeout. On
  base the row does not finish (it builds 10^12 cells); record that red
  on base before the fix.
- **AC-2.** Every existing row in `cat_system_io_read_range.rs`,
  `cat_kv_service_memory.rs`, `cat_linux_abi_exit_tree_mirror.rs` and
  `cat_linux_abi_exit_tree_verify.rs` stays green with its assertions
  unedited, except the bound-edge row (`:190`) where AC-0's new shape
  changes the spare-read arithmetic. Edit that row only to the ruled
  shape, and name the change.
- **AC-3.** Mutation: let the new bound run out after one read. The
  65-read one-octet row turns red with `ReadRangeShort`. Restore it.

## Stop conditions

- AC-0 finds no bound that terminates by structure and stays
  sublinear in `length`. Stop and report the obligation that fails.
- The fix needs a kernel or prelude change. Stop and report it.

## Out of scope

`kv_service` restart time. The Adversary measured 1362 s to serve after
replaying a 64 KiB log on the debug interpreter. That cost is in replay,
not in `readRange`, and it is a separate node.

Checks: 3 fired: grepped `bounded_nat_of_int` and `readRange` across
catalog/, examples/, library/, conformance/ and crates/*/tests; two
bridge sites in IO.ken.md, two clients, one pin file. 8 fired: a 10^12
range over a 65-octet file does not finish on base and returns
`ReadRangeEof` after the fix, so the row tells the two apart.
