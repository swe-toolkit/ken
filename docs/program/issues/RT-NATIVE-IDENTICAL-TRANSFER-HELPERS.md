---
id: RT-NATIVE-IDENTICAL-TRANSFER-HELPERS
title: "Native lowering emits the same transfer helper many times, because its key includes the place in the source. In a program with five brackets 61 % of the code repeats another function. Emit each identical helper once"
status: ready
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
- **The difficulty (Architect):** a helper's body is emitted after its caller has
  been defined, so its code is not known when the caller needs its name.
- Programs and object listings: `/workspaces/ken/tmp/brackets-seq/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which facts decide that two helpers are
  equal, and when that is known. Compare a key made of those facts with a
  comparison of finished bodies. State what each costs in build time.
- **AC-1.** No two transfer helpers in `V5`, `supervisor` or `line_service` have
  identical code. State the object size of each before and after.
- **AC-2.** The Linux ABI exit rows that run today, and `rt_parity_native`
  in CI, pass unchanged.
- **AC-3.** Two mutations, each red on a named row: leave one deciding fact out of
  the key; put the source seat back. CI is green.

## Stop

- Equal code at two places means different things, for example in a trace or a
  diagnostic that names the place.

Checks: 8 fired: a smaller object would not show that every repeat is gone, so
AC-1 counts identical bodies.
