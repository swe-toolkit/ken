---
id: PX12-NONBLOCKING
title: "Spec 38 §1.16 admits level-triggered readiness waits, but every stream and datagram operation still blocks, so a Ken program that waits for readiness and then drains a socket can block on the drain, and edge-triggered and one-shot registration stay refused because without a nonblocking drain they lose wakeups. Admit nonblocking stream and datagram operations that answer a typed WouldBlock, then the EdgeTriggered and OneShot registration modes with a one-shot re-arm, on the host and interpreter lanes, the native lane refusing the new operations by typed cause"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed scope: nonblocking-mode transitions, explicit one-shot/level/edge registration). Spec 38 §1.16.4 names PX12-NONBLOCKING as the readiness slice's successor. Operator 2026-11-27: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Native parity is an L1 successor. Steward-filed per COORDINATION section 2."
---

# Nonblocking sockets and edge readiness

## Objective

A Ken program can register a socket for readiness, wait, and drain it
without blocking: a nonblocking receive, send or accept on a socket with
nothing to do answers a typed `WouldBlock` rather than waiting. With
that in place, `EdgeTriggered` and `OneShot` registration are admitted,
with a re-arm operation for a one-shot member. The interpreter and host
lanes run them; a native build refuses them with a typed cause.

## Settled inputs (main `ca20ff477`; anchors re-checked at release)

- **The successor is named.** Spec 38 §1.16.4
  (`spec/30-surface/38-ffi-io.md:2617`): "`PX12-NONBLOCKING` adds
  nonblocking stream and datagram operations with `WouldBlock` before
  adding `EdgeTriggered` and `OneShot` registration and a one-shot re-arm
  operation." §1.16.2 (`:2464`) admits only `LevelTriggered` and refuses an
  unknown mode code; edge and one-shot "require the nonblocking successor:
  otherwise a client can lose a wakeup or block after draining a
  descriptor". `ReadinessMode` is at `:2375`.
- **Every operation blocks today.** `receive_socket` (`:1634`),
  `send_socket` (`:1637`), `with_socket_accept` (`:1624`),
  `send_datagram` and `receive_datagram` (`:1823`, `:1826`) have no
  nonblocking form. §1.13 (`:1787`) and §1.13.1 (`:1899`) leave nonblocking
  mode and nonblocking receive to PX12.
- **`WouldBlock` has no carrier.** The prelude's `IOError`
  (`crates/ken-elaborator/src/prelude.rs:1102`) has no `WouldBlock` case.
  §1.3 (`:714`) says "`WouldBlock` belongs to PX12 and is not a PX8
  progress status", and the progress/error partition there must not
  change.
- **The op tables.** Net runs `0x0701` through `0x070E` (`:1777`-`:1781`);
  Readiness is family `0x09`, `0x0901` through `0x0904` (§1.16.1). The
  consumer census in §1.16.4 (op inventory, availability and admission
  tables, codecs, C ABI catalog, checked pairs, lifetime plans, native
  rosters) applies to any new operation.
- **The native lane is L1's.** New operations are
  `RepresentedUnavailable` with the existing `N0001` refusal, as §1.16.4
  does for the readiness operations.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 38 (§1.13, §1.13.1 and §1.16), the host and interpreter
implementation, the typed native refusal, conformance seeds, and paired
tests. No native lowering.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - how nonblocking is expressed: separate operations, a per-call mode, or
    a resource-level transition, and which operations gain it;
  - where `WouldBlock` lives (an `IOError` case or a result constructor)
    without changing the §1.3 progress/error partition, and the
    `error_transience` and retry classification it takes;
  - the `EdgeTriggered` and `OneShot` mode codes, the re-arm operation's
    code and signature, and how a fired one-shot member is reported;
  - the native refusal seat and cause;
  - the consumer census per §1.16.4;
  - whether this is one candidate or two increments (nonblocking, then the
    modes).
- **AC-1, behavior.** Interpreter rows:
  - a nonblocking receive on a connected stream with no data answers
    `WouldBlock`, and the same receive after the peer writes returns the
    bytes;
  - a nonblocking accept on a listener with no pending connection answers
    `WouldBlock`;
  - an edge-triggered member written twice before one wait is reported
    once, and after a full drain to `WouldBlock` a further write is reported
    again;
  - a one-shot member is reported once and not again until re-armed;
  - a level-triggered member still behaves as §1.16 states.
- **AC-2, native refusal.** Building each AC-1 program natively fails with
  the typed cause; the stream-only native control still builds and runs.
- **AC-3, mutation.** Make the nonblocking receive block instead of
  answering `WouldBlock` (or make one-shot re-report without re-arm). The
  matching AC-1 row reddens and the level-triggered row does not. Restore
  byte-identically.
- **AC-4.** Every touched target passes on the exact candidate by name
  (COORDINATION §12), re-run by QA there. Full-workspace CI is green on
  the exact candidate.

## Stop conditions

- `WouldBlock` cannot be carried without changing the §1.3 progress/error
  partition.
- The design needs native lowering, a kernel rule or a trusted postulate.
- An existing blocking operation's contract changes.

Checks: 4 fired. I read §1.16.2 and §1.16.4 and the prelude `IOError` on
`ca20ff477`; the modes are refused pending this node and `WouldBlock` has
no case. 8 fired. AC-1's edge row fails if the mode is level-triggered in
disguise (two reports), and the one-shot row fails if re-arm is a no-op.
