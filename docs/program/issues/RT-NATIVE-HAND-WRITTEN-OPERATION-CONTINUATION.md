---
id: RT-NATIVE-HAND-WRITTEN-OPERATION-CONTINUATION
title: "An operation written out by hand, ITree.Vis with a continuation that matches on the answer and then writes, is refused natively: a carried recursive hypothesis is an eliminated value"
status: ready
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT]
blocks: []
github: null
origin: "Architect evt_2ca2jxpy4cjv2 and evt_1x8gnacz33h71 section 5; found by language-implementer as k_partial. Steward-framed 2026-12-27."
---

# The continuation of an operation written out by hand

## Objective

A program that writes an operation as `ITree.Vis`, with a continuation that looks
at the answer and performs another operation, builds natively and equals
`ken run`.

## Fixed inputs

- **The program:** `k1_plain.ken` in `/workspaces/ken/.scratch/arch-tree/h/`. Its
  core:

```text
proc after (b : Bytes) (r : Result IOError Unit) ... =
  match r { Ok _ ↦ write ConsoleStream.Stdout b; Err e ↦ ITree.Ret ... }

ITree.Vis ConsoleOp console_resp (Result IOError Unit)
  (ConsoleOp.Write ConsoleStream.Stdout b"x") (after b"y")
```

- It is refused with N0001, "a carried recursive hypothesis is an eliminated
  value, not a callable". `k3_lambda`, with `λr. after ... r`, is refused in the
  same way.
- **`cat` stops at the same text** natively. Whether it has the same cause is not
  checked.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause, and whether it is that of `cat`.
  If `cat` has another cause, name its smallest program and leave it out.
- **AC-1.** `k1_plain`, `k2_match` and `k3_lambda` equal `ken run`, with standard
  output normal and full.
- **AC-2.** The repair undone turns the rows red. CI is green. If the cause is
  `cat`'s, the handoff says where the native build of `cat` ends now.

## Stop

- The operation would have to be performed twice, or its answer kept past the
  continuation.

Checks: 4 fired: the program was run and refused by the Architect.
