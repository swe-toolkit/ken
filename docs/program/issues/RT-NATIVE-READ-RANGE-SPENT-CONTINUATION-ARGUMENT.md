---
id: RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT
title: "After READ-RANGE AC-1, tree_mirror's native build refuses at ClosureArgument: parameter 10 (spent) of read_range_doubling is not passed unchanged at a recursive call. Lower the changed continuation argument, or have the Architect rule the refusal lawful"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-RECURSIVE-TEMPLATE-ENDPOINTS]
blocks: [LINUX-ABI-EXIT-TREE-MIRROR]
github: null
origin: "Next first refusal measured by RT-NATIVE-READ-RANGE-RECURSIVE-TEMPLATE-ENDPOINTS AC-1 6fa72ed35 (QA evt_1k7q1jn4ehtb). L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-16."
---

# readRange: lower the changed `spent` continuation argument

## Objective

`examples/tree_mirror` native-builds past its current first refusal. That
refusal is a `readRange` boundary, so a plain `readRange` program must build
past it too.

## Settled inputs

- **The sentinel.** At `6fa72ed35`,
  `tree_mirror_native_refuses_read_range_spent_closure_argument`
  (`crates/ken-cli/tests/cat_linux_abi_exit_tree_mirror.rs`) pins:
  `ObjectEmission/checked_process_object: unsupported runtime-IR lowering:
  ClosureArgument: parameter 10 of
  decl:native-program::Capability::System::IO::read_range_doubling is not
  passed unchanged at a recursive call`.
- **The check.** `classify_formals`
  (`static_transition/closure_arguments.rs:692` at `6fa72ed35`) refuses a
  callee formal with `changed_self_argument`. It admits a callee formal only
  when every self-call passes it unchanged.
- **The source.** `read_range_doubling`
  (`catalog/packages/Capability/System/IO.ken.md`) has formal 10 `spent`, a
  continuation it calls. Under `Suc half`, the outer self-call passes a fresh
  lambda in place of `spent`. That lambda captures `spent` and makes the
  inner self-call with it unchanged. The nesting depth of these lambdas
  follows `depth`, a runtime `Nat`, so it is not bounded statically.
- **Out of scope:** the pre-existing two-host-bind finish panic that QA
  recorded on both base and candidate.
- **Prior ruling.** The Architect ruled the lowering on `6fa72ed35`
  (`evt_4makn5994pwaa`, `thr_3xqcfgxrkzcsd`): a defunctionalized flow per
  ADR 0023, admitted only for the four-condition class. AC-0 on the new
  base reports the measured facts SAME or CHANGED (`evt_3zacy6g2yxbx8`);
  if all are SAME, that ruling stands and Step 1 starts.

## Order of work

1. **AC-0, log-only.** Report, for `read_range_doubling` at main:
   - every formal that `classify_formals` reaches, with its uses (callee,
     captured, other, changed self argument);
   - which self-call changes formal 10 and what it passes;
   - whether any other declaration in the tree_mirror and plain `readRange`
     programs reaches the same refusal.
   Then stop to the Architect.
2. **Architect ruling** on the lowering, for example a changed callee
   formal carried as a dynamic closure value rather than a specialization,
   or the refusal ruled lawful.
3. **Implementation** as ruled.

## Acceptance

- **AC-1.** tree_mirror and a plain `readRange` program both build past
  this refusal. Retarget the sentinel to the measured next first refusal,
  or retire it on native success.
- **AC-2.** A mutation that restores the refusal for formal 10 reddens a
  named row. Name the row and its assertion.
- **AC-3.** Every new test has its `scripts/ci-read-sets.tsv` row. CI is
  green.

## Residuals

- **Source-machine guard** (Architect `evt_76y97pr2t70m`). Residual: the
  source-machine `Call` guard has no witness. 14 probed shapes entered the
  machine, and none sent a flow application to its `Call` arm. It can only
  refuse programs whose changed callee formal the base refused at
  96e50b4cd closure_arguments.rs:688: `flow_applications` is written only at
  :973, for `flow_candidates`, which are gated at :785 on
  `uses.changed_self_argument`. It is kept because removing it would lower a
  flow application as an ordinary closure call on a `[Label, Child]`
  carrier. The guard is `lowering/source.rs:3733-3744`. A rebase that moves
  the gate at :785 or adds a second writer to `flow_applications` reopens
  the ruling.
- **Static captures** (Architect, on `69da898c1`). A flow member that captures
  a static closure formal is refused at compile time. Admitting it needs a
  select arm that calls the member's capturing worker by worker id.

## Stops

Hand back if:
- the repair needs a kernel, surface or catalog-semantics change;
- it would admit a changed callee formal for every declaration without the
  Architect's ruling on the class;
- AC-0 finds a different first refusal.

Checks: 4 fired: the refusal string has one production site
(`closure_arguments.rs:692` at `6fa72ed35`), and formal 10 is `spent` by
counting the eleven formals of `read_range_doubling`. 6 fired: the
population is the declarations of two programs, tree_mirror and plain
`readRange`; AC-0 counts which of them reach the refusal.
