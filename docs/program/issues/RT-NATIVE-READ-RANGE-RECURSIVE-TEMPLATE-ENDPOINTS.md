---
id: RT-NATIVE-READ-RANGE-RECURSIVE-TEMPLATE-ENDPOINTS
title: "After its performed-scrutinee repair, tree_mirror's native build refuses at main with checked_oriented_marker_location 'recursive call template checked endpoints do not compose', at catalog readRange's two read_range_doubling self-calls. A plain readRange program reproduces it. Make the two templates compose, or have the Architect rule the refusal lawful"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-TREE-MIRROR-PERFORMED-SCRUTINEE-DIRECT, RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER]
blocks: [LINUX-ABI-EXIT-TREE-MIRROR]
github: null
origin: "The tree_mirror sentinel was retargeted by RT-NATIVE-TREE-MIRROR-PERFORMED-SCRUTINEE-DIRECT cbc166382, and its next first refusal was measured. L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-15."
---

# readRange: compose the doubling self-call templates

## Objective

`examples/tree_mirror` native-builds past its current first refusal. That
refusal is a `readRange` boundary, not a tree_mirror one, so a plain
`readRange` program must build past it too.

## Settled inputs

- **The sentinel.** At `cbc166382`,
  `tree_mirror_native_refuses_recursive_template_endpoints`
  (`crates/ken-cli/tests/cat_linux_abi_exit_tree_mirror.rs`) pins this
  error at `native-program::main`:
  `ErasureError::ExpressionLowering { lane:
  "checked_oriented_marker_location", reason: "recursive call template
  checked endpoints do not compose" }`.
- **The check.** `oriented_subcontinuation_plan.rs:632` refuses when the
  last callee frame's `output_interface` differs from the call's
  `result_interface`, or when that `result_interface` differs from the
  call's `caller_interface`.
- **The source.** `read_range_doubling`
  (`catalog/packages/Capability/System/IO.ken.md:459`) has two self-calls
  under `Suc half`:
  - the outer call, in tail position;
  - the inner call, inside the `spent` continuation lambda that the outer
    call receives.
  The sentinel's doc comment says their checked result interfaces differ.
- **APP-ORDER.** `RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER` `60fcba162` was
  routed after the sentinel was measured. Before it, a recursive call
  could take another occurrence's template by traversal ordinal. It now
  keys templates by checked node id. A swap between these two same-callee
  self-calls would produce exactly this refusal, so the refusal must be
  re-measured with APP-ORDER in place.

## AC-0 (measure, then Architect rules)

Work on `main` once TREE-MIRROR and APP-ORDER have landed, or on a local
merge of `cbc166382` and `60fcba162` if one of them has not.

- **Re-measure.** Native-build tree_mirror and a plain `readRange` program.
  - If neither refuses this way any more, AC-0 is the report of the next
    first refusal of each, and AC-1 reduces to retargeting the sentinel.
  - Otherwise, for each of the two self-call templates, report the
    checked node id, the caller frame, the last callee frame's
    `output_interface`, the `result_interface`, and the
    `caller_interface`. Name which equality fails.
- **Ruling.** The Architect rules from these numbers: the template's
  endpoints are recorded wrongly, or a call inside a continuation lambda
  needs a different composition rule, or the refusal is lawful and the
  fix belongs in the catalog source.

Use at most two bounded runs with log-only markers, restored byte for
byte. Make no repair before the ruling.

## AC-1

- **Gets past it.** The plain `readRange` program and tree_mirror
  native-build past this refusal. tree_mirror's next first refusal is
  reported, and the sentinel is retargeted to it or retired into parity
  rows.
- **Control.** A single-self-call recursive program and the APP-ORDER
  node-identity rows keep their current outcome, byte for byte.
- **Read sets.** Each new test file has its `scripts/ci-read-sets.tsv`
  row, and CI is green.

## Stop

Hand back if:
- the first refusal at the merged base is a different one: report it and
  stop;
- the repair would change the recursive-call duplicate, SCC or arity
  checks, or weaken the endpoint check for every call;
- the repair needs a kernel, surface or catalog-semantics change.

## Symptom inventory

1. D2 call-local refusal sat at the seed builder: keyed on
   closure-collector membership (every reachable recursive call), not
   plan-row membership (calls whose callee owns frames).

Checks: 4 fired: the refusal string occurs once in the code
(`oriented_subcontinuation_plan.rs:632`). Its two equalities name the
three interfaces AC-0 must report. 8 fired: an ordinal template swap and
a true interface mismatch both produce this refusal. That is why AC-0
re-measures with APP-ORDER's node-id keying in place before any ruling.
