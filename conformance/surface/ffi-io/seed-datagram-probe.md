# Datagram probe operational seeds

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.13.1–1.13.4, 1.15, 1.16,
1.16.5–1.16.7. Protocol: the checked `Capability.Net.DatagramProbe` package
and the DATAGRAM-PROBE design, with the nonzero-port amendment.

Use `examples/datagram_probe/datagram_probe.ken` with the interpreter. Work
in an isolated directory containing `probe.hosts` with `127.0.0.3 probe`
as its sole entry. Reserve a nonzero UDP/TCP port pair on `127.0.0.3` and
start the responder on that port after releasing the reservations. The
responder must announce that port. A raw TCP client can synchronize by
sending the bytes `Q12345678` and reading exactly `A12345678`.

Except for the signal case, run `client probe PORT 2 3 3000 10`. Event
lines have decimal exchange and attempt ordinals and exactly sixteen
lowercase hexadecimal ID digits. Normalize numeric and ID fields for
line-shape comparisons, but retain their parsed values for relational
checks. Parse `wall_start_ns` and `monotonic_elapsed_ns` as integers; the
elapsed value must be nonnegative. No timing comparison requires accuracy
finer than the three-second deadline contract.

## Clean and retried datagrams

- promise class: durable invariant.
- given: first use policy `answer`; then start a new responder using policy
  `drop 2`.
- expect: the clean case accepts the first datagram attempt of each
  exchange. The retry case accepts the third attempt of exchange one and
  the first attempt of exchange two. Each accepted ID must have been sent
  in that exchange and neither mode may open a client stream.
- check: observe resolver request `probe` and port with a nonempty
  answer, entropy requests of eight bytes, the typed datagram reply peer
  among earlier receipt senders, and a successful `NetDatagramLocalAddress`
  reply for the reserved address. The two completed retry timer takes
  before the first acceptance are followed by rearm on the timer's own
  OneShot member.
- why: the destination, timer and accepted ID are independently observed;
  stdout alone cannot prove that those operations happened.

## Bounded stream fallback

- promise class: durable invariant.
- given: use policy `mute`.
- expect: each exchange sends three datagram attempts and accepts one
  stream answer. The responder receives those requests but sends no
  datagram replies. Observe connect, successful true set and get for
  NoDelay and KeepAlive on the stream, then send and receive.
- why: an unbounded datagram retry does not reach the accept line within
  the observation bound.

## Replayed ID

- promise class: durable invariant.
- given: use policy `replay`.
- expect: each exchange accepts its own first datagram attempt. A drop in
  the second exchange names the first accepted ID. The second accepted ID
  appeared on a send line for exchange two and differs from the first.
- why: the replay is delivered before the new answer, so accepting by
  arrival alone would report the wrong ID.

## Claimed stop and frame boundaries

- promise class: normative compatibility vector for the fixed wire bytes;
  durable invariant for shutdown and destination observations.
- given: run `responder PORT answer 4096` under a default signal disposition
  and an empty mask. Perform the TCP synchronization exchange and send
  truncated, empty, wrong-tag and wrong-length datagrams before sending
  `Q87654321` on a separate UDP socket.
- expect: the UDP socket receives `A87654321` from the responder. The prior
  frames do not receive replies. Send `SIGTERM`; in a fresh run, repeat
  with `SIGINT`. In both runs the final line is `stopped` and the wait
  status is a normal exit with code zero.
- why: the live exchanges precede signal delivery; a missing termination
  claim gives a signal wait status instead of the checked clean stop.

The package laws are separate from these finite cases. This seed does not
claim native parity, official conformance-runner execution, or CI.
