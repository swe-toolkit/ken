---
id: RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING
title: "tree_mirror runs on the interpreter but native-build refuses at walk_complete_batches with checked_recursive_invocation_mismatch (a recursive application template's callee/group/SCC/arity binding is stale)"
status: active
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NAT-RECURSION-LEAF-FAMILY-EMISSION]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Measured exit-path first error: the tree_mirror native transition sentinel, retargeted by RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL (da391981b, Architect D4 evt_2zb3ypy5p3xdq) and unframed since. Steward-framed for L1b verify, 2026-12-14."
---

# tree_mirror: bind the recursive invocation in walk_complete_batches

## Objective

`examples/tree_mirror/tree_mirror.ken` native-builds past its current
first refusal. tree_mirror is one of the four section 6 exit programs
(`docs/program/10-linux-abi-completion.md`), so this refusal blocks the
program exit directly.

## Settled inputs (main `4949c5787`)

- **The failure.** `ken_cli::build_native_program_with_roots` on
  tree_mirror returns `ErasureError::ExpressionLowering` with lane
  `checked_recursive_invocation_mismatch` and symbol `walk_complete_batches`
  ("recursive application template callee/group/SCC/arity binding is
  stale"). The sentinel
  `tree_mirror_native_refuses_recursive_invocation_mismatch` in
  `crates/ken-cli/tests/cat_linux_abi_exit_tree_mirror.rs` pins exactly
  that, and it is green in CI on main. The interpreter rows in that file
  pass.
- **The refusal site.** `consume_recursive_invocation` in
  `crates/ken-elaborator/src/erasure.rs` (near line 2204) looks up the
  checked template by `(owner, ordinal)` and rejects it when callee,
  recursion group, SCC index or eta-adjusted arity disagree with the
  call view.
- **The source shape.** `walk_complete_batches` is a proc over
  `List (List DirEntry)`. Its self-recursive call sits inside the
  `λwalked.` continuation passed to `host_bind`, after a call to
  `walk_children`. `walk_batches` also calls `walk_complete_batches`
  from its `DirectoryEnd` arm, so the procs may share a recursion
  group.
- **Base.** Stack on LEAF-FAMILY `db90c96bb` (routed, queue item 4):
  both repairs touch `erasure.rs` on this ring.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The template binding in `walk_complete_batches` agrees with its call
view, so tree_mirror builds past this refusal. The Architect's AC-0
names which of the four bindings is stale and the layer that owns the
repair.

## Acceptance

- **AC-0.** The Architect names the stale field, where producer and
  consumer diverge on it, and the repair layer. The Architect also
  gives a minimal repro program of the same shape.
- **AC-1.** A CLI row for the minimal repro: native-build succeeds, and
  exec stdout and exit status equal `ken run`. The tree_mirror sentinel
  retargets to the measured next first error (lane and symbol), or, if
  tree_mirror builds, it is replaced by one native-versus-interpreter
  row over the fresh-tree fixture.
- **AC-2.** A restoring mutation that removes the repair reddens the
  repro row at `checked_recursive_invocation_mismatch`; restore it
  byte-identically.
- **AC-3.** The recursive-invocation suites in `ken-elaborator` and the
  tree_mirror file pass by exact name, and full CI is green on the
  exact candidate.

## Stop conditions

- The repair needs the recursive-template producer restructured beyond
  this binding: report to the Architect before building.
- A kernel or `trusted_base()` change: an operator question.
- The next tree_mirror error is in BUILD's area (supervisor or
  line_service closure value position): stop, report, and let BUILD own
  it.

Checks: 8 fired: a repair that refuses earlier also removes this lane
from the sentinel, so AC-1 compares the repro's exec bytes with run
bytes and the retarget names the new lane and symbol. 4 fired: the
sentinel's error type and lane are read from the test at `4949c5787`,
not from prose.
