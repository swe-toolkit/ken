---
id: LANG-NATIVE-CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD
title: "A native build refuses with E0079 a choice between two pairs when one of them holds a fold over a tree with a list of children"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: [APP-KV-SERVICE-RUNS-NATIVELY, LANG-NATIVE-NESTED-FOLD-INSIDE-TWO-BRACKETS, RT-NATIVE-LOOPS-THAT-READ-TWICE-IN-ONE-ROUND]
github: null
origin: "foundation-implementer 2026-12-30, evt_6z7g16ycq8w9z: the service ends in performed_bind_slot_mismatch. Reduced by the Steward 2026-12-30. L1b."
---

# A pair with a fold in it, chosen while the program runs

## Objective

A program chooses between two pairs while it runs, and a part of one pair is a fold
over a tree. It builds natively and equals `ken run`. `kv_service` gets past this
refusal.

## Fixed inputs (compiler of UNION-57)

```ken
data T = Lf Bool | Nd (List T)
fn act (arguments : List Bytes) : Pair Bool Got =
  match arguments {
    Nil ↦ mk_pair Bool Got False (flat (Nd (kids arguments)));
    Cons _ _ ↦ mk_pair Bool Got True (Nil Bool) }
```

| Program | Native |
|---|---|
| the above (`t2.ken`), no input or output in it | refused, E0079, `checked_computational_ih_slot_unconsumed` |
| the pair written `(b : Bool) × Got` (`w5.ken`) | refused, same words |
| the choice in `HostIO`, with and without a bind in the other arm (`t1`, `t3` to `t5`, `o2`, `o3`, `n5`) | refused, same words |
| a data type of one's own in place of the pair (`w1.ken`, `o1.ken`) | builds |
| the pair without a choice (`t6.ken`) | builds |
| a fold over a list of arguments in the pair, not over the tree (`w2.ken`, `w3.ken`) | builds |

- **It is older:** the compilers of UNION-48 and UNION-50 refuse `n5.ken` with the
  same words. So it is not the regression of UNION-51 that
  `RT-NATIVE-A-CHOICE-THAT-WRITES-ANSWERS-A-RECORD` repairs.
- **The service:** `commit` answers `Pair ServiceState Wire`, and a refusal in it
  holds the encoded body. That part of the service alone (`m2.ken`) is refused with
  `performed_bind_slot_mismatch`. With a data type of its own in place of the pair
  (`m2own.ken`) that refusal is gone, and the build ends later with "native static
  transition planner invariant failed: a checked-IH call-population Var is not a
  typed induction-hypothesis binding".
- **Not known:** whether the two refusals have one cause, and what causes the last
  message. In `main` of the service, the lowering stands at a bind where the
  collector recorded the match on the list of children (`evt_6z7g16ycq8w9z`).
- **Programs:** `/workspaces/ken/tmp/stw-slot.cxT8/`, `b.sh NAME...` builds them. The
  small ones take 3 seconds, `m2*.ken` 80.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which step counts or numbers the results of the
  children differently from the lowering, for the pair and not for a data type.
- **AC-1.** `t2.ken`, `w5.ken`, `n5.ken` and `t5.ken` build and equal `ken run` for
  no argument and for three. Both parts of the pair are read, and both arms.
  `t2.ken` folds over an empty tree and answers 0 in both arms. `t2b.ken` has the
  fold in the other arm and answers 0 and 7; the rows give another number for each
  count.
- **AC-2.** `m2.ken` and `m2own.ken` build, or the handoff names a separate cause for
  what still stops them, with a small program.
- **AC-3.** The programs that build stay as they are: the same object for `w1.ken`,
  `w3.ken` and `t6.ken`.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- `t2.ken` and `m2.ken` have two causes. Then deliver the first and report the
  second.

Checks: 9 fired: `t2.ken` differs from `w1.ken` in the pair alone, from `t6.ken` in
the choice alone, and from `w3.ken` in the fold alone.
