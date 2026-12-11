---
id: APP-SYSTEM-IO-POSITIONED-READ-LOOP
title: "kv_service and tree_mirror each hand-write the same positioned readAt loop over an open file (read, freeze, advance by transfer_count_int, stop at ReadEof or a fuel bound). kv_service derives its fuel by rendering the Int file size as decimal text and parsing it back to Nat. Give Capability.System.IO one package-owned read loop beside writeAll, and migrate both clients onto it"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-SERVICE-WIRE-TEXT-LITERAL]
blocks: []
github: null
origin: "L3b successor to APP-SERVICE-WIRE-TEXT-LITERAL (landed d78faa46f). docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md step 4: which generic code the application still owns, tested against the client pair's system-tool half. Measured on main d78faa46f. Steward-framed, 2026-12-11."
---

# A package-owned positioned read loop

## Objective

A client that reads an open file to its end, or over a known length,
calls one `Capability.System.IO` procedure. It does not write its own
`readAt` recursion or convert a size to a loop bound itself.

## Settled inputs (main `d78faa46f`; re-check at AC-0)

- **kv_service.** `examples/kv_service/kv_service.ken:577-647`:
  `read_fuel` and `decimal_digit` turn the sampled `Int` size into a
  `Nat` bound through `render_decimal` and `charToInt`. `read_chunks`,
  `gather_log` and `read_log` then read 2048-octet windows until
  `ReadEof`.
- **tree_mirror.** `examples/tree_mirror/tree_mirror.ken:728-776`,
  `copy_small`, reads `size - offset` windows until the offset equals
  the size. It treats an early `ReadEof` as an error. Its bound is the
  constant `exclusion_read_budget` (line 81), not the size. Each chunk
  goes to `write_chunk`, which writes it and folds a checksum.
- **The write side already exists.** `writeAll` in
  `catalog/packages/Capability/System/IO.ken.md` owns its loop and
  budget, with checked laws. There is no read counterpart.
- **No `Int` to `Nat` conversion in the catalog.** A grep of `catalog/`
  for a function from `Int` to `Nat` finds none. The loop bound is part
  of AC-0.

## AC-0 (Architect, read-only)

1. Name the interface that both clients use without keeping a private
   loop. A per-chunk step serves both: kv_service accumulates the
   chunks, and tree_mirror writes and checksums each one. Say whether
   end-of-file before the requested length is a result or an error.
2. Name the bound: where the fuel comes from, without a client-side
   conversion and without the decimal round trip. If the bound needs a
   new prelude, intrinsic or primitive name, stop (below).
3. Name the rows that a dropped final chunk turns red in each client. If
   no kv_service row replays a log longer than one 2048-octet window,
   the candidate adds one.

## Deliverable

1. The read loop in `Capability.System.IO`, or the home AC-0 names,
   exported beside `writeAll`.
2. kv_service and tree_mirror migrated onto it. Delete kv_service's
   `read_fuel`, `decimal_digit`, `read_chunks` and `gather_log`, and
   tree_mirror's `readAt` recursion in `copy_small`.

## Acceptance

- **AC-1.** `crates/ken-cli/tests/cat_kv_service_memory.rs`,
  `cat_linux_abi_exit_tree_mirror.rs` and
  `cat_linux_abi_exit_tree_verify.rs` stay green with their existing
  assertions unedited. An AC-0 multi-window row is the only addition.
- **AC-2.** `git grep -n -E 'readAt|read_fuel|decimal_digit' examples/kv_service examples/tree_mirror`
  is empty.
- **AC-3.** Mutation: make the package loop drop its final chunk. The
  AC-0 rows turn red in both clients. Then make it ignore its bound.
  The package check or a named row fails rather than hanging. Restore
  both afterwards.

## Stop conditions

- AC-0 finds that no bound is available without a kernel, prelude,
  primitive or TCB change. Stop, and report the obligation as written.
  Do not keep a client-side conversion as the fix.
- One interface cannot serve both clients without a mode flag that only
  one of them uses. Stop and report the two shapes. Do not ship an
  interface that only one client uses.

## Out of scope

kv_service's `append_synced` (thaw, `writeAll`, `sync`) and
tree_mirror's `finalize_staged` share a write-then-sync tail. That is a
separate reuse finding, not this node.

Checks: 3 fired: `readAt` under `examples/` appears only in kv_service
and tree_mirror. Its other uses are runtime test fixtures under
`crates/ken-cli/tests/fixtures/` and conformance seeds, which are not
catalog clients. 4 fired: the obligation is written above (a `Nat`
bound with no client conversion); the route that meets it is AC-0's.
