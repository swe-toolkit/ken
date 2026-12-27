---
id: RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL
title: "The native compiler writes a pure function out again at every call, however large it is: the error text of the catalog stands 80 times in one function of env, which is then refused for its size"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-EXITCODE-CHOSEN-FROM-CONSTANTS]
blocks: []
github: null
origin: "research evt_1zak9txpd8bap, asked by the Steward why env and mv are refused natively. Steward-framed 2026-12-26."
---

# A large pure function is compiled once

## Objective

The size of a native program grows by the size of a call when a program calls a
large pure function once more, not by the size of the function. `env` builds
natively as it stands.

## Fixed inputs

Measured on `4a15811cf` with a size profile; compiler, programs and profiles in
`/workspaces/ken/tmp/research-size.GXSG/` (`README.txt`, `prof.sh`).

- **`env` is refused,** N0002, "function u2:81 is too large for Cranelift register
  allocation", after 861 s. That function has 2,967,465 instructions. **84% of them
  are 80 copies of `io_error_text`.** With the text computed once before the match
  the program builds in 75 s.
- **What makes 80:** ten arms call it; the code after a run-time branch is copied
  (× 4, `RT-NATIVE-CODE-AFTER-BRANCH-COPIED`); both forms of a list (× 2,
  `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH`). This package removes the text itself
  from each copy, whatever makes the copies.
- **The small program:** `p/a<n>.ken`, with n arms that ask for a text from a small
  table. Largest function, in instructions:

| n | 1 | 2 | 3 | 4 | 5 | for each arm |
|---|---|---|---|---|---|---|
| `a`, as in `env` | 42,193 | 67,063 | 91,933 | 116,803 | 141,673 | 24,870 |
| `b`, the text computed once | 42,193 | 42,217 | 42,241 | 42,265 | 42,289 | 24 |

- **`mv` is refused too,** and there 71% of the instructions of one function are
  three such places. It needs the two packages named above as well.
- Recursive functions and functions that perform are already units of their own.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled: `evt_7a527sgffdwh8`.** A large pure function is kept as a
  declaration of its own, as a recursive one is today. The choice is made in the
  elaborator, by five conditions: among them only plain data as arguments, an
  answer of `Bytes`, `Int` or `UInt8`, and a normal form of at least 64 nodes that
  run. Every call of a kept function is a call. The kernel's
  `with_recursion_barriers` loses one condition; its view then only reduces less,
  and nothing is admitted through it. The ruling lists three measurements to make
  before the rows, and when to come back.
- **Added by `evt_7stngxd837js7`: callees first.** A function counts as large by what
  is left when its kept callees are calls. Two rows more: a thin wrapper over a large
  function is written out, and a large caller of a kept function is kept. The
  ruling's limit of 5% on the time of the selection holds only for programs that
  lower.
- **AC-1.** For `a` at n = 1 to 5, each arm adds less than 1,000 instructions. A row
  compares the steps, not the totals. All equal `ken run`.
- **AC-2.** `env` builds and equals `ken run` on the 14 command lines that research
  used. Its build time is in the handoff.
- **AC-3.** The text and the run time of `echo`, `wc`, `seq` and `tree_mirror`,
  before and after, are in the handoff. None grows by more than 5% without a reason.
- **AC-4.** A fault inside such a function, an argument that is not used, and a call
  under a branch that is not taken behave as in `ken run`. A row each, with a
  function that is large enough to be kept. Three programs stay written out: the
  function passed on as a value, an answer `Option Int`, and a small function.
- **AC-5.** Undoing the change turns AC-1's row red. CI is green.

## Stop

- One of the ruling's five reasons to come back occurs.
- A function's answer is needed at compile time by its caller, for a type or a
  static plan, and a program that builds today is refused.

Checks: 6 fired: the 80 copies were counted by research in the compiler, not
inferred. 9 fired: `a` and `b` differ in one thing, where the text is computed.
