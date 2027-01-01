---
id: LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL
title: "A native program holds a copy of a procedure for every call of it, and the copies multiply through the procedures that it calls: dd does not finish its build"
status: active
owner: verify
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK]
blocks: [RT-NATIVE-ANSWER-OF-A-CALLED-PROCEDURE-IN-A-BRACKET, RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD]
github: null
origin: "Research evt_69fc68p4z8pgr, 2026-12-31, asked by the Steward why dd and sort do not build natively, for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1."
---

# A procedure is compiled once

## Objective

A procedure that is called from many places stands once in the native program,
as a recursive one and a large pure one do today. The time to build a program
grows with its text.

## Fixed inputs

- **What is kept as a call today:** recursive functions; pure ones if they
  answer `Bytes`, `Int` or `UInt8`
  (`RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL`). A procedure that performs
  and does not recur is written out at every call by the normalizer.
- **The small programs** in `/workspaces/ken/tmp/research-ddsort.4Anf/p/`: `w2`
  to `w12` hold n helpers, each of which calls the next from two arms; in `v`
  the next is called once; `x` is `w` with each helper made recursive.

| n | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|
| `w`, whole build | 2 s | 2 s | 4 s | 14 s | 44 s, refused as too large for Cranelift |
| `w`, program | 1.2 MB | 1.6 MB | 3.1 MB | 8.9 MB | none |
| `v` and `x` | 2 s | 2 s | 2 s | 2 s | 2 s, 1.3 MB |

- **`dd`:** eight routes lead to its copy. By reading, `copy_and_end` stands 12
  times and `end_output` 56 times. The normalizer takes 12, 26, 63 and 91 s for
  1, 2, 4 and 8 routes. The build was stopped by a memory limit after 310 s, at
  4.3 GB, before the planner.
- **An action is performed where it is reached,** not where its call is built. A
  call that stays a call must keep that, also in the arm of a match, in a
  bracket and in a loop.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which procedures are kept as calls: size,
  number of calls, what they answer, and what they may take (a resource, a
  function, a buffer). How a kept call performs in each position.
  Ruled in `evt_4zcddmbqc1m4d`: a procedure above 150 nodes is kept, the repair
  of a kept answer stands in erasure, and the order of the tries is the one of
  `LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK`, on which this is built.
- **AC-1.** `w` at n = 10 and 12 builds in 5 s and equals `ken run`; its program
  grows by a constant for each helper.
- **AC-2.** `dd` whole passes the normalizer within 30 s of processor time. Its
  next refusal is quoted.
- **AC-3.** A program with small procedures keeps its size and speed within 5
  percent: `cat`, `cut` and `wc`.
- **Mutation.** The new rule off turns AC-1 red. CI is green.

## Stop

- A program that builds today is refused, or performs an action earlier, later
  or twice.

Checks: 9 fired: `v` and `x` differ from `w` only in how the next helper is
reached. 6 fired: the counts in `dd` are by reading.
