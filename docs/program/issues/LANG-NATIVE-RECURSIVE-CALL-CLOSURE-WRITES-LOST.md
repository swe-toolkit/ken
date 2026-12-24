---
id: LANG-NATIVE-RECURSIVE-CALL-CLOSURE-WRITES-LOST
title: "A native program silently loses output: a recursive function that passes a new I/O closure to its own call drops what that closure writes. Certify every closure passed to a recursive call, or refuse it by name"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION]
github: null
origin: "Architect evt_3fp641c8v31tf, found while ruling RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION; the second route is verify-implementer's evt_6thzxe0naxxa0. Steward-framed 2026-12-23."
---

# A closure passed to a recursive call keeps its writes

## Objective

A native program performs every write of an I/O closure that a recursive
function passes to its own call, or the build refuses the program by name.

## Fixed inputs (Architect, measured on `a56f93056`)

```ken
proc go (fuel : Nat) (n : Int) (k : Int → HostIO AFull ExitCode)
  : HostIO AFull ExitCode visits [FS, Console] =
  match fuel { Zero ↦ k (2 : Int);
    Suc smaller ↦ host_bind AFull ExitCode ExitCode
      (go smaller n (\a. say (bytes_encode "x") a)) (\w. k (5 : Int)) }
```

- Called with `\a. say "end" 4`, `ken run` prints `xxend`. The native program
  prints `end` and exits with the same code. Nothing is refused.
- `t1_tail`, `t1_say`, `a_choose`, `a_deep` and `a_mutual` show it. `t1_nok` (no
  closure) and `t1_unch` (`k` passed on unchanged) agree in both lanes. All are
  in `/workspaces/ken/tmp/closure-writes-lost/`.
- **Cause, in `crates/ken-elaborator/src/erasure.rs`:** the recursive case of
  `performed_bind_call` lowers the call with `lower_body_term_with_plans`, which
  lowers a closure as data. The check that should refuse it,
  `member_host_arguments`, returns nothing when the callee is the function
  being compiled.
- **The second route:** the `recursive_application_spine` arm of
  `lower_checked_host_computation` lowers a closure without the number of
  arguments that the callee applies it to.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable: the ruled rule

- **A parameter needs a certified closure** if the function calls it, or passes
  it straight on to a parameter that needs one. The chain can go through
  several functions, so follow it to the end.
- **An argument is certified** if it is lowered as an I/O closure for the number
  of arguments that the callee applies, or if it is one of the calling
  function's own parameters that needs a certified closure for that number. Its
  position and the callee do not matter.
- **Anything else is refused by name,** on both routes.

This is the Architect's corrected wording (`evt_3qpx7hb12dxp7`). `m_pass`, which
hands `k` on between two functions, is refused on main and builds with
`RT-NATIVE-FUNCTION-PARAMETER-FORWARDED`. Whichever of the two packages lands
second adds it as an accepted row.

The Architect posts a reference in the thread.

## Acceptance

- **AC-1.** The five programs write the same bytes and give the same exit code
  in both lanes, or are refused by name. The two controls still build and agree.
- **AC-2.** Undoing the repair on either route reddens a named row of its own.
  A route whose programs are all refused before it is named as not covered.
- **AC-3.** The four exit programs' native rows and `rt_parity_native` keep
  their verdicts. CI is green.

## Stop

A program that builds and agrees today becomes a refusal.

Checks: 2 fired: the self-call exemption leaves the bind route with no check.
9 fired: the same recursion without a new closure agrees, so only the closure
loses its writes.
