---
id: LANG-NATIVE-ARGUMENT-EVALUATED-ONCE
title: "The native build substitutes an argument into every use of its parameter, so a value that comes from a run-time branch is compiled once per use and may run once per use. Keep the argument bound, as call-by-value requires"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NODES-DOUBLE-PER-CONNECTION, LANG-NATIVE-KEPT-LET-BESIDE-BRACKET, RT-NATIVE-FUNCTION-PARAMETER-FORWARDED, LANG-ERASURE-PLAN-LET-DEFINITION]
blocks: []
github: null
origin: "Architect evt_3ay8jd9rjv2m0, measured while reviewing SPEC-DATA-TEXT-PRINTF-FORMAT: a program that reads and prints one number took 650 s to build natively and was 17.1 MB. Steward-framed 2026-12-22."
---

# A native argument is evaluated once

## Objective

In a native build, `f (g x)` compiles `g x` once and runs it once, however
many times `f` uses its parameter.

## Fixed inputs (main `e60f526ca`)

- **Contract.** Spec 42 §2: application arguments and `let` bindings are
  evaluated eagerly, and "a bound result is evaluated once and reused".
- **Measured by the Architect.** With `as_box` a function that branches at run
  time and `thrice` one that uses its parameter three times, native code size
  is 1,334,635 for one use, 1,423,963 for `thrice (as_box x)`, and 1,345,579
  when the caller matches on the box first and passes the bound part.
  Programs and commands: branch `architect/argument-once-probe`, commit
  `6bfbd638772bca316580bbb833fe86002e601eb5`, `probes/argument-once/`
  (`k1_once`, `k2_thrice`, `k4_bound`; read the README on `k3_match`). The
  branch is for reference and does not land.
- An earlier reproducer whose `as_box` returned a constructor without
  branching showed no growth.
- **`RT-NATIVE-NODES-DOUBLE-PER-CONNECTION` (`23c9968d8`) builds the mechanism
  and does not cover this case.** Its `normalize_runtime_body` binds a value
  used more than once only when evaluating it can lead back into the
  definition being normalized. The Architect measured the same three sizes on
  its reference, to within 1 KB. The implementer adds that a repeated argument
  whose value is a function or a host computation is still copied.
- **A shipped tool pays for it** (`evt_2f9p6xqde4c1y`). `echo`'s
  `all_of parts = joined parts parts` ran out of memory at 1,927 one-octet
  arguments with `-e`; the form that uses `parts` once reached 3,640. That is
  consistent with the argument running twice. The implementer inferred it and
  did not read the lowering.
- **Two services cannot be built for this reason** (`evt_570qyz7pgaf05`, main
  `638570e0c`). `kv_service` and `file_service` run out of memory while
  `Protocol.Http1.Message.scan` is normalized. `bit_push`, inside `octet_code`,
  writes its argument four times and is nested eight deep. The normalized body
  of `scan` has 38,943 + 416 x 4^bits terms: 1,742,879 at 6 bits, and about 27
  million at the real 8. With the argument written once per branch, the same
  nest does not grow this way.
- The rule to prototype and what to measure are in `evt_28vdgsynhk1yd`. Programs:
  `/workspaces/ken/tmp/language-wc-build/` (`gen4.py`, `gen5.py`).
- **Probable site, read and not tested.** The native driver
  (`compiler_driver.rs:3262`) passes each executable body to
  `normalize_runtime_body` (`omega_erasure.rs:392`). That calls the kernel's
  `whnf`, which contracts a redex by substitution. An argument that does not
  reduce to a constructor is therefore copied into each use. Checked core and
  erasure already carry a `Let` term.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## AC-0 is ruled

`evt_2e382mjzc7abr` (2026-12-24), with one row corrected in
`evt_4trbhpfszwj2w`, gives the rule, its two parts in the
normalizer, the rows with their mutations, and the two landed rows that change.
**Build from it.** The prototype is `d3eea7c4e`, branch
`architect/argument-once-ruled`; it is a probe and does not land.

- Bind an argument that still computes after reduction, is used more than once
  where the program runs, and is not a proof, a type, a function or a host
  computation.
- Measured on a chain of five functions that each use their parameter more than
  once: 14,056,790 bytes without the rule, 1,492,326 with it. A chain of six is
  refused today and builds with it.
- **Accepted limit:** a value bound in front of a function is computed once per
  call of that function, not once in all.

## Deliverable

**The question AC-0 answered.** Confirm the site by printing the
normalized body of the reproducer. Measure whether the copies also run more
than once: count the work of `as_box` for one, two and three uses, and for a
chain of functions that each use their parameter twice. Propose the rule for
which arguments stay bound. The default widens the landed rule from recursive
values to every argument that is not a value after reduction and is used more
than once at run time.

Then the repair. The kernel does not change.

## Acceptance

- **AC-1.** For the reproducer, `as_box` is lowered once and runs once. The
  control is the same program on the base, which must show three.
- **AC-2.** The chain of doubling functions grows linearly in code and in work.
- **AC-3.** Native output matches the interpreter on both programs. The named
  native rows for bracket regions and staged results, listed in the AC-0
  answer, stay green.
- **AC-4.** `scan` normalizes: its term count at 4, 6 and 8 bits no longer
  quadruples per bit. `kv_service` and `file_service` get past normalization,
  and a later refusal is recorded by name.
- **AC-5.** No program that builds today is refused. CI is green.

## Stop

- Keeping the argument bound hides a redex that a landed native program needs
  in order to build. Report the program and the redex.
- The repair needs a change to the kernel or to its conversion.

Checks: 4 fired: `Let` is a term of checked core and erasure handles it
(`erasure.rs:5651`, `:8643`); whether every lowering route accepts one is
AC-0's to show. 8 fired: a reproducer without the run-time branch shows no
growth, so the branch is part of the condition.
