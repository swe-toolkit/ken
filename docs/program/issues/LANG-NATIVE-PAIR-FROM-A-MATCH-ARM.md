---
id: LANG-NATIVE-PAIR-FROM-A-MATCH-ARM
title: "A pair written as the arm of a match is refused natively, so no recursive function can answer with a pair, and half of a pair that a match gives cannot be read"
status: closed
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF]
blocks: []
github: null
origin: "Named and left out by verify-implementer (evt_w57vha4z1e0w) and the Architect (evt_4p2zy7bxrgt2n) in RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF. Measured and Steward-framed 2026-12-26."
---

# A pair can be the arm of a match

## Objective

These two ordinary functions build natively and give the answer of `ken run`:

```ken
fn f (n : Nat) (x : Int) : Pair Int Int = match n {
  Zero ↦ mk_pair Int Int x (add_int x (1 : Int));
  Suc m ↦ f m (add_int x (2 : Int))
}

fn g (p : Pair Int Int) : Bool = eq_int (pair_snd Int Int p) (2 : Int)
```

where `g` is also given the answer of a function whose body is a `match` with
a pair in each arm.

## Fixed inputs

Measured on verify-implementer's prototype for LIST-OF-PAIRS, which is main
`9627d5dbe` with that repair. `ken run` accepts all of them.

| Program | Native build |
|---|---|
| `c_snd_rec`, `d_fst_rec`, `e_param`: the recursive `f` above | refused, 1 |
| `f_arm`: `match eq_int x 1 { True ↦ mk_pair ..; False ↦ mk_pair .. }`, read by `g` | refused, 2 |
| `c_mixed`: such a match as an element of a list that a recursion builds | refused, 1 |
| `d_fault`: `mk_pair` with a division in one half, in the same place | refused, 1 |
| `w_fn`, `w_nested`: `pair_snd` of a call with several arguments, and of a half of a pair | refused, 2 |
| `call_field`, `call_let`: a record written out as the argument of a function that a match takes out of a data value (Steward, 2026-12-30) | refused, 1 |
| `a_snd_call`, `b_fst_call`, `j_let`, `g_nest`: a pair that is the whole body of a function | builds, equal |
| `m_someopt`: a pair under `Some` in an arm | builds, equal |
| `l_data`: the recursive `f` with a constructor of two fields in place of the pair | builds, equal |

- **Refusal 1:** `stale_field_identity_order`, "pair body has no package-owned
  expected record/Sigma type".
- **Refusal 2:** `unsupported_record_projection_shape`, "bare proj2 exposes a
  record/Sigma tail, not an executable field".
- **Where:** `crates/ken-elaborator/src/checked_core.rs`, before erasure.
  - `decode_supported_pair_construction` makes a `StructuralPair` only when it is
    given the expected type. The arms of a match do not get it.
  - `decode_structural_sigma_projection` accepts a base only if it starts with a
    variable or a constant. It takes the pair's type from there.
- **Programs:** `/workspaces/ken/tmp/stw-pairread.Lfz2/` (`one.sh NAME`),
  `/workspaces/ken/tmp/stw-loopfold.1mqK/` (`call_field`, `call_let`),
  `/workspaces/ken/.scratch/arch-rec/` (`c_mixed`, `d_fault`) and
  `/workspaces/ken/tmp/tagseat/rec/` (`w_fn`, `w_nested`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** Where each of the two places can take
  the type of the pair from, without guessing it, and whether one repair covers
  both. The type must come from what was checked.
- **AC-1.** Every refused program of the table is a row that builds and equals
  `ken run` on two arguments with different answers. The ones that build today
  still do.
- **AC-2.** Undoing each of the two repairs reddens its own rows.
- **AC-3.** A pair with a proof in one half, in an arm, is a row: it builds, or
  it is refused by name. A fault in the half that nobody reads still counts, in
  both lanes. CI is green.

## Stop

- A type is not at hand in the checked form, so that it would have to be
  inferred again. Take that to the Architect.

Checks: 3 fired: searched the issue files by both refusal texts; none. 9 fired:
the constructor in place of the pair, and the pair outside an arm, were each
measured. 4 fired: `ken run` accepts all refused programs.

**Closed 2026-12-30, not built:** most of its programs build since UNION-65 and
`LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON`. The rest goes to
`LANG-NATIVE-PAIR-BEHIND-A-LET`.
