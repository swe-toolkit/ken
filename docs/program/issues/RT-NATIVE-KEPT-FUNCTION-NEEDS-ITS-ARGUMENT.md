---
id: RT-NATIVE-KEPT-FUNCTION-NEEDS-ITS-ARGUMENT
title: "A native build that worked is refused: a large pure function is compiled once, and its body needs to know a constant argument, or the argument is a Float constant"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL]
blocks: []
github: null
origin: "Adversary evt_7a1f82njpzqk0 on UNION-24 (5fb93405b), a regression. Steward-framed 2026-12-27."
---

# A function compiled once still builds with a constant argument

Merged as `c0167dec38ed725eeea77b3506871e0c7b263eb9` (PR #6508).

## Objective

A program that calls a large pure function with a constant builds natively again,
as it did before `RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL`, and `env` still
builds.

## Fixed inputs

Repeated by the Steward with the compilers of `e83cf08a1` (before) and `5fb93405b`
(after). Programs and `run.sh KEN LIB_A` in
`/workspaces/ken/tmp/adversary-scratch/kept-function-chooses-a-function/`.

| Program | Before | After |
|---|---|---|
| `large`: `score Double numbers`, whose body calls `sum (weight style) numbers` | builds, equals `ken run` | N0001, "ClosureArgument: the argument at parameter 0 of `sum` is not a static lexical closure" |
| `small`: the same with 2 arms, not 12 | builds | builds |
| `large-fixed`: `weight Double` written in `score` | builds | builds |
| `fl_arg`: a large function given `(1.5 : Float)` | builds | E0075, `body_reference_outside_selected_closure`: "references `status#0` outside selected closure" |
| `fl_small`: the same `Float` given to a small function | builds | builds |

- **First case.** `kept_functions` in
  `crates/ken-elaborator/src/omega_erasure/kept_functions.rs` keeps `score`, so
  `style` is no longer known in its body, and `weight style` is no function known
  at compile time. `plain_signature` asks about the arguments and the answer, not
  about what the body does with an argument. An `Int` that is compared in place of
  `Style` does the same.
- **Second case.** The `Float` constant vanished when the call was written out.
  Now it stays in the call. Constants of `String`, `Char`, a large `Int` and the
  unsigned fixed widths build. Native code has no symbol for a `Float` constant.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled: `evt_exk7wzvt0cph`.** The condition is read from the normal form
  of the function's body: a match that runs must answer plain data and must not
  recur. A function that fails this is written out at each call, as before
  UNION-24. Code, not built: branch `architect/kept-needs-a-form-ruled`,
  `6e2549f4c`, on `d4c0533a3`.
- **AC-1.** The eleven programs of the ruling's first table build and equal
  `ken run`. They are in `/workspaces/ken/.scratch/arch-keptarg/`. The ten that it
  names under "Stay as they are" do; for `f1` and `o1` the row also shows that the
  function is still kept.
- **AC-2.** `fl_arg` and `fl_named` build and equal `ken run`. A `Float` constant
  given to a recursive function was refused before UNION-24 too and is not part of
  this package.
- **AC-3.** The rows of the package that landed stay green, and `env` builds in no
  more than a tenth longer. The functions kept in `env`, `mv` and `cp`, by name,
  before and after, are in the handoff; for each one lost, which match and what it
  answers.
- **AC-4.** The ruling's three mutations turn their rows red. CI is green.

## Stop

- One of the four cases in part 6 of the ruling. The first is that `env` is
  refused or a function that carries error texts is lost.

Checks: 9 fired: `small` and `large-fixed` each differ from `large` in one place
and build on both compilers. 7 fired: the ruling ran the siblings of the reported
use and found four more kinds.
