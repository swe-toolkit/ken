# Area adds across a y split

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §25.
Frame: `docs/program/issues/SPEC-GEOMETRY-AREA-SPLIT-Y-SUM.md`.
Architect AC-0: `evt_5p442jajheqks`.

This seed covers the public `area_split_y` law. Its accepted client is
open in `hy`, with both order premises supplied as hypotheses. The
closed values are controls for the boundary and refused twin; they do
not replace the generic law application.

## Accepted open application

The split is at `m = 2`. The lower box runs from y-coordinate 1
through 2, the upper starts at 3, and `hy` remains open. Both order
premises are hypotheses in the accepted theorem, which applies
`area_split_y`.

```ken
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue, leq_nat)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (MkPoint, MkBox, area, area_split_y)

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three

theorem lower_row_area : Equal Nat (area (MkBox (MkPoint Zero one) (MkPoint one two))) four = Proved
theorem upper_row_area : Equal Nat (area (MkBox (MkPoint Zero three) (MkPoint one four))) four = Proved
theorem whole_area : Equal Nat (area (MkBox (MkPoint Zero one) (MkPoint one four))) (add four four) = Proved
theorem empty_lower_row : Equal Nat (area (MkBox (MkPoint Zero three) (MkPoint one two))) Zero = Proved

theorem split_open_in_hy (hy : Nat)
    : CatalogIsTrue (leq_nat one three)
      → CatalogIsTrue (leq_nat two hy)
      → Equal Nat
          (add (area (MkBox (MkPoint Zero one) (MkPoint one two)))
               (area (MkBox (MkPoint Zero three) (MkPoint one hy))))
          (area (MkBox (MkPoint Zero one) (MkPoint one hy))) =
  λhl. λhh. area_split_y Zero one two one hy hl hh

theorem dropped_low_premise_false_at_three :
  Equal Nat
    (add (area (MkBox (MkPoint Zero four) (MkPoint one two)))
         (area (MkBox (MkPoint Zero three) (MkPoint one three))))
    two = Proved
theorem dropped_low_whole_is_zero :
  Equal Nat (area (MkBox (MkPoint Zero four) (MkPoint one three))) Zero = Proved
theorem dropped_low_premise_is_false : Equal Bool (leq_nat four three) False = Proved
```

### `stdlib/geometry/area-split-y-open-in-hy`

- spec: `spec/50-stdlib/67-geometry.md` §25.
- promise class: durable invariant.
- given: an open `hy`, the lower row through coordinate 2, the upper
  row beginning at 3, and both order premises as hypotheses.
- expect: applying `area_split_y` yields the whole box's area.
- measured: Architect AC-0's scratch D0 checked this exact open client
  with the law application.
- claimed: under both stated comparisons, the adjacent y spans add to
  the whole span, with the shared x span unchanged.
- gap: this client does not establish the generic law body.
- controls: closed checks give each partial area as four, the whole
  area as `add four four`, and the empty lower row as zero.
- why: `hy` stays open and the accepted proof explicitly applies the
  public law rather than closing by computation.

## The open client does not close by computation

For each trial, start from a fresh copy of the accepted block's imports,
constants, and closed controls. Append the same `split_open_in_hy`
theorem type, changing only its body to the indicated compute-only
closing. Keep `hy` open in both trials.

```ken
theorem split_open_in_hy (hy : Nat)
    : CatalogIsTrue (leq_nat one three)
      → CatalogIsTrue (leq_nat two hy)
      → Equal Nat
          (add (area (MkBox (MkPoint Zero one) (MkPoint one two)))
               (area (MkBox (MkPoint Zero three) (MkPoint one hy))))
          (area (MkBox (MkPoint Zero one) (MkPoint one hy))) =
  λhl. λhh. Proved
```

### `stdlib/geometry/area-split-y-open-hy-proved-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §25.
- promise class: durable invariant.
- given: the fresh accepted prefix and the same theorem type, closed
  with `λhl. λhh. Proved`.
- expect: refusal with `KernelRejected(TypeMismatch)` at the theorem.
- measured: Architect AC-0 observed this refusal in scratch D0.
- claimed: this open client is proved by applying the public law;
  computation-only closings do not discharge the goal.
- gap: this does not characterize all proofs of the open equality.
- why: only the proof body changes; the accepted input and open `hy`
  stay fixed.

```ken
theorem split_open_in_hy (hy : Nat)
    : CatalogIsTrue (leq_nat one three)
      → CatalogIsTrue (leq_nat two hy)
      → Equal Nat
          (add (area (MkBox (MkPoint Zero one) (MkPoint one two)))
               (area (MkBox (MkPoint Zero three) (MkPoint one hy))))
          (area (MkBox (MkPoint Zero one) (MkPoint one hy))) =
  λhl. λhh. Refl
```

### `stdlib/geometry/area-split-y-open-hy-refl-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §25.
- promise class: durable invariant.
- given: a fresh accepted prefix and the same theorem type, closed
  with `λhl. λhh. Refl`.
- expect: elaborator `TypeMismatch` because the goal sides are not
  convertible.
- measured: Architect AC-0 observed this refusal in scratch D0.
- claimed: the open area equality is not reflexive by conversion.
- gap: no finer source span or diagnostic wording is pinned.
- why: with `hy` open, the area and addition terms remain neutral;
  changing only the terminal cannot make the two sides convertible.

## Dropping the low-bound premise is false

Start from a fresh copy of the accepted block above and append only the
twin below. It drops `leq_nat ly (Suc m)` while retaining the premise
`leq_nat m hy`, and claims the same area-sum equation.

```ken
theorem refused_split_without_low_premise (hy : Nat)
    : CatalogIsTrue (leq_nat two hy)
      → Equal Nat
          (add (area (MkBox (MkPoint Zero four) (MkPoint one two)))
               (area (MkBox (MkPoint Zero three) (MkPoint one hy))))
          (area (MkBox (MkPoint Zero four) (MkPoint one hy))) =
  λhh. area_split_y Zero four two one hy Proved hh
```

### `stdlib/geometry/area-split-y-low-premise-dropped-refusal`

- spec: `spec/50-stdlib/67-geometry.md` §25.
- promise class: durable invariant.
- given: the fresh accepted prefix followed by the same-sum claim with
  only `leq_nat four three` omitted.
- expect: `KernelRejected(TypeMismatch)` at declaration granularity.
- measured: Architect AC-0 observed this exact refusal in scratch D0;
  its span covers the declaration, not a finer term.
- claimed: `leq_nat ly (Suc m)` is required for this application of
  `area_split_y`.
- gap: the refusal alone would not show the claim is false rather than
  merely missing a proof.
- controls: at `hy = 3`, the retained order premise holds; the closed
  controls show the sum is two, the whole area is zero, and the dropped
  low premise is false.
- why: the accepted prefix supplies a concrete counterexample to the
  same-sum claim when only the low-bound premise is removed.

## Evidence boundary

Architect AC-0 `evt_5p442jajheqks` reports that its detached scratch D0
checked the accepted block and refused twin exactly as written. It also
measured the compute-only closings in fresh copies of the same prefix.
On pinned base `4272f3627010e259692a2bc9b6c6e61357831887`, NatBox does
not yet export `area_split_y`; the D0 used a detached scratch overlay.
Architect's D0 command was
`scripts/ken-cargo test -p ken-elaborator --test arch_d0_geo_split_y`.
It returned rc 0 with 4/4. The scratch trusted `GlobalId` identity set
was unchanged (114 → 114). These are Architect D0 findings; CV ran no
tests. This authored seed has not been executed by the official
conformance runner. No assembled AC-T, CI, publication, landing, or
measured landed-trust result is claimed.
