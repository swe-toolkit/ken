---
id: RT-NATIVE-NESTED-INDUCTIVE-RECURSION-TRAP
title: "A recursive member over a program-declared nested inductive (data Tree = Node : Nat -> List Tree -> Tree) native-builds, then the binary traps with a planned runtime trap token (rc 1) where ken run exits 12. Build success with a wrong run is the worst native failure. Lower the recursion correctly, so the t-rows run with exec = run"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect PARTIAL-RECURSIVE AC-0 D0 evt_5e2553k7nktst section 5: pre-existing, independent of partial application. tree_mirror's directory tree is a nested inductive. Steward disposition evt_dkx11xzempcz. Steward-filed per COORDINATION section 2."
---

# Recursion over a nested inductive runs natively

## Objective

A natively built program whose recursive member walks a program-declared
nested inductive (a constructor carrying `List Tree`) runs and reports
what the interpreter reports, instead of trapping after a successful
build.

## Settled inputs (main `4eef4e7e6`; anchors re-checked at release)

- **The defect.** Rows t0, ta, tg and th in `/workspaces/ken/tmp/pri-d0/`
  native-build rc 0; the binary prints "ken native trap: planned runtime
  trap token" and exits 1, where `ken run` exits 12. No partial
  application is involved; the eta twin t2e traps the same way.
- **Controls.** td and te (non-recursive Tree access) and tf (fuel
  recursion over `List Nat`) run with exec = run. The fault needs both
  recursion and the nested inductive.
- **AC-0 ruled (Architect `evt_596rky0c5ktm9`, adopted
  `evt_6ry4nmmw87qp9`; re-homed to Language as one slice).** The cause is
  in ken-elaborator: `is_recursive_constructor_arg` (compiler_driver.rs
  near :5744) counts `List Tree` as non-recursive, while the kernel's
  `recursive_shapes` gives it an IH binder, so one lambda stays unpeeled
  and native correctly traps. The interpreter is right (th runs 14).
  Repair: `lifted_ih_positions` on `ConstructorMetadata` and the checked
  constructor view, one `ih_binder_count` at the peelers, and a named
  `nested_lifted_ih_use` refusal for any use of a lifted IH.
  `recursive_positions` is unchanged.
- **Why CI is green.** No native row recurses over a program-declared
  nested inductive.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

ken-elaborator `checked_core.rs`, `erasure.rs` and `compiler_driver.rs`,
with rows. No kernel, runtime, surface or catalog change.

## Acceptance

- **AC-0 (D0, Architect).** Locate which match plans the trap and why
  the nested position reaches it; rule the repair.
- **AC-1.** t0, ta, tg and t2e as rows with exec = run at 12, th at 14;
  td, te, tf kept as controls. Mutations, each restored byte-identically:
  M1 (`ih_binder_count` returns `recursive_positions.len()`) returns the
  trap; M2 (removing the `enter_match_branch` guard) lets a synthetic Node
  view with `lifted_ih_positions = [1]` lower instead of refusing
  `nested_lifted_ih_use`. A unit pin gives `Node : Nat -> List Tree ->
  Tree` recursive_positions [] and lifted_ih_positions [1]; one existing
  non-nested family keeps canonical-byte identical metadata.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- Each returns to the Architect: the `nested_lifted_ih_use` refusal
  fires on a row (s1); the shape/position disagreement fires for a family
  in catalog/, examples/, conformance/ or a CLI fixture (s2); canonical
  or golden churn on a family without nested positions (s3); any
  ken-runtime source change (s4); a row still traps after the peel (s5).

## Adopted rulings (binding over the text above)

- **AC-1 final** (Architect O2 `evt_57jm659428117`, adopted; supersedes
  the AC-1 rows above and the s1 recut). Run rows, exec = run and native
  equal to the interpreter: tg 12 and th 14. Named-refusal rows: t0 (decl
  deepen) and ta, t2e and tl (decl leftmost). Each fails native-build
  with E0074 `nested_lifted_ih_use` naming the decl, emits no artifact,
  and the interpreter stays at 12. tl is ta with `graft` added, and
  leftmost's recursive call is `leftmost f (graft k)`.
- **Unchanged.** Controls td, te and tf at 12; M1 (guard removed: tg and
  th trap again, and the four refusal rows lose E0074); M2; the Node
  metadata pin; non-nested canonical-byte identity; touched targets by
  name. No census and no new pins.
- **Follow-on.** Runtime use of a lifted IH is
  `LANG-NESTED-LIFTED-IH-NATIVE-USE`, with tl as its witness.
- **C2 red** (Architect `evt_4cb7kmf6f2ajr`, adopted). Verdict (a): C2
  is not a soundness finding on main. The C2 refusal is keyed on the
  motive's encoding, which depends on the preparation path. Admitting the
  bare motive form is unsound: Tree rows t0, ta, t2e, tl, a7 and a8 flip
  to LandedLane and miscompile (native exit 1, `ken run` 12). No
  motive-form or constructor-shape widening. Next is the non-advancing
  locate probe: (P-a) where the landed nested-IH lane builds the lifted
  IH, with the declaration and arguments it invokes for a8 and C2's
  liftSize; (P-b) whether that invocation equals the source's recursive
  call at the IH use site. The Architect rules the criterion on that
  return. Intended form: LandedLane iff direct [] and the realized
  invocation is the match owner's own structural recursion on this
  scrutinee, every other argument passed through unchanged; everything
  else refuses. The repaired candidate's QA runs every
  crates/ken-elaborator/tests r3_* and native-preparation target, plus
  a7 and a8 as refused rows.

## SYMPTOM INVENTORY (append one line per hard-stop; never rewrite history)

1. Refusal fired at plan-bearing preparation and refused programs the
   interpreter and the landed lane already ran. Keyed on which
   preparation path reaches the guard.
2. Guard narrowed by a motive allowlist (constant motive, ind_former
   head), measured on one path. Keyed on the motive's canonical encoding
   as that path delivers it.
3. C2: same liftSize, same lane shape, refused because the motive
   arrives un-ascripted on the C2 preparation path. Keyed on the motive's
   canonical encoding form.
4. bare-form motive admission flips t0/ta/t2e/tl/a7/a8 to LandedLane,
   native 1 vs run 12. Keyed on motive constancy, a property the lane's
   correctness does not depend on.
