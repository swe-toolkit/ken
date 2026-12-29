---
id: RT-NATIVE-FUNCTION-PARAMETER-FORWARDED
title: "A recursive function that passes its own function parameter on to another function, or returns it inside data, cannot build natively. Specialize through the forwarded parameter, and rule how datagram_probe's returned function is built"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT]
blocks: [LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME, LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Native build of datagram_probe, a Linux ABI exit program, on f5609ac66 (language-implementer evt_78x9w9pctc4r7). Steward reduction, 2026-12-22. L1b (operator 2026-11-27)."
---

# A function parameter can be passed on

## Objective

A recursive function may call its function parameter and also hand it to
another function, and the program builds natively with the interpreter's
result.

## Fixed inputs (main `f5609ac66`)

- **`datagram_probe` stops here.** `N0001`, "ClosureArgument: a closure
  capturing a static closure argument is not admitted". The message names no
  function, and the one responsible has not been identified.
- **The reduction** (`/workspaces/ken/tmp/captured-and-forwarded-probe/`).
  `twice` is a recursive function that takes and calls `f`. Every row returns
  7 under `ken run`.

  | program | the parameter `next` of a recursive function is | native build |
  |---|---|---|
  | `rec-forwarded` | called in a closure, and passed to `twice` | refused, text above |
  | `rec-nocapture` | called, and passed to `twice`, no closure | refused, "the argument at parameter 2 of `twice` is not a static lexical closure" |
  | `rec-eta` | as the first, but passed as `λm. next m` | builds, 7 |
  | `forwarded` | as the first, in a function that is not recursive | builds, 7 |
  | `stored-only` | returned as `Some next` | refused, "a closure cannot cross the boundary" |

- **The site.** `classify_formals` in `planning/static_transition/`
  `closure_arguments.rs` counts a parameter passed to any other function as an
  ordinary value use. `rec-eta` shows that the specialization itself can carry
  the forwarded function.
- **The same program returns a function in data.** `decimal_steps` in
  `examples/datagram_probe` returns its parameter inside an `Option`. A slice
  that reaches only `parse_count` is refused in this same planner
  (`parsecount.ken`).
- The console batch `ccad738f3` changes this file. Start from the tree that
  contains it.

The Steward built these programs and read the site. If a fixed input is false
on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, to the Architect before the repair.** First make the refusal name the
declaration and the parameter, as its two sibling messages do, and report which
function stops `datagram_probe`. Then propose:

1. how a forwarded parameter resolves to the caller's specialization;
2. for `decimal_steps`, whether a returned function belongs to this repair,
   needs its own package, or whether the example should be written without one.
   Editing the example is allowed only on the Architect's ruling.

Then build what is ruled.

## Acceptance

- **AC-1.** `rec-forwarded` and `rec-nocapture` build natively and return 7. So
  does a chain of two forwards, and one parameter forwarded to two functions.
- **AC-2.** A forwarded parameter that has no static source is still refused,
  with a message that names the function and the parameter. Reverting the
  repair reddens AC-1.
- **AC-3.** Existing `rt_native_static_closure_argument` rows keep their
  results, except refusals the ruling removes. CI is green.
- **AC-4.** The handoff states `datagram_probe`'s next native refusal, or that
  it builds.

## Stop

- The repair needs a closure value with a durable or cross-artifact form.
- Specialization grows without a bound on a source program that `ken run`
  accepts.

Checks: 4 fired: `rec-eta` builds, so the specialization can carry the
function. 7 fired: the sibling uses (call, capture, forward, return) are each a
row above. 8 fired: both AC-1 programs are refused on the base, with two
different texts.
