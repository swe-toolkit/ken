---
id: PX12-EVENTFD
title: "Spec 38 §1.16.4 names PX12-EVENTFD as a readiness successor, but Ken has no event-counter resource, so a single-threaded Ken service cannot wake its own readiness wait from a completed step or count pending work in a registrable descriptor. Add a nonblocking eventfd resource, its open, read and write operations, and ReadableInterest registration on the host and interpreter lanes, the native lane keeping its typed refusal"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [PX12-NONBLOCKING]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed scope: epoll/eventfd/timerfd/signalfd resources). Spec 38 §1.16.4 names PX12-EVENTFD. Operator 2026-11-27: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# An eventfd counter is a readiness member

## Objective

Ken source can open an event counter, add to it, read and reset it, and
register it in a readiness set with `ReadableInterest`. A wait reports
the counter ready exactly when its count is nonzero. The host and
interpreter lanes run it; native builds refuse it with the existing
typed `N0001` represented-unavailable refusal.

## Settled inputs (main `0a9a3b6eb`; anchors re-checked at release)

- **Readiness contract.** Spec 38 §1.16 (`:2531`): public types and
  operations §1.16.1 (`:2548`), the interest table in §1.16.2
  (`:2631`-`:2636`), lane refusal and successors §1.16.4 (`:2784`,
  successor sentence `:2833`). A set confers no authority and its
  operations visit `[FS]` (`:2574`).
- **No eventfd today.** `ResourceKindV1` (`effect_v1.rs:1215`) ends at
  `ReadinessSet`; no crate mentions `eventfd`. Readiness host ops are
  `0x0901`-`0x0904` (`effect_v1.rs:118`); fit is `check_fit`
  (`effect_v1/readiness.rs:44`) and the member descriptor is `member_fd`
  (`:171`).
- **Single-threaded.** The descriptor must not block the only thread:
  read on a zero count and a write that would overflow must return
  `WouldBlock`, the result `PX12-NONBLOCKING` introduced.
- **Builds on `PX12-NONBLOCKING` Inc B.** Inc B adds the mode allow-list
  and `ReadinessRearm` in the same files; this WP starts from its landed
  tree and AC-0 rules whether `EdgeTriggered` and `OneShot` fit the new
  kind.
- **Kind census.** Kind lists sit in spec 30 (ledger, taxonomy), 33, 38,
  39 and 71-assumption-boundary, and in the seeds `seed-readiness-wait`,
  `seed-resource-lifetime`, `seed-modules` and `taxonomy/minimality`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 38 text and kind lists, CV seeds, the host and interpreter
operations, the elaborator prelude and `Capability.System` exports, the
lifetime plan, and tests. No native lowering beyond exhaustive
unavailable arms.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - the kind name, the operations and their signatures, the effect row
    and grant (a counter has no outside authority), and the op codes;
  - the counter's width and initial value, and whether semaphore mode
    is in scope;
  - which interests and modes fit, with registered and reported bits;
  - the error context case, the lifetime plan, and the consumer census
    of every exact roster and kind count.
- **AC-1, readiness follows the count.** On one set:
  - a counter opened at zero leaves a bounded wait `ReadinessExpired`;
  - after a write of 3, the wait reports `MemberReady` with
    `ReadableInterest`;
  - a read returns 3, the next read returns `WouldBlock`, and the next
    wait expires again.
- **AC-2, refusals are typed.** A write that would overflow the
  counter returns `WouldBlock` without changing the count. Every
  argument AC-0 rules invalid returns `InvalidInput` before any
  syscall.
- **AC-3, the rows bite.** Each mutation is restored byte-identically:
  - register `EPOLLOUT` for `ReadableInterest` on the counter, and
    AC-1's post-write report reddens;
  - drop the zero-count `WouldBlock` mapping, and AC-1's second read
    reddens.
- **AC-4.** A native build using the new operations refuses with
  `N0001` naming the represented-unavailable lane. Each touched package
  test target passes on the exact candidate by name, and full-workspace
  CI is green on the exact candidate.

## Stop conditions

- The contract needs a second thread, a signal handler, a kernel rule
  or a trusted postulate.
- The change alters an existing kind's interests, reported events or
  wire encoding.
- `PX12-NONBLOCKING` Inc B has not landed when implementation starts.

Checks: 4 fired. I read §1.16.1-§1.16.4, `ResourceKindV1`, the host op
table and `check_fit` on `0a9a3b6eb`; no eventfd kind or op exists. 3
fired. I listed the spec and seed files that enumerate resource kinds;
AC-0 owns the full census. 8 fired. AC-1's zero-count expiry before the
write and after the read separates readiness that follows the count
from a member that is always ready.
