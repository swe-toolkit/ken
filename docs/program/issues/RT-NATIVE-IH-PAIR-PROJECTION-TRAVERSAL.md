---
id: RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL
title: "A recursive function over a list of pairs whose arm projects the element with pair_fst or pair_snd runs on the interpreter but refuses native-build with E0074 (missing checked computational IH runtime occurrence traversal metadata). tree_mirror's directory_edge is this shape. Supply the traversal metadata, so the l1-l3 rows and tree_mirror build past it with exec = run"
status: active
owner: language
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-PARTIAL-RECURSIVE-INVOCATION]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect PARTIAL-RECURSIVE AC-0 D0 evt_5e2553k7nktst section 6: with the arity refusal bypassed, tree_mirror stops here. Steward disposition evt_dkx11xzempcz. Steward-filed per COORDINATION section 2."
---

# Pair projections carry computational IH traversal metadata

## Objective

A recursive member over `List (Pair A B)` whose arm projects the element
with `pair_fst` or `pair_snd` builds natively and runs with exec = run.
tree_mirror's `directory_edge` builds past this refusal.

## Settled inputs (main `4eef4e7e6`; anchors re-checked at release)

- **The refusal.** The pairing fallthrough of
  `ComputationalIHTemplateCollector::visit` (`compiler_driver.rs` near
  :2252) refuses E0074 "target closure is missing required checked
  computational IH runtime occurrence traversal metadata". It runs after
  the recursive-invocation collector, so on base the arity refusal masks
  it in tree_mirror.
- **The rows.** `/workspaces/ken/tmp/pri-d0/`: l1 (no `let`), l2
  (`pair_fst` only) and l3 (`pair_snd` only) run 12 or 10 and refuse at
  this cause for decl `find`. l4 stops elsewhere (E0075) because of its
  row shape; it is not a claim.
- **tree_mirror.** With `(\x. insert_directory rest x)` at
  TreeMirror.ken.md:390, native-build refuses here for
  `TreeMirror::directory_edge` after 355 s. After PARTIAL-RECURSIVE lands
  the eta spelling is unnecessary.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

- **AC-0 ruled, widened (Architect `evt_2ehp69hhk0c51`, adopted
  `evt_5yxae0ebb0kyb`; D1b `evt_5jh4p7pr70zh8`).** The repair is the two
  projection arms plus decoding an application-argument pair against the
  head's Pi parameter, and a `StructuralPair` arm at the collector's
  catch-all (the sweep found it is the only missing variant). A new
  head-Pi field, or a further E0074, returns to the Architect.

## Scope

Collector, erasure and lowering for pair projections inside a
computational IH occurrence, with rows. No kernel, surface or catalog
change.

## Acceptance

- **AC-0 (D0, Architect).** Rule which projection forms the traversal
  admits, and whether tree_mirror then stops at a further producer.
- **AC-1.** l1, l2 and l3 as rows with exec = run. Mutations, each
  restored byte-identically: (a) removing the projection arms returns
  E0074; (b) dropping the argument's expected type returns E0075; (c)
  removing the `StructuralPair` arm returns E0074. The tree_mirror
  sentinel retargets to the measured next first error, or is retired if
  tree_mirror builds.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The repair needs a runtime representation or kernel change.
- AC-0 measures tree_mirror stopping at a further producer. It returns to
  the Steward with that line.

## Adopted rulings (binding over the text above)

- **D1b** (`evt_5jh4p7pr70zh8`). The `(Term::Pair, StructuralPair)`
  collector arm is admitted in the narrow form: both children visited in
  source order with `false`, no binder push. Mutation (c) guards it.
- **D2** (`evt_3ef7d98j9bfxy`, re-delivered `evt_2tvgtb1q2wgw0`). The N0001
  on l1 to l3 is the specialized `RuntimeExpr::Project` arm in
  ken-runtime lowering/core.rs. Probe P1 decides the outcome.
- **D3** (`evt_2w1ffw9h6jkt0`). A Project on a `BorrowedNativeValue` is a
  dead ingress leaf, because borrowed ingress never holds a Pair. It fails
  closed in place, in frame, with no new variant. Stop s1 is withdrawn.
- **D4** (`evt_2zb3ypy5p3xdq`). Keep D3's abort, but the dead block hands
  onward a Carried word, not a Trap: same file, same arm, no new variant.
  The D4 ruling's controls apply as written there; the pass is l1 to l3
  with exec = run at 12, 12 and 10.
- **Base.** Rebased onto PARTIAL-RECURSIVE `478508dbf`
  (`evt_tge9gk9b7edy`).

## SYMPTOM INVENTORY (append one line per hard-stop; never rewrite history)

1. The native specialized `Project` received a non-Record operand for a pair
   projection inside a computational IH body (N0001 on l1 to l3). Keyed on
   the operand's lowered representation (ruled D2 `evt_3ef7d98j9bfxy`,
   re-delivered `evt_2tvgtb1q2wgw0`; §1a 1).
2. Built D3's in-frame abort for a borrowed `Project`, and the dead block's
   onward Trap word produced a new failure in the remainder. Keyed on the
   word a dead ingress leaf hands onward (ruled D4 `evt_2zb3ypy5p3xdq`:
   hand on a Carried word; §1a 2).
3. M5 red on d44cb2eab (run 48381451253, shard 4/13): default-stack overflow
   in `ken-elaborator::rt_bracket_normalized_regions::socket_brackets_pair_each_checked_acquisition_with_its_finalizer`,
   green on main. Keyed on the recursive frame size of
   `decode_supported_body_term_after_tag` at opt-level 0 (depth measured
   unchanged: min-pass gap 57,344 B = frame growth; research
   `evt_23mfbpta6vj7g`, ruled `evt_pjxxh29v3gq4`; withdrawn
   `evt_7c9az7dhfx4fh`; §1a 3).
