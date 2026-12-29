---
id: LANG-NATIVE-CHOSEN-RECORD-TAKEN-APART-FIRST
title: "A native build refuses a function that comes out of a record chosen at run time when the record is taken apart once, in front of the loop"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME]
blocks: []
github: null
origin: "language-implementer evt_1kn722ea2wjvn, the question at its end, 2026-12-29; the Steward chose a package of its own. Steward-framed 2026-12-29. L1b."
---

# Take the handler out first, then loop

## Objective

The usual way to write it builds natively and equals `ken run`: choose a record of
functions, take the function out, use it in a loop.

## Fixed inputs (compiler of the candidate `b4b220379`; the base is the same)

```ken
let h : Handler = pick n in match h { MkH f ↦ sum (map (λb. f b) xs) }
```

- Refused: N0001, "Call: callee is not a closure". `ken run` answers 165. Without the
  `let` (`k_out2`) it is the same.
- With the match inside the loop it builds since the package before this one. That
  one binds the choice as data in three places; a match on a choice that is used once
  is none of them.
- `k_out4`, the same without a loop, builds today; its code may change.
- Programs: `k_out1`, `k_out2`, `k_out4` in `/workspaces/ken/tmp/language-chosen/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether a fourth caller of the same step serves,
  and for which choices it stays out.
- **AC-1.** `k_out1` and `k_out2` build and equal `ken run` at 0, 1 and 5; also with
  a record of two functions, and with one behind `Option`.
- **AC-2.** What a choice computes, it computes once.
- **AC-3.** The programs of `examples/` that build natively give the same objects, or
  the handoff explains each change.
- **Mutation.** Without the caller AC-1 is red. CI is green.

## Stop

- A program that builds today is refused.

Checks: 4 fired: `k_out1` was built here with the candidate's compiler.
