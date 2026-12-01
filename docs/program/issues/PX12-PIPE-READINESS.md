---
id: PX12-PIPE-READINESS
title: "Spec 38 §1.16.2 refuses PipeRead and PipeWrite as readiness members, so a Ken supervisor that holds a child's stdout, stderr and stdin cannot wait for whichever pipe is ready and must block on one of them. Admit parent pipe ends as readiness members, PipeRead for readable and peer-closed and PipeWrite for writable, on the host and interpreter lanes, the native lane keeping its existing typed refusal"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [PX12-NONBLOCKING]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed scope: readiness resources, explicit registration). Spec 38 §1.16.4 names PX12-PIPE-READINESS as a readiness successor. Operator 2026-11-27: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# Pipe ends as readiness members

## Objective

A Ken program that runs a child with piped stdout, stderr and stdin can
register those parent ends in a readiness set and wait for whichever is
ready: a `PipeRead` end reports readable and peer closed, and a
`PipeWrite` end reports writable. The interpreter and host lanes run it;
the native lane keeps the existing typed readiness refusal.

## Settled inputs (main `417fa5a0b`; anchors re-checked at release)

- **The successor is named.** Spec 38 §1.16.4
  (`spec/30-surface/38-ffi-io.md:2622`): "`PX12-PIPE-READINESS` adds
  `PipeRead` (readable and peer closed) and `PipeWrite` (writable)."
- **Pipes are refused today.** §1.16.2 step 2 (`:2476`) refuses `PipeRead`
  and `PipeWrite` with `ResourceHostIO IOError.Unsupported`. The interest
  table (`:2448`-`:2453`) admits only socket kinds and `ChildProcess`. The
  host mirrors both: `check_fit`
  (`crates/ken-host/src/effect_v1/readiness.rs:44`) and `member_fd` (`:177`) return the refusal and no descriptor for
  `ResourceOwnerV1::PipeRead` and `PipeWrite`.
- **The pipe operations.** `take_stdin`, `take_stdout`, `take_stderr`,
  `read_pipe`, `write_pipe`, `close_pipe_read` and `close_pipe_write`
  (`:1210`-`:1228`) are owned by the child bracket. The host reads and
  writes with one blocking `read` or `write` (`crates/ken-host/src/process_v1.rs:316`,
  `:326`).
- **Linux pipe readiness differs from sockets.** A pipe's read end reports
  writer closure as `EPOLLHUP`, not `EPOLLRDHUP`. A write end reports
  `EPOLLERR` when the reader closes. A blocking pipe `write` larger than
  the free capacity blocks after `EPOLLOUT`.
- **The native lane is L1's.** Readiness is already `RepresentedUnavailable`
  natively with `N0001` (§1.16.4); this node adds no native row.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 38 §1.16.2 and §1.16.4, the host readiness admission and descriptor
lookup for pipe owners, the interpreter rows, conformance seeds, and
paired tests. No new operation, no native lowering.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - the registered and reported epoll bits for `PipeRead` with
    `ReadableInterest` and `PeerClosedInterest`, and for `PipeWrite` with
    `WritableInterest`, given that pipes report closure as `EPOLLHUP`;
  - what writable promises for `write_pipe`, given that a blocking write
    larger than the free capacity blocks; whether that needs the
    nonblocking write from `PX12-NONBLOCKING`, or a bound on the span;
  - how a pipe end closed or released while registered is reported
    (`MemberReleased`), including release at child-bracket exit;
  - the consumer census per §1.16.4.
- **AC-1, behavior.** Interpreter rows on a real child:
  - a set holding the child's stdout and stderr reports only the end the
    child wrote, and `read_pipe` on it returns those bytes;
  - after the child closes stdout, the stdout end reports peer closed (or
    readable, as AC-0 rules) and `read_pipe` returns `ReadEof`;
  - a stdin end reports writable while the pipe has room;
  - a pipe end closed by `close_pipe_read` while registered is reported
    as released;
  - an existing socket registration still behaves as §1.16 states.
- **AC-2, refusal.** `FsHandle`, `Buffer`, `Mapping`, `SpawnPlan` and
  `ReadinessSet` are still refused with `Unsupported`, and an interest
  that does not fit a pipe direction (`WritableInterest` on `PipeRead`)
  is refused with `InvalidInput`.
- **AC-3, mutation.** Return no descriptor for `PipeRead` in the host
  lookup (or register the socket bit for pipe peer closure). The matching
  AC-1 row reddens and the socket row does not. Restore byte-identically.
- **AC-4.** Every touched target passes on the exact candidate by name
  (COORDINATION §12), re-run by QA there. Full-workspace CI is green on
  the exact candidate.

## Stop conditions

- Writable cannot be made true for `write_pipe` without changing its
  blocking contract.
- The design needs a new operation, native lowering, a kernel rule or a
  trusted postulate.
- Admitting pipes changes an existing socket or child registration's
  reported events.

Checks: 4 fired. I read §1.16.2's table and step 2, and the host
`check_fit` and `member_fd` on `417fa5a0b`; both refuse pipe kinds.
8 fired. AC-1's peer-closed row fails if the host registers `EPOLLRDHUP`
alone on a pipe, and AC-3's lookup mutation fails the stdout row while
the socket row stays green.
