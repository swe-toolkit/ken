---
id: LINUX-ABI-EXIT-DATAGRAM-PROBE-REPLAY-STREAM-SINGLE-ANSWER
title: "Under the replay policy, the datagram_probe responder sends two frames on a stream request (the previous answer, then the current one); the client reads one 9-byte frame, drops the replayed id and exits 75 after a stream fallback. Replay affects datagram requests only, so every stream reply carries exactly one frame"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [LINUX-ABI-EXIT-DATAGRAM-PROBE]
blocks: []
github: null
origin: "Adversary advisory on landed DATAGRAM-PROBE (e267d427a); Architect design answer evt_37fzcp1dc6zbc rules option (a) and names the defect as its own AC-0 contradiction. Steward-filed per COORDINATION section 2."
---

# A replaying responder still answers a stream request once

## Objective

With the replay policy, a stream fallback ends in an accept and client
exit 0, and every stream reply is one 9-byte frame.

## Settled inputs (main `e267d427a`; anchors re-checked at release)

- **The producer.** `reply_request`'s `StreamRequest` arm in
  `catalog/packages/Capability/Net/DatagramProbe.ken.md` calls
  `emit_reply ordinal previous frame (replays policy)`, so replay sends
  `A<previous>` then `A<current>` on the stream.
- **The consumer.** `stream_exchange` in
  `examples/datagram_probe/datagram_probe.ken` reads exactly one frame; a
  non-outstanding id in `AwaitingStream` is `Drop`, and `await_exchange`
  maps `AwaitingStream` at close to exit 75.
- **The ruling.** Architect evt_37fzcp1dc6zbc is the AC-0: the arm becomes
  `emit_reply ordinal previous frame False`, `replays` is deleted, and the
  client protocol does not change.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The package arm and its prose, the example README's replay sentence, the
trace test, and the conformance seed's "Replayed ID" scenario if CV
changes it. No host, runtime, kernel or spec change.

## Acceptance

- **AC-1.** A new exchange arm in the trace file's single test: policy
  replay with `client probe <port> 2 0 3000 10`. It expects "accept 1
  stream 0" and "accept 2 stream 0", client exit 0, two NetConnect, zero
  NetDatagramSendToNonblocking, and exactly 9 bytes transferred per
  accepted responder stream, summed over its NetSendNonblocking requests
  (spec 38 permits a short send, so neither the request count nor each
  request's length is pinned; Foundation QA evt_27qbhbwhqjsw5). Its
  twin is the landed package, which drops
  exchange 1's id in exchange 2 and exits 75.
- **AC-2.** T1 to T4 still check at zero trust, with `trusted_base()`
  unchanged as an identity set, and every existing datagram_probe row
  passes unchanged.
- **AC-3.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The fix needs a client protocol change or touches T1 to T4's statements.
