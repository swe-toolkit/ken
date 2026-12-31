---
id: LANG-NATIVE-RESULT-WRITTEN-AT-EACH-READ-GROWS-THE-BUILD
title: "The native build of a fold over a tree that the source writes out grows several times with each level, because the result of a child is written again at every place that reads it"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT]
blocks: [RT-NATIVE-CHILDREN-RESULTS-SHARED, LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN]
github: null
origin: "Adversary, after UNION-79 (evt_mhjqzydazysy, 2026-12-31): a regression of LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT. Reproduced by the Steward the same day. L1."
---

# The build grows with the tree, not with its reads

## Objective

A program that UNION-78 built in a second builds in about that time again, and
no fault that `ken run` reports is lost.

## Fixed inputs

- **The programs** are in `/workspaces/ken/tmp/stw-grow.4u6E/`, with `run.sh KEN
  LIB [NAME...]`. Processor time, UNION-78 against UNION-79 (reproduced for the
  second and the fourth row):

| Program | UNION-78 | UNION-79 |
|---|---|---|
| `a_two_children_2_levels` | 1.2 s, 110 KB | 2.2 s, 271 KB |
| `a_two_children_3_levels` | 1.3 s, 194 KB | 8.9 s, 1.4 MB |
| `a_two_children_4_levels` | 1.7 s, 365 KB | no end in 40 s |
| `b_one_child_8_levels` | 1.2 s, 121 KB | 8.4 s, 2.6 MB |
| `b_one_child_10_levels` | 1.3 s, 140 KB | no end in 40 s |
| `c_child_added_to_itself_12_levels` | 1.4 s | 6.6 s |
| `c_child_added_to_itself_14_levels` | 1.3 s | no end in 40 s |

- The controls without a division that can fault build alike with both.
- **Cause of `a` and `b`, by reading:** `with_results_in_place` in
  `omega_erasure.rs` asks `bind_where_read` for one binding. It goes past a
  `let` and into the arms of a match, but not into the argument of a call. In
  these programs the match stands under `add_int`, so nothing is bound, and
  `with_result_written` writes the whole result at each read, with the results
  of the grandchildren in it.
- **Cause of `c`:** not traced. A fold that cannot fault does the same with
  UNION-78 (11.9 s at 14 levels).
- **What is accepted, and is something else:** a result that is *computed* at
  each read while the program runs (`evt_3gq440yggpy6n`, 4.1).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where a result is bound that is read under
  the argument of a call, or in several arguments, so that it is written once
  and evaluated only if it is read; and what happens where no such place exists.
- **AC-1.** All programs of the table build within twice the time of UNION-78
  and equal `ken run`. The object grows with the number of nodes: 4, 6 and 8
  levels of `b` show it.
- **AC-2.** Every row of `rt_native_unread_child_result` stays green.
- **AC-3.** `c` at 14 levels with and without the division: built in 5 s, or the
  handoff names the cause and the place.
- **Mutation.** The new binding off turns AC-1 red. CI is green.

## Stop

- A fault would be reported that `ken run` does not report, or one would be
  lost.

Checks: 7 fired: two of the programs were built again here with both compilers.
9 fired: the twins of the Adversary differ only in the division at the leaf.
