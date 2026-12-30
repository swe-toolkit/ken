---
id: RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET
title: "A native program that puts 40,000 octets into a buffer with one thaw crashes: the length of the span is counted by a recursion over a list of the octets"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-MOST-PROGRAMS-ARE-LOWERED-TWICE]
github: null
origin: "runtime-implementer 2026-12-29, evt_5a2958xjpttn2, beside RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT. Steward-framed 2026-12-29. L1."
---

# A thaw of any length the buffer holds

## Objective

One `thaw` of 1 MiB, the largest buffer, works natively in the starter profile and
with a stack of 8 MB. Its memory does not grow with a cell for each octet.

## Fixed inputs (compiler and runtime of UNION-48, starter profile)

- **The program** reads a block from standard input, puts it into a buffer with
  `thaw`, takes it out with `freeze` and writes it:
  `/workspaces/ken/tmp/answers/b/full.ken`; `nofreeze.ken` beside it has no `freeze`
  and fails too. `ken run` is right for every size.

| Octets in one `thaw` | Native |
|---|---|
| 1,000 and 32,768 | right |
| 40,000, 50,000 and 60,000 | segmentation fault |
| 65,535 and 65,536 | exit 1, no message |

- **The likely cause, read in the source:** the prelude gives the new span its length
  with `private_thaw_budget (bytes_to_list bytes)`. That makes a list of the octets
  and then a `Nat` with a recursion that is not a tail call: cells and stack for each
  octet. A read into a buffer does not do this; its span gets a number that the host
  answered.
- **A second cause, found by the implementer** (`evt_7ckzsd9drpayc`): the length of
  any span is turned into an `Int` by a recursion that is not a tail call. So
  `readAt` and `freeze` of 40,000 octets crash without a `thaw`.
- **Refusals happen before the host is asked** (`private_thaw_admitted`): a negative
  start, no octets, and a range past the end answer `InvalidBounds`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled** (`evt_7ckzsd9drpayc`): two commits. The first makes the length of a
  span a tail call; it lands alone. The second lets the host's answer to a `thaw`
  carry the count, with the text of chapter 38 (`evt_4tvndpgr83vbe`,
  `evt_chzmdvgwt7bm`).
- **AC-1.** Native and `ken run` give the same octets for one `thaw` of 40,000,
  65,536 and 1,048,576 octets, in the starter profile and with a stack of 8 MB. The
  program compares or writes them inside the body of the buffer; octets carried out
  of the body have a limit of their own, which the handoff names.
- **AC-2.** The peak memory for a `thaw` of 1 MiB is less than 8 MiB above that for a
  `thaw` of one octet with the same buffer and input.
- **AC-3.** The three refusals, and the span's length, are as today in both lanes.
- **AC-4.** Mutations, each red: the old count is back; the count is one too small.
  CI is green.

## Stop

- The repair needs a new axiom or a new host operation: then the Architect rules
  first.
- The crash stays after the count is gone: report where it comes from.

Checks: 4 fired: `private_thaw_budget` was read in `prelude.rs`. 6 fired: seven sizes
run, on one program; the cause is read, not traced.
