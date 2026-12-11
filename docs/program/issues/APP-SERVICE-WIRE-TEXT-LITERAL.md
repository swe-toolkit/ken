---
id: APP-SERVICE-WIRE-TEXT-LITERAL
title: "kv_service spells every protocol token (GET, PUT, Content-Type, application/json, its route prefix and JSON member names) as hand-built MkOctet bit constants, about 160 lines, while file_service spells the same kind of token through from_host (bytes_to_list (bytes_encode ...)). Give the shared stack one package-owned way to write a text literal as wire octets that still computes inside a client's field-list proof, and migrate both services onto it"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-SERVICE-HTTP1-STATUS-REPLY]
blocks: []
github: null
origin: "L3b successor to APP-SERVICE-HTTP1-STATUS-REPLY. docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md step 4 (reassess which generic code the application still owns). Measured on the HTTP1 candidate 3cf0d0761. Steward-framed, 2026-12-10."
---

# Text literals as wire octets for the service pair

## Objective

A service built on `Application.Service` writes a protocol token or a
JSON member name as a text literal through one package-owned function.
It does not build octets bit by bit. kv_service and file_service are the
two clients.

## Settled inputs (HTTP1 candidate `3cf0d0761`; re-check at AC-0)

- **The duplication.** `examples/kv_service/kv_service.ken:100-258`
  declares 24 `MkOctet` bit constants (`o45` to `o121`, comment
  "Literal API tokens, not a parser"). It chains them into
  `put_method`, `get_method`, `key_prefix`, `replace_key`, `value_key`,
  `version_key`, `content_type` and `json_media_type`.
  `examples/file_service/file_service.ken` spells `GET` and `/files/`
  as `from_host (bytes_to_list (bytes_encode "..."))` in `file_routes`.
- **The obligation the route must meet.** kv_service proves
  `json_fields_ok : reply_fields_ok json_fields = (Proved, Proved)`
  once (HTTP1 AC-0 `evt_4w187dxr0xrhp`). `json_fields` is built from
  `content_type` and `json_media_type`. A literal route that does not
  compute in the kernel would leave that theorem unprovable by
  reduction. This is the likely reason kv_service hand-builds octets.
- **Home and mechanism are the Architect's AC-0.** AC-0 names the
  owning module (`Protocol.Encoding.Varint` owns `Octet`;
  `Application.Service.Connection` owns `Wire` and `from_host`). It
  also names the literal route, for example through
  `string_to_list_char` and `charToInt`, which
  `Application.CommandLine.ArgParse` already uses. AC-0 shows that
  `json_fields_ok` still checks with `json_fields` written through
  that route. If AC-0 adds a public name to a spec-backed roster, the
  Spec enclave writes that roster text first, as a spec child of this
  node.

## Deliverable

1. The literal-to-wire function in the home that AC-0 names.
2. kv_service and file_service migrated onto it. Delete kv_service's
   `MkOctet` alphabet and file_service's `bytes_encode` token spelling.

## Acceptance

- **AC-1.** `crates/ken-cli/tests/cat_kv_service_memory.rs` and
  `crates/ken-cli/tests/cat_file_service.rs` stay green with their
  assertions unedited. `json_fields_ok` is still a theorem, not a
  `const` and not an axiom.
- **AC-2.** `git grep -n 'MkOctet' examples/` is empty.
- **AC-3.** Mutation: change one character of the `Content-Type`
  literal in kv_service to a non-token character such as a space. The
  package check of `json_fields_ok` fails. Then change one character of
  `application/json` to another token character. The kv_service row
  that matches the header (`cat_kv_service_memory.rs:269`) turns red.
  Restore afterwards.

## Stop conditions

- AC-0 finds that no literal route computes in the kernel without a
  kernel, primitive or TCB change. Stop and report the obligation as
  written. Do not keep a per-client bit alphabet as the fix, and do not
  add a primitive.
- The HTTP1 migration also edits these files. Rebase after it lands.
  That is not a stop.

Checks: 3 fired: `MkOctet` in `examples/` appears only in kv_service
(25 lines); `bytes_encode` in other examples is host text, not wire
tokens, so it is out of scope. 4 fired: the obligation is written above
(`json_fields_ok` by reduction); the route that meets it is AC-0's.
