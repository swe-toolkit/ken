---
id: LANG-NATIVE-ANSWERED-ACTION-PERFORMED-EARLY
title: "A native program performs an action that a procedure only gives back as its answer: it writes what ken run never writes, or writes it too early and then traps"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT]
blocks: []
github: null
origin: "Architect evt_6ak74n31vw1hb, part 2, found on 5fb93405b. Reproduced by the Steward 2026-12-27. Steward-framed 2026-12-27."
---

# An action that is only answered is not performed

## Objective

No native program performs an action that a procedure gives back as its answer
before the caller performs it. Where native code cannot keep such an action, the
build is refused with a stated reason.

## Fixed inputs

- **The shape,** without a bracket and without a choice:

```text
proc make (name : Bytes) (n : Nat) : HostIO AFull (HostIO AFull Said) visits [FS, Console] =
  match n { Zero ↦ host_pure AFull (HostIO AFull Said) (write "only");
    Suc rest ↦ host_bind … (write "c") (λ_. make name rest) }
```

- **Measured** on `5fb93405b` with the argument `ab`; programs and `u.sh NAME` in
  `/workspaces/ken/.scratch/arch-later/`:

| The caller | `ken run` writes | Native writes |
|---|---|---|
| never performs the answer (`s13w`) | `c`, `c` | `c`, `c`, `only` |
| writes `before`, then performs it (`s14w`) | `c`, `c`, `before`, `only` | `c`, `c`, `only`, `before`, then a trap, exit 1 |

- **Four kinds of answer** do so when the caller drops them: one write, two
  writes, a chosen write, a call. Of the same four performed later, three trap and
  one is refused.
- **The place,** from the Architect's reading: the `Ret` case of
  `lower_checked_host_computation` in `crates/ken-elaborator/src/erasure.rs`
  lowers the answer with `lower_checked_host_value`, which tries to read any value
  as a computation, and so performs it. The `let` case at the top of the same
  function refuses such a value already.
- **Tests that name the type** `HostIO … (HostIO …)`:
  `crates/ken-cli/tests/lang_let_hostio_action.rs`,
  `lang_effect_row_let_bound_scrutinee_latent.rs`, and
  `crates/ken-elaborator/tests/lang_let_hostio_action.rs`. No file of `catalog/`
  or `examples/` writes it out.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The exact form of the refusal, from a count:
  every answer whose checked type is `HostIO` that the native build meets in the
  examples with a native test and in the three test files above. An answer that is
  data and holds an action (a list, a pair or an option of actions) is tried too.
- **AC-1.** `s13w`, `s14w` and the other three kinds of answer give what `ken run`
  gives, or are refused with `host_computation_as_data` in the text. Each refused
  row states what `ken run` writes.
- **AC-2.** A procedure that answers plain data after a write, and one whose
  answer is performed directly by a bind, build and equal `ken run` as today.
- **AC-3.** The repair undone: `s13w` builds and writes `only`. CI is green.

## Stop

- A program of `examples/` or a landed test is newly refused.

Not in this package: an action kept in a list or an option inside a bracket's body
(`s6c`, `s6d`), which `RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP` repairs; and
building programs that keep an action, which is a later question.

Checks: 7 fired: `s13w` and `s14w` were built and run on the compiler of main. 3
fired: the sources were searched for the type as written; a type behind a name
would not show, hence the count in AC-0.
