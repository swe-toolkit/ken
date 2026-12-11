---
id: APP-SYSTEM-IO-WRITE-BYTES-AT
title: "kv_service (append_synced) and tree_mirror (copy_mapping) each hand-write the same thaw-into-buffer-then-writeAll sequence to put a Bytes value at a file offset. Give Capability.System.IO one package-owned procedure for it beside writeAll and readRange, and migrate both clients"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-SYSTEM-IO-POSITIONED-READ-LOOP]
blocks: []
github: null
origin: "L3b successor to APP-SYSTEM-IO-POSITIONED-READ-LOOP (its out-of-scope reuse finding, re-measured). docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md, Proposed Steward action 3 (duplicate glue first). Measured on READ-LOOP exact d2adf6aad. Steward-framed, 2026-12-11."
---

# A package-owned write of a Bytes value at an offset

## Objective

A client that holds a `Bytes` value and wants it written at a file
offset calls one `Capability.System.IO` procedure. It does not thaw into
a buffer and chain `writeAll` itself.

## Settled inputs (READ-RANGE landed `78305362d`; re-check at AC-0)

- **kv_service.** `examples/kv_service/kv_service.ken`, `append_synced`
  (about line 630): `thaw AFull buffer 0 bytes`, then
  `writeAll AFull file offset buffer span`, then `sync`. Any error maps
  to `False`.
- **tree_mirror.** `examples/tree_mirror/tree_mirror.ken`,
  `copy_mapping` (about line 775): `thaw AFull buffer 0 bytes` on the
  mapped bytes, then `write_chunk`, which runs `writeAll` and then
  `freeze`s the written span to fold the checksum. Here the octets are
  already in hand as `bytes`. The buffer comes from `stage_bytes`,
  which sizes it to the whole file (`capacity = size` once `size` reaches
  `chunk_capacity`, 4096) only so that this `thaw` can take the whole
  mapping. AC-0 item 2 decides whether that file-sized buffer stays.
- **The re-measured finding.** The READ-LOOP frame called the shared
  part a write-then-sync tail. It is not: tree_mirror syncs only in
  `finalize_staged`, after `setLength`. The shared sequence is thaw then
  `writeAll`. `sync` stays a separate one-call step in each client.
- **No other file client.** `thaw` in `datagram_probe`, `line_service`
  and `Application.Service.Lifecycle` feeds a socket send, not a file
  write. They are not clients of this node.

## AC-0 (Architect, read-only)

1. Name the signature and result type. Say whether a thaw failure and a
   write failure stay distinguishable to the caller. tree_mirror reports
   them with different messages today.
2. Name what the procedure does with empty `Bytes` and with `Bytes`
   longer than the buffer. `thaw` refuses empty input today.
3. Say whether tree_mirror's checksum may fold `bytes` directly instead
   of freezing the written span. That holds only if success means the
   whole span was written. Name the `writeAll` law that gives it.

## Deliverable

1. The procedure in `Capability.System.IO`, exported beside `writeAll`,
   with the law AC-0 names for the success case.
2. `append_synced` and `copy_mapping` migrated onto it. Neither keeps a
   `thaw` call.

## Acceptance

- **AC-1.** `cat_kv_service_memory.rs`,
  `cat_linux_abi_exit_tree_mirror.rs` and
  `cat_linux_abi_exit_tree_verify.rs` stay green with their existing
  assertions unedited.
- **AC-2.** `git grep -n thaw examples/kv_service examples/tree_mirror`
  shows only import lines, or nothing.
- **AC-3.** Mutation: make the procedure skip `writeAll` and still
  return success. A named kv_service replay row and a named tree_mirror
  copy row turn red. Restore afterwards.

## Stop conditions

- The two clients need different error shapes that one result type
  cannot carry without a flag only one of them reads. Stop and report
  both shapes.
- AC-0 finds no law that lets the success case stand for a full write.
  Keep tree_mirror's freeze and report it; do not weaken the checksum.

## Out of scope

`sync` and `setLength` composition, and socket-side thaw in the service
stack.

Checks: 3 fired: `thaw` across `examples/` and `catalog/` has five
callers. Two are file writes (kv_service, tree_mirror) and the rest are
socket sends. 4 fired: the obligation is written above in delivered
vocabulary (`thaw`, `writeAll`, `BufferSpan`); AC-0 owns the empty and
oversized cases.
