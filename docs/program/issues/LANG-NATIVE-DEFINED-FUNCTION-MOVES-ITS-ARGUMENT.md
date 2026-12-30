---
id: LANG-NATIVE-DEFINED-FUNCTION-MOVES-ITS-ARGUMENT
title: "A native program answers where it must stop with a division by zero, and another one no longer ends: an argument of a local function that became a definition runs at the wrong time or too often"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN]
blocks: [LANG-NATIVE-FOLD-CALLS-A-WALK-WITH-A-FUNCTION]
github: null
origin: "Adversary 2026-12-30, evt_b25epnncrep1, hunt of UNION-58. Both regressions rerun by the Steward 2026-12-30. L1b."
---

# The argument of a function that became a definition

## Objective

A local function that native code turns into a definition gets its arguments when
and as often as `ken run` computes them. Both programs below are right again, as they
were with the compiler of UNION-57.

## Fixed inputs (compiler of UNION-58, regressions of CHOSEN-FUNCTIONS)

Both need a local function that is used more than once and has 64 nodes or more.

**1. A partly applied function.** `let h : Int → Int = g (div_int 60 n) in …`, where
`g` takes two arguments.

| Program | `ken run` | UNION-57 | UNION-58 |
|---|---|---|---|
| `n = 0`, nothing calls `h` (`a_never_called.ken`) | zero divisor | zero divisor | exit 35 |
| `n = 0`, `h` called in the arm that is not taken (`a_called_in_one_arm.ken`) | zero divisor | zero divisor | exit 35 |
| both arguments given at once (`b_both_arguments.ken`) | zero divisor | zero divisor | zero divisor |
| `g (slow text)`, called for each of 4,000 octets (`d_slow_argument_let.ken`) | | 0.005 s | 2.4 s |
| the slow argument bound by a `let` first (`e_slow_argument_bound_first.ken`) | | 0.005 s | 0.004 s |

- **Place, from reading:** `with_all_arguments` in
  `crates/ken-elaborator/src/omega_erasure/defined_functions.rs` turns `g' n (60 /
  n)` into `λz. g' n (60 / n) z`. The argument then stands under the `λ`.
- **The rule:** `spec/40-runtime/42-evaluation.md` §2, a fault in a strict position
  is observable, and §3.4, an argument is computed once.

**2. A recursive result as an argument.** `g x (recursive result for k)` twice in an
arm, and `g` reads that argument in one arm only, which no call takes.

| levels | 10 | 20 | 30 |
|---|---|---|---|
| UNION-57 | 0.002 s | 0.001 s | 0.001 s |
| UNION-58 | 0.002 s | 0.7 s | stopped after 5 s |

- `define` asks whether a function **reads** a recursive result. It does not ask what
  a call **gives** it.
- **The same with `g` at top level** did not end before UNION-58 either. That is
  `RT-NATIVE-RECURSIVE-RESULT-SHARED`, and not part of this package.

Programs, each folder with a `run.sh KEN LIBSUPPORT_A`, in
`/workspaces/ken/tmp/adversary-scratch/`:
`partly-applied-function-loses-its-argument/` and `recursive-result-as-an-argument/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The rule for 1 and for 2, in one post. For 1:
  the given arguments are bound in front of the `λ`, in their order. For 2: such a
  function is written out as before UNION-58, or the argument is bound once.
- **AC-1.** The four `a_*` places of the first folder stop with the zero divisor in
  both lanes: in a `let` that nothing calls, in one arm, in a constructor, given to a
  walk over an empty list. A row with two given arguments that both fault shows that
  the first one is reported.
- **AC-2.** The work of `d_slow_argument_let.ken` grows with the length and not with
  its square, by a count of work and not by time.
- **AC-3.** `a_argument_30.ken` and `a_in_a_sum_30.ken` end natively and equal
  `ken run`; the row limits the processor time. (`a_under_a_map_30.ken` was never
  built by any compiler: `LANG-NATIVE-FOLD-CALLS-A-WALK-WITH-A-FUNCTION`.)
- **AC-4.** The rows of `rt_native_chosen_functions_in_a_chain` stay green, sizes
  included.
- **AC-5, the class.** The handoff lists each place where the step moves a term under
  a `λ`, out of one, or to another number of places, with the row that covers it.
- **Mutation.** Without each half its rows are red. CI is green.

## Stop

- A chain of chosen functions doubles again under the rule. Then report the numbers
  and hand over the half that stands.

Checks: 7 fired: the two programs of the report were run with the compilers of
UNION-57 (report) and UNION-58 (report and Steward). 9 fired: each control differs in
one place.
