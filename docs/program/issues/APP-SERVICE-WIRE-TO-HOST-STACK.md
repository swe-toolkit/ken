---
id: APP-SERVICE-WIRE-TO-HOST-STACK
title: "One GET for a file of 8 KiB or more aborts the whole file_service process with C0023 (native stack exhausted) and drops every peer: Connection.to_host recurses once per reply octet in non-tail position, and send_wire calls it on every reply before chunking. Make to_host run in constant stack in the reply length"
status: closed
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-INTERP-CONSTANT-STACK-RECURSION]
blocks: []
github: null
origin: "Adversary finding evt_2t40bt24v486 on CHUNKED-SEND b6dbcb151 (pre-existing at b33db654a). Measured product defect against spec 76 section 1.3, which allows only Success, or Failure 70 on a bracket or tag-space failure, and a failed send closes only that peer. Steward-framed."
---

# Constant-stack wire-to-host conversion

## Closed as subsumed (Steward, 2026-12-10)

RT-INTERP-CONSTANT-STACK-RECURSION landed at `1ad07ad29`. On that exact
main, AC-1 `file_reply_64_kib_leaves_service_running` and AC-2
`connection_round_trips_one_mib_of_octets` both pass, with TMPDIR outside
the checkout (ergo-leader `evt_7qdtz3nf4gncc`). No catalog change is
needed.

## Parked (Steward, 2026-12-10)

Blocked on RT-INTERP-CONSTANT-STACK-RECURSION. The Architect upheld this
node's stop (`evt_351j5p0c57snb`): the interpreter spends native stack on
every object-level call, so no catalog form of `to_host` runs in constant
stack, and `from_host` alone fails at 1 MiB. RT-INTERP carries this node's
AC-1 and AC-2 rows unchanged. **Disposition:** when RT-INTERP lands with
those rows green, close this node as subsumed; the evaluator loop covers
the AC-4 siblings by mechanism. Reopen only for a reply-path recursion
that RT-INTERP's rows do not reach.

## Objective

file_service serves a large existing file as a byte-equal 200, and the
service keeps running. Stack use on the reply path no longer grows with
the reply length.

## Settled inputs

- **The defect.** `to_host` at
  `catalog/packages/Application/Service/Connection.ken.md:226` matches on
  `to_host rest` before building each cell. That is one native frame per
  octet. `send_wire` (`Lifecycle.ken.md:620`) calls it on every reply
  before `send_all`, so chunking never gets the bytes.
- **Measured** by the Adversary on debug `ken run` (256 MiB worker
  stack), current main:
  - 5000 octets: byte-equal 200.
  - 8192 octets up to 1 MiB: 0 octets to the peer, C0023, exit 1.
  - The pure program `to_host (from_host xs)` over 8192 octets: C0023.
    `from_host` alone and `render_response` alone exit 0.
  - The probes are untracked in the adversary worktree at
    `crates/ken-cli/tests/fixtures/zz_adv_chunk/`, stage 2 in
    `s2_8192.ken`.
- **Behaviour kept.** The `None` arm is retained, any `None` makes the
  whole result `None`, and the signature is unchanged. This is a catalog
  repair only: no spec text, runtime or compiler change.

## Deliverable

`to_host` runs in constant stack in the length of its input. The
implementer chooses the form. Add the rows below to the existing
file_service and Connection tests.

## Acceptance

- **AC-1.** A file_service row serves a 65536-octet file: the reply is
  byte-equal, and a later request on a second peer is still answered.
- **AC-2.** A pure row converts a 1 MiB wire with `to_host (from_host
  xs)` and gets `Some xs` back. A `None` row is unreachable:
  `octet_value` is a weighted sum of eight bits, in [0, 255]
  (`Varint.ken.md:120`, `:321`), so `intToUInt8` cannot return `None`;
  the arm is retained because the converter is `Option`-typed (Architect
  `evt_5m6rg7t8ca32d`).
- **AC-3.** Mutation: restoring the landed `to_host` turns AC-1 and the
  1 MiB arm of AC-2 red with C0023. Restore afterwards.
- **AC-4.** Sibling sweep. List every recursion that a reply passes
  through, from `send_wire` to `send_all`, including `take_bytes`
  (`Lifecycle.ken.md:754`). AC-1 is the measured evidence for those
  sharing its path. Record any recursion it does not reach.

## Stop conditions

- If a constant-stack `to_host` cannot pass AC-2 without a new primitive
  or a runtime change, stop and report the measured form you tried.
- APP-SERVICE-LIFECYCLE-IDLE-DEADLINE also edits the service shell and
  file_service. Whichever lands second rebases; that is not a stop.
