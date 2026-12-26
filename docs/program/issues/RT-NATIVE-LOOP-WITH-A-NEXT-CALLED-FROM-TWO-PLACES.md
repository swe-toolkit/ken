---
id: RT-NATIVE-LOOP-WITH-A-NEXT-CALLED-FROM-TWO-PLACES
title: "A loop that takes what comes next as a function, and is called from two places, is refused natively: the force of its bracket's body finds two continuation units and does not ask which of them it is in"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION]
blocks: []
github: null
origin: "research evt_4dn6zqjt7vp5p and evt_3jb6784n8a7fa: the refusal of datagram_probe behind LOOP-BRACKET-AFTER-PREPARATION. Reproduced by the Steward. Steward-framed 2026-12-26."
---

# A loop that is told what comes next, from two places

## Objective

`datagram_probe`, one of the four programs of the Linux ABI exit, gets past the
refusal N0003 "an exact labelled force has ambiguous selected unit envelopes". The
shape is ordinary: a loop over a resource that takes its continuation as a function,
called from two arms of a match.

## Fixed inputs

- **The smallest program:** `q/q01.ken` in
  `/workspaces/ken/tmp/research-suffix.BEZW/`, 35 lines, console and `withBuffer`
  only, refused in seven seconds. It takes a loop with a `next` parameter, called
  from two places, whose bracket has a body that matches something and then takes a
  step. Each neighbour changes one thing:

  | Program | Change | Native |
  |---|---|---|
  | `q01` | | refused |
  | `q04` | both calls pass the same function | refused |
  | `q03` | the loop is called from one place | builds, equal |
  | `q05` | the body does not match before its step | builds, equal |
  | `q06` | the body matches, but takes no step | builds, equal |
  | `q02` | the procedure is not a loop | builds, equal |
  | `q07` | the loop takes no `next` | builds, equal |

- **Where:** `lowering/source.rs:6115`. The search for the continuation unit compares
  the worker's body, the continuation's origin and the recursive position. The loop
  is specialized for each caller, so two units agree in all three.
- **What tells them apart**, printed at the refusal in `q01` and in a cut of the
  probe: the **emission owner** (`ClosureArgument(0)` and `ClosureArgument(1)`), and
  with it the worker's captures. The function that is being emitted is known at that
  place; there it was the owner of the first unit.
- **In the probe** the two places are the arms of `with_batch`, `ReadinessExpired`
  and `ReadinessReady`; the match is `match server` in `serve_connection`. With one
  of the two arms stopping instead, the refusal is gone.
- **Not measured:** whether the emission owner alone always gives exactly one unit,
  and whether the envelope of the first unit would have been right for the second.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling (Architect, `evt_3ne9rqvg8wg6s`)

- **The force does not choose a unit.** A unit is told by its body, its continuation
  origin, its recursive position and the emission root of the function being emitted.
  The call at the end of the same force already finds the right copy that way
  (`carried_invocation_context_in`). The search at `source.rs:6115` reads only the
  constructor's fields, which every copy names alike: it reads them from every copy
  and refuses if two disagree.
- No other search over continuation units can take a wrong first match.
- Reference: `e59b6a361bf70a6caa3cf55bcad37a3b46317a9c`, branch
  `architect/two-next-ruled`, on the LOOP-BRACKET reference `c737b5570`, not built.
- The programs are in `/workspaces/ken/.scratch/arch-twonext/`; `t.sh NAME` compares
  a build with `ken run`. Build them first, then write the rows.

## Acceptance

- **AC-1.** `q01` and `q04` build and equal `ken run`: output, exit code, and the
  order of acquire and release. Both are red without the change. The five neighbours
  are rows and stay green.
- **AC-2.** `two`: the callers pass different functions, and handles with different
  numbers that the body writes. Two mutations turn it red: the old refusal put back
  (`matching.next().is_some()`), and the root filter removed (the
  `shares_emission_root` test in `carried_invocation_context_under`). The first match
  taken blindly is not a mutation: both units name the same fields.
- **AC-3.** The other programs of the ruling are rows: `three` (three callers),
  `innext` and `midnext` (a caller inside the loop's own `next`), `after`, `mid2`,
  `one` and `mid1`.
- **AC-4.** `datagram_probe`: the handoff gives its next refusal, or that it builds,
  or that the build did not finish with the time after which it was stopped.

## Stop

A program builds and differs from `ken run` in any octet: back to the Architect with
the program, whatever the count. The same goes for the texts "disagree on its
constructor fields", "bind more than one generated context" and "resolved no
generated execution context" when no mutation is in place, and for a second mutation
that stays green.

Checks: 7 fired: `q01`, `q03` and `q04` were built by the Steward with a compiler
without the LOOP-BRACKET change: refused, equal, refused. 3 fired: no file in
`docs/program/issues/` has this text, and `crates/` raises it in one place.
