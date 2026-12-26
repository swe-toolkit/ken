---
id: RT-NATIVE-TREE-MIRROR-MEMORY-GROWTH
title: "Native tree_mirror stops with exit 1 on a tree of 17 directories, where ken run mirrors it. The memory it needs grows with about the third power of the number of directories. Find what grows and bound it"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CARRIED-CALL-AT-A-DEFERRED-CASE, LANG-NATIVE-ARGUMENT-EVALUATED-ONCE]
blocks: []
github: null
origin: "verify-implementer evt_n8v1g3btg397, measured on the first native build of tree_mirror. Steward-framed 2026-12-26."
---

# A native mirror for ordinary trees

## Objective

Native `tree_mirror`, one of the four programs of the Linux ABI exit, mirrors
an ordinary directory tree within a declared memory limit.

## Fixed inputs (`77f741362`, usual profile unless stated)

- **What happens.** With 65,536 nodes and 262,144 words, 17 directories side by
  side end in exit 1 with an empty stderr. `ken run` exits 0. The silence is
  RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC, and not this package.
- **The limit that stops it** is `invocation_words`. With every other limit at
  64 times the usual one:

  | `invocation_words` | directories side by side | files in one directory |
  |---|---|---|
  | 262,144 | 16 | 123 |
  | 1,048,576 | 26 | 252 |
  | 4,194,304 | 43 | 299 or more |
  | 16,777,216 | 69 | 299 or more |

  So the need grows with about the third power of the directories and the
  square of the files. A chain of directories stops after 17; `ken run` mirrors
  a chain of 63.
- **Not from the repair of CARRIED-CALL.** Research's `t2`, built without it,
  stops at the same number.
- **To measure without a build of the program:**
  `/workspaces/ken/tmp/defcase/grow.sh` links the finished object again with
  other limits, and gives the table in minutes. `relink-*` and `tree_mirror-*`
  beside it hold its parts.
- **What releases memory today.** RT-NATIVE-PER-ITERATION-NODE-RELEASE frees at
  the head of a loop what the next turn does not reach. The counts per
  activation are reported (RT-NATIVE-INVOCATION-ARENA-COST-OBSERVATION).
- **The cause (AC-0, `evt_17w32j7pchjef`).** A value that is bound outside a
  predicate is computed again for every element. `under_directories` binds the
  directory index and answers with a predicate that reads it, and native code
  builds the whole index on each call of that predicate. That is about 95 % of
  all words at 32 directories. Comparing the paths is below 1 %. With the index
  built once, the same filter needs 7,472 words instead of 223,168.

## Ruling (Architect, `evt_6war1nngrcdpf`)

The compiler computes what a function was built from once, before the call that
the function is given to. The catalog stays as it is, and nothing is released.
Reference: `16ed9304cdbf726f73007c9f869c3477bd07dee1`, branch
`architect/function-built-once-ruled`, on LANG-NATIVE-ARGUMENT-EVALUATED-ONCE.
The measurements come before the rows. If AC-2 is still missed, releasing memory
is a question again.

## Acceptance

- **AC-1.** A small program with the shape that grows runs natively in memory
  that follows its answer, at two sizes. It is red without the change.
- **AC-2.** Native `tree_mirror` equals `ken run` on 200 directories side by
  side, 1,000 files in one directory, and a chain of 63, with 16,777,216 words
  or fewer.
- **AC-3.** The ruling's rows and its four mutations. A mutation that stays
  green goes back to the Architect.

## Stop

Back to the Architect: a program is refused that builds today, or the plan still
grows with the third power anywhere.
