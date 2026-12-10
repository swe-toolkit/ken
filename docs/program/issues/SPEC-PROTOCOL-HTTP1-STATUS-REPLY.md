---
id: SPEC-PROTOCOL-HTTP1-STATUS-REPLY
title: "The shared status reply that APP-SERVICE-HTTP1-STATUS-REPLY places in Protocol.Http1.Message adds twelve public names (a closed ReplyStatus with seven constructors, status_code, refusal_status, reply_fields_ok, status_reply) that spec 75 §1.1 does not list. Specify them in spec 75 §1.1 and §1.4 so the package can be built against /spec"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: [APP-SERVICE-HTTP1-STATUS-REPLY]
github: null
origin: "Spec child of APP-SERVICE-HTTP1-STATUS-REPLY, required by its AC-0 (Architect evt_4w187dxr0xrhp; ergo-leader evt_5yjay71t8z7qc). Steward-framed."
---

# Status replies in the HTTP/1.1 message roster

## Objective

Spec 75 lists and specifies the shared status reply, so Ergo can build it
in `Protocol.Http1.Message` and migrate kv_service and file_service onto
it.

## Settled inputs (main `dbdbf0641`; Architect AC-0 `evt_4w187dxr0xrhp`)

- **Home.** `Protocol.Http1.Message` only. Spec 76 §1 excludes
  shell-owned reply policy, and spec 76 needs no edit.
- **Names (probe-checked by the Architect, `ken check` rc 0).** A closed
  `ReplyStatus` with `StatusOk`, `StatusBadRequest`, `StatusNotFound`,
  `StatusConflict`, `StatusContentTooLarge`,
  `StatusHeaderFieldsTooLarge` and `StatusInternalError`; `status_code`;
  `refusal_status`; `reply_fields_ok`; `status_reply`. The status proof
  `status_code_ok` is exhaustive on the status and stays private.
- **Evidence.** The package discharges status and reason evidence. The
  caller supplies one closed `(Proved, Proved)` per field list, not per
  status. The reason is `Nil Octet`, and bodies stay caller-owned.
- **Closed set.** A new status is a roster edit. Candidate law:
  `status_reply s fs ok body` equals
  `render_response (MkResponse (status_code s) (Nil Octet) fs body) _`.

## Scope

The twelve names enter spec 75 §1.1. Their prose and laws go in §1.4;
the enclave decides the wording and which laws are stated.

## Acceptance

- **AC-1.** Spec 75 §1.1 lists all twelve names with signatures that
  match the Architect's probe. §1.4 states the `refusal_status` mapping
  for each `Refusal` constructor and the `status_reply` law against
  `render_response`. Conformance-validator and Architect approve the
  exact SHA.

## Stop conditions

Stop if a name cannot be stated without a status that `response_ok`
excludes (204, 205, 304), or without moving reply policy out of
`Protocol.Http1.Message`.
