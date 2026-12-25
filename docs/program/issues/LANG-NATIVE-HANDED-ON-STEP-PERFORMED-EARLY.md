---
id: LANG-NATIVE-HANDED-ON-STEP-PERFORMED-EARLY
title: "A loop that hands its own step on to a function that keeps the answer writes early in the native build: the output is wrong and the exit code is 0. Refuse or build it right"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL]
blocks: []
github: null
origin: "language-implementer evt_6vwgmk7h94zp2 and evt_225pskea2zv0r; Architect evt_655geq5xpwnnr (own package, third hard stop on the guard). Steward-framed 2026-12-25."
---

# A step handed on is not performed early

## Objective

A native build never performs a host computation that the program only keeps. Where
native code cannot keep it, the build refuses with a message.

## Fixed inputs

- `keep` takes a function `Int → HostIO …` through a type parameter or a chosen type,
  calls it, and keeps the answer without performing it. A loop has a formal `step` of
  that type. Programs and runner: `/workspaces/ken/tmp/language-union2/pass`.

| Program | The loop does | `ken run` | Native, on main and on the language union |
|---|---|---|---|
| `any_eta`, `chosen_eta` | `keep … (λv. step v)` | `p` 2; `p` 1 | `s p` 2; `s p` 1 |
| `both_formal` | performs `step n` in one arm, `keep … step` in the other | `p` 3; `s` 13 | `s p` 3; `s` 13 |
| `both_eta` | the same with `(λv. step v)` | `p` 3; `s` 13 | `s p` 3; `s` 13 |

- **Where it was measured:** the arguments of a call to a recursive function. With a
  `keep` that does not call itself, the guard refuses. Two other sites, the arguments
  of an induction hypothesis and of a formal's own call, are not tested.
- **Must keep building:** `λv. step v` handed to a loop that performs it, and a pure
  lambda handed to `keep` beside a performed step.
- **One cause, three times** (`evt_655geq5xpwnnr`): the caller's type says "host
  computation", the receiver's type as native code reads it does not. The guard so far
  looks at how an argument is written, and each time another spelling had no sign.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The rule, after research's answer to the three
  questions in `evt_655geq5xpwnnr`. The candidate compares the two types where a value
  is handed over: the argument's type at the call with the type that the callee
  declares. The ruling lists every place that must be checked: arguments, constructor
  fields, captured variables, the answer of a match, and the arguments of a parameter.
- **AC-1.** The four programs are refused or agree with `ken run`. The two that must
  keep building do, and agree.
- **AC-2.** One program for each place in the ruling, and one for a computed type
  (`match b { True ↦ HostIO …; False ↦ Int }`) and for a step inside an `Option`.
- **AC-3.** The sweep of the 739 programs: each program newly refused is listed, and
  the Architect accepts the list. Mutation: take out the check at each place; the
  program for that place reddens. CI is green.

## Stop

- An ordinary landed tool is newly refused and the list has no reason for it.
- A fifth way of writing the same thing passes the rule: report it, do not add a case.

Checks: 6 fired: the Architect ran all four programs on main and all are wrong there.
9 fired: bare or wrapped, performed elsewhere or not, and the kind of callee were
varied one at a time by the finder. 3 fired: no other node covers a function handed on
through a formal.
