---
id: RT-NATIVE-RECURSIVE-FUNCTION-FRAME
title: "The landed merge of stack slots does not cover slots that hold decoded integers, so a recursive function with several run-time branches keeps a large frame. Second step, only if one is still needed"
status: closed
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-ARGUMENT-EVALUATED-ONCE]
blocks: []
github: null
origin: "language-implementer evt_5xgvp2dr60d94 and Architect evt_173n5cdjtpm2a, on the crash of base64. Steward-framed 2026-12-25."
---

# Slots for decoded integers are merged too

## Closed without work (2026-12-26)

`LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` left nothing to do. Built with a compiler
that contains it, on an 8 MiB stack: `enc.ken` is right at 15, 18, 1,000, 3,600
and 5,000 octets, and `d6c4.ken` equals `ken run` at 500, 2,000 and 4,000.

## Before the kick

**`LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` may leave nothing to do here.** The
Steward measures these two programs on its landed base. If both are right, this
node closes without work.

- `enc.ken` with 1,000 octets on an 8 MiB stack.
- `d6c4.ken` with 2,000 octets on an 8 MiB stack.

## Fixed inputs (language union `6049eed3a`)

- `enc.ken` writes the base64 of its argument. Natively built it is right up
  to 15 octets and dies of SIGSEGV at 18. Its one large frame belongs to
  `from_host`, 489,952 bytes for each octet. The cause is copied code, which
  the package above repairs.
- **What fills that frame** (`evt_173n5cdjtpm2a`): named slots, not spilled
  values. Those the Architect could identify hold decoded integers and integer
  results, which the merge of `RT-NATIVE-UNIT-FRAME-SIZE` does not cover.
- `d6c4.ken` recurses over a list and puts four answers of a 64-arm function
  before the recursive answer. Its frame is 28,480 bytes, and it dies at 2,000
  octets.

Programs: `/workspaces/ken/tmp/language-bind-parameter/h1/enc/` and
`/workspaces/ken/tmp/stw-frame.d19P/`. If a fixed input is false on the landed
base, stop and report the mismatch.

## Deliverable

The landed merge covers the slots of decoded integers and integer results
whose uses never overlap, with its check on the finished code.

A frame for each octet stays, because the recursion is not a tail call. Only
its size is in scope.

## Acceptance

- **AC-1.** The program that failed before the kick is right at the length
  given there, on a stated 8 MiB stack, and equals `ken run`.
- **AC-2.** The handoff gives the largest frame of that program, `supervisor`
  and `line_service`, before and after.
- **AC-3.** The landed native rows pass, and CI is green.
- **Mutation.** Undoing the repair reddens AC-1.

## Stop

- The repair raises the stack limit, or starts a thread with a larger stack.
- The repair changes the order in which a program's effects or faults run.

Checks: 1 fired: the Steward's small programs agreed with the wrong cause,
because frame size follows code size in all of them; the Architect separated
`from_host` from the encoder.
