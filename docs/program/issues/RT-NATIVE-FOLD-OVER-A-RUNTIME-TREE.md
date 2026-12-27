---
id: RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE
title: "A fold over a tree whose nodes hold a list of children is refused natively when the tree is built from input: native lifted-host seating is not enabled"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS, RT-INTERP-CONTAINER-FIELD-WRAPS-THE-CHILD]
blocks: [LANG-NATIVE-BIND-OVER-A-LISTED-RESULT]
github: null
origin: "research evt_5z1yydbampbwj, reading why the planner's miscount gives no wrong value; reproduced and reduced by the Steward 2026-12-26. The rest of LANG-NESTED-LIFTED-IH-NATIVE-USE."
---

# Fold a tree that is built at run time

## Objective

A program that folds a tree with lists of children builds natively and equals
`ken run`, also when the shape of the tree depends on the input.

## Fixed inputs

- **Programs,** 20 lines each, in `/workspaces/ken/tmp/stw-ihc.hgiJ/`. All
  fold `data T = Leaf Nat | Node Nat (List T)` with `plus (recursive result for x)
  (recursive result for rest)`:

| Program | The tree | Native |
|---|---|---|
| `rose` | a node with two leaves, written out | builds, equal |
| `rosed` | a node with as many leaves as arguments | refused |
| `rosen` | nested as deep as the number of arguments | refused |

- **The refusal:** N0001, "LiftedHostReentry: native lifted-host seating is not
  enabled", `lowering/mod.rs`, on `69039e4e6`. Its comment says that the checked
  transport can describe the slot today, and that running it waits for the
  borrowed-selector prerequisite. `RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY` is
  merged.
- `rose` builds because its lists are known at compile time, so the arm that
  would need the slot is resolved there.
- 30 of the 193 programs of research are refused, each for its own reason, some
  for this one: `/workspaces/ken/tmp/research-ihcount.ofBC/p/`.
- **The planner may drop arms that are needed** (`evt_7hg1pmcx37fm9`, from reading):
  `computational_match_can_reenter` (`aggregates.rs`) asks only for direct recursive
  fields. The question to ask is whether this match is the target of a container's
  result, as `is_lifted_host_target` asks in lowering. Its callers are in
  `aggregates.rs` and `returned_vis.rs`. Test it with a tree whose first value is a
  `Node` with a `Leaf` child.
- The rulings that `LANG-NESTED-LIFTED-IH-NATIVE-USE` has adopted hold here.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled: `evt_x94t23meqccb`.** The outer and the inner match both use the
  loop that native code already has; no new run-time value is needed. **A push saves
  every value that can be written again before its return.** Without that, an arm
  that reads the result for `rest` before the one for `x` computes a wrong number:
  the prototype gave 8 for 10. The ruling holds the code, the checks of the frame
  validator, three commits, the programs, the mutations and when to come back.
- **AC-1.** `rosed` and `rosen` equal `ken run` for 0 to 5 arguments, and the
  ruling's programs for 0 to 3. The folds in `HostIO` are rows of
  `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT`, which lands after this package.
- **AC-2.** A fold whose case uses names from outside it, and one that carries an
  accumulating function, are rows. They are the shapes in which a wrong count
  picks a neighbour's value.
- **AC-3.** A tree of 1,000 nodes in one list does not need more stack than the
  same fold over a plain list; the handoff gives both numbers.
- **AC-4.** The guard put back refuses `rosed` with the text above. CI is green.

## Stop

- It needs a change to the kernel, the surface or the form of run-time values.

Checks: 3 fired: `docs/program/issues/` was searched for the text; two merged
packages name it as held back, and none is open for it. 9 fired: `rose` and `rosed`
differ only in where the tree comes from.
