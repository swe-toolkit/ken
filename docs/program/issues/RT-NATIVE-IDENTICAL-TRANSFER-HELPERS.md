---
id: RT-NATIVE-IDENTICAL-TRANSFER-HELPERS
title: "Native lowering emits the same transfer helper many times, because its key includes the place in the source. In a program with five brackets 61 % of the code repeats another function. Emit each identical helper once"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH]
blocks: []
github: null
origin: "runtime-implementer evt_4bszkgrnqcymd (change B); Architect evt_42vm5wv1stdhx ruled it a package of its own."
---

# One copy of each transfer helper

## Objective

A native program contains each transfer helper once, however many places in the
source use it.

## Fixed inputs (on `a60f9acdf` with a prototype of the package this depends on)

- Identical helpers are 1,219 of 1,993 KB of code in `V5` (five brackets in
  sequence), and 838 of 1,531 KB in a program of the Architect's.
- Most helpers are 38 KB each. The key includes the source seat, so equal code is
  emitted again.
- Computed from the objects, not built: for `V` at n = 1 to 5 the code would be
  263, 388, 515, 643 and 773 KB, steps of 125 to 130 KB.
- **A helper's finished body is known before its caller is defined** at five of the
  six places that request one; at the sixth, `define_unit_body`, two lines change
  places (measured on `c15208dc6`).
- Programs and object listings: `/workspaces/ken/tmp/brackets-seq/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0: ruled** in `evt_4mftnbgfqhwzd`. Finished bodies are compared, with the
  names they call; there is no key. Every request still runs every check.
- **AC-1.** A CI row on `V5`: no two defined helpers are equal, and there are more
  requests than definitions. `line_service` and `supervisor` are measured by hand
  at the final tip, before and after, as object size and as code, and each runs once
  against `ken run`.
- **AC-2.** The Linux ABI exit rows that run today, and `rt_parity_native`
  in CI, pass unchanged.
- **AC-3.** Mutations: compare the signature only, and a named row's output changes;
  add the source seat to the comparison, and the AC-1 row turns red. A unit test of
  the comparison covers bodies that differ only in the function they call. CI is
  green.

## Stop

- Equal code at two places means different things, for example in a trace or a
  diagnostic that names the place.

Checks: 8 fired: a smaller object would not show that every repeat is gone, so
AC-1 counts identical bodies.
