---
id: RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER
title: "Two procedures that call each other are refused natively with an internal error when only one of them matches on a host answer. Establish recursion-group membership from the group, not from plan rows that erasure leaves out"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_7qrhw6ash9x8t on f5609ac66, reproduced by the Steward the same day. L1b (operator 2026-11-27). Steward-framed 2026-12-22."
---

# Mutual recursion with one matching procedure builds

## Objective

A mutually recursive pair of procedures builds natively whether one or both of
them match on a host operation's answer.

## Fixed inputs (main `f5609ac66`)

- **Refused with `N0003`**, "OrientedSubcontinuationPlanV1: checked recursive
  invocation's callee is not a recursive member of its own recursion group".
  `ken run` accepts all four programs in
  `/workspaces/ken/tmp/mutual-one-root-probe/`:

  | program | shape | native build |
  |---|---|---|
  | `mutsingle` | only `ping` matches a `thaw` answer | refused |
  | `mutual1` | as above, with one match in each arm of a `Bool` | refused |
  | `mutsym` | `pong` matches one too | builds |
  | `mutself` | as `mutsingle`, and `ping` also calls itself | builds |

- **Cause, by reading.** `erasure.rs` writes no plan row for a call whose
  callee owns no oriented frame, on purpose. The check in `lowering/calls.rs`
  then accepts a callee only if some row in the group was declared by it. In
  the refused programs `ping` declares none, although it is in the group.

## Deliverable

The check takes membership from a source that lists every member of the
recursion group: the program's own `recursion_metadata` (Architect,
`evt_6q8r9n9w5az4a`). The check keeps its purpose: a callee outside the group is
still refused.

## Acceptance

- **AC-1.** All four programs build natively and match `ken run`'s output and
  exit code with an argument that reaches the recursion.
- **AC-2.** A plan altered so that the callee is outside the group is still
  refused by this check. Restoring the old membership test reddens
  `mutsingle` by name.
- **AC-3.** The multi-root rows of `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT`
  stay green. CI is green.

## Stop

- The repair would drop the membership check rather than ground it.

Checks: 2 fired: read the check and the erasure arm that omits the row. 7
fired: the four sibling shapes were built. 8 fired: `mutself` differs from
`mutsingle` in one arm and builds.
