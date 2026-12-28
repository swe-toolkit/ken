---
id: RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND
title: "Ordinary code is refused natively: a call that chooses between two writes, followed by a choice on its answer, inside a function that main binds"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-READLINK-LINK-TEXT]
blocks: []
github: null
origin: "verify-implementer evt_54rvqkszwqr7c (section 4) and Architect evt_ewnczat3v5z3 (section 4), from the AC-0 of RT-NATIVE-READLINK-LINK-TEXT. Steward-framed 2026-12-28."
---

# When something inside a bind is performed, is the bind too?

## Objective

The ordinary program below builds natively and equals `ken run`, and the native build
of the whole `readlink` ends.

```ken
proc pick (args : List Bytes) : HostIO AFull Body visits [FS, Console] =
  match args { Nil ↦ passed; Cons a1 r2 ↦
    host_bind AFull Body Body (look r2 b"s")
      (λs. match s { ResourceBodyOk _ ↦ say b"o" passed;
                     ResourceBodyErr _ ↦ say b"t" passed }) }
```

`look` chooses between two writes, and `main` binds `pick`.

## Fixed inputs

| Program | Today | With `KEN_RL=host` |
|---|---|---|
| `e1` (above) | N0003, "a closure reconstructed from a boundary environment reached an invoker with no environment route" | builds |
| `c1` | refused | builds |
| `a2`, with the rule of the `readlink` package on | 1.2 MB | 182 KB |
| `a0`, a bracket in the arm beside | builds | refused with that rule on |
| a chain of five two-case steps | 1.8 MB | 0.23 MB |
| `v2`, `readlink` resolving the whole path | no end in 1,060 s | builds |
| the whole `readlink` | refused | about 420 s, 30 of 30 equal |
| `rp32`, `realpath` | builds; its `walk` has 131,620 instructions | no end in 500 s; 922,446 |

- **Cause.** On the host route a choice between plain steps is no reason to perform a
  bind (`performs_chosen_steps()` in `erasure.rs`), so the outer bind stays data. A
  bind inside its scrutinee is performed by the body route all the same, and the tree
  that is half data has no way back.
- **The plain switch is not the repair:** it loses `a0` and makes `walk` seven times
  as large. Most of that growth hangs on `hindrance`: if it answers `None` at once,
  `walk` has 36,661 instructions. The mechanism is not known.
- **Files:** `e1`, `c1`, `a0`, `a2` in `/workspaces/ken/.scratch/arch-rlt/red/`, with
  the random programs of `g.py` beside them; `v2`, the chain and `rp32` in
  `/workspaces/ken/tmp/rlt/`; the switches in `/workspaces/ken/tmp/rlt/scratch.diff`.

If a fixed input is false on the landed base, stop and report the mismatch.

## AC-0 (Architect), before code

- When is the outer bind performed, if something in its scrutinee will be?
- Where the growth of `walk` comes from, with a small program that shows it.
- Whether the condition ruled for the `readlink` package (`evt_ewnczat3v5z3`) can go.

## Acceptance

- **AC-1.** `e1` and `c1` build and equal `ken run`, for each arm, with standard
  output normal and full. `a0` and `a2` still build.
- **AC-2.** `readlink` builds natively and equals `ken run` in the rows of its
  package. The time is stated.
- **AC-3.** The largest function of `rp32` does not grow by more than a tenth, and no
  program of the scan is lost or changes its answer.
- **Mutation.** The rule of today turns `e1` red. CI is green.

## Stop

- A repair of `e1` that keeps `rp32` needs another plan for the whole function. Land
  `e1` without `v2`, if the Architect agrees, and report the rest.

Checks: 4 fired: the Architect built `e1` and `c1` with the switch. 6 fired: the
random programs, not only the reduced ones, are the population for a lost program.
