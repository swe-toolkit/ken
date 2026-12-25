---
id: RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC
title: "A native program that runs out of stack dies of a bare SIGSEGV, exactly like a memory fault in the runtime. Name the stack on stderr"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC]
blocks: []
github: null
origin: "language-implementer evt_5xgvp2dr60d94. Steward-measured and framed 2026-12-25."
---

# Running out of stack says so

## Objective

When a native program exhausts its stack, its stderr says so in one line, and
it still ends abnormally. Today nobody can tell it from memory corruption.

## Fixed inputs (language union `6049eed3a`)

- **An ordinary program does it.** `a3c1.ken` maps a small function over the
  octets of its argument by plain recursion. With 2,000 octets it is right;
  with 20,000 it dies of SIGSEGV with an empty stderr. `ken run` is right on
  20,000.
- **It is not a defect of the recursion.** The recursive call is not a tail
  call, so each octet needs a frame. The missing line is the defect.

Evidence: `/workspaces/ken/tmp/stw-frame.d19P/`. If a fixed input is false on
the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: how the program recognises that the fault
address belongs to its own stack's guard, on which stack the handler runs, and
what happens to a program that has handed a signal to Ken's signal operations.
Then one line on stderr that names the stack and its limit.

## Acceptance

- **AC-1.** `a3c1` with 20,000 octets on a stated 8 MiB stack prints the line
  and dies of a signal. With 2,000 octets it prints nothing extra.
- **AC-2.** A SIGSEGV that does not come from the stack prints no such line and
  ends as it does today.
- **AC-3.** The landed native rows pass, and CI is green.
- **Mutation.** Removing the address test reddens AC-2.

## Stop

- The handler allocates, takes a lock or calls code that is not safe in a
  signal handler.
- The repair raises the stack limit.

Checks: 8 fired: dying of SIGSEGV is what the failing program does too, so
AC-1 reads the line, and AC-2 holds the other case.
