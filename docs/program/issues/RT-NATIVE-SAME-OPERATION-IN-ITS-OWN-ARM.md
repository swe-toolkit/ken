---
id: RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM
title: "When a bracket's body performs an operation, matches the answer, and performs it again in the arm, native-build stops with an internal error, or it builds a program that traps: ordinary code with an open buffer or file cannot check one write before the next"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CONSOLE-READ-INSIDE-BRACKET]
blocks: []
github: null
origin: "Architect evt_2c3qs2kbstbvf, found beside RT-NATIVE-CONSOLE-READ-INSIDE-BRACKET. Reduced further by the Steward 2026-12-25. L1b (operator 2026-11-27). Steward-framed 2026-12-25; the trap and the calls with one operand added 2026-12-26 from the Adversary's evt_1ndcdgta3663n, reproduced by the Steward."
---

# The same operation again, in the arm of its own answer

## Objective

Inside a bracket a program performs an operation, matches on its answer, and
performs the same operation again in an arm. It builds natively and equals `ken
run`.

**Delivered in `RT-NATIVE-PREPARED-LOOP-IN-A-BRACKET-BODY`** (2026-12-26): both
have one cause, and one handoff brings the rows of both.

## Fixed inputs

- **The refusal:** `N0003`, "unsupported runtime-IR lowering: Var: no runtime
  binding for index 1". `ken run` is right on every program below.
- **Programs:** `/workspaces/ken/.scratch/arch-tagseat/` (Architect) and
  `/workspaces/ken/tmp/stw-sameop.WVge/` (Steward). All are measured on the
  language union (`1d24b2c56` and `6049eed3a`); the first is refused on main
  `fe37bfba2` too, with an unrelated repair applied.

| In the body of `withBuffer` | Native |
|---|---|
| write, then in an arm of its answer another write (`w2`) | refused |
| the same with other octets, with standard error, in a `proc` of its own, with a literal text, with the second answer ignored, or in the `Err` arm | refused |
| console read, then in an arm another console read | refused, once the read itself is accepted |
| write, then in an arm a flush | builds |
| write, in its arm a flush, in the flush's arm a write (`wr_fl_wr`) | builds, equal |
| write, flush, and in an arm of the flush's answer a write (`seq_then_arm`) | builds, equal |
| two writes in sequence, the first answer ignored | builds, equal |
| `w2` without a bracket | builds |

- So it takes a bracket, and one operation directly in an arm of its own answer.
  What the operation is given does not matter. A different operation in between
  is enough to avoid it. This suggests that two places are told apart only by
  the operation; the cause is not known.
- **A call with one operand fails in other ways, and one of them is a trap.**
  Programs: `/workspaces/ken/tmp/adversary-scratch/same-call-in-own-arm/`
  (`run.sh`), measured on `e5dfb7bc7`. The trap is older: it is on `d999261f8`
  too.

| Call, and in an arm of its answer the same call | Native |
|---|---|
| `flush`, stream chosen at run time | **builds, then `ken native trap: malformed borrowed process input`, exit 1**; `ken run` exits 3 |
| `flush ConsoleStream.Stdout`, written out | refused: "Console operation has a malformed Stream operand" |
| `random_bytes n` | refused: "positioned entropy count operand is not Int" |
| `is_terminal`, stream chosen at run time | refused: "a handler-owned response effect did not produce a HostResult" |
| the first row without a bracket | builds, equal |

- So the second call may take another value for its operand, such as the first
  answer. This is not traced, and the last refusal may have another cause.
- `RT-NATIVE-NESTED-BRACKET-CONTINUATION-SHAPES` (merged) had this text for
  another shape.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** The step that loses the binding, and
  the repair. Say which operations it reaches: try one file and one buffer
  operation, and a bracket other than a buffer. Say whether `is_terminal` is the
  same defect; if not, it leaves this package.
- **AC-1.** The refused programs of both tables, and the one that traps, build
  and equal `ken run`, in the order of their output too, also with three writes
  in one another's arms. The ones that build keep building.
- **AC-2.** The repair undone reddens `w2` with the text above, and the chosen
  `flush` with its trap. CI is green.

## Stop

- A repaired program performs a write twice, or not at all.

Checks: 9 fired: the operation, what it is given, the arm, the use of the answer
and the bracket were each varied alone; only the first and the last matter.
