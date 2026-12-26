---
id: LANG-NATIVE-HANDED-ON-STEP-PERFORMED-EARLY
title: "A loop that hands its own step on to a function that keeps the answer writes early in the native build: the output is wrong and the exit code does not show it. Refuse or build it right"
status: merged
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

- **Two more, from research** (`evt_3tq74f7rm3rzb`; programs and runner in
  `/workspaces/ken/tmp/research-rep-boundary/r2`): `kept_alias`, whose callee takes
  `Int → Host ExitCode` with `Host` a constant for `HostIO AFull`, and `kept_choice`,
  with `Int → answer True`. `ken run` prints nothing and gives 41 for `a`; native
  writes `s` first. The control `kept_plain`, with `HostIO` as written, is refused.
  Both types are the same once reduced, so comparing reduced types accepts them.
- **Three more, from the Architect** (`/workspaces/ken/.scratch/arch-step/`): the bare
  `step` goes to a pure `count` that stands as an operand of `add_int` (`prim_bare`),
  in the answer `leave (…)` (`data_bare`), or in the text that is written (`op_bare`).
  For `a`, native writes `s` first in all three.
- **`kept_alias` and `kept_choice` are wrong on main too**, measured on `7e9b70c16`.
- **Likely cause of those two:** `host_answer_formal` (`erasure.rs`) and four other
  places read the head of a type as written; `is_host_io_type` reduces it first.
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

- **AC-0, ruled** (`evt_zzbhwa5s083v`): a formal that performs may only be performed
  with its exact number of arguments, passed on bare to a formal that is performed, or
  used so inside a lambda that will itself be performed. One walk over the body of each
  function refuses everything else, in the lane `host_computation_as_data`. The ruling
  gives the walk by kind of term, the three places that call it, and the text.
- **AC-1.** The nine programs are refused in that lane. The two that must keep
  building do, and agree. `ok_bind_perform` and `ok_inside_write` are measured on the
  tip of BIND first, and stay as rows if they build there.
- **AC-2.** The three mutations that the ruling names each redden their own row.
- **AC-3.** The sweep of the 739 programs against the tip of BIND: each program newly
  refused goes to the Architect. CI is green.

## Stop

- An ordinary landed tool is newly refused and the list has no reason for it.
- A program still writes early under the ruled walk: report it, do not add a case.

Checks: 6 fired: the Architect ran all four programs on main and all are wrong there.
9 fired: bare or wrapped, performed elsewhere or not, and the kind of callee were
varied one at a time by the finder. 3 fired: no other node covers a function handed on
through a formal.
