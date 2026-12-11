---
id: APP-SERVICE-HTTP1-STATUS-REPLY
title: "kv_service and file_service each carry their own status-to-response ladder and Refusal-to-status mapping, with each status code spelled as a sum of hand-built Nat constants and the response check re-discharged per arm. Move the status reply and the refusal mapping into the shared stack and migrate both services onto it"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-SERVICE-WIRE-TO-HOST-STACK, SPEC-DATA-JSON-BODY-DECODE, SPEC-PROTOCOL-HTTP1-STATUS-REPLY]
blocks: []
github: null
origin: "L3b successor to APP-SERVICE-WIRE-TO-HOST-STACK. docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md, Proposed Steward action 3 (duplicate glue first); docs/program/06-catalog-campaign.md, Ring roles (a second endpoint tests a shared interface). Measured duplication on main 101b67576. Steward-framed."
---

# Shared HTTP/1.1 status replies for the service pair

## Objective

A service built on `Application.Service` answers a request or a reader
refusal with a status reply from the shared stack. It does not spell
status codes or discharge the response check itself. kv_service and
file_service are the two clients.

## Settled inputs

- **The duplication.** Each service has a local `data Status` and a
  `fn reply` that matches each status to `render_response (MkResponse
  <code> empty <fields> body) (Proved, (Proved, (Proved, Proved)))`:
  - `examples/kv_service/kv_service.ken:270-312` has seven arms with
    `json_fields`.
  - `examples/file_service/file_service.ken:60-88` has five arms with
    `Nil Field`.

  Codes are written as Nat sums, for example 413 is `add n256 (add n128
  (add n16 (add n8 (add n4 n1))))`. Both files also map `Refusal` to
  400, 431 and 413 (`kv_service.ken:785`, `file_service.ken:90`). The
  maps are the same, except that kv_service sends a JSON `{}` body.
- **The contract today.** `response_ok` and `render_response` are in
  spec 75 §1.4 (`Protocol.Http1.Message`). The reader's `Refusal` is in
  spec 75. Connection policy is outside that package: spec 75 §1.3
  says "Connection policy, transfer coding, and routing are outside
  this package". The service shell is spec 76 (`Application.Service`).
- **Home is the Architect's AC-0.** AC-0 places the status reply and
  the refusal mapping in `Protocol.Http1.Message`, in
  `Application.Service`, or across both. It also says how a caller's
  fixed field list, such as kv_service's `content-type`, carries its
  `response_ok` evidence. If AC-0 adds a public name to a spec-backed
  roster, the Spec enclave writes that roster text first, as a spec
  child of this node.

**AC-0 ruled (Architect `evt_4w187dxr0xrhp`).** The home is
`Protocol.Http1.Message` only. Each client proves its field list once,
for example `json_fields_ok : reply_fields_ok json_fields = (Proved,
Proved)`, or the theorem for `Nil Field`; `const` is rejected for this
proof (E0038). kv domain statuses may stay and map to `ReplyStatus`. The
roster text is the spec child `SPEC-PROTOCOL-HTTP1-STATUS-REPLY`, which
lands first.

## Deliverable

1. The shared status reply and refusal mapping, in the home that AC-0
   names, with any `response_ok` evidence discharged inside the package.
2. kv_service and file_service migrated onto them. Delete both local
   `reply` ladders and both refusal maps. Keep each service's domain
   status type only if it still carries meaning beyond the code.

## Acceptance

- **AC-1.** `crates/ken-cli/tests/cat_kv_service_memory.rs` and
  `crates/ken-cli/tests/cat_file_service.rs` stay green with their
  assertions unedited. They cover every status each service sends,
  byte-equal on the wire. A status with no existing row gets one row,
  added before the migration and green on base.
- **AC-2.** `git grep -n 'render_response\|MkResponse' examples/` is
  empty. `git grep -n 'RefusedHeadTooLarge' examples/` shows no local
  match arm.
- **AC-3.** Mutation: change the code for 413 in the shared mapping to
  another admitted code such as 414 (not 204, 205 or 304, which fail
  package checking first). The 413 rows of both services turn red.
  Restore afterwards.

## Stop conditions

- AC-0 finds that a caller-chosen field list cannot carry its evidence
  without a proof in each client. Stop and report the obligation as
  written, rather than keeping a per-client ladder.
- Foundation's kv_service migration (`SPEC-DATA-JSON-BODY-DECODE` AC-2)
  and WIRE-TO-HOST-STACK also edit these files. Rebase after both land.
  That is not a stop.
