---
id: LANG-NATIVE-FOLD-THAT-ANSWERS-DATA-GROWS-THE-BUILD
title: "A fold that answers a pair, an Option, a record, a list or an alias of Int still builds slower with each level of the tree, up to no end"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-RESULT-WRITTEN-AT-EACH-READ-GROWS-THE-BUILD, LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN]
blocks: [LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER, LANG-NATIVE-PROOF-NAMES-A-RESULT-GROWS-THE-BUILD]
github: null
origin: "Adversary 2026-12-31, evt_5c12w4xkar8ad (UNION-82): the rest of the regression of UNION-79. Steward-framed the same day. L1."
---

# The answer's type does not decide whether a build ends

## Objective

A fold that UNION-78 built in a second builds in about that time again, whatever
it answers. `Int` and `Bytes` do since UNION-82.

## Fixed inputs

- **One fold, one child in each node, a leaf that divides.** Only the type of the
  answer differs:

| Answer | Levels | UNION-78 | UNION-82 |
|---|---|---|---|
| `Int` | 8 | 1.4 s, 119 KB | 1.9 s, 203 KB |
| `Num`, with `const Num : Type = Int` | 8 | 1.4 s, 119 KB | no program after 38 s |
| `data W = MkW Int Int` | 8 | 1.3 s, 119 KB | no program after 38 s |
| alias, pair, `Option`, `Prod`, `W` | 6 | 1.5 s, 101 KB | 13 to 20 s, 3.3 MB |

- **Answers are right** in every program that builds.
- **Causes, by reading (Adversary):** a shared result becomes a function, and
  that becomes a definition only if its answer reduces to a primitive type
  (`defines` in `kept_functions.rs`); otherwise it is written at each read. An
  alias fails earlier: `is_childs_data` in `omega_erasure.rs` looks at the head
  of the motive as it is written. A pair is refused there too.
- **What may stay as it is:** an answer that holds a function, and one whose type
  is computed (`evt_3w55dz1y07fqr`, 3.4).
- **Repro:** `run.sh KEN LIB [NAME...]` in
  `/workspaces/ken/tmp/adversary-scratch/fold-that-answers-data-still-grows-the-build/`,
  results in `results.txt`. Copy it before running it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which answers get a definition, as a rule
  on the type: first-order data all the way down, seen through aliases; and what
  the definition of such an answer needs that one of `Int` does not.
- **AC-1.** The rows of the table build within twice the time of UNION-78 and
  equal `ken run`. At 4, 6 and 8 levels the object grows with the nodes.
- **AC-2.** The four ways to read a result (in some arms, in two arguments, in
  every run under a call, under a `let`) with a pair, a record, a list and an
  alias.
- **AC-3.** The rows of `rt_native_unread_child_result` and
  `rt_native_result_written_once` stay green; no program of
  `/workspaces/ken/tmp/stw-grow.4u6E/` gets slower.
- **Mutation.** The new rule limited to primitive types again turns AC-1 red. CI
  is green.

## Stop

- A fault would come that `ken run` does not report, or one would be lost.

Checks: 8 fired: the twins of the Adversary differ only in the type of the
answer. 6 fired: seven types and four ways to read were measured, the `let` was
not.
