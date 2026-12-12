---
id: LANG-NATIVE-CARRIED-SCRUTINEE-PENDING-EXEC-EQ-RUN
title: "A carried recursor whose IH is a match or if scrutinee native-builds and silently computes a wrong value. Refuse it with a named diagnostic, or build it to match the interpreter"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NONTAIL-IH-RETURNING-CALL]
blocks: []
github: null
origin: "Adversary F1/F2 evt_2mbmesqdknx3r (population corrected evt_70ehatfwfyj2v) on NONTAIL 353a98dc3. F1 introduced by that merge; F2 pre-existing. Steward-framed, 2026-12-12."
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

AC-0 with the Architect first: name the route each F1 and F2 probe takes,
then rule refusal or lowering per class. Fail-closed refusal is
acceptable; lowering is preferred where the Architect rules it in scope
for an M. Then the change.

## Acceptance

- **AC-1.** Each of the ten F1 and six F2 probes either native-builds
  with exec = run on both runs (no argument, and argument `x`), or
  refuses at native-build with a named diagnostic and no artifact. On
  `353a98dc3` each builds and differs, so the receipt names both
  results per probe.
- **AC-2.** The 19 control probes (base-parity members) and
  NONTAIL's own rows (P2, P9, px, DrainK) still native-build with exec = run.
- **AC-3.** Reverting the change restores at least one F1 miscompile;
  restore byte-identically. Named targets pass; Full CI green on the
  exact candidate.

## Stop conditions

- The route analysis shows F2 needs a base-lowering redesign beyond an
  M: refuse F2 by name in this node and return the lowering to the
  Architect as a successor.
- Any control probe or NONTAIL row would have to refuse.
