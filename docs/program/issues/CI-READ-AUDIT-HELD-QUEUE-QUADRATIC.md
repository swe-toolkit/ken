---
id: CI-READ-AUDIT-HELD-QUEUE-QUADRATIC
title: "One CI shard spends 30 minutes in the read audit after its tests have passed, because draining a long queue of held trace records takes quadratic time. Make it linear"
status: ready
owner: verify
size: S
tier: T2
gate: none
depends_on: []
blocks: []
github: null
origin: "CI capacity on the Verify ring (operator 2026-12-13). Measured by the Steward on runs 51802365670, 51802512008 and 51814358246, 2026-12-25."
---

# The read audit drains its held records in linear time

## Objective

The step "Audit executed test reads and build inputs" takes minutes on no shard.
Today it alone sets the length of a full CI run.

## Fixed inputs

- **The cost.** In run 51802512008 the step took 1,785 s on shard 2 and between
  11 s and 102 s on the other twelve. In run 51802365670 shard 2 passed its
  tests at 15:22 and ended at 15:58; the other shards had ended by 15:38.
- **Where.** The time goes to one trace, of a `ken-cli` binary between
  `px11_datagram_socket` and `rt_native_closure_argument_curried` in name order.
  The output is buffered, so the log does not say which one.
- **The cause, by measurement on a made trace.** `trace_records` in
  `scripts/ci_read_audit.py` holds every record behind an unfinished `clone` or
  `vfork` in the dictionary `queued`, and then takes them out with
  `next(iter(queued))` and `pop`. In a plain dictionary each `next(iter(...))`
  walks over all entries removed before it. With `collections.OrderedDict` it
  does not:

| Records held behind one `vfork` | As it is | `OrderedDict` |
|---|---|---|
| 20,000 | 0.43 s | 0.23 s |
| 40,000 | 1.03 s | 0.34 s |
| 80,000 | 3.43 s | 0.79 s |

- **Not measured:** that the slow trace of shard 2 holds such a queue. CI does
  not keep the traces.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

`queued` keeps its order and gives up its first entry in constant time. No
finding, message or verdict of the audit changes.

## Acceptance

- **AC-1.** A row in `scripts/test-ci-read-audit.py` with a made trace of many
  records behind one unfinished `vfork`. It fails on the old code by a ratio of
  times between two sizes, not by an absolute limit. The other rows of that file
  pass unchanged.
- **AC-2.** The handoff names the slow trace, or says that the cause is another
  one. A local run of the audit on one of the listed binaries is enough; no
  population run.
- **AC-3.** In this package's own CI run the step takes under 180 s on every
  shard. If the run selects too few tests to show it, the next full run is read
  instead.

## Stop

- The slow trace holds no long queue. Report what it does instead, with its
  size.

Checks: 4 fired: the function was run as it is and with the change, on the same
made traces; the records that came out are equal in number and in the first 50.
8 fired: a limit in seconds would also pass on the old code with a small trace,
so AC-1 asks for a ratio.
