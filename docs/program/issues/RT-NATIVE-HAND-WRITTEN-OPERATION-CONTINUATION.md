---
id: RT-NATIVE-HAND-WRITTEN-OPERATION-CONTINUATION
title: "A procedure that performs a list of actions one after the other is refused natively, and so is an operation written out by hand with a continuation that performs another: a carried recursive hypothesis is an eliminated value"
status: ready
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect evt_2ca2jxpy4cjv2 and evt_1x8gnacz33h71 section 5; found by language-implementer as k_partial. The list of actions: Architect evt_2tbhppmhg2grd. Steward-framed 2026-12-27."
---

# An action that a program holds, performed before more work

## Objective

A procedure that performs the actions of a list one after the other builds
natively and equals `ken run`. So does a program that writes an operation as
`ITree.Vis`, with a continuation that performs another operation.

## Fixed inputs

- **A list of actions:** `a4.ken` in `/workspaces/ken/.scratch/arch-chosen/w/`, an
  ordinary program:

```text
proc all (c : List Act) (n : Int) : HostIO AFull ExitCode ... =
  match c { Nil ↦ leave n;
            Cons a more ↦ host_bind AFull Int ExitCode a (λv. all more (add_int n v)) }
```

- `a5`, an optional action performed after a loop and then a write, and `a3`, two
  actions in one data value, are refused with the same text as `a4`.
- **Written out by hand:** `k1_plain.ken` in
  `/workspaces/ken/.scratch/arch-tree/h/`. Its core:

```text
proc after (b : Bytes) (r : Result IOError Unit) ... =
  match r { Ok _ ↦ write ConsoleStream.Stdout b; Err e ↦ ITree.Ret ... }

ITree.Vis ConsoleOp console_resp (Result IOError Unit)
  (ConsoleOp.Write ConsoleStream.Stdout b"x") (after b"y")
```

- All of these are refused with N0001, "a carried recursive hypothesis is an
  eliminated value, not a callable". `k3_lambda`, with `λr. after ... r`, is
  refused in the same way.
- **`cat` stops at the same text** natively. Whether it has the same cause is not
  checked.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause, whether `a3`, `a4`, `a5` and
  `k1_plain` share it, and whether it is that of `cat`. The list of actions comes
  first. If `cat` has another cause, name its smallest program and leave it out.
- **AC-1.** `a3`, `a4`, `a5`, `k1_plain`, `k2_match` and `k3_lambda` equal
  `ken run`, with standard output normal and full.
- **AC-2.** The repair undone turns the rows red. CI is green. If the cause is
  `cat`'s, the handoff says where the native build of `cat` ends now.

## Stop

- The operation would have to be performed twice, or its answer kept past the
  continuation.

Checks: 4 fired: the program was run and refused by the Architect.
