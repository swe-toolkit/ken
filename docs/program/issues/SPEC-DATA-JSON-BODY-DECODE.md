---
id: SPEC-DATA-JSON-BODY-DECODE
title: "kv_service hand-decodes its PUT body: it reads JSON text, checks the trailing octets are whitespace by a local scan, matches a two-member object in either order by local name comparison, and refuses signed or fractional versions by inspecting number octets. Specify a typed decoder from a complete JSON document to named object members with presence and value-shape refusals, and migrate kv_service onto it"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: [SPEC-PROTOCOL-HTTP1-ROUTING]
blocks: []
github: null
origin: "Operator 2026-12-09: Foundation continues adding catalog packages along the practical software engineering roadmap. Briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md, Application assembly): routing, then typed request decoding and response encoding. Routing is SPEC-PROTOCOL-HTTP1-ROUTING; this WP is typed request decoding. Steward-framed."
---

# Typed decoding of a JSON request body

## Objective

An endpoint states the members it expects in a JSON object body, with
each member's presence and value shape. One call over the body octets
returns the decoded members, or a refusal that names the first member
that is missing, duplicated, unexpected or of the wrong shape, or says
the document is malformed or has trailing content. `examples/kv_service`
decodes its PUT body through it and keeps its own status policy.

## Settled inputs (main `2e7778ecf`; anchors perishable)

- **JSON text (landed):** `Data.Serialization.JsonText` exports
  `JsonText` with `TextObject (List (Pair (List Octet) JsonText))`,
  `read : List Octet → Result TextError (Pair JsonText (List Octet))`
  (`JsonText.ken.md:60`), `text_suffix_ok` (`:133`) and
  `number_has_marker` (`:143`); spec 71 §2.
- **kv_service today:** `json_space` and `whitespace_only`
  (`kv_service.ken:323`, `:340`) check that the rest after `read` is
  whitespace. `put_fields` (`:387`) accepts exactly two members in either
  order. `member_named` (`:378`) compares names with a local `wire_eq`.
  `replacement` (`:356`) refuses a version with a sign, a fraction or an
  exponent. `read_put` (`:413`) composes them. Every refusal is
  `Option.None`, so the application cannot say which member failed.
- **Existing shared interface:** `Application.Input.Schema` is already
  the field-description vocabulary shared by the command-line and
  config decoders: field identity, presence, value shape, and the two
  traversals (`Schema.ken.md:1`). Its names are `String` and its shapes
  are `SchemaFlag | SchemaBytes`. Reuse it before cutting a parallel
  abstraction (briefing, System tools).
- **The Architect rules (AC-0):**
  - whether the decoder is a third `Schema` client or a separate module
    beside `JsonText`;
  - the home, and the spec section (71 §4 or 77);
  - the refusal type;
  - how duplicate member names are treated.
- **Ring.** The spec-author writes the section. Foundation (L3) builds
  the package and migrates kv_service in the same candidate.

If a fixed input is false on the landed base, stop and report the
mismatch.

## Scope

A spec section with its completion laws, the CV seed, one catalog
package (or a `Schema` extension, if the Architect rules that), and
kv_service's PUT decoding and its CLI rows. `JsonText`'s existing
exports and laws do not change. No kernel, surface, primitive or
runtime change, and no trusted fact. `examples/kv_service` is shared
with APP-KV-SERVICE-DURABLE: whichever lands second rebases.

## Acceptance

- **AC-0 (D0, Architect, before the spec text).** A checked development
  on the landed base: rc 0, no `Axiom`, postulate, primitive or hole,
  and landed authored imports only. It proves:
  - **sound decode:** a success gives, for each declared member, the
    value of the unique object member with that name, and that value
    has the declared shape;
  - **complete decode:** a whole-document object whose members are
    exactly the declared required ones, each present once and of the
    declared shape, decodes successfully;
  - **refusal is specific:** a missing required member, a duplicate, an
    undeclared member, a wrong shape and trailing non-whitespace each
    give a distinct refusal.
- **AC-1.** The spec states the operations by public type and the
  AC-0 laws as completion laws. The CV and the Architect review it,
  with a Decision.
- **AC-2 (catalog and client).**
  - kv_service defines no `whitespace_only`, `put_fields` or
    `member_named`. Its existing memory, float and stale-write rows
    pass unchanged.
  - The PUT member is `replace` (`kv_service.ken:140`), not `version`;
    `version` appears only in responses (Architect
    `evt_6e4avjk26f68d`). Each of these bodies is refused at the
    decoder with the named refusal and answers 400 (all four are 400
    on the base too):
    - `{"replace":0}`: `MemberMissing value`;
    - `{"replace":0,"value":2,"extra":3}` on a fresh key:
      `MemberUndeclared extra`;
    - `{"replace":-1,"value":2}`: `MemberWrongShape replace`;
    - `{"replace":0,"value":2}x`: `BodyTrailing`.
  - Mutation: making the decoder accept an undeclared member turns the
    `extra` row red (the mutant answers 200 on the fresh key).
  - Named test binaries only (`COORDINATION.md §12`).

## Stop conditions

- Decoding needs a new primitive, a kernel or surface change, or a
  trusted fact. Return to the operator (TCB growth).
- `Schema` cannot describe a JSON member without changing what its two
  existing clients observe, and a separate module would duplicate its
  traversals. Stop and report the conflicting field shapes.

Checks: 4 fired: `read`, `TextObject` and `number_has_marker` are
exported at JsonText.ken.md:42-143 on 2e7778ecf; kv_service's decode
path (kv_service.ken:323-421) consumes only those. 3 fired: grepped
examples/ and catalog/ for `import Data.Serialization.JsonText`; within
examples/, kv_service is the only consumer.
