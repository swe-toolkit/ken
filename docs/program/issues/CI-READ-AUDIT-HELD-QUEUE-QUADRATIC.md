---
id: CI-READ-AUDIT-HELD-QUEUE-QUADRATIC
title: "One CI shard spends 30 minutes in the read audit after its tests have passed, because each path comparison builds every parent folder. Compare paths as text, and drain held records in linear time"
status: active
owner: verify
size: S
tier: T2
gate: none
depends_on: []
blocks: []
github: null
origin: "CI capacity on the Verify ring (operator 2026-12-13). Measured by the Steward on runs 51802365670, 51802512008 and 51814358246, 2026-12-25."
---

# The read audit compares paths as text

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

- **The larger cause** (`evt_1txv6xbdkd459`). The slow trace is that of
  `rt_fs_follow_within_scope`, which walks 1,100 nested folders. The audit asks
  `Path.is_relative_to` for each read, and since Python 3.12 that call builds every
  parent folder of the path. The whole trace takes 2,084 s with Python 3.13 and the
  linear queue, and 81 s with paths compared as text. Its longest queue holds 1,180
  records, so the queue alone would not make CI faster.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The audit asks whether a path lies in the checkout by comparing normalized text,
in one function. `queued` keeps its order and gives up its first entry in constant
time. No finding, message or verdict of the audit changes.

## Acceptance

- **AC-1.** A row in `scripts/test-ci-read-audit.py` with a made trace of many
  records behind one unfinished `vfork`. It fails on the old code by a ratio of
  times between two sizes, not by an absolute limit. A second row does the same for
  two depths of a path on Python 3.12 or newer, and says so when it is skipped. The
  other rows of that file pass unchanged.
- **AC-2.** The handoff names the slow trace, or says that the cause is another
  one. A local run of the audit on one of the listed binaries is enough; no
  population run.
- **AC-3.** In this package's own CI run the step takes under 180 s on every
  shard. If the run selects too few tests to show it, the next full run is read
  instead.
- **AC-4.** One row with written answers shows that the new function agrees with
  `is_relative_to`: the root, with and without a final `/`; a sibling whose name
  starts with the root's name; a path that leaves through `..`, and one that comes
  back; a relative path; the root `/`.

## Stop

- A finding, message or verdict differs between old and new code on a real trace.

Checks: 4 fired: the function was run as it is and with the change, on the same
made traces; the records that came out are equal in number and in the first 50.
8 fired: a limit in seconds would also pass on the old code with a small trace,
so AC-1 asks for a ratio.
