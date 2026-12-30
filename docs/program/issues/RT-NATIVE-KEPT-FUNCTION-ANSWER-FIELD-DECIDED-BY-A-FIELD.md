---
id: RT-NATIVE-KEPT-FUNCTION-ANSWER-FIELD-DECIDED-BY-A-FIELD
title: "A native build refuses two kinds of answer that it built before: data with a field whose type depends on an earlier field, and many small types over a number"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-DATA-OVER-A-VALUE, RT-NATIVE-KEPT-FUNCTION-FOLD-OF-TWO-PARAMETERS]
blocks: []
github: null
origin: "Adversary evt_5v5h27hwyxr83 (hunt of UNION-42), recorded side by side for UNION-30 to UNION-42. The rest of a regression since UNION-31. Steward-framed 2026-12-28. L1b."
---

# What a field may be does not hang on a value that nobody has

## Objective

A match that answers data is judged by what native code can take. A field whose type
an earlier field decides, and a type that is met again, do not make it a refusal.

## Fixed inputs (`d042d6cc5`)

All of it is in `need_of_type`, `omega_erasure/kept_functions.rs`.

| Answer of the match | UNION-30 | since UNION-31 |
|---|---|---|
| `Dp`, below | builds, right | refused, N0001 |
| `Hd` over `D0` … `D12` with a number as parameter | builds | refused, since 36 at the latest |
| the same types without the parameter | builds | builds |
| a field of the fixed type `Bytes` | builds | builds |

```ken
fn Sel (b : Bool) : Type = match b { True ↦ Int; False ↦ Bytes }
data Dp : Type where { MkDp : (b : Bool) → Int → Sel b → Dp }
data D1 (p : Int) : Type where { MkD1 : D0 p → D0 p → D1 p }   -- and so on
```

- **First.** `b` is a field and has no value, so `Sel b` stays a match and counts as
  `Constant`. Native code does take such a value from the run: without the other
  constant the program builds and equals `ken run`. A chain of calls over `Dp` is
  written out: 6.8 MB instead of 0.24 MB.
- **Second.** Each type is asked about again on every way that leads to it, 2^12
  times, and that uses up `ANSWER_ARGUMENT_NODES`. The limit is there for families
  that hold themselves at ever larger arguments.
- **The question without arguments** repeats itself in the same way and has no limit.
  One more level doubles the build: 13.9 s at 22 levels, 27.1 s at 23. UNION-41 does
  the same. Part of the time may lie elsewhere: 22 levels take 6.9 s without the
  second constant.
- Programs and results:
  `/workspaces/ken/tmp/adversary-scratch/field-type-decided-by-another-field/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## AC-0 (Architect), before code

- What a field counts as when its type is a match on an earlier field: the greatest
  need of the arms, or something narrower. An arm that is a function stays refused.
- What an answer already given is keyed by, so that a family inside its own question
  still ends.

## Acceptance

- **AC-1.** Both programs build and equal `ken run`. The chain over `Dp` is about as
  large as the chain over data with a number.
- **AC-2.** `Sel` with a function in one arm gives a refusal and no wrong answer. The
  family that grows, or the row that has taken its place, stays refused.
- **AC-3.** Doubling is gone from `need_of_type`: a counter of its questions grows by
  a fixed step for each level. If the build still doubles, the handoff names the
  place.
- **Mutation.** Without each repair its program is refused. CI is green.

## Stop

- Native code does not take a value of such a field in some place where the program
  above has none. Then the need stays, and the title's first half is a limit.

Checks: 7 fired: the control with a fixed field type builds, so the dependence is
what refuses. 8 fired: a counter is asked for, because a build time also holds other
work.
