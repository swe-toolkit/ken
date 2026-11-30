---
id: PX12-READINESS-WAIT
title: "PX12 is the Linux ABI program's last committed slice, and nothing of it exists: spec 38 leaves nonblocking and readiness as subsequent work (§1.13, §1.13.1), so a Ken program serving several sockets or a child must block on one of them and cannot wait for whichever is ready first or give up at a deadline. Admit a readiness set on the host and interpreter lanes: register held stream, listener, datagram and child resources with a typed interest, and wait for the next ready resource with the deadline and its expiry carried in the operation type, the native lane refusing the new operations by typed cause"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: []
blocks: [PX12]
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed scope: readiness resources, explicit registration, cancellation and timeout in the operation type). Operator 2026-11-27: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" The interpreter and host halves do not touch native lowering; native parity is an L1 successor, as for PX11. Steward-filed per COORDINATION section 2."
---

# Waiting for whichever resource is ready first

## Objective

A Ken program holding several stream, listener, datagram or child
resources registers them in one readiness set, each with a typed interest,
and waits for the next ready one until a monotonic deadline. The wait's
result type says which resource is ready and for what, or that the
deadline passed. Expiry is a constructor of the result, not an error code
or a prose convention. It runs on the interpreter lane under the existing
capability and resource-release rules. A native build of such a program
refuses at build time with a typed cause that names the operation.

## Settled inputs (main `8a3349741`; anchors re-checked at release)

- **The committed scope.** PX12 (`docs/program/issues/PX12.md`; program
  `10-linux-abi-completion.md:176`) commits nonblocking transitions,
  `epoll`/`eventfd`/`timerfd`/`signalfd` resources, explicit
  one-shot/level/edge registration, and "cancellation and timeout in the
  operation type rather than in prose". This node is its first slice.
- **The spec leaves it open.** Spec 38 §1.13 (`38-ffi-io.md:1785`) and
  §1.13.1 (`:1896`) name nonblocking and readiness as PX12 work.
- **What can be registered already exists.** The resource kinds
  `ChildProcess` (wire tag 4), `SocketListener` (7), `SocketStream` (8) and
  `SocketDatagram` (9) are at `abi_v1.rs:1687`-`:1692`. A held child's pidfd
  comes from `PX10-PIDFD-CHILD-SIGNAL`.
- **The deadline exists.** Spec 38 §1.15 (`:2299`) gives the monotonic
  clock and `sleep_until`, so a deadline is a monotonic instant, not a
  duration in prose.
- **The op table.** The Net family ends at `0x070E`, and `ResolveName` is
  `0x0801` (`effect_v1.rs:113`). A new family follows the same codec, trace
  wire and availability rosters.
- **The native lane is L1's.** No native lowering is in scope. The new
  operations are `RepresentedUnavailable`, with a typed native refusal, as
  PX11's slices were.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

- Spec 38: a new §1.16 stating the readiness-set resource, registration
  with its interest family, the wait and its result type, the op codes, the
  resource kind, release, and error context.
- The host implementation (`epoll` over the held descriptors) and the
  interpreter execution.
- The typed native refusal.
- Conformance seeds, and paired tests that run both lanes.

Out of scope: `eventfd`, `timerfd` and `signalfd` resources, nonblocking
mode transitions on existing operations, and native parity. AC-0 splits
them into PX12 successors.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - the operation set and order, the op family and codes, and the
    readiness-set resource kind and wire tag;
  - the interest family (readable, writable, peer closed, child exited) and
    the registration mode (level, edge, one-shot): which ship in this slice
    and how each is typed;
  - the wait's result type, including the expiry constructor and how a
    released or deregistered member is reported, and how cancellation is
    expressed in the type;
  - the native refusal seat and cause;
  - the census of consumers of the op tables and resource kinds (codec,
    trace wire, availability rosters, `executor_admits`, spec rosters);
  - the split of the remaining PX12 scope into successors.
- **AC-1, behavior.** Interpreter rows:
  - two connected stream pairs, data written to the second only: the wait
    returns the second, readable, and the first is not reported;
  - a listener with a pending connection is reported ready to accept;
  - a held child that exits is reported as child exited;
  - an empty or idle set with a near deadline returns the expiry
    constructor, and does so no earlier than the deadline;
  - registering a released resource, or waiting without the grant that the
    member needs, refuses with a typed error before any syscall.
- **AC-2, native refusal.** Building each AC-1 program natively fails with
  the typed cause. A stream-only program in the same suite still builds and
  runs natively.
- **AC-3, mutation.** Make the wait report the first registered member
  instead of the ready one. The two-pair row reddens and the expiry row does
  not. Restore byte-identically.
- **AC-4.** Every touched target passes on the exact candidate by name
  (COORDINATION §12). QA re-runs it there. Full-workspace CI is green on
  the exact candidate.

## Stop conditions

- The design needs a trust or kernel change. That is an operator stop.
- Expiry or cancellation can be expressed only as an error code or a
  documented convention, not in the result type.
- A row needs a change to an existing operation's behaviour or wire.

Checks: 4 fired. I read the resource-kind table, the op table's tail, and
spec 38's §1.13, §1.13.1 and §1.15 on `8a3349741`. No readiness operation
exists, and each registrable kind does. 3 fired. I grepped `crates/` and
spec 38 for `epoll`, `eventfd`, `timerfd` and `signalfd`, and found only a
test's `O_NONBLOCK`. 8 fired. The two-pair row separates a wait that
reports the ready member from one that reports any member, and the expiry
row separates a typed expiry from a hang or an error.

## Symptom inventory

1. The AC-0 census omitted tests that hand-enumerate a closed population or
   the next free tag of an extended enumeration (ResourceKind role list,
   binding-role byte, an IR byte snapshot downstream of the population).
   Keyed on: the constructor set of an enumeration the WP extends.
