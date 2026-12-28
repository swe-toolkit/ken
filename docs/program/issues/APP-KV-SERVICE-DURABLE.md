---
id: APP-KV-SERVICE-DURABLE
title: "kv_service forgets every write when it stops: the catalog now has a checksummed record log with torn-tail recovery (Protocol.Encoding.RecordLog), but the service keeps its state in memory only. Make an acknowledged write durable, so that a restart replays exactly the acknowledged writes and discards a torn final record, and retire the duplicate Connection.octet_code on the way"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [SPEC-APPLICATION-STREAM-SERVICE-LIFECYCLE]
blocks: [CAT-COLLECTIONS-BALANCED-MAP]
github: null
origin: "L3b successor to the STREAM-SERVICE catalog child. docs/program/06-catalog-campaign.md, Client pair: kv_service persistence policy. CAT-PROTOCOL-ENCODING-RECORD-LOG origin: the Ergo slice that persists kv_service follows the package. Architect follow-up evt_19x5qrtjadhyk (spec 76 octet_code duplicates spec 73.1 octet_value). Steward-framed."
---

# Durable kv_service

## Objective

`kv_service` acknowledges a successful PUT only after its log record is
synced. When the service is restarted with the same log, it serves exactly
the acknowledged writes. A final record that was cut off is discarded, and
the next write starts at the end of the valid prefix. The existing HTTP and
JSON behaviour (`examples/kv_service/README.md`) does not change.

## Settled inputs (main `7a45f25b2` plus the STREAM child; anchors perishable)

- **Log format (landed):** `Protocol.Encoding.RecordLog`, spec 73 §4.
  `append_record` and `encode_record` write a record, and `recover` returns
  the longest valid prefix with its length in octets. The package is pure.
  Opening, writing and syncing the file belong to the service.
- **File operations (landed):** `Capability.System.IO` exports `readAt`,
  `writeAll`, `setLength` and `sync`. `examples/tree_mirror` already uses
  all four on one handle (`tree_mirror.ken:44`, `:848`, `:857`).
- **Service (after the STREAM child lands):** kv_service runs on
  `Application.Service.{Lifecycle,Connection}` (spec 76).
- **Octet values.** Spec 76 publishes `Connection.octet_code : Octet → Int`
  and spec 73.1 publishes `Varint.octet_value : Octet → Int`. Both read the
  unsigned value of all eight bits. The Architect ruled this a duplicate
  (evt_19x5qrtjadhyk). `octet_of_code` stays: it clamps, which is a
  different contract.
- **Design (Architect, AC-0, before code):** the record payload for one
  write (key, version and value); where the log path comes from (a second
  argument is the expected form); how replay rebuilds the association
  list; and whether any file glue is generic enough for a package. A second
  consumer is required before a package is cut (06 §Ring roles).

## Scope

1. **Spec 76 amendment** (the spec-author stages it; Ergo integrates it, as
   the STREAM child did). Drop `octet_code` and import
   `Protocol.Encoding.Varint.octet_value`. Migrate its consumers:
   `examples/kv_service` and Connection's `to_host`. The private
   `Http1/Message.octet_code : Octet → Nat` may move in the same pass if
   it is a plain rename. Otherwise leave it.
2. **Durability** in `examples/kv_service` and its CLI tests.
3. **Reuse in Connection** (Architect residual on the STREAM child).
   `chunk_fueled` in `Application/Service/Connection.ken.md` (near
   `:875`) carries an inline witness that `prepend_nil_drained` already
   proves. Replace it with the lemma; no statement changes.

No kernel, surface, primitive or runtime change. No new trusted fact.

## Acceptance

- **AC-1, acknowledged means durable.** A CLI row runs PUT `a`, PUT `b` and
  a replacement of `a`, stops the service, restarts it on the same log, and
  reads back all three effects at their versions.
- **AC-2, torn tail.** A row writes two acknowledged records and then a
  strict prefix of a third, restarts, and serves the first two records. The
  log is then cut back to the valid prefix, and a new PUT after the restart
  is read back after a second restart.
- **AC-3, refusal changes nothing.** A stale (409) or malformed (400) PUT
  appends no record: the log length is the same before and after.
- **AC-4, ordering.** The 200 reply is sent only after `sync` returns
  success. A sync error refuses the write with a 5xx status and does not
  update memory. Name the row or the code path that shows this.
- **AC-5, dedup.** Spec 76 and the catalog no longer define
  `octet_code`. The grep in Checks below returns 0 definitions outside
  Varint, and every former consumer still passes its rows.

## Stop conditions

- Syncing a write needs a capability that `System.IO` does not export.
  Report the missing operation and stop. Do not add a primitive.
- Replay cannot rebuild the state without a keyed map that the
  association list cannot provide within the test sizes. Report the
  measured need. That is the trigger for the ordered-map row; do not
  build the map in this WP.

Checks: 4 fired: `readAt`, `setLength`, `sync` and `writeAll` are exported
by catalog/packages/Capability/System/IO.ken.md at 7a45f25b2, and
tree_mirror imports all four at :44. `recover` and `append_record` are pub
in RecordLog.ken.md (:113, :131). 3 fired: Architect grep at 537d6305 over
catalog/, crates/, examples/, conformance/ and spec/: the `octet_code`
consumers are kv_service, Connection `to_host`/`from_host` and §76, plus the
private Http1/Message definition. Rerun that grep on the integration base
before AC-5.
