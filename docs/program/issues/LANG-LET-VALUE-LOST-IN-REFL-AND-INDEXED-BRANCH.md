---
id: LANG-LET-VALUE-LOST-IN-REFL-AND-INDEXED-BRANCH
title: "Three checks forget the value of an enclosing let: Refl between a let-bound name and its value, a let-bound type name inside a match on an indexed family, and a let whose own type uses an earlier let-bound type. Check them with the value known"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-LET-BOUND-TYPE-NAME-REFUSED-IN-LATER-ANNOTATION]
blocks: []
github: null
origin: "language-implementer evt_4vp4jdh5qwtn7, AC-0 for LANG-LET-BOUND-TYPE-NAME-REFUSED-IN-LATER-ANNOTATION: two shapes refused with or without the calls that caused that regression. Steward-framed 2026-12-22."
---

# Three more places that lose a let's value

## Objective

Spec 18 section 2 (Let-Check) checks a `let` body with the binder's value
known. These programs check when the value is written out, and must check
with the name.

## Fixed inputs

On main `8cb945e03`; programs in `/workspaces/ken/tmp/let-type-name-ac0/`:

| program | today |
|---|---|
| `c_refl.ken`: `let z : Bool = x in let p : Equal Bool z x = Refl in p` | refused, `E0038`, at `Refl` |
| `p_indexed_match.ken`: `let o : Type = Bool` around a match on `Vec Bool n`, with `p : Equal o x y = h` in each branch | refused, `K0004` |
| `p_indexed_field.ken`: the same `let`, with `r : Vec o m = rest` in a `VCons` branch | refused, `K0004` |

- These three are also refused with the three calls from `c2405a97a`
  removed, and with the wrapping prototype for that regression. They are
  not that regression.
- `p_let_in_indexed.ken`, where the `let` is inside the branch, passes with
  that prototype.
- **`eq1`**, found by the Architect at that WP's AC-0
  (`evt_3fjcyne8s2mjm` section 6):
  `let o : Type = Bool; g : Equal o x y → Type = λe. Bool; p : Equal (g h) x y = h`
  stays refused under the ruled repair. `let_equation` records no value
  for `g`, because its own query on `g`'s type runs without `o`'s value.
  Recording it changes the hypotheses of emitted obligations.
- **`f_performed.ken`**, in the same directory, stays refused with `E0038`
  after that repair.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

AC-0 (Architect), ruled in `evt_284fgdykg8q7e`: one cause and one repair,
with no kernel change. While a `let` body is elaborated its context holds
the binder without its value; a refused kernel question is asked again with
the values. Reference patch `be451b791`, to apply on the landed
`54348050a`. `let_equation` does not change. The ring builds the ruling.

## Acceptance

- **AC-1.** The three programs, `eq1` and `f_performed` check. Each has a twin whose
  `let` value is wrong (`z : Bool = y`, `o : Type = Nat`; `o : U = Int` for
  `f_performed`), and the twin stays refused.
- **AC-2.** Reverting each part C, D, E and F of the ruling alone, and
  narrowing part A to a `let` with an equation, turns a named row red. A
  part that turns nothing red goes back to the Architect.
- **AC-3.** CI is green on the exact candidate.

## Stop

Hand back if the repair needs a kernel change. If the shapes need
different repairs, land each as it is ready.

Checks: 4 fired: the three outcomes are from the implementer's result files
on the named base. 8 fired: each program has a wrong-value twin, so
accepting everything fails.
