---
id: RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION
title: "A program that performs a few steps and then loops over a resource is refused natively when its whole answer is bound: the loop's bracket cannot settle inside a frame that belongs to the steps before it"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CARRIED-SUFFIX-DEPTH-REACHED]
blocks: [RT-NATIVE-WRITE-AFTER-A-KEPT-QUOTIENT]
github: null
origin: "research evt_5trrsnzhhh69r: the next refusal of datagram_probe after the depth bound. Steward-framed 2026-12-26."
---

# A loop that opens a resource, after some preparation

## Objective

`datagram_probe`, one of the four programs of the Linux ABI exit, gets past the
refusal N0001 "a root Deferred bracket settlement cannot settle locally inside a
pending-Vis frame". The shape is ordinary: prepare a few things, any of which
can fail, and then serve in a loop.

## Fixed inputs

- **The smallest program:** `q/y1.ken` in
  `/workspaces/ken/tmp/research-suffix.BEZW/`, 35 lines, console and
  `withBuffer` only. It is refused with the usual depth bound of 16, in five
  seconds. `ken run` writes three lines and exits 0.
- **All four parts are needed.** Each neighbour differs from `y1` in one thing,
  builds, and equals `ken run`:

  | Program | Change |
  |---|---|
  | `y3` | two steps before the loop in place of three |
  | `y4` | the first step's answer is not matched, so it cannot stop early |
  | `y5` | one bracket in place of the loop |
  | `y6` | the three steps in a procedure of their own, whose answer is matched |
  | `x1` | no bind around the whole |

- **The program's own bracket** is `with_socket_accept_nonblocking` in
  `accept_stream` (`datagram_probe.ken:734`). Its three steps are the
  registrations in `server_members`.
- **Where:** `unowned_root_deferred_settles_locally`,
  `lowering/bracket_emission.rs:62`. RT-NATIVE-NESTED-BRACKET-CONTINUATION-SHAPES
  let such a bracket settle when nobody returns into it and its continuation is
  not entered by a transfer. Here nobody returns into it either, but the
  continuation is entered by a transfer, because it is placed in the loop's own
  function (`k_is_transferred`, `lowering/brackets.rs:271`).
- **The frame does not belong to the bracket.** The plan lists the loop's
  function among the units that return through the first step's owner. Without
  the frame the same transfer builds (`y3`), and with the frame but without the
  transfer it builds too (`y5`).
- **Not measured:** whether the program would be right if the refusal were
  lifted.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling (Architect, `evt_6y0g53jpxxjwr`)

- **The bracket may settle there.** A function that has the frame, with a
  bracket that has no owner, uses the bracket up inside itself. How the
  continuation is entered says nothing about who waits for the bracket. The
  condition `k_transfer_claims().is_none()` goes.
- **The refusal behind it.** A loop that does something in the bracket and
  something after it is then refused with N0004, "a call-result obligation's
  Result load is reachable without the current producer or after a clobber".
  After a call returns, the code copies the pending record first and loads the
  answer second. The answer is now loaded first. This is the text of
  RT-NATIVE-FREEZE-WRITE-THEN-RECURSION, whose five programs become rows here.
- **A third check read the same load** (`evt_12v5qh2pgrqvt`). It counted branches
  before the answer's load; it now names the call's own status and trap branches.
- **The loop's answer needs its `Ret`** (`evt_3fkzvjxp4t998`). The planner listed
  only the contexts of installed rows, so a context that an owner resumes later
  handed on the bare answer, and the program trapped. The first commit must not land
  without this repair. Row `nb`: `y1` with a loop that only prints.
- `outer` is another question: RT-NATIVE-PREPARED-LOOP-IN-A-BRACKET-BODY.
- Reference: `b4aa6b94cf5e32da9c8faa2486a21165b835ed31`, branch
  `architect/loop-bracket-ruled`, four commits.

## Acceptance

- **AC-1.** `y1` builds and equals `ken run`: output, exit code, and the order of
  acquire and release. So does a form whose loop performs a write in the bracket
  and stops early, and a form whose first step fails. `y1` is red without the
  change.
- **AC-2.** The five neighbours stay green, as rows.
- **AC-3.** The programs of the ruling's table are rows, among them the five of
  FREEZE-WRITE. No source program keeps the first refusal; the forced-Deferred
  tests are its rows. Each of the four changes put
  back alone is red. `g01`, a small server that builds today, is a row and stays
  equal.
- **AC-4.** `datagram_probe`: the handoff gives its next refusal, or that it
  builds, or that the build did not finish with the time after which it was
  stopped.

## Stop

A step of the preparation runs twice, or a release is lost or comes in another
order, in any of these programs: back to the Architect with the program.
