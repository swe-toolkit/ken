---
id: LANG-NATIVE-REST-OF-THE-WORK-COMPUTED-BEFORE-THE-STEP
title: "A loop that hands the rest of its work on as an argument is refused natively as soon as the program holds a division that can fault: shuf stops there"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-PERFORMED-CALL-TAKEN-AS-DATA]
blocks: []
github: null
origin: "runtime-implementer evt_1713xwdwa0kq9 and Architect evt_2v3axf6yk2am2, 2026-12-31, for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1."
---

# The rest of the work as an argument

## Objective

`write_then writer more (write_lines … rest b"")` builds natively, also in a
program with a division that can fault, and a fault comes when `ken run` reports
it.

## Fixed inputs

- **Small programs** in `/workspaces/ken/tmp/taken/ac0/`: `h_lines` is refused
  with E0079 as `shuf_put` is; `h_alone` with the text of `shuf` itself,
  "requires a host-lowered closure at formal parameter".
- **The cause:** once a program holds a division that can fault, a call of a
  function that was passed in counts as one that can fault. So the argument is
  kept in a `let`, in front of the step, as `ken run` computes it. The loop in
  it is then no member that performs, and it is refused beside one that does.
- **What may not happen:** a loop that is performed at its use would move its
  fault behind the write before it.
- **An action that is only computed performs nothing.** What `ken run` computes
  in front of the step is the action, up to its first operation, with the faults
  on the way there.
- It is not shown that this is the only obstacle in `shuf`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** When the fault of such an argument comes,
  with the clause of 42 §3.3; how the native program computes the action up to
  its first operation without performing it; or which parameters are known not
  to fault, so that the question does not come up.
- **AC-1.** `h_lines` and `h_alone` build and equal `ken run`, for lists of 0, 1
  and 1,000 lines.
- **AC-2** (amended, `evt_48ze504z6xqnz`). `d_late`, whose fault comes after an
  operation, builds and equals `ken run`, also past its fault. `d_text`,
  `d_early`, `d_high` and `d_data`, whose fault would come before an operation or
  whose function nobody knows, are refused; none of them writes a line that
  `ken run` does not write.
- **AC-3.** `shuf` is built once: it equals `ken run`, or its next refusal is
  quoted.
- **Mutation.** The argument performed at its use turns AC-2 red. CI is green.

## Stop

- A program would write something before a fault that `ken run` reports first,
  or the other way round.

Checks: 8 fired: AC-2 is the case where the easy repair and the right one
differ.
