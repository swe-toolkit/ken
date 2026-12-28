---
id: RT-NATIVE-HAND-WRITTEN-OPERATION-CONTINUATION
title: "A procedure that performs a list of actions one after the other is refused natively, and so is an operation written out by hand with a continuation that performs another: a carried recursive hypothesis is an eliminated value"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP, LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT]
blocks: [RT-NATIVE-READLINK-LINK-TEXT]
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

## AC-0 is answered (Architect `evt_27vctkk7fhkvp`)

- **Two causes meet in one refusal.** `k1_plain`, `k2_match`, `k3_lambda`, `i3`,
  `g8`, `i4` and `cat` share the second, a fold over a match over a fold over a
  match. `RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP` repairs it. With
  `LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT` beside it all of them build, and `cat`
  equals GNU in 18 cases.
- `a3`, `a4`, `a5` and `m6` share the first: an action kept in a data value.
  Performing it needs a compiled unit for each stored step and a choice at run
  time. That is not part of this package, and no program in `catalog/` or
  `examples/` needs it.

## Acceptance

Programs: `/workspaces/ken/tmp/handcont/p/`.

- **AC-1.** `i3`, `g8`, `i4`, `k1_plain`, `k2_match` and `k3_lambda` build and equal
  `ken run`, with standard output normal and `/dev/full`, with the arguments that
  take each arm.
- **AC-2.** `a3`, `a4` and `a5` are refused with the words of today and then: "if
  this performs an action that was kept in a list or another data value, keep a
  description of the action there and let a match perform it". `m7` and `j4`, which
  are written that way, build beside them.
- **AC-3.** One native build of `examples/cat/cat.ken.md` equals `ken run` for an
  option, standard input, a missing file, and 300,000 octets of mixed values. The
  build's measured time is stated. The page of `cat` says what is measured, in place
  of "gave no answer".
- **Mutation.** `performed_here = false` in `lower_checked_host_match` turns rows of
  AC-1 red; a row that stays green says so in its comment. CI is green.

## Stop

- The operation would have to be performed twice, or its answer kept past the
  continuation.

Checks: 4 fired: the program was run and refused by the Architect.
