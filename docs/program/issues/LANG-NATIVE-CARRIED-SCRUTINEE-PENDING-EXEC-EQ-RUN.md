---
id: LANG-NATIVE-CARRIED-SCRUTINEE-PENDING-EXEC-EQ-RUN
title: "A carried recursor whose IH is a match or if scrutinee native-builds and silently computes a wrong value. Refuse it with a named diagnostic, or build it to match the interpreter"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NONTAIL-IH-RETURNING-CALL]
blocks: [LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING]
github: null
origin: "Adversary F1/F2 evt_2mbmesqdknx3r (population corrected evt_70ehatfwfyj2v) on NONTAIL 353a98dc3. F1 introduced by that merge; F2 pre-existing. Steward-framed, 2026-12-12. D0 Outcome 2 ruled evt_4h1dse0hx4ja3; stop 1 evt_3sywg3h9ya9xn re-ruled evt_hqmzzxm5jzwc (refusal keyed on CheckedRecursiveInvocation in a scrutinee; G2 recut)."
---

# Scrutinee pendings on a carried recursor: exec = run

## Objective

Every program that native-builds computes what `ken run` computes. Today
a carried recursor whose IH is a `match` or `if` scrutinee builds and
the binary returns a wrong value or traps on an unrelated validated slot.
Restore the invariant: each such program either matches `ken run` or
refuses at native-build with a named diagnostic.

## Settled inputs (`353a98dc3`; anchors perishable)

- **F1, regression from NONTAIL.** The parent `1c5f275d0` refused these
  with N0001 `CarriedSelfResumption` and wrote no artifact. At
  `353a98dc3` ten probes build and miscompile, every one with a declared
  IH in a match or if scrutinee: `a1_min`, `s1_w1`, `s2_w2`,
  `s3_w2const`, `s4_w3`, `n5_scrut`, `n9_if`, `w2_if_once`,
  `w3_if_twice_fresh`, `u1_bool_suc`. Candidacy treats a Match scrutinee
  as pending (`carried_recursor.rs:252`). The declared-key route is the
  `returns` computation (`core.rs:16667`) calling `call_carried_recursor`
  (:16746); `lower_carried_computational_match_with_control` compares the
  pending (:16886) and falls back to `resume_carried_recursor_result`
  (:16908). Which of the two routes the miscompiles take is unmeasured.
- **F2, pre-existing base lowering.** The same scrutinee use on an
  undeclared key miscompiles at both commits with identical object bytes:
  `b1_min`, `m1_flip`, `m2_id`, `w1_m1fresh`, `n19_bool`, `s5_simple`.
  This is concrete evidence on NONTAIL's recorded residual (base's header
  jump for an undeclared key whose pending differs from its entry
  pending).
- **Controls.** Every other fixture in the probe directory, 19 in all
  (Architect `evt_39anb911h6y9f`): `n1 n3 n4 n7 n8 n11 n12 n14 n15
  w4_twice_noif v3_fresh_leaf v1_nowrap m3_flat n2_vary n6_deep n13_clo
  n16_hof n17_hofvary n18_twoparams`. A member that does not match
  `ken run` at base is reported and kept out of the gate.
- **D0 is a discriminating build** (`evt_39anb911h6y9f`): apply Outcome
  1's closure in scratch; F1 green means the jump route, F1 red means a
  call route (Outcome 2); controls must keep byte-identical objects.
- **Probe sources** are untracked in
  `/workspaces/ken/.worktrees/adversary/crates/ken-cli/tests/fixtures/zz_adv_nt/`.
  Copy the ones you pin into the candidate. `b1_min` (F1's `a1_min`
  differs only in `Node a _ks |-> Suc (f a)`, which declares the key):

```ken
data M : Type where { Leaf : Nat -> M; Wrap : M -> M; Node : M -> List M -> M }
fn f (m : M) : Nat = match m { Leaf n |-> n; Wrap u |-> match f u { Zero |-> Zero; Suc j |-> Suc (Suc j) }; Node a _ks |-> f a }
-- main exits Failure (match f (Wrap (Leaf 1)) { Zero |-> 20; Suc z |-> match z { Zero |-> 21; Suc _ |-> 22 } })
-- ken run: 22. native: trap "malformed ExitCode::Failure payload".
```

## Deliverable

Refuse at the planner, in `carried_recursor.rs` only, starting from
WIP `628a319bb` (Architect `evt_hqmzzxm5jzwc`, replacing
`evt_4h1dse0hx4ja3` steps 1-5). D0 came back Outcome 2 (a call route),
and no planner-time key separates the failing programs from three
passing ones: the split is dynamic.

1. Delete the IH-slot scrutinee refusal. `CheckedComputationalIHInvocation`
   scrutinees return to base behaviour.
2. `IhUses` carries `non_tail: BTreeSet<u64>` and
   `recursive_scrutinee: bool`: a `CheckedRecursiveInvocation` evaluated
   anywhere inside an `If`, `Match` or `ComputationalMatch` scrutinee of
   the method body.
3. In `collect_non_tail_ih_slots`, `CheckedRecursiveInvocation` gets its
   own arm (set `recursive_scrutinee` when `in_scrutinee`, then walk its
   body); the `Call { callee: Var }` arm inserts into `non_tail` only;
   the scrutinee threading of `628a319bb` stays, so a nested
   `match g (f u)` is caught.
4. The candidate loop refuses with `unsupported(LoweringCause::Fragment,
   "CarriedSelfResumption", ...)` and the ruled text ("a recursive
   invocation (CheckedRecursiveInvocation) is evaluated inside a match or
   if scrutinee of a carried-recursor method; carried lowering does not
   support that re-entry"), before the `non_tail` test so F2 (empty
   `non_tail`) also refuses. Key on the node kind, never on the callee's
   `DeclarationRef` spelling.

Correct lowering is the successor
`LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING`.

## Acceptance

- **G1.** All 16 F1 and F2 probes, `u1_bool_suc` included, refuse with
  the step 4 text and write no artifact.
- **G2, moved.** `v1_nowrap`, `v3_fresh_leaf` and `n14_pair` are
  expected to refuse with the same text: their shape is identical to a
  miscompiling program, and they pass at base only on dynamic grounds.
  They are the successor's recovery set.
- **G2, unchanged.** Every other control has object bytes identical to
  `bb1ba71cf`: `m3_flat n1 n3 n4 n7 n8 n11 n12 n13 n15 n16 n18 w4`, and
  NONTAIL's rows P2, P9, DrainK_eof, DrainK_fuel1, px_argv, px_live,
  px_null and px_smoke (not yet run; required).
- **Mutation.** Delete `used.recursive_scrutinee = true;`: all 16 F1/F2
  probes build again with rc 0 and G1 turns red; restore
  byte-identically. Named targets pass; Full CI green on the exact
  candidate.

## Stop conditions

- Any control outside the moved three refuses or changes bytes.
- An existing targeted suite test of the touched crate newly refuses.

## Symptom inventory

1. The refusal was keyed on an IH-slot `Var` call in a scrutinee, but
   the miscompile is a `CheckedRecursiveInvocation` self-call in a
   scrutinee (16/16 F1/F2 dumps); it is now keyed on that node kind
   (stop 1, `evt_3sywg3h9ya9xn`; re-ruling `evt_hqmzzxm5jzwc`).
