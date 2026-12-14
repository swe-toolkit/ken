---
id: RT-NATIVE-NAT-RECURSION-HOSTIO-COPRODUCT
title: "A [Console] proc that recurses structurally on Nat, called from a let in main, checks and runs, but native-build refuses it with E0079 host_coproduct_identity: the decoded HostIO operation's outer constructor is neither in_l nor in_r. Its Rose-recursive twin builds and matches. Locate the cause and make the Nat-recursive shape build with exec equal to run"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: [PX10-NATIVE-SPAWN-PARITY]
blocks: []
github: null
origin: "Architect SLOTS AC-0 ruling evt_214sk9hkje5k (s23 classified outside LANG-PROC-TREE-ARGUMENT-AND-SCRUTINEE-SLOTS; D0 evt_vvtjn0gjph49). Steward-filed per COORDINATION section 2."
---

# Nat recursion builds natively

## Objective

The SLOTS D0 row s23 (`cntn : Nat -> Unit visits [Console]`, structural
recursion on Nat, bound by a let in `main`) native-builds, and its
native exec output equals its `ken run` output, `p\nb\n`.

## Settled inputs (measured at `6544ac6ff`)

- **The refusal.** `decode_checked_host_operation` refuses with
  `host_coproduct_identity`, "HostIO coproduct constructor identity
  changed" (`crates/ken-elaborator/src/erasure.rs:4497`), when the outer
  constructor is neither `in_l` nor `in_r`. It is fail-closed: E0079,
  no output.
- **The discriminator.** s21, the same program recursing on Rose,
  builds and matches (D0 `evt_vvtjn0gjph49`, matrix
  `/workspaces/ken/tmp/slots-d0/matrix.tsv`, SHA256 `65bf7a44`). That
  Nat recursion is the trigger is inferred, not located (Architect
  `evt_214sk9hkje5k`).
- **Scope.** The shape is one main already accepts after FSRA. It is
  not a SLOTS slot shape and carries no closure.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

One candidate on `666e3db7a`, in two parts. Inc 1 (`054d1ef38`) and
Inc 2 are withdrawn; neither is carried.

- **Part 2** (Architect `evt_60a56ptn4bw78`): the
  `runtime_selected_operation_term` helper and the guard
  `Err(_error) if allow_runtime_selected &&
  runtime_selected_operation_term(term, spine)` in
  `select_checked_host_operation` (`erasure.rs`). It clears `main`.
- **Part 3** (Architect `evt_18zb04m3b085n`): the host decode entry
  layer, derived from the Vis node's own checked operation family. A
  `HostOperationEntry { HostIo, Leaf(StableSymbol) }` comes from
  `host_operation_entry(vis_args, spine, root)`, which reads args[0]
  with `checked_core::checked_type_rigid_family_head`. It is threaded
  through the decode, the selection, and
  `lower_runtime_selected_host_operation`; `static_vis_operation`
  derives it the same way. The part-2 helper then applies only on the
  HostIo entry.

The rows are s23 (IO-typed), `cnth` (the HostIO-typed twin from D1),
and the s21 Rose control. All five `reject_carried_residual_arguments`
sites stay byte-unweakened.

## Acceptance

- **AC-1.** s23 and `cnth` each native-build with exec stdout equal to
  run stdout, `p\nb\n`. s21 still does.
- **AC-2.** Six restoring mutations each redden a row their repair
  enables, and s21 stays green under each: m-guard, m-identity,
  m-depth, m-entry, m-leaf-check, m-leaf-runtime.
- **AC-3.** Before handoff these suites run to completion by exact
  name (`evt_3sryy9x2nmbtd`): `rt_native_nat_recursion_hostio_coproduct`
  3/3, `px10_recursive_performed_call_scrutinee` 8/8,
  `lang_proc_tree_argument_slots` 6/6, `lang_proc_tree_scrutinee_slots`
  6/6, `lang_proc_fs_row_and_arrow` 8/8, `px8ta_oriented_subcontinuation`
  (8 pass, 2 ignored), `rt_nested_ih_native_realization` 1/1,
  `rt_parity_native` checked_ih 21/21, and the elaborator px7l and
  `selected_host_binder_depth` tests. A red committed row stops the WP.

## SYMPTOM INVENTORY

Node §1a count: 1.

1. "host decode entry layer fixed at HostIO; keyed on the HostIO spine
   rather than the member's checked Vis operation family."
   (Architect `evt_18zb04m3b085n`.)

Earlier finding, kept for reference: N0001 fires in `main`, not in
`cntn`. Main's Vis continuation applies the host result to a Carried
recursor residual whose `recursive_unit_body` is None (Architect
`evt_7k5hxq098ea7g`). Part 2 clears it.

## Stop conditions

- A kernel or `trusted_base()` change: an operator question.
- A change to the decode's refusal for a genuinely foreign constructor.

Checks: 4 fired: read the refusal at `erasure.rs:4497` on `6544ac6ff`.
8 fired: a repair that skips the identity check also builds s23, so
AC-1 compares exec bytes with run bytes, not build success; s21 differs
only in the recursion's carrier and is the control.
