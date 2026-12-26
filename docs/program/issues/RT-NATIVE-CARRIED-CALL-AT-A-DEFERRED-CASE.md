---
id: RT-NATIVE-CARRIED-CALL-AT-A-DEFERRED-CASE
title: "A step that returns a value which a match has just built is refused natively when its caller matches that value at once. tree_mirror stops there next"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF]
blocks: []
github: null
origin: "verify-implementer evt_5emck1ba98qkz, AC-3 of RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF. Reduced by the Architect in evt_780cght1jk633. Steward-framed 2026-12-26."
---

# A caller matches what a match has just built

## Objective

A native program may match, straight away, a value that one arm of a step built
from a run-time value. `tree_mirror`, one of the four exit programs, gets past
this refusal.

## Fixed inputs (`9d6c41484` with LIST-OF-PAIRS)

```ken
proc step (xs : List Bytes) (b : Bool)
  : HostIO AFull (Result Int Int) visits [Console] =
  match b {
    True ↦ host_pure AFull (Result Int Int) (flip (last xs (0 : Int)));
    False ↦ host_bind AFull ...
  }
```

- `flip` matches a `Result` and builds another; `last` is recursive. A caller
  that binds `step` and matches its answer at once is refused with N0003
  `BoundaryCarrier`: "a carried producer-call scrutinee reached an ordinary
  eliminator carrying a deferred constructor case".
- **Refused:** a `Result` of numbers (`g_int`), of octets and a list (`g_turn`),
  a match on the process input without a recursive call (`g_input`), a `List`
  matched for its head (`g_head`), an arm that reads the answer again
  (`g_again`).
- **Lowered:** the arm returns the recursive call itself (`g_bare`), the caller
  hands the answer to a recursive function (`g_fold`), the caller prints first
  (`g_later`), the step has one arm (`g_nofx`). The programs and `run.sh` are in
  `/workspaces/ken/.scratch/arch-ret/`.
- **Cause**, in `lowering/core.rs`: `lower_producer_constructor_bridge` lowers
  the field under the caller's match before the constructor around it exists,
  and leaves the rest in `deferred_constructor_case`. That fits a constructor
  known at compile time. This one holds a run-time field, so
  `transfer_constructor_operands` returns a carried word, and the
  `EliminatorFrame::Ordinary` arm refuses it.

- **In `tree_mirror`** (research, `evt_6k1tgftcxh1gw`): `match staged` in
  `copy_file`, `examples/tree_mirror/tree_mirror.ken:1104`. `stage_file` answers
  `host_pure` of a match whose arms build `Ok` or `Err` around run-time values.
  The cut `z_exec` is refused with this text; the same with a console question
  before that match (`zS`) builds. The programs and a `README.txt` are in
  `/workspaces/ken/tmp/research-defcase.z8bH/`. It is the only
  place, and nothing is refused after it: a copy of the whole program with a
  console question before that match (`t2.ken`) builds and does what `ken run`
  does on two trees (`evt_7p7sjr0sttchs`). That build took 4,146 s on a busy
  machine.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** Ruled, `evt_31d9dte6137vd`: the case's binders are built
  around the carried word, then `lower_carried_match` runs with that
  environment. No constructor is allocated. Code, not compiled:
  `77f74136241640fa194505fc750c28a758142e3d`, branch
  `architect/carried-deferred-ruled`. The ruling names the mutation, the count
  and the test files.
- **AC-1.** The five refused programs build. Output and exit code equal `ken
  run`, with each constructor of the answer reached. `g_again` shows that the
  outer value is the right one when it is read again.
- **AC-2.** A row whose arm divides by zero, or prints, before it answers: the
  order and the fault equal `ken run`.
- **AC-3.** `tree_mirror` builds natively and does what `ken run` does. The
  handoff gives the processor time of the build. The Steward decides from it how
  the whole-program row runs in CI; until then the row is written and not timed
  as a gate.
- **AC-4.** The other refusals of a deferred case keep their text: a carried
  word at a computational frame, a borrowed option, a borrowed process input. CI
  is green.

## Stop

- The repair needs a second transport for a constructor between a step and its
  caller.

Checks: 3 fired: `docs/program/issues/` searched for the refusal text; only two
merged packages mention it. 6 fired: nine programs built by the Architect, five
refused and four lowered; "lowered" means that the build stopped at linking.
