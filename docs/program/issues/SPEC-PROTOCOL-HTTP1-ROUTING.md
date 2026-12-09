---
id: SPEC-PROTOCOL-HTTP1-ROUTING
title: "Each HTTP endpoint hand-writes its own routing: kv_service and file_service each define strip_prefix, compare method octets and return Option from a local route function, and neither can tell an unknown path from a known path with the wrong method. Specify a route table over Protocol.Http1 requests with lookup laws, and migrate both endpoints onto it"
status: merged
owner: spec
size: L
tier: T1
gate: architect
depends_on: [SPEC-APPLICATION-STREAM-SERVICE-LIFECYCLE]
blocks: []
github: null
origin: "Operator 2026-12-09: Foundation continues adding catalog packages along the practical software engineering roadmap. L3 roadmap (docs/program/06-catalog-campaign.md, Layered roadmap: Application, request lifecycle and routing, driven by kv_service and a second endpoint). The lifecycle half lands with the STREAM child; this WP is the routing half. Steward-framed."
---

# Route table for HTTP/1.1 requests

## Landed increments

- AC-1 /spec merged on 2026-12-09 as squash `c1457c2ce`, from candidate
  `4063c80982256f9d3ee83c9d749afa0238c4b744`.
- AC-2 catalog and both endpoint migrations landed on 2026-12-09 as squash
  `2c0027504379e4c4e34f193c1bfb78910e7f2761`.

## Objective

An endpoint declares its routes as data: a method and a path prefix,
each naming a handler tag. One lookup over a `Request` returns the
matched tag with the remaining path, or says that the path is known
but the method is not allowed (with the allowed methods), or that no
route matches. `examples/kv_service` and `examples/file_service` both
route through it. Each keeps its own status policy and its own path
checks.

## Settled inputs (main `1acfce797` plus STREAM `2fd4710d7`; anchors perishable)

- **Request type (landed):** `Protocol.Http1.Message` exports
  `MkRequest (method target : List Octet) (fields : List Field)
  (body : List Octet)` (`Message.ken.md:54`, spec 75 §1.1).
- **kv_service today:** `strip_prefix` (`kv_service.ken:398`),
  `key_path`, which refuses `?` and `#`, and `route` (`:427`) under
  the prefix `/kv/` (`:150`). `answer_request` (`:619`) compares the
  method with `wire_eq` against GET and PUT. An unknown path answers
  `Missing`, and any other method answers `BadRequest`.
- **file_service (arrives with the STREAM child):** its own
  `strip_prefix` (`file_service.ken:96`) and a `route` (`:144`) that
  accepts only GET under `/files/`, then applies `relative` and
  `checked_relative` path safety. Every miss answers `BadRequest`.
- **The duplication is measured:** two `strip_prefix` definitions, two
  method comparisons, and two route functions over the same `Request`.
  That makes these two clients the second-client test that the
  briefing (`docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md`, Application
  assembly) requires before a shared interface is cut.
- **The Architect rules (AC-0):**
  - the package home (`Protocol.Http1.Route` beside `Message`, or under
    `Application.Service`);
  - the spec section (75 §2 or a new chapter);
  - the lookup result type;
  - whether query and fragment splitting belongs in the package or
    stays with the application.
- **Ring.** The spec-author writes the section. Foundation (L3) builds
  the package and migrates both examples in the same candidate.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

A spec section with its completion laws, the CV seed, one catalog
package, and the routing code in both examples and their CLI tests.
Path safety (`relative`, `checked_relative`) and status choice stay in
the applications. Existing `Message` exports and laws do not change.
No kernel, surface, primitive or runtime change, and no trusted fact.
`examples/kv_service` is shared with APP-KV-SERVICE-DURABLE: whichever
lands second rebases.

**Scope amendment (Steward, evt_3q0ef66w2wrng, on AC-0
evt_4pjrczga4q83b Ruling 5).** `Protocol.Encoding.Varint` exports
`octet_eq`, `octet_eq_self` and `octet_eq_sound` (spec 73 §1.1 and §1.3).
The three private copies (`Http1/Message.ken.md:287`,
`RecordLog.ken.md:218`, `JsonText.ken.md:217` `byte_eq`) migrate to the
import, and Route adds no copy. `MirrorManifest`'s `strip_prefix`
(`List Char`) stays out of scope.

## Acceptance

- **AC-0 (D0, Architect, before the spec text).** A checked development
  on the landed base: rc 0, no `Axiom`, postulate, primitive or hole,
  and landed authored imports only. It proves:
  - **sound match:** if lookup returns a tag `t` with remaining path
    `s`, then some route in the table names `t`, its method equals the
    request method, and the target is its prefix followed by `s`;
  - **first match:** the returned route is the first such route in the
    table;
  - **method not allowed:** lookup reports a known path with the wrong
    method exactly when some route's prefix matches and none of those
    routes has the request method. The reported methods are exactly
    those routes' methods.
- **AC-1.** The spec states the operations by public type and the three
  AC-0 laws as completion laws. The CV and the Architect review it,
  with a Decision.
- **AC-2 (catalog and clients).**
  - Neither example defines `strip_prefix` or compares method octets
    itself.
  - kv_service: the existing memory and float rows still pass, and
    `DELETE /kv/a` reports method-not-allowed from the package. The
    application chooses the status and the frame does not fix it.
  - file_service: `GET /files/<name>` still serves the file;
    `GET /files/../x` is still refused by the application's path check;
    `PUT /files/x` reports method-not-allowed.
  - After the swap, a grep over `catalog/` for a private bit-by-bit
    octet-equality body finds only Varint; the existing Varint,
    RecordLog, JsonText and Message rows stay green.
  - Named test binaries only (`COORDINATION.md §12`).

## Stop conditions

- Routing needs a new primitive, a kernel or surface change, or a
  trusted fact. Return to the operator (TCB growth).
- The two clients cannot share one lookup without one of them losing a
  behavior it has today. Stop and report the conflicting route shapes;
  that is evidence against the shared interface.

Checks: 4 fired: `MkRequest` with method and target `List Octet` is
exported at Message.ken.md:54 on 1acfce797; both route functions read
those two fields (kv_service.ken:619-628, file_service.ken:170 at
2fd4710d7). 3 fired: grepped examples/ and catalog/ for `strip_prefix`
and route functions over `Request`; kv_service and file_service are
the only HTTP endpoints. MirrorManifest's `strip_prefix` works on
manifest lines, not requests, and is out of scope.
