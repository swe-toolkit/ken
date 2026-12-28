---
id: RT-NATIVE-WRITE-AFTER-A-KEPT-QUOTIENT
title: "A program that computes a quotient which can fault, writes, and then writes the answer of a nested match on a run-time value is refused natively"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION]
blocks: []
github: null
origin: "adversary evt_6ry2d0qnzhgyk, item 1; reproduced by the Steward 2026-12-26 with a compiler of the UNION-15 members. Older than main c40304537."
---

# A division, a write, and a match

## Objective

A program that keeps the answer of a division, performs a write, and then writes what
a nested match answers builds natively and equals `ken run`.

## Fixed inputs (main `c40304537`)

Programs and `profile.json`:
`/workspaces/ken/tmp/adversary-scratch/write-after-a-quotient/`.

```ken
data D = P Int | Q (Option Int)
fn mk (n : Int) : D = match mkb n { True ↦ P (add_int n 3); False ↦ Q (mkl n) }
fn f (d : D) : Int = match d { P a ↦ a; Q None ↦ 8; Q (Some v) ↦ v }
```

`main` binds `q = div_int n (mod_int n 4)`, writes `q`, and then writes `f (mk n)`.

| Program | One change | Native |
|---|---|---|
| `w1` | none | refused, N0003 |
| `w2`, `w3` | `q` is a sum | builds, equal |
| `w4` | `div_int n 4`, which cannot fault | builds, equal |
| `w5` | `Q Int` in place of `Q (Option Int)` | builds, equal |

- **The refusal:** "a deferred constructor's trailing field is a specialized-only
  surface and a carried boundary word has no compile-time template for it to read".
- It stays when `f` is written as two matches, when the payload is a `List UInt8`,
  and when `q` is not what the first write prints.
- **Cause, by reading:** a quotient that can fault is kept as a `let`, so its word
  stands in the environment around the match. The arm for an ordinary match in the
  deferred-constructor path takes that whole environment as compile-time values
  (`specialized_bindings_at`, `lowering/core.rs:9690`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether the environment may hold carried words
  there, and what a field of the constructor itself may be.
- **AC-1.** `w1` builds and equals `ken run` for arguments of 1 to 7 octets, which
  reach each arm, and for 4 and 8, where the division faults before the first write.
  The four others stay green. All are rows; `w1` is red without the change.
- **AC-2.** Rows: the payload as a `List UInt8`; two kept quotients; and a kept
  quotient that only the last write reads, so that a wrong position in the
  environment gives a wrong octet.
- **AC-3.** Each condition of the change undone alone turns a named row red.

## Stop

A program that builds with the change differs from `ken run`, or a fault comes after
a write that `ken run` does not perform.

Checks: 7 fired: `w1` and `w5` were built and run by the Steward: refused, and equal.
3 fired: nine issue files name the text; all are merged or about another shape.
