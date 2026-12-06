# Exact geometry

> **Status: DRAFT v0 (SPEC-GEOMETRY-EXACT-CONTRACT §1;
> SPEC-GEOMETRY-MANHATTAN-METRIC §2;
> SPEC-GEOMETRY-BOX-CONTAINMENT §3;
> SPEC-GEOMETRY-BOX-AREA §4;
> SPEC-GEOMETRY-BOX-INSIDE-ORDER §5;
> SPEC-GEOMETRY-BOX-INTERSECT-HULL-COMMUTATIVITY §6;
> SPEC-GEOMETRY-BOX-INTERSECT-HULL-ASSOCIATIVITY §7;
> SPEC-GEOMETRY-BOX-INTERSECT-HULL-ABSORPTION §8;
> SPEC-GEOMETRY-BOX-INTERSECT-HULL-DISTRIBUTIVITY §9;
> SPEC-GEOMETRY-MANHATTAN-BOX-DIAMETER §10;
> SPEC-GEOMETRY-BOX-CORNER-MEMBERSHIP §11;
> SPEC-GEOMETRY-BOX-INSIDE-ANTISYMMETRY §12;
> SPEC-GEOMETRY-BOX-INTERSECT-HULL-IDEMPOTENCE §13;
> SPEC-GEOMETRY-BOX-POINT-AREA §14;
> SPEC-GEOMETRY-BOX-POINT-SINGLETON §15;
> SPEC-GEOMETRY-BOX-INSIDE-INTERSECT-HULL §16;
> SPEC-GEOMETRY-BOX-INTERSECT-HULL-MONOTONE §17;
> SPEC-GEOMETRY-NAT-ORIENTATION §18;
> SPEC-GEOMETRY-ORIENT-AXIS-COLLINEAR §19;
> SPEC-GEOMETRY-BOX-AREA-POSITIVE-CONTAINS-CORNER §20;
> SPEC-GEOMETRY-ORIENT-TRANSLATE §21;
> SPEC-GEOMETRY-ORIENT-SCALE §22;
> SPEC-GEOMETRY-ORIENT-REFLECT-DIAGONAL §23;
> SPEC-GEOMETRY-AREA-SPLIT-X-SUM §24;
> SPEC-GEOMETRY-AREA-SPLIT-Y-SUM §25;
> SPEC-GEOMETRY-MANHATTAN-TRANSLATE §26;
> SPEC-GEOMETRY-ORIENT-DIAGONAL-COLLINEAR §27;
> SPEC-GEOMETRY-MANHATTAN-SCALE §28;
> SPEC-GEOMETRY-AREA-HULL-INTERSECT-BOUND §29;
> SPEC-GEOMETRY-MANHATTAN-BETWEEN-ADDITIVE §30;
> SPEC-GEOMETRY-AREA-TRANSLATE §31;
> SPEC-GEOMETRY-CONTAINS-TRANSLATE §32).** Sections 1–4,
> their catalog operations and checked laws, and their seeds are present
> on main.
> Section 4's package-owned roots-loader test executes its positive
> and refused seed fences and measures unchanged trusted identities
> (114 → 114); no official conformance-runner run is established.
> Section 5's three generic checked laws, seed and package-owned test
> are present on main. That test is not official conformance-runner
> execution or a landed trust measurement. Section 6 specifies two
> additional structural box equalities and two public Nat Order
> selector laws. Its catalog exports and package-owned seed test are on
> main; that test is not official conformance-runner execution or a
> landed trust measurement. Section 7 specifies four more laws of
> associativity. All four §7 exports, their seed and package-owned test
> are now present on main; earlier candidate-local checks are not
> official conformance or landed trust. Section 8 specifies two Nat
> selector absorptions and two structural box equalities. Architect D0
> checked their generic proofs on `439fa7bb7` without a new `Axiom`
> and with equal scratch trusted identities 114 → 114. The exports
> and a package-owned seed test are present on main. Neither the D0
> nor the package test establishes official conformance-runner execution
> or a landed trust measurement. Section 9's two further Nat selectors,
> structural box laws and closed seed are now present on main; earlier
> scratch and candidate-local checks are not official conformance-runner
> execution or a measured landed trust result. Section 10 states a
> checked upper bound on Manhattan distance between points contained in
> one box. Its catalog theorem, package-owned test and seed are now on
> main; Architect's AC-0 was isolated scratch evidence, not a landed
> trust measurement. Section 11's two catalog theorems, package-owned
> test and authored seed are now present on main. Its Architect AC-0
> was scratch evidence; an earlier candidate-local target passed 2/2
> with equal trusted identity sets 114 → 114. Neither establishes an
> official conformance-runner run or measured landed trust delta.
> Section 12 states structural antisymmetry of corner-wise inclusion.
> Architect AC-0 checked its generic proof only in scratch; the
> historical spec-only child added no §12 catalog theorem, package test
> or CV seed. This assembled candidate contains the catalog theorem,
> package-owned test and CV-authored seed. The seed is authored but
> unexecuted. Neither it nor candidate-local checks establish official
> conformance-runner execution, CI, publication, landing or a measured
> landed-trust result for §12. Section 13's two catalog laws, closed
> seed and package-owned test are authored in this candidate. Its
> candidate-local checks do not establish official conformance-runner
> execution, CI, publication, landing or a landed-trust result for §13.

## 1. Points and closed boxes over natural coordinates

### 1.1 Carriers, membership and empty boxes

`Algorithm.Geometry.NatBox` uses the existing `Nat` carrier on both
axes. It exports a point's two coordinates and a box's lower and upper
corners as ordinary inductive data:

```ken
pub data Point = MkPoint Nat Nat
export MkPoint

pub data Box = MkBox Point Point
export MkBox

pub fn axis_contains (lo : Nat) (hi : Nat) (x : Nat) : Bool
pub fn contains (b : Box) (p : Point) : Bool
```

The constructor exports are explicit: `pub data` publishes the type,
not its constructor (`../30-surface/33 §4.1`). A client must be able to
build points and boxes to use this interface. A separate checked
scratch client importing both constructors confirmed this correction
to D0's defining-module-only use; it did not change a proof body.

`axis_contains lo hi x` is `bool_and (leq_nat lo x)
(leq_nat x hi)` using the existing checked natural order. For
`MkBox (MkPoint lx ly) (MkPoint hx hy)`, `contains b
(MkPoint px py)` is `bool_and (axis_contains lx hx px)
(axis_contains ly hy py)`. Bounds are **inclusive**: an endpoint is
inside when it satisfies both inequalities. A box with lower bound
above upper bound on **either** axis contains no point. There is no
separate empty-box constructor or validity premise. `MkBox lo hi` is
still a valid `Box` in that case, so all five operations remain total.

`Eq Box` compares **the two corners structurally**, not the set of
points contained. Two differently represented empty boxes may have
unequal `Eq Box` values. No law identifies all empty boxes or equates
boxes solely because they contain the same points. The checked
intersection laws speak about point membership, not structural
identity of boxes.

### 1.2 Intersection, hull and exact distance

```ken
pub fn intersect (b : Box) (c : Box) : Box
pub fn hull (b : Box) (c : Box) : Box
pub fn manhattan (p : Point) (q : Point) : Nat
```

For box corners `blo=(blx,bly)`, `bhi=(bhx,bhy)`, `clo=(clx,cly)` and
`chi=(chx,chy)`, the operations compute:

- `intersect b c` has lower corner
  `(max blx clx, max bly cly)` and upper corner
  `(min bhx chx, min bhy chy)`. It does **not** return `Option` on a
  disjoint pair: inverted bounds represent their empty intersection.
- `hull b c` has lower corner `(min blx clx, min bly cly)` and upper
  corner `(max bhx chx, max bhy chy)`. It contains every point in
  either input. It is a coordinatewise corner hull, not a quotient
  by point-set membership; an empty input's corners still affect it.
- `manhattan (px,py) (qx,qy)` is
  `add (add (sub px qx) (sub qx px))
       (add (sub py qy) (sub qy py))`.
  `sub` is the existing saturating subtraction on `Nat`, so each
  parenthesized pair computes an absolute coordinate difference
  without signed coordinates. This is Manhattan distance, not
  Euclidean distance or box area.

These formulas specify results at **every** input, including inverted
boxes and coincident points. They introduce no new numeric carrier,
primitive, partial result or trusted arithmetic rule.

### 1.3 Six checked-law obligations

The landed `Algorithm.Geometry.NatBox` exports checked proof bodies
for these six §1 laws. The box-membership statements are generic in
`b`, `c` and `p`; the distance statements are generic in `p` and `q`.
`IsTrue` turns the Boolean result into a proposition. `And` here is
the **ambient Ω-valued conjunction** of the checked D0, with
`and_intro` and the two projections; it is not the distinct
`Type`-valued `Core.Logic.And` carrier. It packages the two separately
usable consequences of soundness. `Equal Nat` is
value equality, unlike the structural `Eq Box` of §1.1.

```ken
pub theorem intersect_sound (b : Box) (c : Box) (p : Point) :
  IsTrue (contains (intersect b c) p) →
  And (IsTrue (contains b p)) (IsTrue (contains c p))

pub theorem intersect_complete (b : Box) (c : Box) (p : Point) :
  IsTrue (contains b p) → IsTrue (contains c p) →
  IsTrue (contains (intersect b c) p)

pub theorem hull_contains_left (b : Box) (c : Box) (p : Point) :
  IsTrue (contains b p) → IsTrue (contains (hull b c) p)

pub theorem hull_contains_right (b : Box) (c : Box) (p : Point) :
  IsTrue (contains c p) → IsTrue (contains (hull b c) p)

pub theorem manhattan_symm (p : Point) (q : Point) :
  Equal Nat (manhattan p q) (manhattan q p)

pub theorem manhattan_self (p : Point) :
  Equal Nat (manhattan p p) Zero
```

Together the first two prove **exactly** that a point lies in the
intersection iff it lies in both boxes, including when either box is
empty. They do not assert an `Eq Box` equation for two representations
of an intersection. The §1 hull laws each preserve membership from
one input; they do not themselves prove a least-hull statement.
Section 5 states least-hull containment for every box, including
inverted boxes, without asserting equality between hull and union;
§13 states structural idempotence. The distance laws establish symmetry and
zero at identical points, not triangle inequality. Architect D0 checked
all six laws generically with private per-axis lemmas and existing
checked `Nat`/Boolean laws; no closed seed replaces these proofs.

### 1.4 Visibility dependency, trust and deferrals

The original §1 D0 base kept the `Data.Numeric.Nat.Order` bounds
`greatest for min` and `least for max` private. The proof of
`intersect_complete` needs their public statements to combine the
two lower and two upper inequalities. On that scratch base, the
private declarations caused `UnboundName` at `max::least`; publishing
the existing checked bounds and updating their privacy test removed
that obstacle. Both changes have since landed with the §1 catalog
module. This chapter does not edit `catalog/` or `crates/`.

The Architect's 324-line development at base `813346f95` checked all
six generic law bodies with the two visibility changes and no
`Axiom` declared in the geometry source. An import of
`Core.Classes.LawfulClasses` transitively loads unrelated existing
assumptions (including Int and String), although no geometry proof
body names them. Neither an absence of geometry-local axioms nor a
successful scratch check is a measured `trusted_base()` delta.
Constructor exports were independently added and checked against a
client. The §1 catalog and seed have since landed; that historical
scratch check alone does not establish shipped seed-harness execution,
CI, or a measured landed trust delta.

Section 18 specifies orientation over natural-coordinate points. Signed
coordinates, signed-dependent orientation, cross-product values and
rotation of points remain deferred. Euclidean and floating-point distances,
dimensions other than two, a canonical empty-box representation and
point-set equality of boxes are also deferred. Box area is specified
in §4; the §1 distance operation is not an area calculation. Section
1's six laws alone do not establish the Manhattan triangle inequality;
§2 specifies and exports it separately.

## 2. Manhattan metric laws on natural points

> **Section 2 status: DRAFT v0 (SPEC-GEOMETRY-MANHATTAN-METRIC).**
> Architect D0 checked the two generic laws below on the then-landed
> §1 base. The §2 catalog extension and seed have since landed; the
> historical scratch check alone does not establish shipped seed-
> harness execution, CI, or a measured landed trust delta.

### 2.1 Triangle inequality and zero-distance identity

`Algorithm.Geometry.NatBox` extends §1's `Point`, `manhattan` and
six checked laws with exactly these two public, checked theorem
bodies. The signatures below are the D0-checked statements:

```ken
pub theorem manhattan_triangle (p : Point) (q : Point) (r : Point) :
  IsTrue (leq_nat (manhattan p r) (add (manhattan p q) (manhattan q r)))

pub theorem manhattan_zero_equal (p : Point) (q : Point) :
  Equal Nat (manhattan p q) Zero → Equal Point p q
```

The triangle law bounds the direct Manhattan distance from `p` to
`r` by the sum of distances along **any** detour through `q`. Its
comparison is the existing `leq_nat` converted to a proposition by
`IsTrue`; there is no new numeric carrier, order relation or
primitive. The bound includes both tight paths and strict slack.
For example, `p=(0,0)`, `q=(3,2)` and `r=(1,1)` yield direct
distance `2` and detour sum `5+3=8`. A reverse inequality is not
promised: `8 ≤ 2` is false in that example. A monotone detour can
instead be tight, for example `(0,0)` through `(1,1)` to `(2,3)`.

The identity law says a zero distance forces the two **points** to
be equal, including equality of both natural coordinates. Together
with §1's `manhattan_self`, it establishes zero distance exactly for
equal points, but does **not** add a separate converse theorem:
Architect D0 did not check such an additional law. For the distinct
points `(0,1)` and `(1,0)`, the distance is `2`, not `Zero`; an
attempt to assert zero for that pair must be refused. This is not
`Eq Box` or point-set equality of boxes, and it leaves the §1 box
operations and empty-box behavior unchanged.

### 2.2 Visibility, evidence and remaining scope

The per-axis triangle and zero-distance lemmas and their subtraction,
addition and point-equality helpers are **private** proof structure,
not further public laws. For any natural coordinates `a`, `b`, `c`,
the per-axis triangle bounds `axis_distance a c` by
`add (axis_distance a b) (axis_distance b c)`; the zero lemma turns
`Equal Nat (axis_distance a b) Zero` into `Equal Nat a b`. In
particular, §1's existing private `axis_distance` need not become
public. D0 checked a public-only client against the two theorems;
a client attempt to access `axis_distance` was refused as
`UnresolvedCon axis_distance`. The implementation can extend its
own **private imports** from the existing `Data.Numeric.Nat.Order`
and `Core.Logic.Transport` for proved order bounds and equality
transport. It must not clone the public Nat bounds or expose an
axis helper to make these statements usable. Both public signatures
refer only to the existing `Point`, `manhattan`, `add`, `leq_nat`,
`IsTrue` and `Equal` interface.

On base `3573ec369`, Architect D0 reported `ken check` rc 0 for the
generic in-module triangle and identity proofs in a **scratch copy**
of `NatBox`, with no new `Axiom`, primitive or postulate lines. The
existing `cat_geometry_nat_box` Rust test ran 3/3 against that
scratch module; its `trusted_base()` identity sets matched before
and after loading it, with counts **114 → 114**. A public-only
scratch client checked, including a strict-slack detour, a tight
path and both law instances. Separate negative clients rejected a
false reverse-detour bound and false zero distance or equality for
distinct points; four mutated proof steps also failed. These are
**Architect-reported scratch results**, not an author-run Ken check.
The §2 source and seed are now present on main; D0 by itself is not
shipped seed-harness execution, CI, or a measured landed trust delta.

The §1 Nat Order `greatest for min` and `least for max` exports and
§1 `NatBox` package are present on main. Section 2 adds no new
prerequisite publication or change to §1's public helper boundary.
Signed coordinates and orientation, Euclidean or floating-point
distance, dimensions beyond two, canonical empty boxes and point-set
equality of boxes remain outside this metric extension. Section 4
specifies box area separately from the §2 metric laws.

## 3. Corner-wise containment of boxes

> **Section 3 status: DRAFT v0 (SPEC-GEOMETRY-BOX-CONTAINMENT).**
> The following public operation and seven generic laws were checked
> in Architect D0 on the landed §1–2 base. The §3 conformance seed
> is authored and present at
> `conformance/stdlib/geometry/seed-box-containment.md`. The §3
> `inside` and seven law exports are present in
> `Algorithm.Geometry.NatBox` on main since `e3e0cda6c`. Exact-seed
> shipped-harness execution and CI are unmeasured. D0 scratch results
> do not establish a landed trust measurement.

### 3.1 Definition and inverted-box boundary

`inside b c` means that the **corners** of `b` fit inside the corners
of `c`. For `b = MkBox (MkPoint blx bly) (MkPoint bhx bhy)` and
`c = MkBox (MkPoint clx cly) (MkPoint chx chy)`, the public Boolean
operation has this exact definition, using the existing checked
natural order and conjunction:

```ken
pub fn inside (b : Box) (c : Box) : Bool =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          bool_and
                            (axis_within blx bhx clx chx)
                            (axis_within bly bhy cly chy)
                      }
                  }
              }
          }
      }
  }

fn axis_within (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) : Bool =
  bool_and (leq_nat l2 l1) (leq_nat h1 h2)
```

The matches destructure the corners, as in `contains` and
`intersect`. The per-axis `axis_within` is a private helper, **not**
an exported name or an additional public law. Both comparisons are
made even when `b` is inverted on one or both axes. There is no branch
for an empty inner box, validity
premise, canonical empty representation, or point-set quotient.

For instance, `(3,3)–(2,2)` is inside `(0,0)–(6,6)` by its corners;
`(6,6)–(5,5)` is **not** inside `(1,2)–(3,4)`, even though neither
inverted inner box contains a point. Thus the test is sufficient for
point-set inclusion but, without a witness in `b`, not necessary for
it. Unlike `Eq Box`, `inside` is a directional Boolean comparison of
bounds, not structural equality of two corner pairs.

### 3.2 Seven checked-law obligations

The module must export exactly these seven new public theorem types.
`IsTrue` turns each Boolean into an Ω proposition. Soundness applies
to **every** `b`, `c` and `p`: when the inner box is empty its second
premise is uninhabited, rather than adding a special case to the
operation.

```ken
pub theorem inside_sound (b : Box) (c : Box) (p : Point) :
  IsTrue (inside b c) → IsTrue (contains b p) → IsTrue (contains c p)

pub theorem inside_refl (b : Box) : IsTrue (inside b b)

pub theorem intersect_inside_left (b : Box) (c : Box) :
  IsTrue (inside (intersect b c) b)

pub theorem intersect_inside_right (b : Box) (c : Box) :
  IsTrue (inside (intersect b c) c)

pub theorem inside_hull_left (b : Box) (c : Box) :
  IsTrue (inside b (hull b c))

pub theorem inside_hull_right (b : Box) (c : Box) :
  IsTrue (inside c (hull b c))

pub theorem inside_complete (b : Box) (c : Box) (q : Point) :
  IsTrue (contains b q)
    → ((p : Point) → IsTrue (contains b p) → IsTrue (contains c p))
    → IsTrue (inside b c)
```

The intersection and hull laws hold **unconditionally**, including
for inverted input boxes and empty intersections: `max` of lower
bounds and `min` of upper bounds put an intersection inside each
operand; the reverse extrema put each operand inside the hull. These
are corner facts, not structural equations, and they require no
choice of a canonical empty box. `inside_refl` includes inverted
boxes because each bound compares with itself.

The final theorem is the **witnessed converse** of `inside_sound`.
A point `q` in `b` establishes a non-inverted bound on both axes;
therefore both corners of `b` are themselves points in `b`. The
pointwise inclusion premise puts both corners in `c`, supplying the
four comparisons of `inside b c`. Point-set inclusion **alone** is
insufficient: for inverted `b=(6,6)–(5,5)` and `c=(1,2)–(3,4)`,
`b` has no points, so every pointwise inclusion implication is
vacuously true while `inside b c` is `False`. No unwitnessed converse,
point-set equality, or equivalence of box representations follows.

### 3.3 Evidence and remaining scope

On base `ae42bb7fb56a7f18451578d3bd5cda4075fe7bc4`, Architect
D0 checked the package with the public `inside` and seven transparent
public proof bodies in a detached scratch worktree: rc 0, no `Axiom`,
53 owned declarations with zero `Opaque`, and identical
`trusted_base()` identity sets of 114 entries before and after
loading it. A scratch client checked nested, overlapping, self and
inverted pairs and an instance of `inside_complete`; a separate
client's claim of containment in a strictly smaller box was refused
with `TypeMismatch`. The ambient-passthrough census on that scratch
package passed 1/1 with no residuals. These are **D0 scratch
measurements**, not themselves §3 catalog publication, execution of
its authored seed, CI, or a measured landed trust delta.

Section 5 strengthens §3's one-sided intersection and hull bounds
with order laws; it does not alter `inside`, its seven laws, or the
witnessed premise of `inside_complete`. The approved §3 contract
adds no signed coordinates, dimensions beyond two, new primitive or
surface feature. It does not collapse distinct empty boxes or change
§1's `contains`, `intersect` or `hull`.

## 4. Natural area of a closed box

> **Section 4 status: DRAFT v0 (SPEC-GEOMETRY-BOX-AREA).** Architect
> checked the generic area laws on the landed §1–3 base in scratch.
> The four §4 exports and seed are present on main; the package-owned
> test runs the exact positive and refused seed fences and measures
> unchanged trusted `GlobalId` identities (114 → 114). No official
> conformance-runner execution is established by that package test.

### 4.1 Inclusive spans and inverted axes

`Algorithm.Geometry.NatBox` adds one public natural-valued operation.
For `MkBox (MkPoint lx ly) (MkPoint hx hy)`, `area` is the product of
two inclusive axis spans. The private `axis_span` is part of the
operation's definition, not a new export:

```ken
pub fn area (b : Box) : Nat =
  match b {
    MkBox lo hi ↦
      match lo {
        MkPoint lx ly ↦
          match hi {
            MkPoint hx hy ↦ mul (axis_span lx hx) (axis_span ly hy)
          }
      }
  }

fn axis_span (lo : Nat) (hi : Nat) : Nat = sub (Suc hi) lo
```

`sub` saturates at zero. Thus an axis with coincident endpoints has
span one; `Suc hi ≤ lo` makes that axis's span zero. The area is zero
if **either** axis is inverted, including when the other axis is
nonempty. A point box has area one, not zero: these are counts of
inclusive natural-coordinate positions, not a continuous Euclidean
measure. The area of a valid box with x span three and y span three
is nine. Different inverted boxes remain structurally distinct even
when both have area zero; no canonical empty-box or point-set quotient
is introduced.

### 4.2 Three public checked-law obligations

The module exports exactly these three new public theorem types. The
first reuses §3's corner-wise `inside` and the existing Boolean natural
order. The latter two state the inverted-axis rule for **all** natural
coordinates, not just the closed examples intended for the seed.
`Equal Nat` in these laws is value equality, not structural `Eq Box`.

```ken
pub theorem area_inside (b : Box) (c : Box) :
  IsTrue (inside b c) → IsTrue (leq_nat (area b) (area c))

pub theorem area_inverted_x
    (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) :
  IsTrue (leq_nat (Suc hx) lx) →
  Equal Nat (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) Zero

pub theorem area_inverted_y
    (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) :
  IsTrue (leq_nat (Suc hy) ly) →
  Equal Nat (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) Zero
```

`area_inside` has **only** its `inside b c` premise. It needs no
validity premise on the outer box `c`: if its x bounds are inverted,
`inside b c` requires `clx ≤ blx` and `bhx ≤ chx < clx`, forcing
`b` to be inverted on x as well. Both areas are then zero. The y-axis
case is symmetric. No special case for empty point sets is added to
`inside`; its corner comparisons already imply the required span
inequalities. The proof uses private monotonicity and antitonicity of
saturating `sub`, and multiplication monotonicity also when a factor
is zero.

Area of an intersection is no greater than either input, even for
inverted boxes. These are **corollaries**, not further public theorem
names: `IsTrue (leq_nat (area (intersect b c)) (area b))` follows by
`area_inside (intersect b c) b (intersect_inside_left b c)`; the
right-hand bound is
`area_inside (intersect b c) c (intersect_inside_right b c)`.
Section 3.2 already exports both corner-inclusion premises. These
are area corollaries, not additional area-intersection exports; §5's
separate greatest-intersection law is about `inside`. No structural
intersection equality or area-based equivalence of boxes follows.

### 4.3 Proof boundary and remaining scope

The per-axis span, generic `sub` and `mul` monotonicity helpers,
per-axis inversion and point-span helpers, and the two intersection
corollaries are **private**. Existing `Data.Numeric.Nat.Order` proves
saturation of `sub`, but does not export these generic monotonicity
helpers. Its public `leq_nat_mul_right_mono` requires a successor
factor, so the private proof also handles zero. No Nat library theorem
is promoted as part of this geometry contract. The exported operation
and three theorems require no new primitive, axiom or surface feature.

**Correction (2026-11-14).** The preceding private-helper and
Nat.Order inventories and no-promotion sentence describe the original
§4 geometry increment, not the later provider surface. The three generic `sub` bounds and
monotonicity proofs are now `Data.Numeric.Nat.Order` exports under
§68 §16; NatBox consumes them rather than retaining private copies.
The three §4.2 public area-law types remain unchanged.

On landed base `0fd75f5515dded57eea1aeb47021573cfbc4a5e0`, the
checked scratch D0 `2645b9830d31e75e2d0974185ae3901402958ead`
returned `ken check` rc 0 with no local `Axiom` or postulate. Its
roots-loaded scratch trust test ran 1/1 and compared the exact
`trusted_base()` identity sets before and after the new module:
**114 → 114**. Architect independently repeated those checks on the
exact D0. The D0's inversion theorems were checked as private
proofs; Architect's ruling promotes their **unchanged theorem types**
to the §4 public interface. This is visibility, not an inference from
two closed examples. A separate scratch claim that a closed inner
box has strictly larger area than its enclosing box was refused with
rc 1/K0004. These measurements do **not** establish §4 catalog
exports, shipped-seed execution, CI, publication, landing or a landed
trust measurement.

Signed coordinates and orientations, continuous or approximate area,
higher-dimensional volume, canonical empty boxes and point-set
equality remain outside this extension. Neither area nor containment
supplies a runtime-cost guarantee.

## 5. The corner-wise inclusion order

> **Section 5 status: DRAFT v0 (SPEC-GEOMETRY-BOX-INSIDE-ORDER).**
> Architect checked three generic transparent laws in an isolated D0
> on `4f337ec26`. Those §5 `NatBox` exports, the authored seed and a
> package-owned test of its positive client and three isolated refusals
> are present on main. Neither D0 nor package tests establish official
> conformance-runner execution or a landed trusted-base measurement.

### 5.1 Three checked-law obligations

The module extends §3's corner-wise `inside` relation with exactly
three public theorem types. Every law holds for all `Box` values,
including inverted bounds and disjoint intersections. Each premise
and conclusion is an `IsTrue` proposition over `inside`; none is a
point-set inclusion or a structural `Equal Box` equation.

```ken
pub theorem inside_trans
      (a : Box) (b : Box) (c : Box)
    : IsTrue (inside a b) → IsTrue (inside b c) → IsTrue (inside a c)

pub theorem intersect_greatest
      (a : Box) (b : Box) (c : Box)
    : IsTrue (inside a b) → IsTrue (inside a c)
      → IsTrue (inside a (intersect b c))

pub theorem hull_least
      (b : Box) (c : Box) (d : Box)
    : IsTrue (inside b d) → IsTrue (inside c d)
      → IsTrue (inside (hull b c) d)
```

`inside_trans` composes comparisons of stored lower and upper
coordinates. `intersect_greatest` says any box inside both operands
is inside their coordinatewise intersection; together with §3.2's
`intersect_inside_left` and `intersect_inside_right`, this makes
`intersect b c` a greatest lower bound for **corner-wise** inclusion.
`hull_least` says a box containing both operands also contains their
coordinatewise hull; together with §3.2's `inside_hull_left` and
`inside_hull_right`, the hull is a least upper bound for that same
relation. These conclusions need **both** premises each; they do not
claim that a hull is inside either operand or that either operand is
inside its intersection.

No premise requires a box to contain a point. An inverted box still
has observable corners, so a chain may start with an inverted box and
`hull_least` may take an inverted operand. For example, the inverted
`(3,1)–(1,2)` fits in `(0,0)–(3,3)`, then in `(0,0)–(4,4)`.
The point-set interpretation would lose information about its corners
and cannot substitute for `inside`. The two existing §3.2 one-sided
laws and the three laws above describe bounds in this relation, not
an `Equal Box` identity or a canonical empty box. Section 12 separately
states structural antisymmetry when inclusion holds in both directions.

### 5.2 Proof boundary and observed counterexamples

`axis_within` stays private. The D0's per-axis transitivity, meet and
join proofs (`axis_within_trans`, `axis_within_meet`, and
`axis_within_join`) are likewise **private**, not public Nat-order
laws or exported geometry interfaces. Their per-axis comparisons use the
already-public §1.4 bounds `greatest for min` and `least for max`, plus
`leq_nat` transitivity.
After destructuring the boxes, `bool_and` introductions combine the
two axes. This is a checked
proof route, not a new evaluation rule for `inside`, `intersect` or
`hull`. Neither those operations, §3's seven laws, nor §4's area
operation and laws change here. No validity premise, primitive,
axiom, surface feature or additional public helper is introduced.

The direction of each bound is observable on closed boxes. Let
`small=(1,1)–(2,2)` and `mid=(0,0)–(3,3)`. The hull of `small` and
`mid` fits in `mid` but **not** in `small`, because `mid` is not
inside `small`. Their intersection fits in `small`, but `mid` does
**not** fit in `intersect mid small`, since `mid` is not inside
`small`. The reverse chain `inside big inverted` also fails even
when `inverted` fits in `big`. The seed pairs each refusal with an
accepted observation on the same operands rather than inferring a
refusal from a missing export.

On the exact base `4f337ec26eaebf62d4951878e96809619aedc25f`,
Architect's isolated D0 reported `ken check` and `ken fmt --check`
rc 0 on its patched `NatBox`; four root-loaded providers retained
identical `trusted_base()` GlobalId sets, 114 → 114. The three
public laws were Transparent and owned by `NatBox`; a generic client
applied all three. Selective imports of `axis_within` and the three
new per-axis helpers were refused. The closed controls and isolated
reverse-inclusion claims were checked in that scratch development. The
package test now root-loads this candidate's exports and checks the seed's
accepted declarations and three isolated refused claims, including
same-operand positive controls.
The scratch results alone do not establish this catalog delivery; neither
the package test nor those results establish official conformance-runner
execution, CI, publication, landing or landed trust.

## 6. Intersection and hull commute as boxes

> **Section 6 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INTERSECT-HULL-COMMUTATIVITY).** Architect's
> isolated D0 on `0bb872591` checked all four generic proofs, no new
> `Axiom`, and equal `trusted_base()` identities 114 → 114. The catalog
> catalog exports both Nat Order selectors and both NatBox laws on main;
> its package test checks the §6 seed against roots-loaded exports.
> That test is not official conformance-runner execution or a landed
> trust measurement.

### 6.1 Two public selector laws in Nat Order

`Data.Numeric.Nat.Order` must export exactly these two additional
**public Transparent checked proof selectors** for its existing `min`
and `max` functions. The declarations sit in their respective
operation families: `comm for min` after `greatest for min`, and
`comm for max` after `least for max`.

```ken
pub proof comm for min (m : Nat) (n : Nat) : Equal Nat (min m n) (min n m)

pub proof comm for max (m : Nat) (n : Nat) : Equal Nat (max m n) (max n m)
```

A client imports `min` or `max` and applies `(proof comm for min) m n`
or `(proof comm for max) m n`. These are facts about the public Nat
operations, not geometry-private copies. The existing §1.4 public
min/max bounds remain unchanged; no new Nat carrier, order operation,
axiom or primitive is needed. Their checked proof route splits each
pair of natural arguments and recurses on successor tails, using
congruence through `Suc`. The open successor cases require the
appropriate equality constructor (`Refl` in the two open max corners)
rather than replacing them all with `Proved`. No implementation strategy
is otherwise fixed by the public types.

### 6.2 Two structural box equalities

`Algorithm.Geometry.NatBox` must export exactly these two further
**public Transparent checked theorems**, in the existing package and
after `hull_contains_right` with the other §1 box-operation laws:

```ken
pub theorem intersect_comm (b : Box) (c : Box) : Equal Box (intersect b c) (intersect c b)

pub theorem hull_comm (b : Box) (c : Box) : Equal Box (hull b c) (hull c b)
```

The equalities hold for **every** pair of boxes, without a point
witness, nonemptiness or ordered-corner premise. In §1.2's formula,
intersection takes `max` of each lower coordinate and `min` of each
upper coordinate; hull takes the opposite selectors. Swapping the
two boxes swaps arguments to those Nat selectors, which are equal by
§6.1. Every stored corner coordinate is a `Nat`, so the four
coordinate equalities give equality of both `Point` corners and then
**structural `Equal Box`**. This includes inverted boxes: the
coordinate formulas remain total and the proof does not infer
identity from an empty set of members. It does not equate every
representation of an empty box or state a complement law; §13 states
idempotence. Section 7 separately states associativity for each operation.

The private `point_equal` from the existing package stays private.
The new `box_with_lo`, `box_with_hi` and `box_equal` are private
congruence tools for rebuilding `MkBox` from equal corners, placed
directly after `point_equal`; no client may import them. The box
proofs destructure their two operands to the eight `Nat` coordinates,
apply the Order selectors to each, and assemble corners with
`point_equal` and `box_equal`. These are checked proofs in ordinary
Ken, not a new conversion rule or an `Eq Box` quotient. The existing
§1–§5 operations and laws are unchanged.

The distinction from `68-numerical.md` §5 matters: its rational
interval endpoints can have equivalent **values** but unequal stored
spellings. Swapping operands there guarantees mutual endpoint-value
inclusion, not structural `Equal Interval`. Here each corner is a
`Nat`, so the ruled min/max equalities give exactly the constructor
components needed for `Equal Box`, even if a box is inverted. The
closed seed at
`conformance/stdlib/geometry/seed-box-intersect-hull-commutativity.md`
uses overlapping but unequal boxes: both public laws apply; the
false claim that their hull equals their intersection is refused
with a same-proof-form equal-box control. Those examples delimit the
claim, not the generic proof.

Architect's isolated D0 at landed base `0bb872591` checked `ken check`
and `ken fmt --check` for both package files (rc 0), the four generic
bodies and two probe tests (2/2), with no new `Axiom` and unchanged
scratch `trusted_base()` GlobalId sets 114 → 114. The two Nat Order
selectors and two box laws were owned Transparent globals; selective
imports of the three new box helpers were refused. The new seed was
accepted with an overlay of only that checked package patch, and its
one false claim was refused there. The landed catalog exports all
four checked laws. A roots-loaded package test accepts the entire
seed client, including both direct Order selectors, independent value
checks and the same-form true `Equal Box` control; it pins the refused
`seed_neg` proposition and observes `TypeMismatch` at its own `Refl`.
The test separately checks the four generic public types and exact
before/after `trusted_base()` GlobalId sets (114 → 114), and refuses
selective imports of the three private helpers. The §6 exports and test
are on main. These local checks are not official conformance-runner
execution or a landed trust measurement.

## 7. Associativity of box intersection and hull

> **Section 7 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INTERSECT-HULL-ASSOCIATIVITY).** Architect's
> isolated D0 on `372a6a1a6` checked four generic proofs with no new
> `Axiom` and identical scratch `trusted_base()` identities 114 → 114.
> The earlier spec-and-seed candidate did not deliver the Nat Order or
> NatBox catalog exports. All four laws, the seed and a package-owned
> test are now on main. That test root-loads the laws, checks the
> complete accepted seed and refuses its isolated false claim. Its
> earlier candidate-local execution is not official conformance-runner
> execution or a landed trust measurement.

### 7.1 Associativity selectors in Nat Order

`Data.Numeric.Nat.Order` must export these two further public Transparent
checked proof selectors for its existing natural extrema. Each belongs
directly after the corresponding §6.1 `comm for` selector, in that
operation's proof family:

```ken
pub proof assoc for min
    (k : Nat) (m : Nat) (n : Nat)
  : Equal Nat (min (min k m) n) (min k (min m n))

pub proof assoc for max
    (k : Nat) (m : Nat) (n : Nat)
  : Equal Nat (max (max k m) n) (max k (max m n))
```

Clients apply them as `(proof assoc for min) k m n` and
`(proof assoc for max) k m n`. They equate the two parenthesizations
for all natural arguments, including zero and repeated values, without
an order premise. The §6 commutativity selectors are distinct: swapping
two arguments or checking one closed value cannot replace a generic
regrouping law. The D0 proves these selectors by structural recursion
on the three arguments. The existing operations, Nat bounds and
commutativity laws remain unchanged; no new primitive or postulate is
needed.

### 7.2 Structural box equalities

`Algorithm.Geometry.NatBox` must export these two public Transparent
checked theorems alongside the §6 box laws:

```ken
pub theorem intersect_assoc
    (a : Box) (b : Box) (c : Box)
  : Equal Box (intersect (intersect a b) c) (intersect a (intersect b c))

pub theorem hull_assoc
    (a : Box) (b : Box) (c : Box)
  : Equal Box (hull (hull a b) c) (hull a (hull b c))
```

Both are unconditional for every three boxes, including inverted
bounds and disjoint intersections. By §1.2, each corner coordinate
of either grouping is a nested Nat extremum over the same three
coordinates. Intersection uses `max` on lower corners and `min` on
upper corners; hull reverses them. Section 7.1 equates each pair of
nested coordinates, yielding equality of both stored corners and
hence **structural `Equal Box`**. The argument does not identify
differently represented empty boxes by their point sets. It does
not imply that intersection distributes over hull, that hull
distributes over intersection, or that a mixed regrouping is equal.

The checked proof reuses existing private `point_equal` and
`box_equal` and, through them, private `box_with_lo` and
`box_with_hi`. There is **no new helper**, and none of these four
becomes public. Earlier §1–§6 operations and law types are unchanged.
The closed seed at
`conformance/stdlib/geometry/seed-box-intersect-hull-associativity.md`
uses three distinct pairwise overlapping boxes, independently
computes both sides of both equations, and applies the public laws.
A same-input mixed-operation equation is refused; these examples
delimit, but cannot prove, the generic laws.

On base `372a6a1a6`, Architect's D0 checked both package additions
with `ken check` and `ken fmt --check` rc 0, four owned Transparent
exports, no new `Axiom`, and unchanged scratch trusted GlobalId sets
114 → 114. Selective imports of all four existing private helpers
were refused with `UnboundName`. The D0 probe accepted closed
three-box controls and refused the mixed equation with `TypeMismatch`;
it did not run the CLI, official conformance runner or CI. Those
scratch measurements do **not** establish a shipped §7 export or
landed trust result. All four checked laws, their seed and the
`cat_geometry_box_intersect_hull_associativity` package test are now
present on main. The test root-loads the laws, checks the complete
accepted seed and refuses its isolated false claim; its earlier
candidate-local execution is not an official conformance-runner run
or a landed trust measurement. No new box representation, point-set
quotient, dimension, validity premise or runtime-cost guarantee is
introduced here.

## 8. Absorption of box intersection and hull

> **Section 8 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INTERSECT-HULL-ABSORPTION).** Architect's
> isolated AC-0 on exact landed base `439fa7bb7` checked the four
> generic public laws below with `ken check` and `ken fmt --check` rc 0,
> no new `Axiom` and equal scratch `trusted_base()` identity sets
> 114 → 114. The §8 exports were absent on the spec author's base;
> this assembled candidate adds the checked exports and a package-owned
> test of the complete accepted seed and isolated false claim. Neither
> D0 nor these candidate-local checks establish official conformance-
> runner execution, CI, publication, landing or landed trust.

### 8.1 Absorption selectors in Nat Order

The existing `Data.Numeric.Nat.Order` package must export two public
Transparent checked proof selectors with these exact types, placed
directly after `assoc for min` and `assoc for max`, respectively:

```ken
pub proof absorb for min (m : Nat) (n : Nat) : Equal Nat (min m (max m n)) m

pub proof absorb for max (m : Nat) (n : Nat) : Equal Nat (max m (min m n)) m
```

Each law returns the **left** natural argument after one nested
opposite extremum, for all `m` and `n`. Clients use `(proof absorb
for min) m n` or `(proof absorb for max) m n`; no premise about
their order is needed. These are distinct from §6's commutativity
and §7's associativity, and do not export a separate Nat idempotence
interface; §13 derives box idempotence from the §8.2 laws without one.
All existing Nat selectors keep their types. An internal checked proof
helper may support a recursive case; it is not a new
public law or a new source-visible operation.

### 8.2 Two structural box equalities

`Algorithm.Geometry.NatBox` must export exactly two further public
Transparent checked theorems after `hull_assoc`, with these exact
types:

```ken
pub theorem intersect_hull_absorb (a : Box) (b : Box) : Equal Box (intersect a (hull a b)) a

pub theorem hull_intersect_absorb (a : Box) (b : Box) : Equal Box (hull a (intersect a b)) a
```

Both statements hold **unconditionally** for all boxes, including
inverted bounds and disjoint boxes. The shared box `a` is the **left
operand** of both nested operations: the law does not silently
change the operand order, nor does it identify arbitrary boxes with
the same points. The result is structural `Equal Box` of stored
corners, not an `inside` Boolean, point-set equivalence, or equality
of area. The §1.2 formulas show why the Nat selector laws suffice:
`intersect a (hull a b)` takes `max x (min x y)` on each lower
coordinate and `min x (max x y)` on each upper coordinate. The
second theorem reverses those choices: `min x (max x y)` on lower
coordinates and `max x (min x y)` on upper coordinates. The two
§8.1 proofs restore each coordinate of `a`, regardless of whether
its lower corner is below its upper corner. Private `point_equal`
and `box_equal` assemble the two corner equalities into a checked
`Equal Box`; private `box_with_lo` and `box_with_hi` remain private.
No §1–§7 operation or law type changes, and no new kernel rule,
primitive, postulate, or box-identity quotient is added.

A closed seed may use `a=(1,1)–(4,4)` and `b=(3,0)–(6,2)`:
they overlap, are distinct, and neither contains the other. Their
hull is `(1,0)–(6,4)` and intersection is `(3,1)–(4,2)`.
Both absorption left sides compute back to `a`, including the
unequal lower/upper coordinates contributed by `b`. On the **same**
pair, `intersect (hull a b) b` computes to `b`, not `a`; its
structural equality to `b` is a same-form accepted control, while
the false equality to `a` must be refused at its own proof term after
a fresh accepted prefix. Closed `Equal Box` value controls and the
refused row use `Refl`; closed Nat-value absorption controls use
`Proved`. Architect measured that substituting `Proved` for a closed
`Equal Box` control was itself refused, so such a refusal would not
discriminate the false mixed claim. Finite controls establish this
boundary, not the generic box laws or a distribution law.

The isolated D0 checked ownership and Transparent status for all
four laws, generic clients of each type, selective-import refusal
of the existing private box helpers, and a counterexample to swapping
a lower-corner selector; the new private Nat helper also refused
selective import. Its patch SHA-256 is
`440df27e96f94cb4796e0723cf280781dec2bce2ff2a6ac47b75e6408daca9d7`.
The D0 measurements are scratch-only. The §8 checked exports and
package-owned test are now on main. The package test root-loads the
exports, runs the complete accepted seed and refuses its isolated false
equality after a fresh accepted prefix. Neither the D0 nor that test
establishes official conformance-runner execution or landed trust.

## 9. Distribution of box intersection over hull and conversely

> **Section 9 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INTERSECT-HULL-DISTRIBUTIVITY).** Architect's
> isolated AC-0 on `db6d0fee4` checked all four generic laws below
> with rc 0, no new `Axiom`, and equal scratch `trusted_base()` identity
> sets 114 → 114 → 114. This assembled candidate includes both Nat Order
> selectors, both NatBox laws, the AC-2 seed and a package-owned test.
> The candidate-local target passes 2/2, and the isolated false claim's
> true-neighbor mutation fails at its behavioral refusal assertion.
> Neither scratch D0 nor these candidate-local checks establish official
> conformance-runner execution, CI, publication, landing or landed trust.

### 9.1 Distribution selectors in Nat Order

`Data.Numeric.Nat.Order` must export these two public Transparent checked
proof selectors for the existing `min` and `max`, without an order
premise. The `min` selector follows private `idempotent for min` and
precedes `pub fn max`; the `max` selector follows `absorb for max` and
precedes `pub fn sub`. The argument order is `m`, `n`, `k` in both.

```ken
pub proof distrib for min
    (m : Nat) (n : Nat) (k : Nat)
  : Equal Nat (min m (max n k)) (max (min m n) (min m k))

pub proof distrib for max
    (m : Nat) (n : Nat) (k : Nat)
  : Equal Nat (max m (min n k)) (min (max m n) (max m k))
```

Clients apply `(proof distrib for min) m n k` and
`(proof distrib for max) m n k`. Each equates a mixed nested
extremum with the corresponding extremum of two selected terms for
all naturals. Unlike §8's absorption, neither returns `m` in general.
The proof uses the existing checked order interface; there is no new
public helper. `idempotent for min` remains private, as do existing
box-congruence helpers. The §6–§8 selectors and operation types stay
unchanged.

### 9.2 Two structural box equalities

`Algorithm.Geometry.NatBox` must export these public Transparent
checked theorems after `hull_intersect_absorb` and before
`manhattan_symm`:

```ken
pub theorem intersect_hull_distrib
    (a : Box) (b : Box) (c : Box)
  : Equal Box (intersect a (hull b c)) (hull (intersect a b) (intersect a c))

pub theorem hull_intersect_distrib
    (a : Box) (b : Box) (c : Box)
  : Equal Box (hull a (intersect b c)) (intersect (hull a b) (hull a c))
```

Both laws hold unconditionally for every three boxes, including
inverted boxes and disjoint intersections. They equate stored corners
by `Equal Box`, not point sets or areas. Intersection selects `max` on
lower corners and `min` on upper corners; hull selects the reverse.
For `intersect_hull_distrib`, each lower coordinate uses
`distrib for max` and each upper coordinate uses `distrib for min`.
For `hull_intersect_distrib`, the selectors swap roles. The existing
private `point_equal` and `box_equal` assemble those four Nat
equalities into structural equality. No validity premise, canonical
empty-box representation, new private helper, or §1–§8 operation or
law-type change is introduced.

The closed seed's fixed triple is `a=(1,1)–(4,4)`,
`b=(3,0)–(6,2)`, `c=(0,3)–(2,3)`. The first law's two sides
both compute to `(1,1)–(4,3)`, which is not any input. The second
law's two sides both compute to `a` because `intersect b c` is the
inverted box `(3,3)–(2,2)`; checking both sides independently does
not make them distinct from the inputs. The false mixed regrouping
`intersect a (hull b c) = hull (intersect a b) c` instead compares
`(1,1)–(4,3)` to `(0,1)–(4,3)`. Its refusal must follow a fresh
accepted prefix and a same-form true equality, so the false lower-x
coordinate, not the shape of an `Equal Box` proof, is tested. These
closed computations delimit the claim; they do not replace the
checked generic laws.

Architect's isolated D0 on `db6d0fee4` checked both packages with
`ken check` and `ken fmt --check` rc 0, four owned Transparent
exports, no new `Axiom`, and unchanged scratch trusted identity sets
114 → 114 → 114. Generic clients applied all four laws; importing
private helpers was refused. The wrong Nat selector was refused with
`KernelRejected TypeMismatch`, while the same-form true box claim
was accepted and the false mixed claim refused. These results are
Architect-reported scratch evidence, not tests run in this author
turn. The §9 catalog additions and closed seed are now present on
main. The isolated D0 and earlier candidate-local checks do not
establish official conformance-runner execution or a measured landed
trust delta. This author turn does not rerun their tests.

## 10. Manhattan distance bounded by a containing box

> **Section 10 status: DRAFT v0
> (SPEC-GEOMETRY-MANHATTAN-BOX-DIAMETER).** Architect AC-0 checked the
> generic proof in a scratch NatBox on exact base `5dc5e5eac`, with
> `ken check` rc 0, no new `Axiom`, and equal scratch trusted identity
> sets 114 → 114. These are isolated design results, not candidate
> execution. This assembled candidate contains the catalog theorem,
> package-owned test and CV-authored seed; the seed is authored but
> unexecuted. No official conformance-runner execution, CI,
> publication, landing or landed trust is claimed for §10.

`Algorithm.Geometry.NatBox` must export the following checked theorem
immediately after `manhattan_zero_equal` and before the private
`axis_distance_triangle`. Its public type uses only the existing
`Point`, `MkBox`, `contains`, `manhattan`, `leq_nat` and `IsTrue` names:

```ken
pub theorem manhattan_box_diameter
      (lo : Point) (hi : Point) (p : Point) (q : Point)
    : IsTrue (contains (MkBox lo hi) p)
      → IsTrue (contains (MkBox lo hi) q)
      → IsTrue (leq_nat (manhattan p q) (manhattan lo hi))
```

Both containment hypotheses are **separate, curried premises**: the
first applies to `p`, the second to `q`, and the conclusion bounds
their distance by the distance between the stated corners. The law
holds for any four natural-coordinate points; there is no box-validity
premise. In an inverted box no point satisfies its `contains` premise,
so the implication makes no claim about a distance between points in
that empty box. The bound refers to the stored `lo` and `hi` corners,
not to a canonicalized box or an area.

The proof projects both axis comparisons from each membership and
bounds each per-axis distance by the corresponding corner distance.
`axis_distance_within`, `axis_sub_within` and
`axis_distance_bounded` are new **private** proof helpers;
`axis_distance` remains private. None becomes a client import or a
new public premise, and no §1–§9 operation or law type changes. The
law alone neither supplies an attainment witness nor publishes an extra
corner-membership theorem; §11 states that separate containment claim.

The CV-authored seed is present in this candidate. Its closed box
`(1,1)–(4,3)` contains `(1,3)` and `(4,1)`; their Manhattan distance
and the corners' distance are both `5`, so it exhibits a tight
instance without a second public theorem. Moving the first point to
`(0,3)` makes it outside the box and gives distance `6` to `(4,1)`.
The isolated refusal must follow an accepted prefix and retain the
same bound shape, exposing the missing membership premise rather than
an unrelated type error. A smaller-than-`5` bound on the contained
pair is also false. These closed calculations delimit the generic
contract but do not replace its checked proof or count as execution
of the authored but unexecuted seed.

## 11. A box containing a point contains its stored corners

> **Section 11 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-CORNER-MEMBERSHIP).** Architect's AC-0 on exact base
> `be60eb319` checked both generic proofs in scratch with `ken check`
> and `ken fmt --check` rc 0, no new `Axiom`, and equal scratch trusted
> identity sets 114 → 114. These are scratch design measurements, not
> a landed trust measurement. Both §11 catalog theorems, the package
> test and the authored seed are now present on main. On implementation
> tip `c1d35d108`, the named target passed 2/2 with equal trusted
> identity sets 114 → 114; this candidate-local result is not an
> official conformance-runner run or a measured landed trust delta.

`Algorithm.Geometry.NatBox` must export both checked theorems immediately
after `manhattan_box_diameter` and before the private
`axis_distance_triangle`:

```ken
pub theorem contains_lo_corner
      (lo : Point) (hi : Point) (p : Point)
    : IsTrue (contains (MkBox lo hi) p) → IsTrue (contains (MkBox lo hi) lo)

pub theorem contains_hi_corner
      (lo : Point) (hi : Point) (p : Point)
    : IsTrue (contains (MkBox lo hi) p) → IsTrue (contains (MkBox lo hi) hi)
```

Each theorem has exactly one **curried witness premise**: some `p` lies
in `MkBox lo hi`. The conclusion names the corresponding stored
corner's membership in that same box. No validity premise is needed,
and neither theorem promises that every box contains its own corners:
`(3,3)–(1,1)` contains no point and does not contain its own lower
corner. Omitting the witness would make the lower-corner claim false
for that inverted box.

The checked proof reuses `axis_corner_low` and `axis_corner_high`,
which stay **private** and unchanged. The public contract is at the
`Box` level; no per-axis raw-Nat helper becomes an export or a public
premise. No §1–§10 operation or law type changes.

For any box containing a point `p`, the two theorems establish
membership of `lo` and `hi`. Applying §10's
`manhattan_box_diameter` to those two members bounds their distance
by `manhattan lo hi` itself. Thus the box's own corners attain the
§10 bound whenever it contains any point. This is a consequence of
the two public laws, **not** a third public attainment theorem.

The CV-authored seed in this candidate uses `(1,1)–(4,3)` with
witness `(2,2)`, applies both laws and checks each corner's membership
independently. Its isolated negative expects the lower-corner claim
for the inverted `(3,3)–(1,1)` box to be refused and pairs it with a
`False` value control expected to pass. This pins the missing witness,
not a proof-form mismatch. The seed is authored but has not been
Ken-checked or run through the official conformance runner. Its presence does not
establish CI, publication, landing or a landed-trust result.

## 12. Antisymmetry of corner-wise box inclusion

> **Section 12 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INSIDE-ANTISYMMETRY).** Architect AC-0 on exact
> base `0fdc10a5d` checked the generic proof in scratch with `ken check`
> and `ken fmt --check` rc 0, no new `Axiom`, and equal scratch trusted
> identity sets 114 → 114. Those scratch measurements alone establish
> neither candidate checks nor a landed trust result. The historical spec-only
> child added no catalog theorem, package test or conformance seed.
> This assembled candidate contains the catalog theorem, package-owned
> test and CV-authored seed; the seed is authored but has not been
> Ken-checked or run through the official conformance runner. No CI,
> publication, landing or measured landed-trust result is established
> for §12.

`Algorithm.Geometry.NatBox` must export the following checked theorem
immediately after `inside_trans` and before `intersect_greatest`:

```ken
pub theorem inside_antisym
      (a : Box) (b : Box)
    : IsTrue (inside a b) → IsTrue (inside b a) → Equal Box a b
```

Both premises are **separate, curried** propositions: `a` is inside
`b`, and `b` is inside `a`. The conclusion is structural `Equal Box`
of their stored corners, not equality of the sets of points they
contain. No validity or inhabited-box premise is needed. The
corner-wise comparisons give natural-order bounds in both directions
for each lower and upper coordinate; their checked antisymmetry and
the private `point_equal` and `box_equal` helpers assemble equality
of the two boxes. The new `axis_within_antisym_low` and
`axis_within_antisym_high` helpers remain private, as do existing
`axis_within`, `point_equal` and `box_equal`. None enters the public
type; no §1–§11 operation or law type changes.

Inverted boxes retain their stored corners. For example,
`(3,3)–(1,1)` and `(2,2)–(0,0)` each contain no point, but neither is
`inside` the other: neither directional corner comparison holds.
They are not structurally `Equal Box`, so §12 does not identify all
empty boxes. By contrast, the same box is inside itself in both
directions, and §12 concludes its reflexive structural equality.
A one-direction comparison such as `(1,1)–(2,2)` inside
`(0,0)–(3,3)` does not suffice: the reverse `inside` is `False`, and
the boxes are distinct.

The CV-authored seed in this assembled candidate uses that small/large
pair to test the second premise and pairs the false `Equal Box` claim
for the two inverted boxes with a same-form reflexive equality control.
These closed cases delimit the public law but do not replace its checked
generic proof.
A negative `Equal Box` row must use `Refl`, not `Proved`, so refusal
reflects the false structural equality rather than a malformed
proof form. The historical spec-only child authored no seed; the
assembled candidate contains the CV-authored but unexecuted seed.

## 13. Idempotence of box intersection and hull

> **Section 13 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INTERSECT-HULL-IDEMPOTENCE).** Architect AC-0
> checked both generic proofs on the landed §12 base with no new `Axiom`
> and unchanged scratch trusted identities 114 → 114 → 114. This
> candidate adds the two catalog theorems, a closed seed and a
> package-owned test. Candidate checks do not establish official
> conformance-runner execution, CI, publication, landing or a measured
> landed-trust result.

`Algorithm.Geometry.NatBox` exports two public Transparent checked
proofs immediately after `hull_intersect_absorb`, before the §9.2
structural distribution laws:

```ken
pub theorem intersect_idempotent (b : Box) : Equal Box (intersect b b) b

pub theorem hull_idempotent (b : Box) : Equal Box (hull b b) b
```

Both are structural equalities of stored corners for **every** box,
including inverted `(3,3)–(1,1)`. They require no point witness or
validity premise, and do not identify differently represented empty
boxes. Each derives directly from the two §8.2 absorption theorems:
`hull_intersect_absorb b b` rewrites the second argument of
`intersect b (hull b (intersect b b))` to `b`, while
`intersect_hull_absorb b (intersect b b)` reduces the whole to `b`.
The dual proof uses `intersect_hull_absorb b b` under `hull b` and
`hull_intersect_absorb b (hull b b)`. Equality transport (`cong`,
`sym`, `trans`) composes these checked generic proofs. No Nat
idempotence selector, new helper, assumption, operation change or
§1–§12 law-type change is needed.

The closed seed applies both public theorems to a valid box and an
inverted box. Its same-form true control checks
`Equal Box (intersect large large) large = Refl`. Its isolated false
claim uses the same `Equal Box`/`Refl` form for
`intersect small large = large`, where `small` is strictly inside
`large`, so the intersection is `small`. The control distinguishes the
wrong result from a rejected proof form; closed examples do not
replace the generic proofs.

## 14. Point boxes

> **Section 14 status: DRAFT v0 (SPEC-GEOMETRY-BOX-POINT-AREA).**
> Architect AC-0 `evt_1wj4gfxnmacan` checked both generic proof bodies
> on landed base `fcc816c65` in scratch: `ken check` and
> `ken fmt --check` rc 0, no new `Axiom`, and equal trusted-base
> `GlobalId` identity sets 114 → 114 over the provider closure and
> `NatBox`. Both scratch theorems were `NatBox`-owned and Transparent;
> an open-point client checked. These are Architect's scratch results,
> not this Spec author's tests, an exact assembled-tip gate, official
> conformance-runner execution, CI, publication, landing or measured
> landed trust. The catalog exports, seed and package test belong to
> the separate Foundation and CV assembly.

`Algorithm.Geometry.NatBox` must export two public Transparent checked
proofs for every `p : Point`, with no premise. `contains_point_box`
follows `contains_hi_corner` at the end of the corner-membership
block (§11), and `area_point_box` follows `area_inverted_y` before
the private `axis_within` (§4.2). Their exact public types are:

```ken
pub theorem contains_point_box (p : Point) : IsTrue (contains (MkBox p p) p)

pub theorem area_point_box (p : Point) : Equal Nat (area (MkBox p p)) (Suc Zero)
```

Every point box contains its own point. Each axis includes its own
coordinate by checked `leq_nat` reflexivity; the generic proof uses
the existing Boolean conjunction introduction. A point box has
area one, including at the origin: §4.1's spans count inclusive
natural-coordinate positions, not a continuous measure. The area
proof rewrites both factors of `mul` by the existing private
`axis_span_point`; `cong` and `trans` compose these steps, and
`mul (Suc Zero) (Suc Zero)` reduces to `Suc Zero`. `axis_span_point`
and `axis_span` remain private; neither is a client-visible helper.
No new helper, operation or §1–§13 law type changes.

The closed seed at `conformance/stdlib/geometry/seed-box-point.md`
applies `area_point_box` at the origin and at an off-origin point
with distinct nonzero coordinates, and `contains_point_box` only
at that off-origin point. Its same-box area control claims
`Equal Nat (area (MkBox off off)) (Suc Zero) = Proved`; the isolated
false claim replaces only `Suc Zero` with `Zero`, also using
`Proved`. `Refl` refuses both `Equal Nat` claims as non-`Eq`-shaped
and cannot discriminate the wrong value. The containment control
uses `IsTrue (contains (MkBox off off) off) = Proved`; its isolated
false twin uses the same point box but a distinct point outside it,
again with `Proved`. The controls establish the proof forms and
refusal boundaries, not the two checked generic laws.

## 15. A point box holds only its point

> **Section 15 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-POINT-SINGLETON).** Architect's AC-0 on base
> `dc9914142` checked the generic proof and public-client derivations
> in scratch. The probe and named package/census targets passed; the
> scratch `trusted_base()` identity sets matched at 114 → 114. This
> is design evidence, not an assembled-tip check, official conformance
> run, CI, publication, landing or measured landed trust.

`Algorithm.Geometry.NatBox` must export one public Transparent checked
proof immediately after `contains_point_box`. Its exact public type
holds for all points `p` and `q`, with one membership premise:

```ken
pub theorem contains_point_box_equal
      (p : Point) (q : Point)
    : IsTrue (contains (MkBox p p) q) → Equal Point q p =
```

Together with §14's `contains_point_box`, this says a point box has
exactly its named point as a member. The conclusion equates points,
not boxes: it does not identify different empty-box representations
or alter §1.1's structural box equality. No equality or validity
premise is required. Each axis of `contains (MkBox p p) q` supplies
both directions of `leq_nat` between the coordinates of `q` and
`p`; checked antisymmetry gives equality of each coordinate, and
the existing private `point_equal` assembles `Equal Point q p`.
The new `axis_point_equal` helper follows this law and remains
private. No §1–§14 operation or law type changes.

Two consequences are derived by clients, **not** exported as further
laws. Given `contains c p`, §3's `inside_complete` at witness `p`
proves `inside (MkBox p p) c`: each member `q` of the point box
equals `p` by this law and therefore belongs to `c` by equality
transport. Then §4's `area_inside`, together with §14's
`area_point_box`, shows `IsTrue (leq_nat (Suc Zero) (area c))`.
These compositions add neither a point-set quotient nor an area premise
to the public singleton theorem.

The discriminating closed points are `off=(3,5)` and `other=(3,4)`.
`other` belongs to the two-point box `MkBox other off` but is not
`off`. A claim that its membership implies `Equal Point other off`
by `Refl` is refused, while the same-form claim for `off` in
`MkBox off off` is accepted. `Proved` refuses both forms and would
not discriminate the false claim; applying the singleton law to the
two-point box fails at its mismatched box premise instead. The
closed pair delimits the law, not its generic proof. Architect's
corrected-probe D0 reported 2/2, the three named geometry package
binaries 2/2, 2/2 and 6/6, and the ambient-name census 1/1.
The `Axiom` grep had only its unchanged prose hit before and after
and the exact trusted identity sets matched. These are scratch
results, not execution of the separate CV seed or an official
conformance, CI or landed-trust verdict.

## 16. Nested boxes: intersection and hull

> **Section 16 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INSIDE-INTERSECT-HULL).** Architect's AC-0 on
> landed base `afdb3da35` measured the two generic proofs in disposable
> scratch: the trusted `GlobalId` sets were 109 before providers, 114
> after providers and 114 after `NatBox`, with the last two sets equal.
> The insertion added no `Axiom` (source diff count zero); the one
> existing `NatBox` axiom remained. These are scratch observations,
> not this Spec child's tests, official conformance, CI, publication,
> landing or a measured landed-trust result for §16.

`Algorithm.Geometry.NatBox` must export exactly two public Transparent
checked proofs directly after `hull_least` and before `area`:

```ken
pub theorem intersect_eq_of_inside
      (b : Box) (c : Box)
    : IsTrue (inside b c) → Equal Box (intersect b c) b

pub theorem hull_eq_of_inside
      (b : Box) (c : Box)
    : IsTrue (inside b c) → Equal Box (hull b c) c
```

Both laws concern structural equality of stored box corners, not equality
of point sets. They hold for every pair of boxes satisfying corner-wise
`inside b c`, including inverted boxes; neither needs a validity or
point-membership premise. For the intersection, §5's
`intersect_greatest b b c` combines `inside_refl b` and the given
`inside b c` to show `inside b (intersect b c)`. Section 3's
`intersect_inside_left b c` supplies the opposite bound; §12's
`inside_antisym` yields `Equal Box (intersect b c) b`. Dually, §5's
`hull_least b c c` combines the given premise and `inside_refl c`
to show `inside (hull b c) c`; §3's `inside_hull_right b c` supplies
the reverse bound, and §12's `inside_antisym` yields
`Equal Box (hull b c) c`. These are checked compositions of public
laws, not new reduction rules for `inside`, `intersect` or `hull`.
No Nat Order selector law, private helper, new axiom, operation change
or §1–§15 law-type change is required.

The closed distinction uses `small=(1,1)–(2,2)` inside
`big=(0,0)–(3,3)` to apply both laws. `tall=(0,0)–(3,2)` also contains
`small`, while `short=(0,0)–(3,1)` fails only at its upper y bound.
The claim `Equal Box (intersect small short) small = Refl` must be
refused, paired with the same-form accepted `tall` claim, so refusal
tracks the failed containment rather than an invalid proof form.
These closed cases delimit the contract; they do not replace the
checked generic proofs. The CV seed and its execution are separate.

## 17. Intersection and hull are monotone in corner-wise inclusion

> Section 17 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-INTERSECT-HULL-MONOTONE). Architect's AC-0 on
> landed base `2345d4178` checked both generic compositions in
> disposable scratch: the before/after trusted `GlobalId` identity
> sets were equal (114 → 114), and the insertion added no `Axiom`.
> This is feasibility evidence, not an authored conformance seed,
> official conformance run, CI or landed-trust measurement for §17.

`Algorithm.Geometry.NatBox` must export exactly two public Transparent
checked laws in the following order, directly after
`hull_eq_of_inside` and before `area`:

```ken
pub theorem intersect_monotone
      (a : Box) (b : Box) (a2 : Box) (b2 : Box)
    : IsTrue (inside a a2) → IsTrue (inside b b2)
      → IsTrue (inside (intersect a b) (intersect a2 b2))

pub theorem hull_monotone
      (a : Box) (b : Box) (a2 : Box) (b2 : Box)
    : IsTrue (inside a a2) → IsTrue (inside b b2)
      → IsTrue (inside (hull a b) (hull a2 b2))
```

Each law takes exactly the two displayed premises, in that order.
Containment here is §3's corner-wise `inside`, not inclusion of point
sets. The laws hold for inverted boxes too: they add neither a
validity premise nor an equation identifying differently represented
empty boxes. The conclusion is an `IsTrue (inside …)` proposition,
not structural `Equal Box` of the constructed results.

For intersection, §5's `intersect_greatest (intersect a b) a2 b2`
takes two `inside_trans` chains: §3's `intersect_inside_left a b`
followed by `inside a a2`, and §3's `intersect_inside_right a b`
followed by `inside b b2`. Dually, §5's
`hull_least a b (hull a2 b2)` takes §3's `inside_hull_left a2 b2`
after `inside a a2`, and `inside_hull_right a2 b2` after
`inside b b2`. These are checked compositions of public laws; no
match, Nat lemma, import, new axiom or change to any §1–§16 operation
or law type is required. Closed applications test the interfaces but
do not substitute for the generic checked bodies; CV owns the
separate accepted and refused conformance seed.

## 18. Orientation of three natural points

> Section 18 status: DRAFT v0 (SPEC-GEOMETRY-NAT-ORIENTATION).
> The AC-0 design review checked a scratch development of the operation and
> four generic laws. That development is feasibility evidence, not a catalog
> landing, an official conformance run, CI or a landed trust measurement.

`Algorithm.Geometry.NatOrientation` owns `orient` and its four public laws.
It imports `Point` and `MkPoint` from `Algorithm.Geometry.NatBox`; it does
not change the box carrier or any operation or law from §§1–17. The result
is the canonical `OrdResult` from `Core.Logic.OrdResult`, whose public
`ord_result_flip` maps `Lt` to `Gt`, `Eq` to `Eq`, and `Gt` to `Lt`.
`Data.Numeric.Nat.Order` supplies `compare : Nat → Nat → OrdResult`,
its public `swap for compare` proof and its existing `self_eq for compare`
proof made public without changing that proof's type. These visibility
changes belong to their owning modules, not to copies in geometry.

### 18.1 Exact natural-coordinate turn

```ken
pub fn orient (a : Point) (b : Point) (c : Point) : OrdResult
```

For `a = MkPoint xa ya`, `b = MkPoint xb yb`, and `c = MkPoint xc yc`,
let the two natural sums be:

```text
L = add (add (mul xa yb) (mul xb yc)) (mul xc ya)
R = add (add (mul ya xb) (mul yb xc)) (mul yc xa)
```

`orient a b c` is `compare L R`. `Gt` denotes a counter-clockwise turn
when x increases rightward and y upward; `Lt` denotes a clockwise turn;
`Eq` denotes collinearity, including every repeated-point triple. This
uses only natural addition, multiplication and comparison; it does not
construct a signed cross-product value. For example, `(0,0), (1,0),
(0,1)` gives `L = 1`, `R = 0` and `Gt`; reversing the first two points
gives `Lt`. The zero-free collinear triple `(1,1), (2,2), (3,3)` gives
`L = R = 11` and `Eq`.

### 18.2 Four public checked-law obligations

```ken
pub theorem orient_swap (a : Point) (b : Point) (c : Point) :
  Equal OrdResult (orient b a c) (ord_result_flip (orient a b c))

pub theorem orient_rotation (a : Point) (b : Point) (c : Point) :
  Equal OrdResult (orient a b c) (orient b c a)

pub theorem orient_repeated_point (a : Point) (c : Point) :
  Equal OrdResult (orient a a c) Eq

pub theorem orient_cross
    (xa : Nat) (ya : Nat) (xb : Nat) (yb : Nat) (xc : Nat) (yc : Nat) :
  Equal OrdResult
    (orient (MkPoint xa ya) (MkPoint xb yb) (MkPoint xc yc))
    (compare
      (add (add (mul xa yb) (mul xb yc)) (mul xc ya))
      (add (add (mul ya xb) (mul yb xc)) (mul yc xa)))
```

`orient_cross` fixes the definition at public types; the first three
laws alone do not determine the turn. Both a constant-`Eq` function
and a function comparing `R` with `L` satisfy swap, rotation and the
repeated-point equation as mathematical statements, but disagree with
`orient_cross` and the counter-clockwise example. Rotation and the
repeated-point law also yield `orient a b b = Eq` and
`orient a b a = Eq`. Combining swap with rotation flips every odd
permutation's result. These consequences add no separate public laws.

The AC-0 scratch development checked the four generic laws for the actual
`orient`, with no new local `Axiom`; `orient_cross` closed by `Refl` under
the checked definition. The constant-`Eq` function satisfies swap, rotation
and the repeated-point equation because `ord_result_flip Eq` is `Eq`. The
reversed comparison satisfies them because swapping the first two points
exchanges `L` and `R` up to commuting each product, rotation permutes the
summands of each sum, and a repeated point makes the two sums equal. That
derivation is by hand; the measured evidence covers **closed instances
only** and must not be represented as a checked generic proof. Each
measured alternative falsifies `orient_cross`, as its closed outputs show.
Constant `Eq` and reversed comparison give `Eq` and `Lt` on the
counter-clockwise example, where `compare L R` is `Gt`. Dropping the third
summand of `L` gives `Lt` on the collinear example, where `compare L R` is
`Eq`. A mutated provider rejecting the original `orient_cross` proof is not
itself that evidence, since any change to `orient` breaks a proof written
against its definition.

The scratch trusted-base identity set was unchanged when the new
checked definitions and laws loaded. As in §1.4, this does not remove
assumptions transitively loaded through dependencies, and a scratch
check is neither an official conformance result nor a measured landed
trust delta. This section adds no primitive, axiom, premise, signed
carrier or surface rule. Signed coordinates, a signed cross-product
value, rotation of points, segment intersection and convex hulls remain
deferred; the cyclic permutation law above is not a point-rotation
operation.

## 19. Collinearity from a shared coordinate

> Section 19 status: DRAFT v0 (SPEC-GEOMETRY-ORIENT-AXIS-COLLINEAR).
> Architect's AC-0 on `d42f7ad28` checked both generic laws in a
> scratch development: `ken check` and `ken fmt --check` returned 0,
> with no `Axiom`, postulate or caller premise. The open and closed
> clients checked, and an off-line `Eq` claim refused in each of two
> forms. That D0 did **not** measure equality of exact `trusted_base()`
> identity sets. Foundation QA's AC-T test
> `shared_axis_laws_have_checked_owners_and_zero_new_trust` passed 1/1
> on assembled candidate `a79e131911b6782357bcbd0a32eb48e84a3c620d`:
> it found equal exact trusted `GlobalId` sets before and after loading
> `NatOrientation` over its five providers. An unused `Axiom` mutation
> reddened the set equality, and the restored test passed. This is
> candidate-local zero **new** trust; provider trust is inherited.
> Neither scratch nor candidate-local checks establish official
> conformance, CI, publication, landing or measured landed trust.

`Algorithm.Geometry.NatOrientation` must export two further public checked
Transparent theorems directly after `orient_repeated_point` and before the
existing private `orient_reorder`. Their exact names, binder orders and
types are:

```ken
pub theorem orient_shared_x
      (x : Nat) (ya : Nat) (yb : Nat) (yc : Nat)
    : Equal OrdResult
        (orient (MkPoint x ya) (MkPoint x yb) (MkPoint x yc)) Eq

pub theorem orient_shared_y
      (y : Nat) (xa : Nat) (xb : Nat) (xc : Nat)
    : Equal OrdResult
        (orient (MkPoint xa y) (MkPoint xb y) (MkPoint xc y)) Eq
```

The shared coordinate is bound first; the remaining coordinates follow
the point order `a`, `b`, `c`. These are the two axis-parallel cases of
§18.1's reading of `Eq` as collinearity. All three points may be
distinct. Neither law requires a caller premise or says that any three
distinct collinear points on an arbitrary line are covered by a public
law. No choice of vertical or horizontal axis orientation is assumed.

For shared `x`, the left cross sum is
`(x·yb + x·yc) + x·ya` and the right is
`(ya·x + yb·x) + yc·x`. The existing private
`orient_reorder` exchanges the final two addends using associativity
and commutativity of `add`; one further inner `comm for add` and three
`comm for mul` proofs align both sides. For shared `y`, the left sum is
`(xa·y + xb·y) + xc·y` and the right is
`(y·xb + y·xc) + y·xa`. First commute the inner addends, then
apply `orient_reorder` and commute the three products. Each proof
uses `cong` to transport the equality of natural sums through the
left argument of `compare`, followed by `trans` and public
`self_eq for compare` to conclude `Eq`. The Nat addition facts are
used directly and through `orient_reorder`. Both proofs specialize
`orient` at explicit `MkPoint` terms, so its cross sums compute
without a new pattern match. They add no private helper, import,
refactor, axiom, kernel or surface rule; the four §18 laws and all
§§1–18 operations and law types remain unchanged.

On three distinct points sharing `x`, `(2,1), (2,3), (2,7)`, the
result is `Eq`, as it is for `(1,4), (3,4), (8,4)` sharing `y`.
The off-line triple `(2,1), (2,3), (3,7)` instead has cross sums
`23` and `25`, so `orient` gives `Lt`, not `Eq`. A closed accepted
`Lt` control separates evaluation of this triple from a refused
`Eq` claim. In separate fresh accepted prefixes, the `Eq` claim
must refuse both when asserted by `Proved` and when supplied via
`orient_shared_x 2 1 3 7`; the latter changes only the third
point's `x` relative to the accepted shared-`x` row. These are
CV-owned seed discriminators, not evidence that the D0 ran that seed
or that a generic law follows from closed examples.

## 20. Positive area supplies a stored corner as a member

> **Section 20 status: DRAFT v0
> (SPEC-GEOMETRY-BOX-AREA-POSITIVE-CONTAINS-CORNER).** Architect's
> AC-0 `evt_74t8r7pkyncdg` root-loaded the generic law on detached
> scratch at `1b5e4183e`: the new owner was Transparent, no `Axiom`
> was added, and the exact trusted `GlobalId` sets before and after
> NatBox were equal (114 → 114). A proof-breaking private-helper
> mutation refused inside that helper and was restored. These are
> scratch checks, not execution of this Spec child, the separate
> catalog/test or CV seed children, assembled AC-T, official
> conformance, CI, publication, landing or measured landed trust.
> The §1a chain remains at zero: D0 preceded this text and caused
> no hard stop.

`Algorithm.Geometry.NatBox` must export one public Transparent checked
theorem immediately after `area_point_box` and before private
`axis_within`. Its exact binder order, single premise and type are:

```ken
pub theorem area_positive_contains_lo_corner
      (lo : Point) (hi : Point)
    : IsTrue (leq_nat (Suc Zero) (area (MkBox lo hi)))
      → IsTrue (contains (MkBox lo hi) lo)
```

The premise says that the **inclusive natural-coordinate area** of
this stored box is at least one. It is the existing public `leq_nat`
decision, not an additional validity, point-membership or ordered-
endpoints premise. The conclusion gives `lo` itself as a member of
`MkBox lo hi`; it does not change the box or return an arbitrary
point. An inverted axis has span zero and cannot satisfy the
premise, even if the other axis has positive span. The theorem adds
no axiom, kernel or surface rule, no new public Nat helper and no
§§1–19 operation or law type change. NatBox's public checked-theorem
count grows from forty-two to forty-three; four per-axis and
positive-product helpers stay private in NatBox.

The checked proof destructures the **written** `lo` and `hi` into
coordinates. Since area is the product of the two inclusive axis
spans (§4.1), a positive product has positive factors on both axes.
For each axis, a positive `sub (Suc h) l` span orders `l ≤ h`;
private induction on the endpoints supplies this implication.
Reflexivity gives `l ≤ l`, and `bool_and` introduction combines
these two comparisons for each `axis_contains` and then the two
axes for `contains`. There is no second public per-axis law:
`axis_span` and its proof obligations remain private to NatBox.

The high corner follows without a second export. For any positive-
area witness `h`, the public §11 theorem can use the low-corner
member just obtained:

```ken
contains_hi_corner lo hi lo (area_positive_contains_lo_corner lo hi h)
```

This yields `IsTrue (contains (MkBox lo hi) hi)`; the original
`contains_hi_corner` remains exported and unchanged. Conversely,
§15 already derives `IsTrue (leq_nat (Suc Zero) (area c))` from a
member of `c` via `inside_complete`, `area_inside` and
`area_point_box`. Thus positive area and existence of a member
coincide **at these two implication types**; neither direction
adds a general point-set quotient or equates different boxes.

A closed boundary pair changes only the upper y coordinate.
For `MkBox (MkPoint 1 2) (MkPoint 3 2)`, area is three and
`MkPoint 1 2` is contained; the positive-area premise checks and
the law applies. For `MkBox (MkPoint 1 2) (MkPoint 3 1)`, the
y axis is inverted, area is zero and even its own low corner is
not contained. An attempted same-form application must refuse at
the positive-area premise, not by requiring a second condition.
Architect's D0 observed declaration-level `TypeMismatch` for this
refusal, not an expression-exact span; the separate CV-owned seed
must not claim finer localization from that measurement. The
finite pair shows why the premise cannot be dropped; it does not
replace a generic checked proof or an assembled trust gate.

## 21. A shared translation preserves orientation

> **Section 21 status: DRAFT v0 (SPEC-GEOMETRY-ORIENT-TRANSLATE).**
> Architect's AC-0 on `df1ade4e5` reports that both modified packages
> passed `ken check` and `ken fmt --check` in scratch. The shared-shift
> client checked, the one-point-only client refused with `TypeMismatch`,
> and omitting the new Order law gave `UnboundName` for
> `Data.Numeric.Nat.Order.compare::add_cancel_r`. Source inspection found
> no added `Axiom`, foreign declaration or primitive; exact trusted
> `GlobalId` identity-set equality remains for assembled AC-T. These
> scratch checks do not establish official conformance, CI or landing.

`Data.Numeric.Nat.Order` must export this public Transparent checked
proof selector immediately after `self_eq for compare`:

```ken
pub proof add_cancel_r for compare
      (a : Nat) (b : Nat) (c : Nat)
    : Equal OrdResult (compare (add a c) (add b c)) (compare a b)
```

Adding the same right summand to both arguments leaves their comparison
result unchanged. This is a Nat order law, not a geometry-private copy.
Induction on `c` uses `add`'s recursion on the right and the reduction
of `compare (Suc x) (Suc y)` to `compare x y`.

`Algorithm.Geometry.NatOrientation` must export this public Transparent
checked theorem after `orient_shared_y`:

```ken
pub theorem orient_translate
      (xa : Nat) (ya : Nat) (xb : Nat) (yb : Nat) (xc : Nat) (yc : Nat)
      (dx : Nat) (dy : Nat)
    : Equal OrdResult
        (orient
          (MkPoint (add xa dx) (add ya dy))
          (MkPoint (add xb dx) (add yb dy))
          (MkPoint (add xc dx) (add yc dy)))
        (orient (MkPoint xa ya) (MkPoint xb yb) (MkPoint xc yc))
```

The same `dx` and `dy` apply to every point. The equation is
unconditional over the displayed natural coordinates and offsets,
including zero offsets and collinear or repeated points. It equates
turn results, not the point triples. It introduces no translation
operation and changes no §§1–20 operation or law type.

The checked proof iterates unit shifts along each axis. An x step adds
the sum of the three y coordinates to each cross sum; a y step adds
the sum of the three x coordinates. After rearranging the sums,
`compare::add_cancel_r` removes the common right summand. This needs
no normalization procedure; the unit-step and rearrangement lemmas
remain private.

For `(0,0), (1,0), (0,1)`, the turn is `Gt`. Translating all three
points by `(2,3)` gives `(2,3), (3,3), (2,4)`, still `Gt`. Moving only
the first point gives `(2,3), (1,0), (0,1)` and flips the result to
`Lt`; the same-form equality with the original turn must refuse.
These closed cases distinguish a shared translation from arbitrary
per-point movement; they do not prove the generic law.

## 22. A shared positive scaling preserves orientation

> **Section 22 status: DRAFT v0 (SPEC-GEOMETRY-ORIENT-SCALE).**
> Architect AC-0 `evt_2zvkaccjkdjff` on `80c900f10` reports that both
> modified packages passed `ken check` and `ken fmt --check` in scratch,
> using a checker built from that base. Open clients and the positive
> scaling and zero-value controls checked; both false zero-factor claims
> and a swapped-coordinate proof mutation refused with `TypeMismatch`.
> Removing the Order law gave `UnboundName` for
> `Data.Numeric.Nat.Order.compare::mul_cancel_r`. The existing package
> target passed 10/10 in scratch, measuring equal exact trusted
> `GlobalId` sets at both package boundaries (114 → 114 at each).
> No `Axiom`, foreign declaration or primitive was added. These results
> do not establish assembled AC-T, official conformance, CI, publication
> or landing.

`Data.Numeric.Nat.Order` must export this public Transparent checked
proof selector immediately after `add_cancel_r for compare`:

```ken
pub proof mul_cancel_r for compare
      (a : Nat) (b : Nat) (k : Nat)
    : Equal OrdResult (compare (mul a (Suc k)) (mul b (Suc k))) (compare a b)
```

Multiplying both arguments by the same positive right factor leaves their
comparison unchanged. The proof uses the existing private
`leq_nat_mul_right_equiv` in each argument order, lifting both Boolean
equalities through the private `compare_bits` immediately after the new
law and before `from_lt for compare`. The definition of `compare` is
unchanged.

`Algorithm.Geometry.NatOrientation` must export this public Transparent
checked theorem after `orient_rotate_sum`. Its four private helpers follow
it, before `orient_reorder`, which stays last:

```ken
pub theorem orient_scale
      (xa : Nat) (ya : Nat) (xb : Nat) (yb : Nat) (xc : Nat) (yc : Nat) (k : Nat)
    : Equal OrdResult
        (orient
          (MkPoint (mul xa (Suc k)) (mul ya (Suc k)))
          (MkPoint (mul xb (Suc k)) (mul yb (Suc k)))
          (MkPoint (mul xc (Suc k)) (mul yc (Suc k))))
        (orient (MkPoint xa ya) (MkPoint xb yb) (MkPoint xc yc))
```

Each coordinate is multiplied on the right by the same `Suc k`.
The successor form supplies positivity without a separate premise.
The equation compares turn results, not the points. It introduces no
scaling operation and changes no §§1–21 operation or law type. The
NatOrientation public law roster grows from seven to eight.

Writing `s = Suc k`, associativity and commutativity put each scaled
product in the form `mul (mul (mul x y) s) s`. Factoring the common
right factor out of each cross sum twice uses `mul_add_distrib_l`
backwards. Congruence lifts the two factored sums through `compare`,
and `compare::mul_cancel_r` cancels `s` twice. No induction,
normalization procedure or new import is needed. The four private
helpers, in order, are `orient_compare_congr`, `orient_scale_sum`,
`orient_factor_sum` and `orient_scale_product`.

The triple `(0,0), (1,0), (0,1)` has turn `Gt`, and doubling it gives
`(0,0), (2,0), (0,2)`, also `Gt` by the law. Scaling by `Zero` collapses
all three points to the origin and gives `Eq`. D0 reports that applying
the positive-factor instance to the zero-factor claim refuses. The
stronger test compares the law's equation at the two factors directly:
`Proved` checks the doubled equation but refuses the zero-factor equation,
which compares `Eq` with `Gt`. These closed outcomes distinguish the
factor restriction from a mismatch in the application alone.

## 23. Diagonal reflection flips orientation

`Algorithm.Geometry.NatOrientation` must export this public Transparent
checked theorem directly after `orient_scale_product` and before
`orient_reorder`, which stays last:

```ken
pub theorem orient_reflect_diagonal
      (xa : Nat) (ya : Nat) (xb : Nat) (yb : Nat) (xc : Nat) (yc : Nat)
    : Equal OrdResult
        (orient (MkPoint ya xa) (MkPoint yb xb) (MkPoint yc xc))
        (ord_result_flip (orient (MkPoint xa ya) (MkPoint xb yb) (MkPoint xc yc)))
```

Reflection across `x = y` exchanges the coordinates of each point, not
any two points in the triple. The reflected turn equals the original
turn with `Lt` and `Gt` exchanged and `Eq` unchanged. The theorem has
no premise and is stated directly over `MkPoint`. It adds no point
operation and changes no earlier operation or law type. The
NatOrientation public law roster grows from eight to nine.

Let `L` and `R` be the original left and right cross sums in §18.
Exchanging each point's coordinates exchanges those sums term for term,
so the reflected turn reduces to `compare R L`. The existing Nat Order
proof `swap for compare`, applied to `L` then `R`, equates that result
with `ord_result_flip (compare L R)`. Conversion recovers the original
turn on the right. No new helper or import is needed.

Architect AC-0 (`evt_5mmyq8n4hjj3e`) checked the Transparent body on
`90fe15d2a` in scratch. It cites `Data.Numeric.Nat.Order.compare::swap`,
adds no `Axiom`, foreign declaration or primitive, and leaves the exact
trusted `GlobalId` set unchanged (114 → 114) after loading the providers.
The open client with an original `Gt` derives `Lt` after reflection; the
twin claiming `Gt` refuses. Unlike a closed computation, that pair
requires the law to carry the flip. These are scratch results, not
assembled AC-T, official conformance, CI or landing evidence.

## 24. Splitting a box along x preserves the sum of its areas

> **Section 24 status: DRAFT v0 (SPEC-GEOMETRY-AREA-SPLIT-X-SUM).**
> Architect AC-0 (`evt_79khh3r4s38df`) checked the law and an open client
> in detached scratch on `a6b760ed0`, with no added `Axiom` and unchanged
> exact trusted `GlobalId` identities (114 → 114). This is not assembled
> AC-T, official conformance, CI, publication, landing or measured
> landed trust.

`Algorithm.Geometry.NatBox` must export this public Transparent checked
theorem immediately after `area_positive_contains_lo_corner` and before
the private `axis_within`:

```ken
pub theorem area_split_x
      (lx : Nat) (ly : Nat) (m : Nat) (hx : Nat) (hy : Nat)
    : IsTrue (leq_nat lx (Suc m))
      → IsTrue (leq_nat m hx)
      → Equal
          Nat
          (add
            (area (MkBox (MkPoint lx ly) (MkPoint m hy)))
            (area (MkBox (MkPoint (Suc m) ly) (MkPoint hx hy))))
          (area (MkBox (MkPoint lx ly) (MkPoint hx hy)))
```

The left box ends at column `m` and the right box starts at `Suc m`.
The two premises, in order, require `lx ≤ Suc m` and `m ≤ hx`. They
admit an empty left part at `lx = Suc m` or an empty right part at
`m = hx`. No y-order or positive-area premise is required. Neither
comparison can be dropped in general: with y span one, taking
`(lx, m, hx) = (5, 0, 3)` gives sum 3 and whole area 0; taking
`(lx, m, hx) = (0, 5, 2)` gives sum 6 and whole area 3.

The private NatBox helper `sub_chain_add` splits the inclusive x span
under the two premises. It is applied to `lx`, `Suc m` and `Suc hx`:
`leq_nat m hx` converts to `leq_nat (Suc m) (Suc hx)`. The x span is
the left factor of `area`, so `mul_add_distrib_l` distributes the x-span
sum over the shared y span. The theorem uses that equality in reverse
and then rewrites the summed x span to the full span. No public helper
or horizontal split law is added.

NatBox's public checked-theorem count grows from forty-three to
forty-four. No operation or law type from §§1–23 changes.

## 25. Splitting a box along y preserves the sum of its areas

> **Section 25 status: DRAFT v0 (SPEC-GEOMETRY-AREA-SPLIT-Y-SUM).**
> Architect AC-0 (`evt_5p442jajheqks`) checked the law and an open client
> in detached scratch on `4272f3627`, with no added `Axiom` and unchanged
> exact trusted `GlobalId` identities (114 → 114). This is not assembled
> AC-T, official runner execution, CI, publication, landing or measured
> landed trust.

`Algorithm.Geometry.NatBox` must export this public Transparent checked
theorem immediately after `area_split_x` and before the private
`axis_within`:

```ken
pub theorem area_split_y
      (lx : Nat) (ly : Nat) (m : Nat) (hx : Nat) (hy : Nat)
    : IsTrue (leq_nat ly (Suc m))
      → IsTrue (leq_nat m hy)
      → Equal Nat
        (add
          (area (MkBox (MkPoint lx ly) (MkPoint hx m)))
          (area (MkBox (MkPoint lx (Suc m)) (MkPoint hx hy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy)))
```

The lower box ends at row `m` and the upper box starts at `Suc m`.
The premises, in order, require `ly ≤ Suc m` and `m ≤ hy`. They admit
an empty lower part at `ly = Suc m` and an empty upper part at `m = hy`.
There is no x-order or positive-area premise.

Architect's detached D0 checked both counterexamples with `lx = hx = 0`
(x span one). Dropping the first premise permits
`(ly, m, hy) = (5, 0, 3)`: the sum is `0 + 3 = 3`, but the whole area is
`0`. Dropping the second permits `(ly, m, hy) = (0, 5, 2)`: the sum is
`6 + 0 = 6`, but the whole area is `3`. Each counterexample satisfies
the other premise. The premises are not an exact characterization of
when the equality holds: at `(5, 2, 1)` both fail, but the sum and whole
area are both zero.

The existing private `sub_chain_add ly (Suc m) (Suc hy)` splits the
inclusive y span: `sub (Suc m) ly` and `sub (Suc hy) (Suc m)` sum to
`sub (Suc hy) ly`. The premise `leq_nat m hy` converts to
`leq_nat (Suc m) (Suc hy)`. The two areas share the x span as their left
factor, so the proof uses `mul_add_distrib_r` in reverse to collect that
factor, then rewrites the sum of y spans. NatBox widens its existing
`Data.Numeric.Nat.Arithmetic` import to include `mul_add_distrib_r`. No
new helper, dependency or export outside NatBox is needed.

## 26. A shared translation preserves Manhattan distance

> **Section 26 status: DRAFT v0 (SPEC-GEOMETRY-MANHATTAN-TRANSLATE).**
> The Architect's attached-API ruling (`evt_4631wr3y14ty5`) reports
> checks in scratch on candidate `6159a1c5a` (parent `9e6eb795b`), with
> no added `Axiom` and unchanged exact trusted `GlobalId` sets (114 → 114).
> This is not assembled AC-T, official seed execution, CI or landing
> evidence.

`Algorithm.Geometry.NatBox` must export this public Transparent checked
law, attached to `manhattan` as `manhattan::translate`, as the fourth
metric law in the §2 fence, immediately after `manhattan_box_diameter`
and before `contains_lo_corner`:

```ken
pub proof translate for manhattan
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx) (add qy dy)))
        (manhattan (MkPoint px py) (MkPoint qx qy))
```

Each point moves by the same x offset `dx` and the same y offset `dy`,
like the shared translation in §21. The law takes all natural offsets,
including zero, with no premise. It introduces no translation operation.

The private `axis_distance_translate` goes immediately after
`axis_distance_zero`. It proves that adding the same offset to both
coordinates leaves the axis distance unchanged. Its induction on the
offset closes at zero by `Refl`. For a successor offset, `add` puts a
successor on both shifted coordinates. Each saturated subtraction
reduces by removing one successor from each argument, so the recursive
call closes the step. This proves the axis-level fact for the sum of
both saturated differences; it neither copies nor promotes Order's
private `sub_add_same`.

The attached law uses `cong` with the existing private `add_right`
to rewrite the x distance, then `cong` under addition with the original
x distance fixed to rewrite the y distance. It joins the two rewrites
with `trans`. No import or export outside NatBox changes.

In the attached-API scratch check, the open client needs the law:
`Refl` alone refuses.
Unlike orientation in §22, Manhattan distance is not invariant under
positive scaling. The closed controls have distance `1` between
`(0, 0)` and `(1, 0)`, and distance `2` after scaling both by `2`.
The scaling twin therefore refuses.

NatBox's public checked-law count grows from forty-five to forty-six.
No operation or law type from §§1–25 changes.

## 27. Three points on the main diagonal are collinear

> **Section 27 status: DRAFT v0 (SPEC-GEOMETRY-ORIENT-DIAGONAL-COLLINEAR).**
> Architect AC-0 (`evt_2zxpqzfm3bmv5`) reports scratch checks on
> `1adf6731f`, with no added `Axiom` and unchanged exact trusted
> `GlobalId` sets (114 → 114). This is not assembled AC-T, official
> seed execution, CI or landing evidence.

`Algorithm.Geometry.NatOrientation` must export this public Transparent
checked theorem directly after `orient_shared_y` and before
`orient_translate`:

```ken
pub theorem orient_diagonal
      (xa : Nat) (xb : Nat) (xc : Nat)
    : Equal OrdResult (orient (MkPoint xa xa) (MkPoint xb xb) (MkPoint xc xc)) Eq =
  (proof self_eq for compare) (add (add (mul xa xb) (mul xb xc)) (mul xc xa))
```

All three points lie on `x = y`. They may all be distinct, and the
law requires no order or distinctness premise. Unfolding `orient` on
these three constructors makes both cross sums the same term,
`add (add (mul xa xb) (mul xb xc)) (mul xc xa)`. The public Nat Order
law `compare::self_eq` gives `Eq` without an `orient_cross` step or any
rearrangement. No helper, import, `Axiom` or export outside NatOrientation
is added.

The closed points `(0, 0)`, `(1, 1)` and `(2, 2)` give `Eq`. Moving the
third point to `(1, 0)` gives cross sums `0` and `1`, hence `Lt`; the law
says nothing about that triple. In the Architect's scratch check the open
row refuses bare `Refl` and `Proved`, but it can also close by applying
`compare::self_eq` directly.

The NatOrientation public law roster grows from nine to ten.
No operation or law type from §§1–26 changes.

## 28. Manhattan distance scales by the shared coordinate factor

> **Section 28 status: DRAFT v0 (SPEC-GEOMETRY-MANHATTAN-SCALE).**
> Architect AC-0 (`evt_4h60p6kykr2g3`) checked the law and its client in
> isolated D0 on `0b4c434d7`, without a new `Axiom` and with identical
> exact trusted `GlobalId` sets (114 → 114). This is not assembled AC-T,
> official seed execution, CI, publication or landing evidence.

`Algorithm.Geometry.NatBox` must export this public Transparent checked
law, attached to `manhattan` as `manhattan::scale`. It is the fifth
metric law in the §2 fence, immediately after `manhattan::translate`
and before `contains_lo_corner`:

```ken
pub proof scale for manhattan
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (k : Nat)
    : Equal Nat
        (manhattan (MkPoint (mul px k) (mul py k)) (MkPoint (mul qx k) (mul qy k)))
        (mul (manhattan (MkPoint px py) (MkPoint qx qy)) k)
```

Both points use the same right factor `k` on both axes, and the
original distance is multiplied on the right by `k`. There is no
premise: `Zero` is allowed and sends both points to `(0, 0)`. This is
scaling, not the distance invariance of §26. Clients use
`(proof scale for manhattan) px py qx qy k`.

NatBox adds one private theorem, `axis_distance_scale`, immediately
after `axis_distance_translate` and before `point_with_x`. It equates
`axis_distance (mul a k) (mul b k)` with `mul (axis_distance a b) k`.
Unfolding `axis_distance` gives the sum of two saturated differences.
The helper distributes the right factor over the sum with
`mul_add_distrib_l`, rewrites each difference with `mul_sub_distrib_l`
and congruence, then reverses the resulting equality. The existing
`Data.Numeric.Nat.Order` import gains only `mul_sub_distrib_l`;
`mul_add_distrib_l` is already imported from Nat Arithmetic.

The attached proof rewrites the x distance by congruence with the
private `add_right`, then the y distance by congruence with the rewritten
x distance fixed. It joins the steps with `trans` and uses
`mul_add_distrib_l` in reverse to factor `k` out of the sum. No operation,
`Axiom` or public export outside NatBox is added.

The seed is
[`seed-manhattan-scale.md`](../../conformance/stdlib/geometry/seed-manhattan-scale.md).
In D0, `scaled_distance_open` applies the attached proof with all five
binders open. Bare `Refl` and `Proved` did not close that goal, nor the
variants with points `(0, 0)` and `(1, 0)` fixed and `k` open, or with
`k = 2` and the coordinates open. With `k = Zero`, both sides compute
to zero even with open coordinates; that case is not open law evidence.
These probes describe scratch results, not required refusals of valid
proofs. Changing the factor to the left and citing the law also refused
in scratch: the two factor placements are not definitionally equal for
open inputs. Selectively importing the private helper refused with
`UnboundName`.

The closed controls compute distance `1` for `(0, 0)` and `(1, 0)` and
`2` for the same pair scaled by `2`. The closed law application checks
use of the attached proof; the same-form control `control_scaled_closed`
uses `Proved` instead. On a fresh copy of the accepted prefix,
`refuse_scale_preserves_distance` keeps the scaled points and changes
only the right side to the original distance. Its `Proved` refused
with `KernelRejected(TypeMismatch)` within the appended declaration:
the equality compares `2` with `1`. The seed does not pin a finer span
or diagnostic wording.

The Architect's scratch target `arch_d0_mscale` passed 1/1. With
LawfulClasses, Transport, Nat Arithmetic and Nat Order preloaded,
the exact trusted identity set stayed unchanged across the NatBox load
and the accepted client. This is scratch evidence, not a result on an
assembled candidate or a measurement of landed trust.

NatBox's public checked-law count grows from forty-six to forty-seven.
No operation or law type from §§1–27 changes.

## 29. Hull and intersection bound the sum of box areas

> **Section 29 status: DRAFT v0 (SPEC-GEOMETRY-AREA-HULL-INTERSECT-BOUND).**
> Architect AC-0 (`evt_7rs9vfnw82p2z`) checked the law in scratch on
> `de82614f5` without a new `Axiom` and with identical exact trusted
> `GlobalId` sets (114 → 114). NatBox owned none of those trusted
> identities. This is scratch evidence, not assembled AC-T.

`Algorithm.Geometry.NatBox` must export the following public Transparent
checked theorem immediately after `area_split_y` and before `axis_within`:

```ken
pub theorem area_hull_intersect_bound
      (b : Box) (c : Box)
    : IsTrue (leq_nat (add (area b) (area c)) (add (area (hull b c)) (area (intersect b c))))
```

Clients apply `area_hull_intersect_bound b c` with no premise, including
when either box is inverted or the boxes are disjoint. The areas use §4's
inclusive spans, saturated at zero. A disjoint intersection has area zero;
when an axis of an input is inverted, that input's area is zero. This law
bounds a sum, not either of the individual intersection-area bounds derived
from `area_inside` in §4.2, and it is not a split equality (§§24–25).

On each axis the intersection span is at most either input span, and the
sum of the input spans is at most the hull span plus the intersection span.
Subtracting the intersection span from each input span gives two nonnegative
excesses. The hull span is at least the intersection span plus both excesses.
Multiplying these lower bounds for the two hull spans and adding the
intersection area covers both input products: expansion leaves the two
cross-products between different inputs' excesses. The proof uses only
NatBox-local private helpers and existing laws. Its sole import addition is
Nat Order's existing `leq_nat_add_right_bound`. It adds no `Axiom`, kernel
rule, surface feature or public export outside NatBox.

Two disjoint unit cells at `(0, 0)` and `(2, 2)` give `2 ≤ 9 + 0`. The
two-by-two boxes with low corners `(0, 0)` and `(1, 1)` give `8 ≤ 9 + 1`.
The inequality can be tight: using the first two-by-two box for both `b`
and `c` gives `8 ≤ 4 + 4`. Dropping the intersection term on that same
pair gives the false conclusion `8 ≤ 4`; this is not a failed premise.
AC-0's open client cites the checked law. Bare `Refl` and bare `Proved`
did not close the open goal in scratch; these are observations about the
probe, not a restriction on valid proofs of the stated type.

NatBox's public checked-law count grows from forty-seven to forty-eight.
No operation or law type from §§1–28 changes.

## 30. A waypoint in the bounding box splits Manhattan distance

> **Section 30 status: DRAFT v0 (SPEC-GEOMETRY-MANHATTAN-BETWEEN-ADDITIVE).**
> Architect AC-0 (`evt_21hhfypnjzm7d`) checked the law in scratch on
> `69bef7be0` with no new `Axiom`. The `arch_geo_d0` test passed 1/1;
> with LawfulClasses, Conjunction, Transport, Nat Arithmetic and Nat
> Order preloaded, the exact trusted `GlobalId` set stayed unchanged
> (114 → 114) across the NatBox load and after the accepted client
> prefix. NatBox owned no trusted identity. This is scratch evidence,
> not assembled AC-T or official conformance execution.

`Algorithm.Geometry.NatBox` must export the following public Transparent
checked theorem. It is the sixth metric law in NatBox's §2 fence,
immediately after `manhattan::scale` and before `contains_lo_corner`:

```ken
pub theorem manhattan_between_additive
      (a : Point) (b : Point) (c : Point)
    : IsTrue (contains (hull (MkBox a a) (MkBox c c)) b)
      → Equal Nat (manhattan a c) (add (manhattan a b) (manhattan b c))
```

The sole premise says that the waypoint `b` lies in the hull of the
singleton boxes at `a` and `c`. Each coordinate of `b` lies inclusively
between the corresponding endpoint coordinates, regardless of their
order on either axis. This includes endpoints and degenerate boxes.
It does not require `b` to lie on a straight line between `a` and `c`.
The conclusion is equality in the triangle bound of §2.1, not an
unconditional reverse inequality. Use `manhattan_between_additive a b c`
with a proof of the displayed containment.

The proof matches on the three point binders and projects the two axis
bounds with `proof left/right for bool_and`. The private
`axis_distance_between` splits the distance on each axis. It reduces
successor triples to their predecessors and uses symmetry for the
reversed zero-endpoint case. Its private support lemmas are
`axis_distance_between_zero`, `axis_distance_ordered` and
`axis_distance_from_zero`. All four stay in NatBox's per-axis helper
region immediately before `axis_distance_triangle`. Congruence rewrites
the two axis distances and the existing `add_medial` regroups the sum
into the two Manhattan legs. No new import, kernel or surface rule, or
public export outside NatBox is needed.

With `a = (0, 3)`, `c = (2, 0)` and `b = (1, 1)`, the hull ranges from
`(0, 0)` to `(2, 3)` and contains `b`. The closed law application gives
`5 = 3 + 2`. In contrast, `MkBox a c` alone is inverted on the y axis and
does not contain `b`; it cannot replace the hull premise. The point
`(3, 1)` lies outside the hull and gives split sum `5 + 2 = 7`, not `5`.
This is a false unguarded equality, distinct from the false narrow
containment claim.

The open client cites the public law. On a fresh accepted prefix the
same-form twin drops the premise but retains the law application. In
D0 this refused with `KernelRejected(TypeMismatch)`: the application
still needs the containment proof and has a function type, not the
bare equality. Bare `Refl` and `Proved` under the open premise also
refused in D0. The latter probes are observations about those proof
forms, not required refusals or limits on valid proofs.

NatBox's public checked-law count grows from forty-eight to forty-nine.
No operation or law type from §§1–29 changes.

## 31. A shared translation preserves box area

> **Section 31 status: DRAFT v0 (SPEC-GEOMETRY-AREA-TRANSLATE).**

`Algorithm.Geometry.NatBox` must export this checked proof attached to
`area`, immediately after `area_hull_intersect_bound` and before the
private `axis_within` in its §2 definition fence:

```ken
pub proof translate for area
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (area (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy)))
```

Use `(proof translate for area) lx ly hx hy dx dy`. Adding `dx` to
both x coordinates and `dy` to both y coordinates leaves the natural
area unchanged. The law has no premise: it applies to all six natural
coordinates, including boxes inverted on either or both axes and zero
offsets. It makes no claim about moving just one corner or scaling a
box.

NatBox's public checked-law count grows from forty-nine to fifty.
No operation or law type from §§1–30 changes.

## 32. A shared translation preserves box membership

> **Section 32 status: DRAFT v0 (SPEC-GEOMETRY-CONTAINS-TRANSLATE).**

`Algorithm.Geometry.NatBox` must export this public Transparent checked
proof immediately after `translate for area` and before the private
`axis_within` in its §2 definition fence:

```ken
pub proof translate for contains
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy)))
          (MkPoint (add px dx) (add py dy)))
        (contains (MkBox (MkPoint lx ly) (MkPoint hx hy)) (MkPoint px py))
```

Use `(proof translate for contains) lx ly hx hy px py dx dy`.
Add `dx` to both x coordinates of the corners and to the point's x
coordinate; add `dy` to the corresponding y coordinates. The Boolean
membership result is unchanged. There is no premise: zero offsets and
boxes inverted on either or both axes are included. The law does not
guarantee invariance when only the point moves.

For explicit corners and point, `contains` unfolds to `bool_and` of the
two `axis_contains` results. Private `axis_contains_translate`, immediately
after `axis_span_translate`, proves that adding the same offset to all
three coordinates of an axis preserves `axis_contains`. It recurses on
the offset itself. The zero case closes by `Refl`; in the successor case,
`add` introduces one successor in each coordinate and each `leq_nat`
comparison reduces to the comparison of the predecessors. The recursive
proof therefore has the required type by conversion. One `cong` per axis
rewrites the conjunction and `trans` joins the equalities. The proof does
not use `leq_nat_add_right_equiv`. No import, public helper, `Axiom`, kernel
rule or surface feature is added.

The open client applies the public proof with all eight coordinates and
offsets open. Bare `Refl` and `Proved` did not close that open goal in D0;
these are scratch observations, not required refusals.

For the box `(0, 0)–(1, 1)` and point `(1, 1)`, membership is `True`.
Translating both by `(1, 1)` still gives `True`. Moving only the point
to `(2, 2)` gives `False`. In D0 the closed equality for the shared move
was accepted by `Proved`; the point-only claim refused by the same form
with `KernelRejected(TypeMismatch)` in its own declaration. The open
point-only twin using the public proof also refused because the proof
translates the box as well. Bare `Refl` refused even the true closed
control in D0, so it would not distinguish the closed claims. No exact
span or diagnostic wording is required.

Architect AC-0 (`evt_5mtfcnhw14fv`) measured identical exact trusted
`GlobalId` sets (114 → 114) across the NatBox load and after the accepted
prefix in scratch on `20695985e`. This is not assembled AC-T or official
conformance evidence.

NatBox's public checked-law count grows from fifty to fifty-one.
No operation or law type from §§1–31 changes.
