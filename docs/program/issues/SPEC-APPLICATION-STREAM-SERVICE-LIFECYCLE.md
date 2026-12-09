---
id: SPEC-APPLICATION-STREAM-SERVICE-LIFECYCLE
title: "Every stream service re-implements its connection lifecycle: kv_service spends about 500 of its 1146 lines on a peer table, per-peer buffering, pipelined dispatch, refusal-closes-one-connection and shutdown, and line_service carries the same helpers. Deliver a catalog package whose pure connection-step core has chunking, pipelining and refusal laws, with kv_service migrated and a second HTTP endpoint built on it"
status: merged
owner: spec
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06 practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md, workload 2: 'try a second endpoint or service against the same components to see what the framework should own'); layered roadmap row 'Application: request lifecycle and routing, kv_service and a second endpoint, after the first composition' (docs/program/06-catalog-campaign.md). The first composition, APP-KV-SERVICE-MEMORY, landed at 5e7e2fe5d. Steward-filed per COORDINATION section 2."
---

# One connection lifecycle for stream services

## Objective

The Application section gains a stream-service package. Its core is a
pure connection step: given a peer's buffered bytes, newly read bytes,
a framing reader and a handler, it returns the replies to write, the
bytes kept for that peer, and whether to close the peer. A thin
effectful shell runs the readiness loop, the peer table and shutdown.
The spec section states the operations and a `Completion laws`
subsection (`agent/playbooks/spec/spec-author.md`, "Catalog package
contracts").

Client witnesses:

- `kv_service` migrates onto the package with its behaviour unchanged.
- A second HTTP endpoint, `examples/file_service`, supplies its own
  handler, settings and policy and reuses the lifecycle. It serves
  `GET /files/<relative path>` from one root directory with read-only
  authority.

## Fixed inputs (main `30d3e5d86`; anchors perishable)

- **The duplication is measured.** In `examples/kv_service/kv_service.ken`,
  everything from `drop_bytes` (line 645) to the end is connection
  lifecycle: the `Peer` table (`peer_with`, `without_peer`), frozen
  reads, short-write-complete replies, the readiness loop, and shutdown
  on SIGTERM, SIGINT or the iteration cap. `examples/line_service`
  defines the same `tag_is`, `drop_bytes` and `settled`.
- **line_service is a Linux ABI exit program** (`10-linux-abi-completion.md`
  §6 table). It keeps its local helpers until the exit lands. It is not
  a client of this WP.
- **Framing comes from existing packages.** `Protocol.Http1.Message`
  (spec 75) frames HTTP and stays pure. The `UInt8`/`Octet` bridge in
  `kv_service` (`from_host`, `to_host`) is unproved glue with no law.
  The Architect rules in AC-0 whether it moves into this package, still
  without a law.
- **Path safety and read-only authority exist**: `Path.Posix` and
  `Filesystem.Authority`, as `tree_verify` uses them.

## Scope

The spec section (the Spec author rules its chapter; the Architect
rules the package home in AC-0, provisionally under
`catalog/packages/Application/`), the CV seed, the catalog package with
its completion laws proved, the `kv_service` migration, and
`examples/file_service` with one CLI test target. No change to
`Protocol.Http1.Message`, `Net.Stream`, `Readiness`, `line_service`,
the kernel, the surface or any primitive.

Working hypothesis for the completion list, which the Spec author and
the Architect may revise in AC-0:

1. **Chunking independence.** Stepping input split at any point yields
   the same replies, in the same order, as stepping it whole.
2. **Pipelining.** Two complete requests in one read are answered in
   order, and the remainder is kept.
3. **Refusal closes.** A framing refusal yields exactly its refusal
   reply and a close, and no reply for bytes after it.
4. **Incomplete holds.** A strict prefix of a request yields no reply
   and keeps every byte.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base: rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the package home and the step's types,
  including how the handler threads state (kv_service's store versus
  file_service's none), and proves law 1 for one split of two
  pipelined requests.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2 (catalog child, Ergo ring).**
  - The package's laws are proved.
  - `crates/ken-cli/tests/cat_kv_service_memory.rs` passes with no edit
    to that file.
  - Neither example defines a peer table, a readiness loop or
    `drop_bytes`.
- **AC-3 (file_service, interpreter).**
  - An existing file is served 200, byte-equal to its contents.
  - A target containing `..`, or an absolute path, returns 400. A
    sentinel file beside the root never appears in any reply.
  - A missing file returns 404.
  - A framing refusal closes only its own connection: a second
    connection that was already open is still answered.
- **AC-4.** Reverting the step's chunk handling, so that each read is
  framed alone, makes the law 1 proof fail, or makes an AC-3 pipelined
  row red. Restore byte-identically.

## Stop conditions

- A law needs a new trusted fact or primitive. That is TCB growth and
  returns to the operator.
- The lifecycle cannot be shared without changing `Net.Stream`,
  `Readiness` or `Protocol.Http1.Message`. Stop and report; do not
  widen scope.

Checks: 3 fired: grepped `examples/` for the lifecycle helpers.
kv_service and line_service both define `tag_is`, `drop_bytes` and
`settled`; line_service is an exit program and stays out of scope.
4 fired: the file_service enablers (`Path.Posix`,
`Filesystem.Authority`, `Protocol.Http1.Message`) are on main
`30d3e5d86`. The step's types are the AC-0 ruling, not an assumption.
