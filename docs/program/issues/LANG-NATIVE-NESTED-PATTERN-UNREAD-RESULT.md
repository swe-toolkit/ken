---
id: LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT
title: "A native program with a nested pattern can stop with a fault in a result it never asked for. Do not keep the unread recursive result when native normalization reduces such a match"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES]
blocks: []
github: null
origin: "Found by foundation-implementer in RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES AC-0 (evt_7cf412eqeafhh); split out by the Architect (evt_35ez6eb1tra6e). Steward-framed 2026-12-23."
---

# The native half of the unread recursive result

## Objective

A native build of a match with a nested pattern gives the answer that the flat
form gives. It does not run a recursive result that the selected arm never
reads.

## Fixed inputs (measured on `fab7f048b` by foundation-implementer)

`pick` is not recursive. The first entry answers, and the second would divide
by zero:

```ken
fn pick (xs : List Entry) : Int =
  match xs {
    Nil ↦ 0;
    Cons (MkEntry k v) rest ↦
      match eq_int k 1 { True ↦ 7; False ↦ div_int 10 v }
  }
```

| list | flat, native | nested, native |
|---|---|---|
| literal | 0 | traps |
| values from the arguments | 0 | traps |
| literal head, tail from a recursive function | 0 | traps |
| all from a recursive function | 0 | 0 |

- **The ruling** (`evt_35ez6eb1tra6e`): a recursive result that the selected
  method does not read is not a strict position, so `pick` answers 7 in both
  lanes. The kernel already accepts that equation.
- **The place, read from the code:** when the list's constructor is visible,
  normalization reduces the match through the kernel's `iota_reduct_in`
  (`omega_erasure.rs:854`). There every recursive result of a method shorter
  than its telescope counts as read, so it becomes an argument that can fault
  and is kept. `uses_induction` in the same file counts each such method as
  recursive.
- Programs: `/workspaces/ken/tmp/fi-nested-pattern/` (`ff_*` flat, `nf_*`
  nested) and the Architect's `/workspaces/ken/.scratch/arch-nested-ih/`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- `omega_erasure.rs` and its tests. The interpreter's half has landed first;
  use the same rule for what counts as read.
- `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` changes the same code. Whichever is
  second starts from the other's landed form.
- Out: the kernel, the elaborator's match compiler, and evaluation order of
  arguments the program wrote.

## Acceptance

- **AC-0 (Architect).** Rules the change, in particular where the reduction
  drops the unread result and whether `uses_induction` changes with it.
- **AC-1.** Each row of the table, nested, exits as its flat twin does, and as
  `ken run` does. So do `t_left`, `t_right`, `n_two`, `b_lit` and `w_fall`.
- **AC-2.** A recursive result that one arm reads is still computed, once, and
  its fault still stops the program.
- **AC-3.** Undoing the change makes the first three rows trap again. CI is
  green.

## Stop

- The repair needs a kernel change, or changes the order in which arguments
  that the program wrote are evaluated.

Checks: 4 fired: the interpreter's rule is ruled and is this frame's
dependency. 8 fired: the fourth row passes today, so the first three must be
the ones that fail without the change.
