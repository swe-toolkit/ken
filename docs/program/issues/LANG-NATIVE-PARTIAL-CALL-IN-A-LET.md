---
id: LANG-NATIVE-PARTIAL-CALL-IN-A-LET
title: "A native program computes the first argument of a function named by let again at each call, and with 80 elements ends without its answer"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME]
blocks: []
github: null
origin: "language-implementer evt_33fvzc4ndkg2b, point 2, 2026-12-29. Repeated by the Steward. Steward-framed 2026-12-29. L1b."
---

# A function that already has its first argument

## Objective

A `let` of a function that was given some of its arguments computes those arguments
once in native code, as `ken run` does.

## Fixed inputs (compiler of the candidate `b4b220379`; the base is the same)

```ken
fn addall (k : Int) (l : List Int) : Int =
  match l { Nil ↦ k; Cons a r ↦ addall (add_int k a) r }
let f : List Int → Int = addall (heavy n) in
sum (map (λb. f (Cons Int b (Nil Int))) xs)
```

- With 80 elements `ken run` answers 2,621,605. The native program builds (150,320
  bytes) and ends after half a second without output.
- The candidate named above repairs this inside a field of a constructor and inside
  the arm of a choice (`share_given`), not for the plain `let`.
- Programs: `m_plain.ken` in `/workspaces/ken/tmp/language-chosen/`; `./d.sh d
  m_plain 1` builds and runs it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The program equals `ken run` with 1 and with 80 elements, and a row shows
  that the argument is computed once.
- **AC-2.** The same with two arguments given, with a function that was a parameter,
  and with an argument that can fault: it faults where `ken run` does, also if `f` is
  never called.
- **AC-3.** The programs of `examples/` that build natively give the same objects, or
  the handoff explains each change.
- **Mutation.** Without the step the count in AC-1 is red. CI is green.

## Stop

- A program that builds today is refused.

Checks: 4 fired: `m_plain` was built and run here. 3 fired: the packages for `let`
values and for stored functions were read; none covers a partial call in a `let`.
