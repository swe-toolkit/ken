---
id: RT-NATIVE-SERVICE-LOOP-THROUGH-A-STEP-CONSTANT-STACK
title: "The native datagram_probe responder keeps 87 KiB of stack for every datagram it answers, so it dies with SIGSEGV after about 90 answers. Run its event loop in constant stack and a bounded number of nodes"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK, RT-NATIVE-PER-ITERATION-NODE-RELEASE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "runtime-implementer evt_580srd0v6gs4x, measured on the native datagram_probe; cause narrowed by the Steward 2026-12-27. L1 runtime, Linux ABI program."
---

# A service loop that passes its next turn along does not grow

## Objective

The native `datagram_probe` responder answers for as long as its own budget
lets it, on the default 8 MiB stack. A native event loop that hands its next
turn to a helper as an argument runs in constant stack and a bounded number of
invocation nodes.

## Settled inputs (measured 2026-12-27)

Executable: `/workspaces/ken/tmp/twonext/dp/ken-starter`, on the usual profile
of 65,536 nodes. The logs and scripts are in
`/workspaces/ken/tmp/stw-dgstack.qAQY`.

- **Stack.** SIGSEGV after 92 answers on 8 MiB, 44 on 4 MiB and 20 on 2 MiB.
- **The same eight frames stay for each answer,** 87,472 bytes together
  (`bt.txt`, `map.py`). From the outermost inwards, with the unit's number and
  the size of its frame: 36 (1,712), 66 (26,640), 118 (14,640), 118 (14,640),
  115 (1,392), 117 (1,072), 66 (26,640), 34 (736).
- **In the source** (`examples/datagram_probe/datagram_probe.ken`) the loop is
  `idle_server`, `idle_events`, `receive_request`, `server_datagrams`, then
  `next`, and back to `idle_server` through `next_wait`. Two functional
  arguments carry the next turn. Which unit is which function is not
  established.
- **Every one of these calls is in tail position in the source.** After each
  call the compiled unit tests a status and copies words into its caller's
  frame. The build has one tail-call cycle, `ken_tail_cycle_70`, and none of
  these units runs in it.
- **Nodes.** With an unlimited stack the responder gives 1,356 answers, 16 MiB
  of stack for every 190, and then exits 1 without a message. So its nodes are
  not released either.
- **The client** exits 1 after 200 exchanges with a stack of 2.6 MiB, so it
  runs out of nodes, not of stack.
- **`ken run`** does not stop in any of these cases.

If a settled input is false on the landed base, stop and report the mismatch; do
not build around it.

## Deliverable

1. **AC-0, ruled: `evt_25s9zy445vvzg`.** The calls stay calls because
   `match_tail_call` (`self_tail_call.rs`) refuses every frame that holds the
   record of a returned step. Such a call may become a loop, and the record moves
   with it, if both records have the same two sizes or neither frame has one.
   `returned_vis.rs` stays as it is. The ruling lists the unit rows, the
   mutations, a new observation `with_kept_loop_call_observations`, and four
   reasons to come back. A prototype answers 700 of 700 datagrams.
2. The repair, for this shape in general and not for one example.

## Acceptance

- **AC-1.** A small program with this loop (events from a list, a helper that
  performs an operation for each reply and then the next turn that it was given)
  equals `ken run` at a number of turns that kills the base on 8 MiB. State the
  base's limit.
- **AC-2.** The responder's stack is the same after 20 answers and after 150
  (`VmStk`), and its row answers 150 exchanges on the default stack.
- **AC-3.** The responder's nodes do not grow with its answers, and the client's
  not with its exchanges. The client needs no second package. The handoff says
  what recursion still takes about 300 bytes of its stack for each exchange.
- **AC-4.** A call with work left after it stays a call: a turn inside an open
  bracket still releases its resource after the turn. The landed rows of
  `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK` stay green.
- **AC-5.** The limit stated in `examples/datagram_probe/README.md` goes; where the
  README speaks of long runs it gives the client's count on 8 MiB. CI is green.

## Stop

- The repair needs a kernel change, a new trusted primitive or a change to a
  bracket's settlement contract.
- A program that builds today is refused.

Checks: 4 fired: the frames were read from a backtrace of the native responder
and matched with the object file's symbols, not inferred. 8 fired: with an
unlimited stack the program goes on past 92 answers, so the stack is what kills
it first; it still stops at 1,356, so a repair of the stack alone would not
meet the objective.
