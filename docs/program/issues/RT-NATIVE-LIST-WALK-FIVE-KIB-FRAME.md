---
id: RT-NATIVE-LIST-WALK-FIVE-KIB-FRAME
title: "An ordinary walk over a list takes 5 KiB of stack for each element natively and dies of SIGSEGV near 1,500 octets: cat -A cannot show a full block"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE]
blocks: []
github: null
origin: "runtime-implementer evt_49whtbyk7jjer, trying more options on the first native cat. Reduced by the Steward 2026-12-27. Steward-framed 2026-12-27."
---

# A walk over 4,096 octets fits the default stack

## Objective

A native program that shows a full block of 4,096 octets with `Data.Text.Visible`
gives the answer of `ken run` on the default 8 MiB stack.

## Fixed inputs

- **The program:** `vis.ken` in `/workspaces/ken/tmp/stw-visstep.EPeN/`, one write
  of `visible_bytes (MkVisibleMode True True True) argument`. It builds on
  `5fb93405b` and with the compiler of
  `RT-NATIVE-KEPT-FUNCTION-MEASURED-WITHOUT-ITS-CONSTANTS`, so it does not wait
  for a native `cat`.

| Octets in the argument | Native, 8 MiB stack |
|---|---|
| 100, 1,000, 1,500 | right |
| 2,048, 4,096 | signal 11 |

- **The frames:** `ken_unit_3` has 5,120 bytes and `ken_unit_4` 1,648. No other
  function of the program has more than 176 (`frames.py` in the same folder).
- **In `cat`** the options `-A`, `-v`, `-T` and `-E` die on 4,096 octets or more,
  at 5.3 KiB for each octet. They are right with 32 MiB of stack.
- **The recursion:** `visible_step` calls `visible_glue`, which calls
  `visible_step` on the rest and puts the answer together afterwards. It is no
  tail call, so a frame for each octet stays. Only its size is in scope.
- **Not a regression,** and `RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE` does not change
  it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What fills the 5,120 bytes: named slots or
  values that Cranelift spills, and whether they belong to helpers written out in
  the function that never run while the recursive call is open. Then the repair.
- **AC-1.** `vis.ken` equals `ken run` at 4,096 octets on a stated 8 MiB stack,
  for letters, control octets, line ends and octets above 127. It dies without the
  repair.
- **AC-2.** The handoff gives the largest frame of `vis.ken`, `cat` where it
  builds, and `supervisor`, before and after. None grows.
- **AC-3.** The landed native rows pass, and CI is green.

## Stop

- The repair raises the stack limit, or starts a thread with a larger stack.
- The repair can only be made in the source of `Data.Text.Visible`. Then say so to
  the Steward: a walk with a constant stack is another package.

Checks: 7 fired: the reduced program dies on two compilers without `cat` around
it. 9 fired: the length was varied alone, with one kind of octet.
