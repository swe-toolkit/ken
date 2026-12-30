---
id: RT-INTERP-RESULT-FOR-A-CHILD-BESIDE-A-PROOF
title: "ken run fails on a fold over a tree whose child stands beside a proof"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "foundation-implementer 2026-12-30, evt_3gg71kd12v5j0 section 2. Rerun by the Steward 2026-12-30. L1b."
---

# The result for a child beside a proof

## Objective

`ken run` gives the result of a fold for a child that a pair holds together with a
proof, as the native program does.

## Fixed inputs (compiler of UNION-57)

| A node holds | `ken run` | Native |
|---|---|---|
| `Option ((c : Bool) × ((x : T) × Equal Bool c c))` (`i_proof.ken`) | exit 1, "malformed ExitCode::Failure payload" | 1, right |
| the same with a `Bool` in place of the proof (`i_plain.ken`) | 1 | 1 |

- **Place, from reading:** a pair whose second part is a proof is kept as its first
  part alone. The step for `RecursiveShape::Sigma` in
  `crates/ken-interp/src/eval/machine.rs` takes only an `EvalVal::Pair` and gives
  `Neutral` for anything else.
- **Who meets it:** a tree whose children carry a proof about themselves.
- Programs: `/workspaces/ken/tmp/fi-nested-use-ev/m/`.
- **A class around the child** is the same case, since an instance is a pair and may
  end in a proof (`evt_3vwgyghnfame2`). In `/workspaces/ken/.scratch/arch-cls/` the
  native programs are right and `ken run` is wrong for `c_only`, `c_pair`, `k_law`,
  `c_lawfirst`, `c_lawmid` and `cls`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `i_proof.ken`, with another number than 1 so that the answer is not the
  code of a failure, is equal under `ken run` and natively. A row with the proof as
  the first part, one with a pair in a pair, and one with a list of such pairs and
  different numbers. Where a native build refuses one of them, the row states the
  refusal.
- **AC-1b.** The six programs with a class equal their native answers. The rows of
  `rt_native_fold_over_a_runtime_tree` that run natively alone for this reason run in
  both lanes.
- **AC-2.** The value of a pair without a proof is folded as before: `i_plain.ken`,
  and the rows of `rt_native_fold_over_a_runtime_tree` for `ken run`.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The interpreter cannot tell at this step whether a part was a proof. Then AC-0 goes
  to the Architect: where that fact is kept.

Checks: 9 fired: the two programs differ in the type of one part and in nothing else.
