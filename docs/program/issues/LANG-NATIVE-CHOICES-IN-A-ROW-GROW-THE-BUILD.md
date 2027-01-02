---
id: LANG-NATIVE-CHOICES-IN-A-ROW-GROW-THE-BUILD
title: "A native build takes several times longer with each choice between two functions that is built on the one before: seven in a row do not end in 45 seconds"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK]
blocks: []
github: null
origin: "runtime-implementer evt_3pjddv49ndnsh, with a program of the Architect, 2027-01-01. Steward-framed the same day. L1."
---

# A chain of choices builds in time that follows its length

## Objective

A program that chooses a function several times in a row, each time with the
function chosen before it, builds in a time that grows with the length of the
chain.

## Fixed inputs

- **Programs:** `ch1.ken`, `ch3.ken`, `ch5.ken` and `ch7.ken` in
  `/workspaces/ken/.scratch/arch-wayback/p/`. Copy them before running them.
  Each step is `step i k f`: it answers `plus`, or a function that calls `f` three
  times.
- **Measured:** five steps build in 5.7 s. Seven spend more than 45 s in
  normalization, before any code is made. It is the same without
  `LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK`.
- **`ken run` answers all four.**
- **Presumed cause, not separated:** the chosen function is written out at each of
  its three calls, so each step makes the term three times as large. A chain whose
  steps call `f` once and one whose steps call it twice will tell.
- **Ordinary code:** a handler that is wrapped by one option after another.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0 (Architect), before code.** The cause, separated by the two chains
   above, and the rule for when a chosen function is kept instead of written out.
2. The repair, built to the ruling.

## Acceptance

- **AC-1.** Seven steps build in 10 s or less and equal `ken run`. Fourteen take
  at most three times as long as seven.
- **AC-2.** The rows of `rt_native_chosen_functions_in_a_chain` and
  `rt_native_kept_choice_keeps_its_fault` stay green, and no program that builds
  today is refused.
- **Mutation.** With the repair off, the row for seven steps does not end within
  its limit of processor time. CI is green.

## Stop

- The repair would keep a function in a program whose object is then larger by
  more than a tenth.

Checks: 9 fired: the four programs differ only in the number of steps. 6 fired:
the cause is presumed, and the frame asks for it first.
