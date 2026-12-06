# Dimension-safe exact linear algebra

> **Status: DRAFT v1 (SPEC-LINEAR-ALGEBRA-DIMENSION-SAFE-CONTRACT;
> SPEC-LINEAR-ALGEBRA-PRODUCT-LAWS;
> SPEC-LINEAR-ALGEBRA-PRODUCT-COMPATIBILITY §3;
> SPEC-LINEAR-ALGEBRA-MATRIX-SUM-DISTRIBUTIVITY §4;
> SPEC-LINEAR-ALGEBRA-SUM-COMM-ASSOC §5;
> SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-LINEARITY §6;
> SPEC-LINEAR-ALGEBRA-TRANSPOSE-ADJOINT §7;
> SPEC-LINEAR-ALGEBRA-IDENTITY-SYMMETRIC §8;
> SPEC-LINEAR-ALGEBRA-VECTOR-SCALE-ACTION §9;
> SPEC-LINEAR-ALGEBRA-VECTOR-ZERO-UNIT §10;
> SPEC-LINEAR-ALGEBRA-ZERO-ANNIHILATION §11;
> SPEC-LINEAR-ALGEBRA-MATRIX-ZERO-UNIT §12;
> SPEC-LINEAR-ALGEBRA-MATRIX-PRODUCT-ZERO §13;
> SPEC-LINEAR-ALGEBRA-DOT-SELF-ZERO §14;
> SPEC-LINEAR-ALGEBRA-DOT-RIGHT-LINEARITY §15;
> SPEC-LINEAR-ALGEBRA-MATRIX-SCALE §16;
> SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-SCALE §17;
> SPEC-LINEAR-ALGEBRA-TRACE §18;
> SPEC-LINEAR-ALGEBRA-TRACE-PRODUCT-COMM §19;
> SPEC-LINEAR-ALGEBRA-ADD-CANCEL §20;
> SPEC-LINEAR-ALGEBRA-SCALE-CANCEL §21;
> SPEC-LINEAR-ALGEBRA-GRAM-TRACE-ZERO §22;
> SPEC-LINEAR-ALGEBRA-ADD-ZERO-SUMMANDS §23;
> SPEC-LINEAR-ALGEBRA-TRACE-ZERO §24;
> SPEC-LINEAR-ALGEBRA-GRAM-KERNEL §25;
> SPEC-LINEAR-ALGEBRA-SCALE-ZERO-MATRIX §26;
> SPEC-LINEAR-ALGEBRA-GRAM-ZERO §27;
> SPEC-LINEAR-ALGEBRA-ADD-CANCEL-LEFT §28;
> SPEC-LINEAR-ALGEBRA-DOT-CAUCHY-SCHWARZ §29;
> SPEC-LINEAR-ALGEBRA-TRACE-CAUCHY-SCHWARZ §30;
> SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-FROBENIUS-BOUND §31;
> SPEC-LINEAR-ALGEBRA-TRACE-TRANSPOSE-SWAP §33).** Sections 1–6 and their
> twenty public checked laws are present in the catalog. Package-owned
> tests check the authored §4–6 seeds against root-loaded exports; they
> are not official conformance-runner runs or landed trust measurements.
> Section 7's generic law, closed seed and package-owned test are now
> on main; earlier D0 and local test execution are not official
> conformance or landed trust. Section 8 promotes the existing checked
> transpose-of-identity helper to a public law without a wrapper or
> new proof body. Architect's isolated D0 on `18e269f32` checked its
> public visibility and equal scratch trusted identities 109 → 109.
> The §8 checked export, seed and package-owned test are on main. Neither
> scratch D0 nor that test establishes official conformance-runner
> execution or landed trust. Section 9's four checked scaling laws,
> seed and package-owned test are now on main. Its isolated D0 had equal
> scratch trusted identities 114 → 114; neither that scratch work nor
> candidate-local tests establish official conformance-runner execution
> or a measured landed trust result. Section 10's zero-vector operation,
> four checked laws, authored seed and package-owned test are on main:
> nine operations and thirty laws, thirty-nine public names. Architect's
> §10 AC-0 checked generic proofs in scratch with equal trusted identity
> sets 109 → 109. Sections 11–15's checked catalog exports, seeds
> and package-owned tests are now on main. Their isolated D0s and
> candidate-local tests are not official conformance-runner or
> landed-trust measurements. Section 16 states the matrix-scaling
> contract. Its isolated AC-0 checked the operation and eight generic
> laws with equal scratch trusted-base identity sets 109 → 109; that
> D0 is not an official conformance run or a landed-trust measurement.

## 1. Vectors and matrices over natural scalars

### 1.1 Carrier, dimensions, and imports

`Algorithm.LinearAlgebra.NatMatrix` operates on the **existing**
`Data.Vector.Vector` carrier. A length-`n` vector of scalars is
`Vec Nat n`; an `m`-row, `n`-column matrix is `Vec (Vec Nat n) m`,
with each inner vector a row in order. A matrix has no second indexed
carrier, unchecked shape field, truncating zip, or implicit resizing.
A vector of length zero and a matrix with either dimension zero are
valid. `Vec`, `VNil`, `VCons`, `map`, `zip_with`, and the checked
`vec_zero_vnil` are published by `Data.Vector.Vector`; the latter
supplies the empty-index transport needed by generic proofs. The
chapter neither duplicates the family nor changes its constructors
or law bodies.

`Nat` is the only scalar in this section. Its existing checked `add`
and `mul`, identities, commutativity, associativity, and distributivity
supply the arithmetic. A new semiring class and a `Rational` instance
are not implied: the landed Rational carrier identifies values under
`rational_equiv`, not structural `Equal Rational`, so substituting it
would change the very equality in the laws below. No floating-point
or signed calculation is silently represented by a natural.

### 1.2 Eight exact operations

All eight functions belong to `Algorithm.LinearAlgebra.NatMatrix`.
Their result indices are part of their checked types. `vector_add`
adds aligned components, `vector_scale` multiplies every component
by the natural factor, and `vector_zero n` contains exactly `n`
copies of natural `Zero`. At `n = Zero`, all three return an empty
vector. No zip discards a component.

```ken
pub fn vector_add
  (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) : Vec Nat n

pub fn vector_scale
  (n : Nat) (factor : Nat) (xs : Vec Nat n) : Vec Nat n

pub fn vector_zero (n : Nat) : Vec Nat n

pub fn dot
  (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) : Nat
```

`dot Zero (VNil Nat) (VNil Nat)` is zero. On aligned successors
`VCons Nat k x xs` and `VCons Nat k y ys`, it is
`add (mul x y) (dot k xs ys)`. Thus a mismatch is refused by `Vec`'s
index before the product is evaluated, and every component
contributes exactly once. A natural result has no rounding or
subtraction. The arithmetic's checked laws, not a numeric primitive,
justify the generic equations in §1.3.

```ken
pub fn matrix_vector
  (m : Nat) (n : Nat)
  (rows : Vec (Vec Nat n) m) (vector : Vec Nat n) : Vec Nat m

pub fn transpose
  (m : Nat) (n : Nat)
  (rows : Vec (Vec Nat n) m) : Vec (Vec Nat m) n

pub fn matrix_product
  (m : Nat) (n : Nat) (p : Nat)
  (left : Vec (Vec Nat n) m) (right : Vec (Vec Nat p) n)
  : Vec (Vec Nat p) m

pub fn identity (n : Nat) : Vec (Vec Nat n) n
```

`matrix_vector` takes each row's dot product with the vector, in
row order. `transpose` takes the ordered columns as its rows: entry
at row `i`, column `j` becomes entry at row `j`, column `i`; it does
not reverse either order. `matrix_product` takes each row of the
`m × n` left input and dots it with every ordered column of the
`n × p` right input, producing an `m × p` matrix. The two inner
indices must be the **same `n`**; `m × n` by `p × q` with `n ≠ p`
does not type-check. The zero-dimensional result follows from those
same indexed operations, without an exceptional arithmetic value.

`identity n` has one on its diagonal and zero elsewhere, using
`Suc Zero` and `Zero` as the scalar values. `identity Zero` has zero
rows. At `Suc k`, its first row is one followed by `k` zeros, and
each remaining row prefixes zero to the corresponding row of
`identity k`. This construction returns exactly `Vec (Vec Nat n) n`;
there is no separately stored dimension witness. Private local
helpers for repeating zeros, prepending elements and computing row
products are implementation choices, not additional public
operations.

### 1.3 Five checked-law obligations

The landed catalog module provides a **checked proof body** for each
public theorem below, with no `Axiom`, postulate, assumed lemma, or
open obligation. The statements quantify over every length and
well-typed operand; a finite fixture is not a substitute for any
of them. `Equal Nat` and `Equal (Vec …)` are ordinary checked
propositions here, not floating comparisons or a new matrix
equality relation.

```ken
pub theorem dot_comm
  (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) :
  Equal Nat (dot n xs ys) (dot n ys xs)

pub theorem dot_distrib
  (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n) :
  Equal Nat
    (dot n (vector_add n xs ys) zs)
    (add (dot n xs zs) (dot n ys zs))

pub theorem transpose_invol
  (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m) :
  Equal (Vec (Vec Nat n) m)
    (transpose n m (transpose m n rows)) rows

pub theorem vector_identity
  (n : Nat) (v : Vec Nat n) :
  Equal (Vec Nat n) (matrix_vector n n (identity n) v) v

pub theorem matrix_identity_right
  (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) :
  Equal (Vec (Vec Nat n) m)
    (matrix_product m n n a (identity n)) a
```

The dot laws are over natural sums: commutativity rearranges each
paired factor, and left distributivity expands a componentwise sum
before adding the resulting dot products. The transpose theorem
requires the original **row and column order**, not merely the right
shape. The vector identity law applies to any `Vec Nat n` including
an empty vector. The right matrix identity law composes that
behavior over arbitrary rows and the columns of `identity n`; it
is not a left-identity claim in disguise. The `vec_zero_vnil`
transport used in the checked proof of the dot and transpose empty
cases is a **proved Vec law**, not a fresh axiom.

### 1.4 Trust boundary and evidence limits

The ordinary `Vec` eliminator, natural recursion, `Equal`, and the
existing Nat laws account for §1's specified work. The seven §1
operations landed before §10, and the five generic §1 laws, together
with §2's left identity and product associativity and §3's two
compatibility laws and
`dot_scale`, are landed in `Algorithm.LinearAlgebra.NatMatrix`.
The checked catalog module introduces no `Axiom`. The historical §3
D0 measured `trusted_base()` as 109 before and after its scratch
package; that measurement does not establish a landed §3 trust delta.
The historical §4 D0 is separately measured in §4.3. Section 5's
four sum laws now have checked catalog bodies and a package-owned seed
test. Architect's isolated §5 D0 measured unchanged `trusted_base()`
identities (114 → 114); that scratch measurement is not landed trust.
No statement in this chapter adds a kernel form, syntax, primitive,
or `Float` support. A package test is
not official conformance-runner execution.

Signed scalars, a relation-parametric semiring abstraction and a
Rational-valued matrix tier, determinants, inverses, solving and
decompositions, and every `Float` or approximate/error-bound result
are outside this contract. No requirement is discharged by a comment,
an unchecked assumption, or a numerical example alone.

## 2. Left identity and associativity of matrix products

The following two **generic laws have checked proof bodies** in the
landed catalog module. Its §1–3 public laws are all exported;
§3 states the separate compatibility contract. Neither §2 law
is gated on `LANG-NESTED-INDEX-MATCH-PROPOSITION-GOAL`; both use the
existing `Nat`, `Vec`, and matrix operations, without a new carrier or scalar
tier.

```ken
pub theorem matrix_identity_left
  (m : Nat) (n : Nat) (a : Vec (Vec Nat m) n) :
  Equal (Vec (Vec Nat m) n)
    (matrix_product n n m (identity n) a) a

pub theorem matrix_product_assoc
  (m : Nat) (n : Nat) (p : Nat) (q : Nat)
  (a : Vec (Vec Nat n) m)
  (b : Vec (Vec Nat p) n)
  (c : Vec (Vec Nat q) p) :
  Equal (Vec (Vec Nat q) m)
    (matrix_product m p q (matrix_product m n p a b) c)
    (matrix_product m n q a (matrix_product n p q b c))
```

Left identity picks each row of `a` with the corresponding unit row
and preserves its order, including when either dimension is zero.
This is not a rephrasing of §1's right identity: the unit matrix is
on the other side and its size is the **row** count `n`, rather than
the column count `m`. Product associativity compares two ways to
compose `m × n`, `n × p`, and `p × q` matrices; both sides are `m × q`
and the shared indices are statically equal. Its proof distributes
column products across vector addition and scaling, using the
existing checked Nat distributivity and associativity laws. Neither
a finite equality of products nor the type formation of these
propositions is the generic proof.

The historical §2 D0 check on base `e940e481c` closed each theorem
and both together by structural recursion, using existing Nat proofs and
`Refl`, `Proved`, `J`, `cong`, `trans`, and `sym`. The added proof text
has **no `Axiom`**; the trusted-base delta was **not measured**, so
that observation is not a quantified zero-delta assertion. The
checked D0 uses a private named helper `dot_with n row` where the
earlier §1 package wrote the argument to `map` as
`λcolumn. dot n row column`. With the λ spelling, the proof checks
failed during elaboration at `left_head` and `columns_cons` with an
ill-typed ambient-method error; the named spelling checked both
laws without changing any public type or operation. The λ failure
belongs to `LANG-ELABORATED-BETA-REDEX-AT-KERNEL-INFERENCE`; fixing
that elaborator defect is **not a prerequisite** for these theorems.
The landed catalog uses the named private helper while retaining
the exact public interface above. The historical D0 established
feasibility only; the two §2 catalog proofs have since landed.
Neither that D0 nor their presence proves shipped-seed execution or CI.

## 3. Products acting on vectors and reversing under transpose

Two further generic laws relate the §1 operations over the same `Nat`
scalars and indexed `Vec` carrier. These are required public theorem
types for `Algorithm.LinearAlgebra.NatMatrix`, not consequences of
checking a finite fixture. The first states that applying an
`m × p` product to a length-`p` vector is the same as applying its
`n × p` right factor and then its `m × n` left factor:

```ken
pub theorem matrix_vector_product
  (m : Nat) (n : Nat) (p : Nat)
  (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n) (x : Vec Nat p) :
  Equal (Vec Nat m)
    (matrix_vector m p (matrix_product m n p a b) x)
    (matrix_vector m n a (matrix_vector n p b x))
```

The second states that transpose reverses the factors of a matrix
product. Transposing the `m × p` product yields a `p × m` matrix;
the reversed product multiplies `transpose n p b : p × n` by
`transpose m n a : n × m`. The reversed order is required, not a
notational convenience:

```ken
pub theorem transpose_product
  (m : Nat) (n : Nat) (p : Nat)
  (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n) :
  Equal (Vec (Vec Nat m) p)
    (transpose m p (matrix_product m n p a b))
    (matrix_product p n m (transpose n p b) (transpose m n a))
```

The supporting scaled-dot law is also required to be public. It is
the existing checked private `dot_scale`, promoted without a second
spelling or proof body in the follow-on catalog work. It complements
§1.3's already-public `dot_distrib`, which handles the summed
first argument:

```ken
pub theorem dot_scale
  (n : Nat) (x : Nat) (u : Vec Nat n) (c : Vec Nat n) :
  Equal Nat (dot n (vector_scale n x u) c) (mul x (dot n u c))
```

The four proof-stage helpers `dot_row_product`,
`dot_row_product_empty`, `zero_width_repeat`, and
`zip_prepend_map` stay private: their types refer to private row,
repeat, or prepend stages rather than only the public operations.
Neither compatibility law needs subtraction, signed scalars, a
semiring abstraction, a premise beyond its displayed operands,
or a new primitive, kernel rule, or surface feature. Both apply
at zero dimensions as well as to non-square matrices. An
unreversed product law is not specified: on the D0's closed `2 × 2`
example it equates different matrices. The Architect's development
on base `21c53baae` checked both generic law bodies, their generic
clients and a non-square closed example, with no `Axiom` and an
unchanged `trusted_base()` set of 109 entries. That D0 is historical
scratch evidence; the two laws and `dot_scale` have since landed as
catalog exports. The existing §1–3 seed and its source acceptance
target include closed §3 clients, but this statement is not a fresh
run of that target, CI result, or landed trust measurement. The
catalog places the two compatibility laws after
`matrix_product_assoc` and keeps the four stage helpers private.

## 4. Row-wise matrix sums and distributivity

> **Section 4 status: DRAFT v1
> (SPEC-LINEAR-ALGEBRA-MATRIX-SUM-DISTRIBUTIVITY).** The Architect
> checked the generic definitions and proofs in a scratch package on
> the landed §1–3 base. The five §4 exports now have checked catalog
> bodies; a package-owned roots-loader test checks all five seed source
> fences, including the isolated refusal, and measures unchanged
> trusted identities (109 → 109); the unchanged NatMatrix census row
> passes in the targeted strict-resolution suite (5/5). This test is
> not an official conformance-runner result or a fresh CI run.

### 4.1 Exact sum on the existing indexed carrier

`Algorithm.LinearAlgebra.NatMatrix` adds one public operation. Two
matrices of the same `m × n` dimensions sum row by row by applying
§1.2's `vector_add n` to the corresponding rows. The existing indexed
`zip_with` cannot truncate either operand; no new matrix carrier,
scalar class or implicit broadcasting is introduced. The definition
is exact, including `m = Zero` and `n = Zero`:

```ken
pub fn matrix_add
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Vec (Vec Nat n) m =
  zip_with (Vec Nat n) (Vec Nat n) (Vec Nat n) m (vector_add n) a b
```

### 4.2 Four public checked-law obligations

The first two laws hold over arbitrary `m`, `n`, `p` and typed
operands. The `left` suffix means that the fixed left factor
multiplies a **sum on the right**: `a(b+c) = ab+ac`.
The `right` suffix means a **sum on the left** of a fixed right
factor: `(a+b)c = ac+bc`. These names refer to the product side
held fixed, not to an assumed commutative matrix product. In each
case the two terms have exactly `m × p` shape; `matrix_add n p`
requires both right summands to be `n × p`, whereas
`matrix_add m n` requires both left summands to be `m × n`.

```ken
pub theorem matrix_product_distrib_left
      (m : Nat) (n : Nat) (p : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n) (c : Vec (Vec Nat p) n)
    : Equal (Vec (Vec Nat p) m)
        (matrix_product m n p a (matrix_add n p b c))
        (matrix_add m p (matrix_product m n p a b) (matrix_product m n p a c))

pub theorem matrix_product_distrib_right
      (m : Nat) (n : Nat) (p : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m) (c : Vec (Vec Nat p) n)
    : Equal (Vec (Vec Nat p) m)
        (matrix_product m n p (matrix_add m n a b) c)
        (matrix_add m p (matrix_product m n p a c) (matrix_product m n p b c))
```

Two further public laws give compatibility with §1.2's
`matrix_vector` and `transpose`. In the first, the same length-`n`
vector acts on both `m × n` summands and the results add at length
`m`. In the second, the two `m × n` inputs transpose separately to
`n × m` before addition. Neither law is already supplied by §1–3;
`transpose_add` is also a proof ingredient for the left product law.

```ken
pub theorem matrix_vector_distrib
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal (Vec Nat m)
        (matrix_vector m n (matrix_add m n a b) x)
        (vector_add m (matrix_vector m n a x) (matrix_vector m n b x))

pub theorem transpose_add
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat m) n)
        (transpose m n (matrix_add m n a b))
        (matrix_add n m (transpose m n a) (transpose m n b))
```

Every law is a generic equality of indexed values, not a comparison
of unchecked shapes or of only closed numerals. Zero dimensions and
non-square matrices are included. The section does not specify
`matrix_vector` distributivity over a sum in its **vector** argument:
that is a different orientation, specified separately in §6.

### 4.3 Proof boundary and historical evidence

The checked `dot_distrib_right` is public under §15; the other ruled
proof stages `columns_add_right`, `row_product_add`, and
`zip_prepend_add` remain **private**. Right-argument dot distributivity
follows from public `dot_comm` and `dot_distrib`. It does not add a
fifth §4 law; §15 exposes the already-checked theorem alongside
`dot_scale_right` as part of dot's public bilinearity. The private
`columns_add_right` carries the dot step over columns;
`row_product_add` uses `transpose_add` and the column step. The
previously private `columns_add` and `zero_width_repeat` are reused.
The right product law reduces row-by-row through `columns_add`,
`matrix_vector_distrib` through `dot_distrib`, and `transpose_add`
through the empty-width case and `zip_prepend_add`. No other private
helper is promoted and no §1–3 operation or law type changes.

The Architect's D0 on base `b5b423cad974d803da3286b82156bfcc92d515bb`
added only the scratch `NatMatrix` declarations: `ken check` returned
rc 0 with no new `Axiom`, postulate or opaque declaration. Its scratch
trust test passed 1/1; the exact `trusted_base()` set remained
**109 → 109**, with 61 owned package declarations and five new public
names transparent and owned. At that historical D0, an import of
then-private `dot_distrib_right` was refused with E0012; §15 now
makes that import legal. The ambient-passthrough
census test **was not run to a verdict**: the Architect stopped it to
release the shared build lock. That scratch result claims no census
success; the package candidate separately passes the strict-resolution
suite (5/5) with the NatMatrix row unchanged. Closed scratch values used
`Refl` and covered a `2 × 2` sum and non-square distributivity. The
separate, square-typed false claim `a(b+c) = ab+c` refused with E0038
while its correct-RHS control checked; that negative does not itself
prove any generic law. These are scratch D0 observations, **not** a
§4 catalog or seed delivery, shipped seed execution, CI, publication,
landing or a landed trust measurement.

The §4 seed must include a **direct closed `matrix_add` oracle**:
`[[1,0],[2,1]] + [[0,3],[1,1]] = [[1,3],[3,2]]` as a `2 × 2`
indexed value, comparing `matrix_add` to an independently constructed
expected `Vec`. It must also distinguish the side on which the sum
occurs, with closed non-square products for both distributivity
orientations. The false law `a(b+c) = ab+c` needs a square left
factor so the incorrect `+c` term type-checks. The accepting
positive control must use **the same `a`, `b`, and `c` operands** as
the isolated refusal and assert the correct `a(b+c) = ab+ac` result.
Append only the false-RHS claim to a fresh accepting client: an
unrelated rejection cannot satisfy that negative. The package-owned
test now runs the exact seed fences, but official conformance-runner
execution, CI and landing remain unmeasured. Signed,
Rational-valued, semiring-general and approximate matrices, and
subtraction, are not implied by these natural-number laws.

## 5. Commutativity and associativity of indexed sums

> **Section 5 status: DRAFT v1
> (SPEC-LINEAR-ALGEBRA-SUM-COMM-ASSOC).** Architect checked four
> generic indexed proofs in an isolated D0 on `4e7cf78a6`, with no
> new `Axiom` and identical `trusted_base()` sets (114 → 114). The four
> §5 catalog exports and a roots-loaded package test of the authored
> seed's positive client and isolated refusals are on main. That test
> does not establish official conformance-runner execution or landed
> trust.

### 5.1 Four public checked-law obligations

`Algorithm.LinearAlgebra.NatMatrix` must export the following four
checked theorems for every natural length and matrix dimension. Their
`Equal` claims are structural equalities of indexed `Vec` values;
there is no pointwise equivalence relation, nonempty premise, or new
matrix carrier. Each law includes the zero-index case.

```ken
pub theorem vector_add_comm
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal (Vec Nat n) (vector_add n xs ys) (vector_add n ys xs)

pub theorem vector_add_assoc
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
    : Equal
        (Vec Nat n)
        (vector_add n (vector_add n xs ys) zs)
        (vector_add n xs (vector_add n ys zs))

pub theorem matrix_add_comm
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_add m n a b) (matrix_add m n b a)

pub theorem matrix_add_assoc
      (m : Nat)
      (n : Nat)
      (a : Vec (Vec Nat n) m)
      (b : Vec (Vec Nat n) m)
      (c : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (matrix_add m n (matrix_add m n a b) c)
        (matrix_add m n a (matrix_add m n b c))
```

In both associativity statements the left endpoint groups the first
two operands; the right groups the last two. The existing Nat class
law `(proof assoc for add) x y z` points from `x + (y + z)` to
`(x + y) + z`, so the vector proof uses `sym` for this displayed
direction. `matrix_add_comm` and `matrix_add_assoc` follow row by row
from the corresponding vector laws; neither relies on matrix-product
commutativity. An empty vector, zero-row matrix and positive-row
zero-column matrix remain in the quantified domain. A sum is not
thereby equal to either operand when the other is nonzero, and
regrouping cannot change a component or row.

### 5.2 Proof and trust boundary

The four new per-step helpers `vector_add_cons`,
`vector_add_assoc_cons`, `matrix_add_cons` and
`matrix_add_assoc_cons` remain **private**. `vector_add_cons` is local
because the underlying `zip_with_vcons` is not public in
`Data.Vector.Vector`; the local theorem is not a second public
vector API. Matrix proofs lift the vector equalities through the
ordered rows, with no operation change to `vector_add` or
`matrix_add` and no new Nat lemma. Section 10 subsequently adds a
zero vector and its four laws; it introduces no commutative-monoid
instance.

The proof must not treat both nested additions as definitionally
convertible to a `VCons` result. `zip_with` matches its **first**
operand, then its second within the successor arm. In Architect's
§5 D0, the left-nested successor form reduced, but the right-nested
`vector_add` stayed stuck on an inner `zip_with` result in that
**second** position. Both vector and matrix associativity therefore
pass through one-level cons equations, `cong` and `trans`; the head
step uses the checked Nat law in the required direction. This
records that proof route, not a general second-operand match rule or
a new computation rule.

Architect's isolated D0 inserted only `NatMatrix` proof bodies and
added four names to the base's twenty-two-name allowed-inventory test.
The actual scratch set had twenty-six names; its assertion message's
"twenty-one" numeral was stale. Its generic client applied all four
laws; checked
closed controls included an empty vector, zero rows, zero columns
and changed-component refusals. `ken check` and `ken fmt --check`
returned rc 0; after loading its four providers and again after
loading NatMatrix, `trusted_base()` contained the same 114 GlobalIds.
Those measurements belong to the D0 scratch package, not this candidate.
The package test checks the authored §5 seed against root-loaded
exports and separately measures its trusted-identity set. Its result
is not official conformance-runner execution or a landed trust delta.

## 6. Linearity of matrix-vector application in its vector

> **Section 6 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-LINEARITY).** Architect's
> isolated D0 on `aa6370449` checked both generic proofs with no new
> `Axiom` and identical scratch `trusted_base()` GlobalIds (109 → 109).
> The two catalog exports have checked bodies on main, with a package
> test of the authored seed against root-loaded exports. The isolated
> D0 and that test do not establish official conformance-runner execution
> or landed trust.

### 6.1 Two public checked-law obligations

`Algorithm.LinearAlgebra.NatMatrix` must export both Transparent
checked theorems. The `m × n` matrix acts on the **vector** operand:
additivity compares its image of `vector_add n x y` with addition of
its two images, while homogeneity compares its image of a scaled
vector with scaling its image by the same natural `factor`. These
are structural `Equal (Vec Nat m)` claims, not a numerical
approximation or a new vector equality relation.

```ken
pub theorem matrix_vector_additive
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n) (y : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n a (vector_add n x y))
        (vector_add m (matrix_vector m n a x) (matrix_vector m n a y))

pub theorem matrix_vector_homogeneous
      (m : Nat) (n : Nat) (factor : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n a (vector_scale n factor x))
        (vector_scale m factor (matrix_vector m n a x))
```

Both laws have no side premise and apply to every natural `m`, `n`
and `factor`, including zero dimensions. The dimensions and operand
order are explicit: a length-`n` vector is mapped to length `m`;
there is no implicit resizing. This is not §4.2's public
`matrix_vector_distrib`, which adds the **matrices** at fixed `x`.
Neither a finite closed equality nor only checking the displayed
types supplies the required generic proof.

### 6.2 Proof boundary and historical evidence

Additivity reuses §15's public `dot_distrib_right`, obtained from
public `dot_comm` and `dot_distrib`. For homogeneity, §15's public
second-position sibling `dot_scale_right` follows from `dot_comm` and
`dot_scale`. Its unchanged type is:

```ken
pub theorem dot_scale_right
      (n : Nat) (factor : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat (dot n xs (vector_scale n factor ys)) (mul factor (dot n xs ys))
```

Both matrix-vector proofs descend over the matrix rows. A row step
transports the dot-product head with its corresponding checked law,
then transports the ordered tail with the induction hypothesis using
`cong` and `trans`. The existing vector and matrix operations and all
§1–5 public law types are unchanged. No axiom, new Nat law, kernel
rule, surface form, or additional import is required. The two
right-position dot laws are public under §15; all other helpers in
this proof remain private.

The Architect's detached D0 checked the two generic proof bodies and
a client on `aa6370449`: `ken check` and `ken fmt --check` returned
rc 0, two probe tests passed, no `Axiom` was added, and the scratch
trusted GlobalId set stayed 109 → 109 after loading the existing
providers and NatMatrix. Selective imports of both then-private dot
laws were refused in that historical D0; those refusals do not
describe §15's public import behavior. The separately authored seed
has independent closed `Refl` value oracles for a non-square `2 × 3`
matrix, direct applications of both new public laws, and one false
equation after a fresh accepted prefix; its closed instances do not
prove generic linearity. The D0 checked proposed proofs in isolation;
both checked exports and a root-loaded package test of the seed have
since landed on main. The D0
and package test do not establish official conformance-runner execution
or landed trust.

## 7. Transpose is adjoint to matrix-vector application

> **Section 7 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-TRANSPOSE-ADJOINT).** Architect checked the
> generic proof in an isolated D0 on `54f68d3cc` with no new `Axiom`,
> `ken check` and `ken fmt --check` rc 0, and identical scratch
> `trusted_base()` GlobalId sets (109 → 109). The earlier spec-and-seed
> candidate did not deliver the §7 catalog export. The checked law,
> seed and package-owned test are now on main. Its earlier candidate-local
> checks are not official conformance-runner execution or landed trust.

### 7.1 One premise-free public law

`Algorithm.LinearAlgebra.NatMatrix` must export the following Transparent
checked theorem. An `m × n` matrix acts on a length-`n` vector `x`;
its length-`m` image is dotted with `y`. Transposing the matrix
instead lets `y` act through an `n × m` matrix, and its length-`n`
image is dotted with `x`. Both results are exact naturals.

```ken
pub theorem transpose_adjoint
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n) (y : Vec Nat m)
    : Equal Nat
        (dot m (matrix_vector m n a x) y)
        (dot n x (matrix_vector n m (transpose m n a) y))
```

There is no premise or nonzero-dimension condition. The law holds for
all `m` and `n`, including zero rows or zero columns, without reversing
row order or exchanging `x` and `y`. It is an equality of the two
natural dot results, not an equality of vectors or matrices. Its
argument order is dimensions first, then `a`, `x`, `y`. A closed
example cannot prove the universal theorem.

### 7.2 Proof boundary and historical evidence

The new `dot_zero_columns` handles the zero-row base. The new
`transpose_cons_image` identifies the transposed image after adding a
row: the leading component of `y` scales that row and the tail acts
through the remaining columns. Both are **private** proof helpers,
not additional public laws. The proof reuses public `dot_comm` and
Nat multiplication commutativity, plus the now-public §15 laws
`dot_scale_right` and `dot_distrib_right` and Nat addition's zero law;
`cong`, `sym`, and `trans` transport the equalities. Its public type
has no added premise, import, operation, kernel rule, or scalar tier.
The §1–6 operation and law types and all other private helper
visibilities remain unchanged. The §7 checked export and its
then-current package law count are on main.

The closed seed uses the non-square `2 × 3` matrix with rows
`[1,2,3]` and `[4,0,1]`, `x = [2,1,3]`, and `y = [1,2]`. Separate
closed calculations give both sides as 35; the theorem is also applied
independently of those value controls. With only `y` replaced by
`[2,1]` on the right, that side becomes 37 while the left stays 35.
An isolated refused claim follows a fresh fully accepted prefix and
uses the same `Proved` form as the accepted true `Equal Nat` value
controls. `Refl` is not a proof of `Equal Nat` here, even for two
closed equal naturals; it is appropriate for a structural `Vec`
equality such as the closed transpose oracle. The refusal tests this
false swapped-`y` equality, not a generic limit on the theorem.

Architect's D0 established proof feasibility and isolated client
behavior on a scratch catalog overlay; that historical check did not
establish a shipped §7 export or official seed execution. The checked
law, authored seed and package test are now on main. Neither earlier
candidate-local checking nor the historical D0 establishes official
conformance-runner execution or landed trust. No rational, signed,
semiring-general, or approximate matrix law is asserted.

## 8. Transposing the square identity preserves its entries

> **Section 8 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-IDENTITY-SYMMETRIC).** Architect's isolated
> D0 on exact landed base `18e269f3205be0d6c1d0ab3e776960a824ae2646`
> checked the existing theorem with public visibility, `ken check` and
> `ken fmt --check` rc 0, and equal scratch `trusted_base()` identity
> sets 109 → 109. Its public catalog export, closed seed and package-owned
> test are on main. Neither D0 nor the package test is official
> conformance-runner execution or a landed trust measurement.

### 8.1 One checked law, promoted in place

`Algorithm.LinearAlgebra.NatMatrix` must expose its already checked
private `transpose_identity` proof as a **public Transparent theorem**.
Its name, type and body remain unchanged; the catalog moves the whole
declaration out of the private helper region and places it directly
after `transpose_adjoint`, before `matrix_add_assoc_cons`, with only
the `pub` visibility prefix added. It must not publish a wrapper or
second spelling. Its exact public type is:

```ken
pub theorem transpose_identity
      (n : Nat)
    : Equal (Vec (Vec Nat n) n) (transpose n n (identity n)) (identity n)
```

For every `n`, transposing the `n × n` matrix built by `identity n`
yields exactly that indexed matrix, including `n=Zero`. The equality
is **structural on `Vec` entries**, not equality modulo permutation
or an assumption that every square matrix is symmetric. The theorem
needs no index positivity premise or new operation. It is distinct
from §1.3's `transpose_invol`, which transposes *twice*, and from
§7's `transpose_adjoint`, which equates natural dot results. This
visibility promotion adds one public law, taking the package from
eight operations and twenty-one laws (twenty-nine public names) to
eight operations and twenty-two laws (thirty public names). All
§1–§7 public operation and law types remain byte-identical.

The original proof inducts on `n`, using a zero row over the smaller
identity and the induction hypothesis to recover the trailing rows
when the successor identity is transposed. Existing private
`transpose_zero_prefix_rows`, `zip_zero_map`, `prepend_zero`, and
`repeat` remain private. The existing recursive reference and the
private consumer `row_right_identity` still call the **same**
`transpose_identity` name and type; moving it to the public law
block does not replace or duplicate its body. No new helper,
postulate, kernel rule or surface feature is introduced. Its type
mentions only the already public `transpose`, `identity`, `Vec` and
`Nat`.

### 8.2 Closed discriminator and evidence boundary

The closed seed applies the law at `n=3`. It independently computes
`identity three` and `transpose three three (identity three)` as
the same explicitly constructed `3 × 3` identity, each with `Refl`.
Closed `Equal (Vec (Vec Nat three) three)` goals use `Refl`, **not**
`Proved`: Architect's D0 refused `Proved` even for a true closed
matrix equality. This distinguishes the proof-form boundary from
the law's actual content.

A separate `2 × 2` upper-triangular matrix with rows `[1,2]` and
`[0,1]` transposes to rows `[1,0]` and `[2,1]`. The accepted prefix
computes that transpose with `Refl` and includes the same-form true
control `upper = upper` with `Refl`. An isolated claim that
`transpose two two upper = upper` must then be refused at **its own**
`Refl`, after a fresh fully accepted prefix. The false matrix claim
is not a consequence of the identity-specific law; the true control
with the same proof form and the independently computed transpose
isolate its false content. Closed instances do not prove the generic
`n` theorem.

Architect D0 checked the public theorem's module ownership and
Transparent status, a generic public client, private-import refusals
for all four direct helpers, and one D0 test. The existing
`cat_linear_algebra_nat_matrix` visible-name inventory receives a
matching one-name update: twenty-nine to thirty public names with
`transpose_identity` as the additional visible name. The package-owned
§8 test checks the complete accepted seed and its isolated false claim. The D0 patch
SHA-256 is
`74cff3e2237167533ec8324c0193ab140b871662e3cd7cf394635f46f0a1db4a`.
These scratch checks are not package-test execution on the landed
§8 source or official conformance. The §8 checked export, seed and
package-owned test are on main; the historical D0 does not establish
a landed trust measurement. Neither this visibility promotion nor a
closed symmetric example grants symmetry to an arbitrary matrix.

## 9. Natural scaling acts on vector sums and scalar products

> **Section 9 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-VECTOR-SCALE-ACTION).** Architect's isolated
> AC-0 on `524ea2cfd` checked four generic proofs with rc 0, no new
> `Axiom` or premise, and equal scratch `trusted_base()` identity sets
> 114 → 114. The four §9 exports, closed seed and package-owned test
> are now on main. Isolated D0 and earlier candidate-local tests do
> not establish official conformance-runner execution or a measured
> landed trust result.

### 9.1 Four public checked-law obligations

`Algorithm.LinearAlgebra.NatMatrix` must export exactly these four
public Transparent theorems. The argument order follows
`vector_scale n factor xs`: the dimension comes first, then natural
factors and then the length-indexed vectors. They belong together
after `vector_add_assoc` and before `matrix_vector_additive`, without
moving any §1–§8 declaration or changing its type.

```ken
pub theorem vector_scale_distrib
    (n : Nat) (x : Nat) (u : Vec Nat n) (v : Vec Nat n)
  : Equal
      (Vec Nat n)
      (vector_scale n x (vector_add n u v))
      (vector_add n (vector_scale n x u) (vector_scale n x v))

pub theorem vector_scale_factor_distrib
    (n : Nat) (x : Nat) (y : Nat) (u : Vec Nat n)
  : Equal
      (Vec Nat n)
      (vector_scale n (add x y) u)
      (vector_add n (vector_scale n x u) (vector_scale n y u))

pub theorem vector_scale_compose
    (n : Nat) (x : Nat) (y : Nat) (u : Vec Nat n)
  : Equal
      (Vec Nat n)
      (vector_scale n (mul x y) u)
      (vector_scale n x (vector_scale n y u))

pub theorem vector_scale_one
    (n : Nat) (u : Vec Nat n)
  : Equal (Vec Nat n) (vector_scale n (Suc Zero) u) u
```

The first law scales each component of `vector_add n u v` and equals
adding the separately scaled vectors. The second distributes a sum of
natural factors over one vector; it is not a second vector-argument
law. The third composes two scalar actions in the written `x` then `y`
order, matching `mul x y` on the left. The last identifies the
`Suc Zero` action. Every law is structural `Equal (Vec Nat n)` for
all `n`, including zero, without a nonempty-vector premise. These
are not additional operations or runtime-cost claims, and a closed
example cannot establish their generic proof bodies.

### 9.2 Proof boundary and closed discriminator

`vector_scale` is the existing map of `mul factor`, while
`vector_add` zips componentwise `add`. The checked Nat laws
`mul_add_distrib_r`, `mul_add_distrib_l`, `assoc for mul` (in the
symmetric direction), and `one_l for mul` supply the four head
steps respectively. The single new helper `vector_cons_eq` transports
equal heads and tails through `VCons` and remains private in the
module's helper tail, immediately before `fn prepend` after
`vector_add_cons`. A client cannot import it. The proof needs no new
import, axiom, primitive, kernel or surface rule; all §1–§8
operations and public law types remain unchanged. Adding the four
public laws takes the package from eight operations and twenty-two
laws (thirty names) to eight operations and twenty-six laws (thirty-four
names); the package's public-inventory test must be updated when the
catalog half is assembled.

The closed seed uses `n=2`, factors `x=2` and `y=3`, and vectors
`u=[1,2]`, `v=[3,0]`. Applying each public law and independently
computing both sides with `Refl` gives `[8,4]`, `[5,10]`, `[6,12]`,
and `[1,2]` in order. On the same inputs,
`vector_add two (vector_scale two two u) u` computes to `[3,6]`,
not `[5,10]`. The isolated dropped-scale claim about
`vector_scale two (add two three) u` must be refused at its own
`Refl` after a fresh accepted prefix; a same-scope true claim with
the second scaled operand restored must be accepted. This separates
false content from a proof-shape or scope failure. The finite
calculations delimit the law but do not replace its generic proof.

Architect's isolated D0 on `524ea2cfd` checked the four generic
bodies and public clients, confirmed Transparent module ownership,
no new `Axiom` or premise, equal scratch trusted identity sets
114 → 114, and selective-import refusal for `vector_cons_eq`. The
scratch accepted client and false-claim refusal are AC-0 evidence,
not a shipped §9 conformance run. The §9 catalog code, inventory
update, closed seed and package test are now on main. The historical
§9 spec-only turn ran no Ken test;
its isolated D0 and candidate-local checks did not establish official
conformance-runner execution or a measured landed trust result.

## 10. Zero vectors and four unit laws

> **Section 10 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-VECTOR-ZERO-UNIT).** Architect AC-0 on exact
> base `42ba094f3` checked generic proofs with `ken check` and
> `ken fmt --check` rc 0, no new `Axiom`, and equal scratch
> `trusted_base()` identity sets 109 → 109. That is isolated design
> evidence, not a measurement of landed trust. The §10 operation and
> four checked laws, authored seed and package-owned test are on main.
> Neither scratch D0 nor that test establishes official conformance-
> runner execution, fresh CI or a measured landed trust result.

### 10.1 Public definition and premise-free checked laws

The new public Transparent `vector_zero (n : Nat) : Vec Nat n`
belongs to `Algorithm.LinearAlgebra.NatMatrix` immediately after
`vector_scale`
(§1.2). It returns `repeat Nat n Zero`, using the module's existing
**private** generic `repeat`; it does not publish `repeat` or move it
to `Data.Vector.Vector`. At zero length the result is `VNil Nat`.

The module must export four public Transparent theorems in the order
below, immediately after `vector_scale_one` and before
`matrix_vector_additive`. The existing private `dot_zero_left` is
**promoted**, not duplicated as an alias: its private block is removed
and its public declaration occupies the fourth slot above. Its
conclusion now names `vector_zero n`, which unfolds to its previous
`repeat` form. Its proof body and private callers remain unchanged.

```ken
pub theorem vector_add_zero_left
    (n : Nat) (u : Vec Nat n)
  : Equal (Vec Nat n) (vector_add n (vector_zero n) u) u

pub theorem vector_add_zero_right
    (n : Nat) (u : Vec Nat n)
  : Equal (Vec Nat n) (vector_add n u (vector_zero n)) u

pub theorem vector_scale_zero
    (n : Nat) (u : Vec Nat n)
  : Equal (Vec Nat n) (vector_scale n Zero u) (vector_zero n)

pub theorem dot_zero_left
    (n : Nat) (xs : Vec Nat n)
  : Equal Nat (dot n (vector_zero n) xs) Zero
```

Every statement is structural `Equal` for **all** natural `n`,
including zero, and has no validity, nonempty-vector or other
premise. The first two laws give `vector_zero n` as the left and
right unit of `vector_add`; scaling any vector by `Zero` yields that
zero vector; its dot product with any aligned vector is natural
`Zero`. They assert no commutative-monoid instance and change no
§1–§9 public operation or law type.

### 10.2 Proof route, private boundary and closed discriminator

Both unit proofs match on the written vector `u`, refining its
index so the private `repeat Nat n Zero` unfolds in each successor
case. On the left, the head is `add Zero a` and uses the existing
checked `(proof zero_l for add) a`; on the right, `add a Zero`
reduces definitionally, so `cong` transports the tail equality.
The scaling proof uses `(proof zero_l for mul) a` at each head.
The promoted dot-zero proof keeps its existing body: `vector_zero n`
is definitionally the former `repeat Nat n Zero`, so the four private
callers of `dot_zero_left` remain valid. `repeat`, `vector_cons_eq`,
`vector_add_cons` and the other helper declarations stay private.
These proof routes add no axiom, kernel or surface requirement.

A later CV-authored seed can take `n = 2`, `u = [1,2]` and check both
unit results as `[1,2]`, the scale-zero result and `vector_zero two`
as `[0,0]`, and the dot-zero result as `Zero`. At that closed length,
the Vec equalities accept `Refl`; the true `Equal Nat` dot-zero
claim uses `Proved`, not `Refl` (the latter is refused for this goal
shape). An empty-vector `Equal (Vec Nat Zero)` control also accepts
`Proved`. A refused same-scope `Equal (Vec Nat two)` claim that
`vector_scale two Zero u = u` must be paired with the accepted
same-form `vector_scale two (Suc Zero) u = u` control. The former
has `[0,0]` against `[1,2]`; the latter holds. An optional false
natural dot-zero claim must use `Proved` so its refusal tests the
value rather than an invalid `Refl` proof shape. Finite cases do not
replace the generic checked laws, and no seed is authored or run by
this spec-only turn.

The §9 public inventory on this base is eight operations and
twenty-six laws (thirty-four names). Adding `vector_zero` and
exporting the four theorems above yields **nine operations and thirty
laws, thirty-nine public names** when the catalog half is assembled.
The new names are owned by `NatMatrix`, not by `Data.Vector.Vector`;
`repeat` remains private. The exact-public-inventory package test
must advance to thirty-nine names with the catalog child. Architect
AC-0 measured this roster and equal scratch trust identities, not
candidate-local package tests, official conformance, CI or landing.
§11 advances the roster to nine operations and thirty-three laws,
forty-two public names.

## 11. Zero annihilation for dot, scaling and matrix application

> **Section 11 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-ZERO-ANNIHILATION).** Architect AC-0 on exact
> base `a39d385c8` checked the three proposed generic proof bodies in
> scratch with no new `Axiom` and equal `trusted_base()` identity sets
> 109 → 109. The assembled candidate contains all three checked §11
> catalog laws, CV's authored seed and the package-owned test.
> Foundation's named package test reported 7/7 on this content; the
> seed was package-tested. That result does not establish official
> conformance-runner execution, and none is claimed here. Neither that
> candidate-local test nor scratch AC-0 establishes CI,
> publication, landing or a measured landed trust result.

### 11.1 Three premise-free public checked laws

`Algorithm.LinearAlgebra.NatMatrix` must export these three Transparent
checked theorems, in this order, immediately after `dot_zero_left`
and before `matrix_vector_additive`. Each parameter follows its
operation's argument order. The laws hold for every natural dimension,
including zero, with no premise or change to any §1–§10 operation or
public law type.

```ken
pub theorem dot_zero_right
      (n : Nat) (xs : Vec Nat n)
    : Equal Nat (dot n xs (vector_zero n)) Zero

pub theorem vector_scale_zero_vector
      (n : Nat) (factor : Nat)
    : Equal (Vec Nat n) (vector_scale n factor (vector_zero n)) (vector_zero n)

pub theorem matrix_vector_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec Nat m) (matrix_vector m n a (vector_zero n)) (vector_zero m)
```

`dot_zero_right` places the zero vector on the **right** of `dot`;
it is not a duplicate spelling of §10's left-zero law.
`vector_scale_zero_vector` scales the zero vector by **any** natural
factor, distinct from §10's `vector_scale_zero`, which scales any
vector by the particular factor `Zero`. `matrix_vector_zero`
sends the zero vector of length `n` to the zero vector of length `m`
for any indexed `m × n` matrix, not merely a square or zero matrix.
All three conclusions are structural `Equal` over their indicated
carriers; there is no nonzero-dimension exception, new scalar tier,
semiring abstraction, kernel rule, surface form or postulate.

### 11.2 Proof boundary and closed discriminator

The right-zero dot law is derived directly by `dot_comm n xs
(vector_zero n)` followed by §10's `dot_zero_left n xs`.
`vector_scale_zero_vector` matches on the **written `n`**, which
occurs in both sides of its indexed goal; the base case is empty,
and the successor transports its tail induction hypothesis under
`VCons Nat k Zero` using `cong`. Its head is `mul factor Zero`,
which reduces to `Zero` because `mul` recurses on its second argument.
No `mul::zero_r` is available to this module or required by the
proof; the law does not borrow a new public multiplication lemma.
`matrix_vector_zero` uses the symmetry of
`vector_scale_zero n (vector_zero n)` to express its input as the
zero scaling of itself, then `matrix_vector_homogeneous` at factor
`Zero`, followed by `vector_scale_zero` at length `m` on the image.
It has no match of its own. The existing `repeat` and
`vector_cons_eq` remain private; none of these laws exports a helper
or changes the earlier private proof boundary.

For a closed discriminator take `n = m = two`,
`u = [1,2]`, `zero2 = [0,0]`, and the nonzero matrix with rows
`[1,2]` and `[2,1]`. Its image of `u` is `[5,4]`, not `zero2`;
its image of `zero2` is `zero2`. After a fresh accepted prefix
that applies all three public laws, append alone the false claim
`matrix_vector two two a u = zero2` using `Refl`; it must refuse at
its own proof span. The otherwise identical claim with `zero2`
as the input, also using `Refl`, is an accepted same-form control.
Architect's D0 measured this proof-form distinction: `Proved`
refuses even the true vector-equality control, so it cannot serve
as the negative's discriminating proof form. A closed true
`Equal Nat` dot-zero claim likewise does not accept `Refl`; apply
`dot_zero_right` to establish the generic dot equality instead.
These finite rows separate values and proof forms; they do not
replace the generic checked theorems or claim a seed was run.

The §11 roster is nine operations and thirty-three laws, forty-two
public names. Section 12 advances it to ten operations and thirty-six
laws, forty-six public names; the three new laws do not alter §11's
three law types.

## 12. The zero matrix and the unit of matrix addition

> **Section 12 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-MATRIX-ZERO-UNIT).** Architect AC-0
> `evt_1dgts6nkb7ky2` checked the four public declarations and generic
> clients in scratch on exact base
> `f53d7cfb5bee6a082328d2246827f5ce46cc1130`: `ken check` and
> `ken fmt --check` rc 0, no added `Axiom`, and equal trusted-base
> `GlobalId` identity sets 109 → 109, measured across the provider
> closure and NatMatrix. These are isolated D0 measurements, not
> checks on this Spec child or an assembled candidate. They establish
> neither official conformance-runner execution, CI, publication,
> landing nor measured landed trust. CV owns the separate seed;
> Foundation owns the catalog export and package tests.

### 12.1 Public zero matrix and three premise-free checked laws

`Algorithm.LinearAlgebra.NatMatrix` must export the following four
public Transparent declarations. `matrix_zero` immediately follows
`matrix_add` (§4.1). The three theorems follow `matrix_vector_zero`
(§11.1) in the order displayed, before `matrix_vector_additive`.
Their public types are exactly:

```ken
pub fn matrix_zero (m : Nat) (n : Nat) : Vec (Vec Nat n) m

pub theorem matrix_add_zero_left
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_add m n (matrix_zero m n) a) a

pub theorem matrix_add_zero_right
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_add m n a (matrix_zero m n)) a

pub theorem matrix_vector_zero_matrix
      (m : Nat) (n : Nat) (v : Vec Nat n)
    : Equal (Vec Nat m) (matrix_vector m n (matrix_zero m n) v) (vector_zero m)
```

`matrix_zero m n` has `m` rows, each the `vector_zero n` of §10.
The two matrix-add laws give it both unit orientations for every
indexed `m × n` matrix. `matrix_vector_zero_matrix` fixes the
**matrix** to zero and leaves its length-`n` vector arbitrary;
it complements §11's `matrix_vector_zero`, which fixes the input
**vector** to zero and leaves the matrix arbitrary. All three laws
hold for every `m`, `n`, and well-typed operand, including zero
dimensions, without a premise. At `m = Zero`, the zero matrix and
matrix-add results are `VNil (Vec Nat n)`; the matrix-vector result
is `VNil Nat`, the value of `vector_zero Zero`. No nonempty-row or
nonzero-column exception is implied.

### 12.2 Proof boundary, public roster and closed discriminator

`matrix_zero` repeats `vector_zero n` through the existing private
`repeat (Vec Nat n) m`. The left unit matches on the **written**
matrix `a` and lifts §10's `vector_add_zero_left` across each row
with `cong`, `trans`, and its tail induction hypothesis. The right
unit composes `matrix_add_comm m n a (matrix_zero m n)` with the
left unit; it is a public law rather than a client obligation to
compose commutativity. The zero-matrix action matches on the
**written** row count `m`: each successor result uses the checked
`dot_zero_left n v` at its head and the induction hypothesis at
its tail, transported through the existing private `vector_cons_eq`.
`repeat` and `vector_cons_eq` remain private. No new helper,
import, `Axiom`, kernel or surface rule is required, and no
§1–§11 operation or law type changes.

The §12 public roster specifies **ten operations and thirty-six laws,
forty-six public names**: `matrix_zero` adds one operation to §11's
nine, and these three laws add to §11's thirty-three. The exact
public-inventory test must advance with the catalog child, not
assert these exports are already landed on this Spec-only child.

The closed seed must apply each of the three laws both to a nonzero
`2 × 2` example and to a zero-row matrix, for six public-law
applications. A direct `matrix_zero two two` value row checks its
two zero rows. A same-form `Refl` control equates
`matrix_add two two (matrix_zero two two) a` with the nonzero `a`;
the isolated false claim keeps that sum and proof form but replaces
the right side with `matrix_zero two two`. Architect's D0 accepted
the control and refused the false claim; `Proved` refused both
`Equal (Vec …)` claims, so it cannot distinguish their values.
These closed rows delimit the unit laws and proof-form boundary;
they do not replace the checked generic proofs.

## 13. The zero matrix absorbs matrix products

> **Section 13 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-MATRIX-PRODUCT-ZERO).** Architect's final AC-0
> `evt_8b7cdkzcb58c` followed Foundation's scratch probe on exact
> base `165a98acec79d5e367bfeaa5472e0fd9149313fb`: the probe
> passed 2/2, with equal trusted-base
> `GlobalId` identity sets 109 → 109 and no added `Axiom` line. The
> initially named regression set reddened at its exact public-name
> inventory (46 instead of the ruled 49); the unpatched base passed
> that test 7/7. The final ruling requires the catalog child to
> advance the inventory pin. This scratch evidence is not a check of
> this Spec child or an assembled candidate, nor official conformance,
> CI, publication, landing or measured landed trust.

`Algorithm.LinearAlgebra.NatMatrix` must export three public
Transparent checked laws immediately after `matrix_vector_zero_matrix`
(§12.1), before `matrix_vector_additive`, in the following order.
They require no premises, including when any dimension is zero:

```ken
pub theorem matrix_product_zero_left
      (m : Nat) (n : Nat) (p : Nat) (b : Vec (Vec Nat p) n)
    : Equal (Vec (Vec Nat p) m) (matrix_product m n p (matrix_zero m n) b) (matrix_zero m p) =

pub theorem matrix_product_zero_right
      (m : Nat) (n : Nat) (p : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat p) m) (matrix_product m n p a (matrix_zero n p)) (matrix_zero m p) =

pub theorem transpose_zero
      (m : Nat) (n : Nat)
    : Equal (Vec (Vec Nat m) n) (transpose m n (matrix_zero m n)) (matrix_zero n m) =
```

The left law fixes the **left factor** to `matrix_zero m n`,
leaving the indexed right factor `b` arbitrary. The right law
fixes the **right factor** to `matrix_zero n p`, leaving `a`
arbitrary. Both produce the `m × p` zero matrix; neither assumes
a square product or a nonzero dimension. The third law exchanges
the two dimensions when transposing the zero matrix. It is public:
clients can state the transpose/zero equation without unfolding
private vector repetition or transpose steps. The checked proofs
reuse the existing private `columns_zero_row` on the left and
`zero_width_repeat` for the zero-row transpose case. The new
`map_repeat` and `zero_columns_row` remain private proof helpers.
No §1–§12 operation or law type, kernel rule, surface form or
trusted assumption changes.

The §13 roster has **ten operations and thirty-nine laws,
forty-nine public names**: these three laws add to §12's thirty-six
without adding an operation. The exact public-inventory test must
name all three new exports; a 46-name exact pin rejects them even
when their proofs check.

The closed seed applies each product law to a nonzero `2 × 2`
matrix and to a zero-row matrix, and `transpose_zero` at dimensions
`(two, two)` and `(Zero, two)`. Its isolated false row claims that
`matrix_product two two two a (identity two)` equals
`matrix_zero two two` by `Refl`; the accepted same-form control
replaces only `identity two` with `matrix_zero two two`. The
identity product retains the nonzero `a`, so this refusal separates
the factor from the zero-factor case. Architect's scratch D0
measured `Refl` refusing the false row and accepting the control;
`Proved` refused both, so it is not a discriminator for this
structural vector equality. These closed cases bound the claim;
they do not substitute for checked generic proofs or establish
execution of the separate conformance seed.

## 14. A zero self-dot characterizes the zero vector

> **Section 14 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-DOT-SELF-ZERO).** Architect's final AC-0
> `evt_6dh0j23ng4qg7` ruled from two disposable scratch runs on
> exact base `4090b2b45`. The public law and a generic client checked;
> the trusted `GlobalId` sets were 109 at compiler, providers and
> `NatMatrix`, with `NatMatrix` equal to providers. The scratch Axiom
> and postulate counts stayed at base (1 → 1 and 0 → 0). The second
> run corrected the proof-form harness against the same package source,
> not an independent implementation. These observations are not tests
> of this Spec child or an assembled candidate, official conformance,
> CI, publication, landing or measured landed trust.

`Algorithm.LinearAlgebra.NatMatrix` must export one public Transparent
checked theorem immediately after `dot_zero_right` in the dot section:

```ken
pub theorem vector_zero_of_dot_self_zero
      (n : Nat) (v : Vec Nat n)
    : Equal Nat (dot n v v) Zero → Equal (Vec Nat n) v (vector_zero n)
```

The curried premise is an equality of the natural self-dot with `Zero`;
the conclusion is structural equality of the indexed vectors for
**every** length `n`, including `Zero`. No nonzero-length, component
positivity, validity or additional arithmetic premise is required.
The conclusion does not identify vectors of different lengths. Along
with §10's left-zero and §11's right-zero dot laws, this gives the
zero vector's self-dot characterization without changing the earlier
laws or the definition of `dot`.

The generic proof matches on the written vector. The empty case
returns equality of two empty vectors. In the successor case,
`dot (Suc k) (VCons Nat k x tail) (VCons Nat k x tail)` reduces to
`add (mul x x) (dot k tail tail)`. The public Nat Arithmetic laws
`add::eq_zero_l` and `add::eq_zero_r` extract zero equalities for
its two summands through `(proof eq_zero_l for add)` and
`(proof eq_zero_r for add)`; the private NatMatrix theorem
`mul_self_eq_zero` turns the first into `Equal Nat x Zero`.
Recursion on `tail` uses the second to show
`Equal (Vec Nat k) tail (vector_zero k)`. The existing private
`vector_cons_eq` combines the head and tail equalities.
`mul_self_eq_zero` remains a private NatMatrix zero-inversion helper
after its private `add_shuffle`;
the two add-zero inversion laws are public attached proofs from
`Data.Numeric.Nat.Arithmetic`, not private NatMatrix helpers.
Their constructor splits are on written Nat binders, not a computed
dot; `add` and `mul` recurse on their second argument, so a
successor summand or a successor square cannot equal `Zero`. Beyond
the two attached Nat exports, no new kernel rule, surface form,
public NatMatrix helper, trusted assumption or §1–§13
operation/law-type change is needed.

Before §15's visibility promotion, the §14 roster is **ten operations
and forty laws, fifty public names**: this one law adds no operation to
§13's ten operations and thirty-nine laws. A closed control uses two
zero entries `zeros`, whose self-dot equals `Zero` by `Proved`, then
applies the theorem to obtain vector equality. For `bumped`, with a
nonzero second entry, its self-dot equals `Suc Zero` by the same
Nat-goal proof form `Proved`. An isolated application of the theorem
with a false zero-self-dot premise must refuse; a separate claim that
the self-dot of `bumped` equals `Zero` must also refuse. The true
`bumped` self-dot is the accepted control for these Nat-goal
refusals. Scratch D0 found `Proved` unsuitable for a vector equality
control, so no vector-goal refusal is claimed here. These finite
cases delimit the checked generic law, not execution of the
CV-owned seed or a candidate gate.

## 15. Dot is linear in its second argument

> Section 15 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-DOT-RIGHT-LINEARITY). Architect's AC-0 on
> landed base `208e39926` checked the existing proof bodies after
> moving them into the public dot block, with no added `Axiom` and
> equal scratch trusted `GlobalId` sets. Both laws kept their types.
> Two independent re-privatization mutations reddened the exact
> public-inventory and import pins. These are scratch observations,
> not this Spec child's tests, official conformance, CI, publication,
> landing or a landed-trust measurement for §15.

`Algorithm.LinearAlgebra.NatMatrix` must export the following two
public Transparent checked theorems, directly after `dot_scale` and
before `transpose_invol`, in this order. Their existing proof bodies
and types are promoted without wrappers or new premises:

```ken
pub theorem dot_distrib_right
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
    : Equal Nat
        (dot n xs (vector_add n ys zs))
        (add (dot n xs ys) (dot n xs zs))

pub theorem dot_scale_right
      (n : Nat) (factor : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat
        (dot n xs (vector_scale n factor ys))
        (mul factor (dot n xs ys))
```

Both laws are premise-free equalities of `Nat` for every indexed
length `n`, including `Zero`. `dot_distrib_right` distributes the
second argument over `vector_add` while holding `xs` fixed;
`dot_scale_right` scales that argument by `factor`, which also
appears as the left operand of `mul` in the result. Together with
§1.3's public `dot_distrib` and §3's public `dot_scale` in the first
argument, these four public laws make the dot product bilinear over the
existing natural operations. No function equality, implicit vector
resize, signed or approximate scalar tier is asserted.

Each already-checked proof composes public `dot_comm` with its
first-argument sibling and transports the result using `trans` and
`cong`. Promoting the two laws does not expose their other private
callers, change their definitions, introduce a new `Axiom` or change
any §1–§14 operation or law type. The roster through §15 is **ten operations and forty-two laws,
fifty-two public names**: two more public laws than §14's historical
forty, with no new operation. Section 16 adds one operation and eight
laws, making the §16 roster eleven operations and fifty laws,
sixty-one public names. A closed conformance seed may independently
calculate both sides of each equality and apply the public laws; such
instances do not replace the generic checked proofs. CV owns that
separate seed and its accepted and refused cases.

## 16. Scaling a matrix by a natural factor

> Section 16 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-MATRIX-SCALE).
> The isolated AC-0 D0 on `38796115f` checked the operation and eight
> generic laws with no new local `Axiom` and equal scratch
> `trusted_base()` identity sets 109 → 109. This scratch evidence
> establishes neither an official conformance result, CI nor a
> measured landed-trust delta.

### 16.1 Operation and eight public checked-law obligations

`Algorithm.LinearAlgebra.NatMatrix` adds `matrix_scale` immediately after
`matrix_zero`. It scales each row of an `m`-row, `n`-column matrix by
`vector_scale n factor`, preserving both indexed dimensions. It then
exports eight public Transparent checked theorems together after
`transpose_identity` and before the private `matrix_add_assoc_cons`.
The order is dimensions, natural factors, then matrices. No existing
operation or law type from §§1–15 changes.

```ken
pub fn matrix_scale
    (m : Nat) (n : Nat) (factor : Nat) (rows : Vec (Vec Nat n) m)
  : Vec (Vec Nat n) m

pub theorem matrix_scale_distrib
    (m : Nat) (n : Nat) (x : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
  : Equal
      (Vec (Vec Nat n) m)
      (matrix_scale m n x (matrix_add m n a b))
      (matrix_add m n (matrix_scale m n x a) (matrix_scale m n x b))

pub theorem matrix_scale_factor_distrib
    (m : Nat) (n : Nat) (x : Nat) (y : Nat) (a : Vec (Vec Nat n) m)
  : Equal
      (Vec (Vec Nat n) m)
      (matrix_scale m n (add x y) a)
      (matrix_add m n (matrix_scale m n x a) (matrix_scale m n y a))

pub theorem matrix_scale_compose
    (m : Nat) (n : Nat) (x : Nat) (y : Nat) (a : Vec (Vec Nat n) m)
  : Equal
      (Vec (Vec Nat n) m)
      (matrix_scale m n (mul x y) a)
      (matrix_scale m n x (matrix_scale m n y a))

pub theorem matrix_scale_one
    (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
  : Equal (Vec (Vec Nat n) m) (matrix_scale m n (Suc Zero) a) a

pub theorem matrix_scale_zero
    (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
  : Equal (Vec (Vec Nat n) m) (matrix_scale m n Zero a) (matrix_zero m n)

pub theorem transpose_scale
    (m : Nat) (n : Nat) (x : Nat) (a : Vec (Vec Nat n) m)
  : Equal
      (Vec (Vec Nat m) n)
      (transpose m n (matrix_scale m n x a))
      (matrix_scale n m x (transpose m n a))

pub theorem matrix_product_scale
    (m : Nat) (n : Nat) (p : Nat) (x : Nat)
    (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n)
  : Equal
      (Vec (Vec Nat p) m)
      (matrix_product m n p (matrix_scale m n x a) b)
      (matrix_scale m p x (matrix_product m n p a b))

pub theorem matrix_product_scale_right
    (m : Nat) (n : Nat) (p : Nat) (x : Nat)
    (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n)
  : Equal
      (Vec (Vec Nat p) m)
      (matrix_product m n p a (matrix_scale n p x b))
      (matrix_scale m p x (matrix_product m n p a b))
```

The distributivity laws distinguish scaling a sum of matrices from
scaling by a sum of factors; the latter holds one matrix fixed.
Composition follows the `vector_scale` order, with `mul x y` on the
left and the `x` action outside the `y` action on the right. The last
two laws scale the first and second product arguments respectively;
transpose exchanges the dimensions. All eight are premise-free
indexed equalities, including when either dimension is zero.

### 16.2 Proof boundary and closed discriminator

Each inductive head step uses a checked vector or dot law already
owned by the module: §9's `vector_scale_distrib`,
`vector_scale_factor_distrib`, `vector_scale_compose` and
`vector_scale_one`; §11's `vector_scale_zero`; §15's public
`dot_scale_right`; or the existing private `columns_scale` for a
scaled left product row. The right product route first uses
`transpose_scale`, then the new private `columns_scale_right`, whose
head invokes `dot_scale_right`. The transpose route uses the existing
private `zero_width_repeat` at zero rows and the new private
`zip_prepend_scale` for the inductive row. Both new helpers remain
private; clients import the operation and eight laws, not the helpers.
This needs no new import, axiom, premise, primitive, kernel or surface
rule. The proposed roster grows from **ten operations and forty-two
laws (fifty-two public names)** to **eleven operations and fifty laws
(sixty-one public names)**. That count is a public-export contract,
not a claim that adding proofs removes trust inherited from imports.

For the closed discriminator, take the non-square matrix
`A = [[1,2,3],[4,5,6]]` and factor `3`. Row-wise scaling gives
`matrix_scale 2 3 3 A = [[3,6,9],[12,15,18]]`. Scaling only the first
row gives `[[3,6,9],[4,5,6]]`; adding three to every entry gives
`[[4,5,6],[7,8,9]]`. Both alternatives disagree with the true
output. A separate false claim for each alternative must refuse at
its own proof term after a fresh accepted prefix carrying the true
claim in the same form. The checked generic laws are distinct from
these finite computations.

The isolated D0 measured each of the eight law statements at closed
instances under three operation-only alternatives, with the original
generic proof bodies removed. Its factor-ignoring alternative returned
the unscaled matrix: the factor-distribution and zero laws failed on
the D0 inputs, while the other six closed instances passed. Thus the
law set rules out that alternative through these two statements, but
the measured table neither proves the other six laws generically for
a mutant nor uniquely determines `matrix_scale`. Proof bodies failing
when a definition changes do not by themselves show that a law
statement is false. The correct operation passed all eight closed
instances, and its eight generic proofs checked in that separate D0.
This is not an official conformance run, a catalog package test on the
assembled candidate or a measured landed-trust result.

## 17. Scaling a matrix scales its application to a vector

> Section 17 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-SCALE). Architect's AC-0 on exact
> landed base `cb25f536d` checked the generic law and an importing client
> without a new `Axiom`; disjoint-root trusted identity sets remained
> 109 → 109. The accepted client checked four rows, including a generic
> application and the closed `[9, 21]` values. A false `[3, 7]` claim
> refused at its own `Refl`. These are scratch D0 observations, not a
> check of this Spec child, an assembled candidate, official conformance,
> CI, publication, landing or a landed-trust measurement.

`Algorithm.LinearAlgebra.NatMatrix` must export one additional public
Transparent checked theorem, directly after `matrix_product_scale_right`
and before the private `matrix_add_assoc_cons`. Its exact name, binder
order and type are:

```ken
pub theorem matrix_vector_scale
      (m : Nat) (n : Nat) (factor : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n (matrix_scale m n factor a) x)
        (vector_scale m factor (matrix_vector m n a x))
```

For every row count `m`, column count `n`, natural factor and
well-indexed matrix and vector, scaling the **matrix** before
application gives the same length-`m` vector as scaling the result.
The `matrix_scale` application is on the left; neither the factor nor
the `Vec Nat m` result index moves. This is distinct from §6's
`matrix_vector_homogeneous`, which scales the **input vector** and
uses `dot_scale_right` on each row. The new matrix-side law uses
§3's public `dot_scale` for the row head, and recursion on the matrix
for the tail. The empty matrix gives two empty output vectors;
in the successor case `dot_scale n factor row x` equates
`dot n (vector_scale n factor row) x` with
`mul factor (dot n row x)`, while the induction hypothesis equates
the tails. Congruence under `VCons`, then transitivity, combines
both equalities. No new helper, premise, axiom, import, kernel or
surface rule is needed. The public type is an indexed structural
`Equal`, not a scalar dot-product equality or a runtime-cost claim.

The §§14–16 rosters above count exports **through those sections**:
§16 has eleven operations and fifty laws, or sixty-one public names.
Adding this one law and no operation gives the §17 roster **eleven
operations and fifty-one laws, sixty-two public names**. The exact
public-inventory pin must include `matrix_vector_scale`, and the
separate package-owned generic client must import and apply it.
Those consumers test the public export; they do not replace the
checked generic proof. No §§1–16 operation or law type changes.

A closed discriminator uses `m = n = 2`, `a = [[1, 2], [3, 4]]`,
`x = [1, 1]` and factor `3`. The scaled application and the scaled
unscaled-result both compute `[9, 21]`, while the unscaled
application computes `[3, 7]`. The CV-owned seed's accepted block
checks both scaled values independently and applies the public law
at this instance. On a fresh accepted prefix, its same-form false
claim that the scaled application equals `[3, 7]` must refuse at its
own `Refl`. Architect's scratch client did so with `TypeMismatch`
at that proof term. Mutating the law's right-hand side to drop the
factor or substituting `dot_scale_right` for the row-head bridge also
refused in D0; those proof failures alone do not establish that an
alternative law statement is false. The distinct closed values
witness why omitting the factor changes the intended result. These
finite probes delimit the contract but do not establish a generic
proof, a fresh exact-tip check, or execution of the separate seed.

## 18. The trace of a square matrix

> Section 18 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-TRACE).
> Architect's AC-0 `evt_54wftzbtc5k09` was measured by Foundation
> Implementer in detached scratch on
> `77a4e9907d78d48389424e4904804cfd0871ceff`: the generic
> bodies checked, exact trusted GlobalId identity sets stayed equal
> (109 → 109), the public inventory grew 62 → 67 with the five
> named additions below, and no `Axiom` or postulate was added.
> No fallback fired. The later authoring base
> `820722005a96376834415414448a9d2520327443` does not convert
> those scratch observations into a current-base check, official
> conformance, CI, publication, landing or measured landed trust.

`Algorithm.LinearAlgebra.NatMatrix` must export a public pure `trace`
operation directly after `matrix_scale` and before
`matrix_product_distrib_left`. It sums the diagonal of a square
natural matrix by recursively removing its first row and first
column. Its definition is:

```ken
pub fn trace (n : Nat) : Vec (Vec Nat n) n → Nat =
  match n {
    Zero ↦ λrows. Zero;
    Suc k ↦
      λrows.
        match rows {
          VCons _ row rest ↦ add (trace k (drop_column k k rest)) (row_head k row)
        }
  }
```

`row_head k row` selects the upper-left entry, while
`drop_column k k rest` removes the first column from each trailing
row. Those operations remain private to NatMatrix: the current
Vector package does not export its `head` or `tail`. The recursive
sum puts the minor's trace **first** and the corner **second**;
`add k (Suc Zero)` then computes to `Suc k` in the identity-law
step because `add` recurses on its second argument. The matrix
argument occurs after the result colon. Matching on `n` before
introducing `rows` as a lambda refines its indexed square type;
a matrix binder placed before the colon remains unrefined by that
match and was refused in D0 with `ExhaustivenessError` for the
apparently missing `VNil` case. This is a checked source-shape
constraint, not a new vector operation or a change to the public
Pi-type meaning.

Directly after `matrix_vector_scale` and before the private
`matrix_add_assoc_cons`, NatMatrix must export these four public
Transparent checked theorems in order. Each square matrix is bound
after the colon for the same index-refinement reason:

```ken
pub theorem trace_add
      (n : Nat)
    : (a : Vec (Vec Nat n) n)
      → (b : Vec (Vec Nat n) n)
      → Equal Nat (trace n (matrix_add n n a b)) (add (trace n a) (trace n b))

pub theorem trace_scale
      (n : Nat) (x : Nat)
    : (a : Vec (Vec Nat n) n)
      → Equal Nat (trace n (matrix_scale n n x a)) (mul x (trace n a))

pub theorem trace_transpose
      (n : Nat)
    : (a : Vec (Vec Nat n) n)
      → Equal Nat (trace n (transpose n n a)) (trace n a)

pub theorem trace_identity (n : Nat) : Equal Nat (trace n (identity n)) n
```

The laws hold at every dimension including zero, with no ordering,
nonzero or matrix-value premise. All are structural `Equal Nat`
claims. They add **one operation and four laws**: the §17 historical
roster remains eleven operations, fifty-one laws and sixty-two
public names; the §18 roster is **twelve operations, fifty-five
laws and sixty-seven public names**. No §§1–17 operation or law
signature changes.

The four proofs induct on the dimension, matching only binders.
For `trace_add`, `drop_column_add` moves the minor through the
row-wise sum; the induction hypothesis acts on both minor matrices,
and the existing private `add_shuffle` regroups the corner values.
For `trace_scale`, `drop_column_scale` moves scaling through the
minor; the induction hypothesis and the reverse of existing
`mul_add_distrib_r` combine the minor and corner. For
`trace_transpose`, `transpose_column_split` exposes the transposed
first column, `drop_column_prepend` removes the resulting prepended
column, and the induction hypothesis applies to the remaining
minor. The neutral inner transpose is rewritten by `cong`, never
matched as if it were a constructor. For `trace_identity`,
`drop_column_prepend_zero` removes the zero column, the induction
hypothesis determines the minor's trace, and adding the unit
corner on the right computes to the successor. The helper proofs
`drop_column_add`, `drop_column_scale`, `transpose_column_split`,
`drop_column_prepend` and `drop_column_prepend_zero` and the helper
functions `drop_column`, `first_column`, `row_tail` and `row_head`
stay private. There is no new public vector adaptor, helper export,
axiom, primitive, kernel or surface rule.

A closed 3 × 3 matrix `a = [[1,2,3],[4,5,6],[7,8,9]]` has
diagonal `[1,5,9]` and `trace 3 a = 15`; its first row sums to
`1+2+3 = 6` instead (X-ROW). With factor 3, the scaled trace is
`3·15 = 45`, not `3+15 = 18` (X-SCALE). The D0 accepted independent
closed value and first-row controls and rejected each false claim
at its own appended `Proved` theorem after a fresh accepted prefix.
These finite observations distinguish the diagonal sum and
multiplicative scaling from the two alternatives, but do not prove
the generic laws or execute CV's separate seed.

## 19. Exchanging product factors under a trace

> Section 19 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-TRACE-PRODUCT-COMM). Architect AC-0
> `evt_643c3q2targa0` checked the law and its private helpers in
> scratch on base `760b8eccd42a5e3161b00c42eb51b731d1be8976`:
> `ken check` and `ken fmt --check` returned rc 0, with no new
> `Axiom` or premise. An isolated open client and closed rectangular
> and square applications checked; two proof-body mutations refused
> within the declarations they changed. The probe binary had the
> same crate source as the assigned base. Architect did **not**
> measure `trusted_base()` as an identity set; the separate package
> test owes that gate. These are scratch results, not checks of this
> Spec child, a catalog or seed child, assembled candidate, official
> conformance, CI, publication, landing or measured landed trust.

`Algorithm.LinearAlgebra.NatMatrix` must export one public Transparent
checked theorem immediately after `trace_identity` and before the
private `matrix_add_assoc_cons`, as the final public law:

```ken
pub theorem trace_product_comm
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat m) n)
    : Equal Nat (trace m (matrix_product m n m a b)) (trace n (matrix_product n m n b a))
```

Both factors and both dimensions are bound before the colon. The
product `a b` has shape `m × m`, while `b a` has shape `n × n`;
each trace is therefore taken at its own dimension. The law is
premise-free for all dimensions, including zero and rectangular
factors. It concludes `Equal Nat` of trace values, not structural
matrix equality or commutativity of `matrix_product`. Unlike §18's
four dimension-inductive laws, this public theorem does not match
on a dimension: all required induction stays in private helpers.
It adds one law and no operation, taking the §19 roster to **twelve
operations, fifty-six laws and sixty-eight public names**. The §18
roster of twelve operations, fifty-five laws and sixty-seven public
names remains historical; no §§1–18 declaration or law type changes.

The checked route uses a private `row_dot_sum` that sums the dots of
corresponding rows. A private bridge `trace_row_dot_sum` expresses
`trace m (a b)` as `row_dot_sum m n a (transpose n m b)`.
`row_dot_sum_transpose` exchanges both row-paired arguments for
their transposes; public `transpose_invol` then removes the double
transpose of `b`. `row_dot_sum_comm` swaps the paired arguments,
using the existing `dot_comm` per row. Applying the trace bridge
backwards to `b a` closes the equality. The nine new helpers, two
functions and seven theorems, remain private; they introduce no
additional public operation or axiom. The square-matrix
`trace_transpose` and `transpose_product` do not by themselves
bridge the dimensions: transposing `a b` still gives an `m × m`
product, not the `n × n` product `b a` when `m ≠ n`.

For rectangular `a = [[1,2,0],[0,1,3]]` of shape `2 × 3` and
`b = [[1,0],[2,1],[0,1]]` of shape `3 × 2`, the product `a b`
is the `2 × 2` matrix `[[5,2],[2,4]]`, while `b a` is `3 × 3`.
Both traces are **9**, despite the unequal matrix shapes. For
square `c = [[1,1],[0,1]]` and `d = [[1,0],[1,1]]`, the products
are `c d = [[2,1],[1,1]]` and `d c = [[1,1],[1,2]]`; they differ
structurally, yet both traces are **3**. The accepted closed
matrix-value claims use `Refl`, and their trace-value claims use
`Proved`. On a fresh accepted prefix, a same-form `Refl` claim
that `c d` equals `d c` is refused at its own proof term with
elaborator `TypeMismatch` (E0038), “Refl expects an `Eq`-shaped
goal”. This discriminator rules out matrix commutativity; it does
not replace the generic checked proof or run the separate CV seed.

## 20. Cancellation of vector and matrix sums

> Section 20 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-ADD-CANCEL).
> Architect's AC-0 on `f3ecab2b9` checked both generic laws in a
> scratch catalog development: `ken check` returned rc 0 without a
> new `Axiom`, postulate or foreign declaration. An imported client
> checked the two closed applications and observed a false vector
> premise refusing at its own `Refl`. The D0 did **not** measure exact
> `trusted_base()` identity-set equality. The Foundation package test
> owes that gate on the assembled candidate before a Decision opens;
> a changed set stops to the Architect. Scratch checks do not attest
> this Spec child, a catalog or CV seed child, official conformance,
> CI, publication, landing or measured landed trust.

`Algorithm.LinearAlgebra.NatMatrix` must export two public checked
Transparent right-cancellation theorems. The exact public types retain
the dimension binders before the colon and place the indexed inputs and
the **sole** sum-equality premise in the dependent Pi telescope after
it:

```ken
pub theorem vector_add_cancel_right
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → (zs : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n xs zs) (vector_add n ys zs)
      → Equal (Vec Nat n) xs ys

pub theorem matrix_add_cancel_right
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → (c : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n a c) (matrix_add m n b c)
      → Equal (Vec (Vec Nat n) m) a b
```

`vector_add_cancel_right` follows `vector_add_zero_right` and
`matrix_add_cancel_right` follows `matrix_add_zero_right` in their
respective public law sequences. In each type the **same** right
summand, `zs` or `c`, appears on both sides of the premise; the
conclusion removes it and equates the original operands structurally.
There is no distinctness, positivity or nonzero-dimension requirement:
`n`, `m` and all entries may be zero. Neither conclusion follows
without its sum-equality premise.

The vector proof inducts on dimension `n`, keeping the dependent
vectors and premise inside that induction's motive rather than
matching on computed or indexed vector expressions. At `Zero`,
zero-length vector equality closes the case. At `Suc k`, private
head/tail and vector-sum views project the premise into equality
of head sums and of tail sums. The existing public Nat law
`add_cancel_r` cancels the common head summand; the recursive
`vector_add_cancel_right` cancels the common tail vector. Private
vector cons/eta equalities reassemble structural equality of the
original vectors. The matrix proof inducts on row count `m`:
its head-row equality invokes the **public vector law** at width
`n`, and its tail-row equality invokes the matrix law recursively;
private cons/eta views reassemble the matrix. There is no second
element-level cancellation proof for rows. The private projections
and views are not new public operators or premises. Only the
`add_cancel_r` import is added to the package; no §1–19 operation
or law type, kernel or surface rule changes. Left cancellation
follows from these right laws and existing add commutativity, so
§20 adds no separate left-cancellation law.

At dimension two, the equal-sum instance with `xs = ys = [1,2]`
and `zs = [0,0]` admits the vector law, and an equal pair of
`2 × 2` matrices admits the matrix law. On a fresh accepted
prefix, changing only `ys` to `[2,1]` while keeping `xs = [1,2]`
and `zs = [0,0]` makes the attempted premise equality false;
its `Refl` must refuse at that premise, before a conclusion
`[1,2] = [2,1]` is reached. These are closed client discriminators
owned by the separate CV seed, not a substitute for the checked
generic proofs. The two additions take the §19 roster of twelve
operations and fifty-six laws to twelve operations, fifty-eight
laws and seventy public names; §19's sixty-eight-name count remains
historical.

## 21. Cancellation of successor scaling on vectors and matrices

> **Section 21 status: DRAFT v0
> (SPEC-LINEAR-ALGEBRA-SCALE-CANCEL).** Architect's AC-0
> `evt_2twr47xg6kkf6` root-loaded both generic proofs in detached
> scratch on `72f02b12a`. Both owners were Transparent, three private
> helpers refused selective import, no `Axiom` was added, and exact
> trusted `GlobalId` identity sets agreed before and after NatMatrix
> (109 → 109). A proof-breaking multiplication-commutation mutation
> refused at load and was restored. These scratch results are not
> execution of this Spec child, separate catalog or CV seed children,
> assembled AC-T, official conformance, CI, publication, landing or
> measured landed trust. The §1a chain remains at zero: AC-0 preceded
> this text and caused no hard stop.

`Algorithm.LinearAlgebra.NatMatrix` must export two public checked
Transparent theorems. The dimension binders and the predecessor of
the positive factor come before the colon; inputs and their **sole**
scaled-equality premise follow in dependent Pi telescopes. Their
exact public types are:

```ken
pub theorem vector_scale_cancel
      (n : Nat) (k : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → Equal (Vec Nat n) (vector_scale n (Suc k) xs) (vector_scale n (Suc k) ys)
      → Equal (Vec Nat n) xs ys

pub theorem matrix_scale_cancel
      (m : Nat) (n : Nat) (k : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_scale m n (Suc k) a) (matrix_scale m n (Suc k) b)
      → Equal (Vec (Vec Nat n) m) a b
```

`vector_scale_cancel` follows `vector_add_cancel_right` and precedes
`vector_scale_zero` in the public law sequence;
`matrix_scale_cancel` follows `matrix_add_cancel_right` and
precedes `matrix_vector_zero_matrix`. The conclusions are structural
equalities of the original indexed vectors or matrices, not just
equality of their dimensions. The same factor
`Suc k` scales both operands, and no premise beyond their scaled
equality is needed. Dimensions may be zero, and entries may be zero.
A caller with a general factor and a separate positivity proof needs
a separate conversion to this successor form; this law neither
assumes an unprovided `Nat.Order` premise nor adds an import to
NatMatrix's existing three providers.

The vector proof uses the existing `vector_scale` map of left
multiplication by `Suc k`. The private `mul_cancel_left` commutes
both products and applies public `cancel_r for mul` to cancel the
now-right successor factor; private `map_injective` lifts entry
injectivity through `Vec` by dimension recursion, using private
`map_view` and existing vector cons/eta equalities. The matrix law
uses the **public vector law** as its injective row function and
the same private map-injectivity step over `m` rows. There is no
second per-entry matrix cancellation proof, no public left-mul or
map-injectivity helper, and no new `Axiom`, kernel or surface rule.
All §§1–20 operation and law types remain unchanged.

The successor factor is essential. Scaling `[1,2]` and `[3,4]`
by `Zero` produces `[0,0]` on both sides, so the scaled-equality
premise is inhabited, while the original vectors are unequal.
One-row matrices made from these vectors give the same
counterexample for matrix scaling. At factor two (`Suc one`), the
public vector and matrix laws cancel from a supplied scaled-equality
premise; the equal-input closed controls check. A Zero-factor
application in that same form must refuse for a factor mismatch,
not because its scaled premise is false. The D0 observed a
whole-declaration `TypeMismatch` for each such refusal, not an
expression-exact span. A separate false-conclusion control refuses
`[1,2] = [3,4]` independently. The finite pair discriminates the
factor boundary but does not prove the generic theorems or execute
the CV-owned seed.

The roster at the end of §21 was **twelve operations, sixty laws and
seventy-two public names**. The counts in §§19–21 describe those respective
steps in the contract.

## 22. The Gram trace detects zero and the Gram product is symmetric

> **Section 22 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-GRAM-TRACE-ZERO).**
> Architect AC-0 `evt_363q07ast3fb6` reports successful scratch checks on
> `4a4ce82f2`: the generic proofs and closed clients checked, the false
> premise refused, and no `Axiom`, foreign declaration or primitive was
> added. D0 did not measure trusted identity-set equality; the package test
> compares exact identities after loading the package over its providers.
> These are not official conformance, CI, or landed-trust results. The §1a
> chain stays at zero: AC-0 preceded Spec text and neither stop fired.

`Algorithm.LinearAlgebra.NatMatrix` must export two checked Transparent
laws. For `m × n` input `a`, its Gram matrix is the `m × m` product of
`a` and its transpose; there is no separate Gram operation. The exact
public types are:

```ken
pub theorem matrix_zero_of_trace_gram_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal Nat (trace m (matrix_product m n m a (transpose m n a))) Zero
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n)

pub theorem transpose_gram
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat m) m)
        (transpose m m (matrix_product m n m a (transpose m n a)))
        (matrix_product m n m a (transpose m n a))
```

The first law needs only the stated trace equality and concludes structural
matrix equality. The second is premise-free. Both allow independent `m`
and `n`, including zero dimensions. The laws follow `trace_product_comm`
in the order shown and leave §§1–21 operation and law types unchanged.
The roster is twelve operations and sixty-two laws, seventy-four public
names in total.

The existing private `trace_row_dot_sum` and public `transpose_invol`
rewrite the trace as a sum of self-dot products of the rows. The private
`row_dot_sum_self_zero` uses the existing public Nat Arithmetic proofs
`add::eq_zero_l` and `add::eq_zero_r` to split a zero sum into zero summands.
The §14 law gives a zero head row and recursion gives the zero tail. The
symmetry proof reverses the factors using `transpose_product` and removes
the double transpose with `transpose_invol`. Neither proof requires a new
Nat law, a new trusted declaration, or a kernel or surface change.

The [closed seed](../../conformance/stdlib/linear-algebra/seed-gram-trace-zero.md)
checks the 2 × 2 zero input and a rectangular 1 × 3 zero input. For
`[[1,0],[0,0]]`, the Gram trace is one, so the first law refuses when
applied with `Proved` at the false trace-zero premise. For `[[1,2],[0,1]]`,
the input differs from its transpose but its Gram product is
`[[5,2],[2,1]]`, to which the second law applies. These finite observations
distinguish the premises and the product from its input; the checked
public laws establish the generic claims.

## 23. A zero sum forces each summand to be zero

> **Section 23 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-ADD-ZERO-SUMMANDS).**
> Architect AC-0 `evt_218ra2xfqjyj5` reports that on scratch base
> `da3f45295`, checking and formatting passed, the four open clients
> checked, and the three false-premise clients refused at the premise
> `Refl`. No `Axiom` was added. The scratch package test passed its
> trusted identity-set assertion before refusing on the old roster,
> which lacked exactly the four new names. The exact trusted identities
> of the assembled candidate remain to be checked by AC-T. These results
> do not establish official conformance, CI or landing.

`Algorithm.LinearAlgebra.NatMatrix` must export four public Transparent
checked theorems. The vector pair goes immediately after
`vector_add_cancel_right` and before `vector_scale_cancel`, in this order:

```ken
pub theorem vector_add_eq_zero_left
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n xs ys) (vector_zero n)
      → Equal (Vec Nat n) xs (vector_zero n)

pub theorem vector_add_eq_zero_right
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n xs ys) (vector_zero n)
      → Equal (Vec Nat n) ys (vector_zero n)
```

The matrix pair goes immediately after `matrix_add_cancel_right` and
before `matrix_scale_cancel`, in this order:

```ken
pub theorem matrix_add_eq_zero_left
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n a b) (matrix_zero m n)
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n)

pub theorem matrix_add_eq_zero_right
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n a b) (matrix_zero m n)
      → Equal (Vec (Vec Nat n) m) b (matrix_zero m n)
```

Each law has one premise: the sum is structurally equal to the zero
vector or matrix at the stated dimensions. It concludes structural
`Equal` for the designated summand, not a conjunction or pointwise
predicate. All dimensions are allowed, including zero. The dimensions
precede the colon so the left proofs can split on the vector length or
matrix row count before taking the operands and premise.

The left proofs reuse §20's cons views and empty-length equality. In a
vector successor case, `add::eq_zero_l` gives the zero head and the
induction hypothesis gives the zero tail. The matrix proof uses the
vector law on its head row and recurses on the remaining rows. The right
proofs commute the operands, then use the corresponding left law without
another induction. The private `vector_add_eq_zero_cons` and
`matrix_add_eq_zero_cons`, in that order, go immediately after
`matrix_add_cancel_cons` and before `vec_zero_length_eq`.

No §§1–22 operation or law type changes. The roster grows to twelve
operations, sixty-six laws and seventy-eight public names. No new import,
kernel rule or surface form is required.

Open clients supply the premise explicitly and conclude equality for the
specified summand, distinguishing the four types even when closed zero
sums compute. In the closed controls, two zero vectors of length two
satisfy the premise. Changing only the right vector to `[1,0]` leaves
the left conclusion true but makes the sum `[1,0]`, so `Refl` refuses
at the premise. The scratch clients also measured that refusal when
changing only the left vector and when changing one entry of the left
2 × 2 matrix.

## 24. The trace of the zero matrix is zero

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem directly after `trace_identity` and before
`trace_product_comm`:

```ken
pub theorem trace_zero (n : Nat) : Equal Nat (trace n (matrix_zero n n)) Zero
```

The law has no premise and holds for every square dimension, including
zero. It gives the trace of `matrix_zero n n`, not `identity n`, whose
trace is `n` by §18. No earlier operation or law type changes. The
§§1–24 roster is twelve operations, sixty-seven laws and seventy-nine
public names.

Apply `matrix_scale_zero` in reverse to rewrite the zero matrix as its
own scaling by `Zero`, then lift the equality through `trace n`.
`trace_scale` brings the factor out, yielding `mul Zero` applied to the
original trace. The public Nat Arithmetic proof `zero_l for mul`
closes that equality: multiplication recurses on its second argument,
so `mul Zero` of this open trace does not reduce to `Zero` by conversion.
No new helper, import or induction is needed.

Architect AC-0 (`evt_4cc69yznrxcpn`) checked the Transparent body in
scratch on `206d4cc53`, with no new `Axiom`, foreign declaration or
primitive and with identical exact trusted `GlobalId` sets (109 → 109)
after loading the providers. Applying `trace_zero` to an open `n` checks
with result `Zero` and refuses the otherwise identical claim with result
`n`. The closed dimension-three controls give `Zero` on the zero matrix
and `3` on the identity. These are scratch results, not assembled AC-T,
official conformance, CI or landing evidence.

## 25. A Gram-kernel vector is in the kernel of the matrix

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem immediately after `transpose_gram`, as the last public
law before the private `matrix_add_assoc_cons`:

```ken
pub theorem matrix_vector_zero_of_gram_vector_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (v : Vec Nat n)
    : Equal
        (Vec Nat n)
        (matrix_vector n n (matrix_product n m n (transpose m n a) a) v)
        (vector_zero n)
      → Equal (Vec Nat m) (matrix_vector m n a v) (vector_zero m)
```

For an `m × n` matrix `a`, the sole premise says that the `n × n` product
`transpose a × a` sends `v` to zero. The conclusion says that `a` sends
`v` to zero, not that `v` is zero. This is distinct from §22, which
uses the `m × m` product `a × transpose a`; no kernel law for that
product is added here. There is no square-input or nonzero-dimension
premise.

Use `matrix_vector_product` in reverse to rewrite the premise as the
transpose applied to `a v` being zero. `transpose_adjoint` equates the
self-dot of `a v` with the dot of `v` and that transposed result.
Congruence through `dot n v` and `dot_zero_right` make the self-dot zero,
and `vector_zero_of_dot_self_zero` gives the conclusion. The proof adds
no helper or import.

Architect AC-0 (`evt_51w8rbr649att`) checked the Transparent body and
open client in detached scratch on `3c2b7066d`, with no added `Axiom`
and identical exact trusted `GlobalId` sets (109 → 109) after preloading
the three providers. At `a = [[1, 0]]`, the client open in `v` needs the
law: neither `Proved` nor `Refl` closes its conclusion under the
premise. The twin claiming that `v` itself is zero refuses. The closed
vector `[0, 1]` meets the premise but has self-dot one, so it is not the
zero vector. These scratch results do not establish assembled AC-T,
official seed execution, CI or landing.

The historical roster for §§1–25 is twelve operations, sixty-eight
laws and eighty public names. No operation or law type from §§1–24
changes.

## 26. Scaling the zero matrix leaves it unchanged

> **Section 26 status: DRAFT v1 (SPEC-LINEAR-ALGEBRA-SCALE-ZERO-MATRIX).**
> Architect AC-0 (`evt_hqct7wq2e3r`) checked the law on `9d304042b` in
> detached scratch. The exact trusted `GlobalId` identities were
> unchanged (109 → 109), with no added `Axiom`. This is not assembled
> AC-T, official conformance execution, CI, publication or landing.

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem immediately after `matrix_scale_zero` and before
`transpose_scale`, in the same fence:

```ken
pub theorem matrix_scale_zero_matrix
      (m : Nat) (n : Nat) (factor : Nat)
    : Equal (Vec (Vec Nat n) m) (matrix_scale m n factor (matrix_zero m n)) (matrix_zero m n) =
  match m {
    Zero ↦ Proved;
    Suc k ↦
      let
        old_head = vector_scale n factor (vector_zero n);
        new_head = vector_zero n;
        old_tail = matrix_scale k n factor (matrix_zero k n);
        new_tail = matrix_zero k n
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k new_head old_tail)
          (VCons (Vec Nat n) k new_head new_tail)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat n) k v old_tail)
            (vector_scale_zero_vector n factor))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat n) k new_head)
            (matrix_scale_zero_matrix k n factor))
  }
```

The zero matrix is fixed by every factor, with no premise on the factor
or either dimension. This is the matrix counterpart of
`vector_scale_zero_vector`, not the factor-zero law `matrix_scale_zero`
for an arbitrary matrix.

The proof matches on the written `m`. At `Zero`, both matrices compute
to `VNil`, and `Proved` closes the goal. At `Suc k`, congruence lifts
`vector_scale_zero_vector n factor` at the head row and the recursive
call at the tail. The existing `trans` joins the two equalities. Both
matrix operations reduce once `m` is a constructor, so no bridge lemma,
helper or new import is needed. No export is added outside NatMatrix.

In the detached D0, both the generic client and the client open in `m`
with two columns and factor three checked and cited the law. Neither
`Proved` nor `Refl` alone closes the latter goal. The fresh-prefix twin
scaling `identity two` instead refuses with `KernelRejected(TypeMismatch)`
inside its own declaration. Separate closed `Refl` controls show why:
scaling the two-by-two identity by three gives `[[3, 0], [0, 3]]`, not
the zero matrix. The closed controls do not need the law.

The §§1–26 roster is twelve operations, sixty-nine laws and eighty-one
public names. No operation or law type from §§1–25 changes.

## 27. A zero Gram product forces the zero matrix

> **Section 27 status: DRAFT v1 (SPEC-LINEAR-ALGEBRA-GRAM-ZERO).**
> Architect AC-0 (`evt_4zz19yzac7e8s`) checked the law in detached D0
> on `7b356739d` plus the law. After preloading `Core.Logic.Transport`,
> `Data.Numeric.Nat.Arithmetic` and `Data.Vector.Vector`, the exact trusted
> `GlobalId` sets were equal (109 → 109), with no added `Axiom`. These
> results are not assembled AC-T, official seed execution, CI, publication
> or landing evidence.

`Algorithm.LinearAlgebra.NatMatrix` must export this checked Transparent
law as a flat theorem, immediately after `matrix_zero_of_trace_gram_zero`
and before `transpose_gram` in the main fence:

```ken
pub theorem matrix_zero_of_gram_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat m) m) (matrix_product m n m a (transpose m n a)) (matrix_zero m m)
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n)
```

The sole premise equates the `m × m` product of `a` with its own
transpose to the `m × m` zero matrix. The conclusion is structural
matrix equality at the input shape `m × n`. The dimensions are
independent and either may be zero. This is not a law about an arbitrary
second factor or the reversed product of §25.

The proof names the product `gram`. Applying `cong` through `trace m`
to the premise gives equality between `trace m gram` and
`trace m (matrix_zero m m)`. The proof uses `trans` with `trace_zero m`
(§24) to obtain zero trace, then applies `matrix_zero_of_trace_gram_zero`
(§22) to conclude that `a` is zero. No new helper, import, operation or
export outside NatMatrix is needed.

The [seed](../../conformance/stdlib/linear-algebra/seed-gram-zero.md)
uses a client open in `a` that cites the law; neither `Proved` nor `Refl`
alone closes that row in D0. The twin replaces the transpose with an
arbitrary right factor and refuses. Separate checked controls show why:
`[[1, 0]]` times `[[0], [1]]` is `[[0]]`, but the first factor's own Gram
trace is one, and equality of that factor with zero would imply
`Equal Nat (Suc Zero) Zero`.

The §§1–27 roster is twelve operations, seventy laws and eighty-two
public names. No operation or law type from §§1–26 changes.

## 28. Left cancellation of vector and matrix sums

> **Section 28 status: DRAFT v1 (SPEC-LINEAR-ALGEBRA-ADD-CANCEL-LEFT).**
> Architect AC-0 (`evt_1197xjjvghwfx`) checked both laws in detached
> scratch on `7274dfe4a`, with identical exact trusted `GlobalId` sets
> (109 → 109) and no added `Axiom`. This is not assembled AC-T,
> official seed execution, CI or landing evidence.

`Algorithm.LinearAlgebra.NatMatrix` must export these public Transparent
checked theorems in the main fence. Place `vector_add_cancel_left`
immediately after `vector_add_zero_right` and before
`vector_add_cancel_right`. Place `matrix_add_cancel_left` immediately
after `matrix_add_zero_right` and before `matrix_add_cancel_right`.

```ken
pub theorem vector_add_cancel_left
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → (zs : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n zs xs) (vector_add n zs ys)
      → Equal (Vec Nat n) xs ys

pub theorem matrix_add_cancel_left
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → (c : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n c a) (matrix_add m n c b)
      → Equal (Vec (Vec Nat n) m) a b
```

In each law the same left summand, `zs` or `c`, appears on both sides
of the sole sum-equality premise. The conclusion equates the right
operands structurally. There is no distinctness, positivity or
nonzero-dimension requirement. Without a shared summand the implication
is false: at length one, `[1] + [0] = [0] + [1]`, but `[0]` and `[1]`
are different. The same counterexample works for `1 × 1` matrices.

Use `vector_add_comm` or `matrix_add_comm` to rewrite each side of the
premise. For vectors, commute `xs + zs` to `zs + xs`, use the premise to
reach `zs + ys`, then commute to `ys + zs`. Compose these equalities
with `trans` and apply the corresponding §20 right-cancellation law.
The matrix proof follows the same steps with `a`, `b` and `c`. No helper,
import, induction, operation or export outside NatMatrix is added.
Section 20 leaves left cancellation to clients; §28 publishes both left
forms without changing either §20 law type.

The [seed](../../conformance/stdlib/linear-algebra/seed-add-cancel-left.md)
uses open applications of both laws and controls with equal sums but
unshared left summands. An open application does not close by `Refl`:
the right operands are distinct variables, not definitionally equal.
The same conclusion can be proved by writing the commutativity and
right-cancellation steps inline.

The §§1–28 roster is twelve operations, seventy-two laws and eighty-four
public names. No operation or law type from §§1–27 changes.

## 29. The squared dot product is bounded by the product of the self-dots

> **Section 29 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-DOT-CAUCHY-SCHWARZ).**
> Architect AC-0 (`evt_37wxcre4spftv`) checked the law and its client in
> isolated D0 on `be897ec6f`. No `Axiom` was added, and the exact trusted
> `GlobalId` sets were identical (114 → 114). This is not assembled AC-T,
> official seed execution, CI, publication or landing evidence.

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem in its main fence immediately after
`vector_zero_of_dot_self_zero` and before `vector_scale_zero_vector`:

```ken
pub theorem dot_cauchy_schwarz
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Bool
        (leq_nat (mul (dot n xs ys) (dot n xs ys)) (mul (dot n xs xs) (dot n ys ys)))
        True
```

This is the natural-number Cauchy–Schwarz inequality for vectors of the
same length. It needs no premise, including at length zero or when one
self-dot vanishes. It is an inequality, not an equality in general.

`Data.Numeric.Nat.Order` must export this public checked theorem at the
end of its §2 fence, immediately after `leq_nat_suc_add_right`:

```ken
pub theorem leq_nat_add_mono
      (a : Nat)
      (b : Nat)
      (c : Nat)
      (d : Nat)
      (left : Equal Bool (leq_nat a b) True)
      (right : Equal Bool (leq_nat c d) True)
    : Equal Bool (leq_nat (add a c) (add b d)) True
```

The Order proof composes `a + c ≤ b + c` and `b + c ≤ b + d` with
`leq_nat::trans`. It uses the existing private `leq_nat_add_right_equiv`
for both steps and `leq_nat_cong_two` with commutativity of `add` to put
`b` on the right in the second step. Order adds no helper. NatMatrix
adds selective imports of `leq_nat` from `Core.Classes.LawfulClasses`
and `leq_nat_add_mono` from `Data.Numeric.Nat.Order`, in that order
immediately after the Nat Arithmetic import. Existing private copies
of addition monotonicity in NatBox, Statistics Exact and Rational stay
unchanged.

The proof uses induction with a strengthened step, not a double sum
across pairs of indices:

1. `two_mul_leq_squares` proves `ab + ab ≤ aa + bb` by recursion on the
   two natural arguments. With `a = Zero` it rewrites `mul Zero b`
   using `mul::zero_l`; with `b = Zero` in the successor arm it reduces
   directly. For paired successors of `a` and `b`, `mul_suc_suc` exposes
   the terms added to the predecessor products. `add::suc_l` and
   `add_shuffle` show that `Suc(a+b) + Suc(a+b)` and
   `Suc(a+a) + Suc(b+b)` are equal. Addition monotonicity combines that
   comparison with the induction hypothesis.
2. `dot_two_leq_self_sum` proves `x·y + x·y ≤ x·x + y·y` by induction
   on the first vector. At a cons, `add_shuffle` regroups each side;
   `leq_nat_add_mono` adds the scalar bound on the heads to the tail
   hypothesis. The empty-vector case closes by `Proved`.
3. `dot_cauchy_schwarz` also inducts on the first vector, with `Proved`
   at `VNil`. For heads `x`, `y`, write `C = xt·yt`, `A = xt·xt`, and
   `B = yt·yt` for the tail dots. `mul_add_expand` expands each product
   into a head product, a sum of two mixed terms, and a tail product.
   The head products are equal by `mul_shuffle`: `(xy)(xy) = (xx)(yy)`.
   For the mixed terms, apply the vector bound to
   `vector_scale k y xt` and `vector_scale k x yt`. The existing
   `dot_scale` and `dot_scale_right` give the cross dot `(xy)C` and the
   two self-dots `A(yy)` and `(xx)B`. This bounds the mixed sum. The tail
   comparison `CC ≤ AB` is the induction hypothesis. Two applications
   of `leq_nat_add_mono` combine the three comparisons, and
   `leq_transport` rewrites the endpoints to the original products.

The eight private NatMatrix helpers go immediately after
`mul_self_eq_zero` and before `transpose_zip_cons_empty`, in this order:
`dot_two_leq_self_sum`, `two_mul_leq_squares`, `mul_add_expand`,
`add_regroup`, `mul_shuffle`, `mul_suc_suc`, `mul_suc_left`, and
`leq_transport`. They reuse `add_shuffle` and `swap_middle`. The
corrected `leq_transport` (`evt_13arhz1csq727`) transports both operands
by congruence using the symmetric endpoint equalities, then composes the
resulting Boolean equality with the original bound. The proof needs no
square root, cancellation by a self-dot, new operation, `Axiom`, or
public export outside NatMatrix and Nat Order.

The [seed](../../conformance/stdlib/linear-algebra/seed-dot-cauchy-schwarz.md)
uses `cauchy_schwarz_open` as its law evidence. All three arguments are
open. Bare `Refl` and `Proved` did not close that goal in D0; citing
`dot_cauchy_schwarz` did. Fixing `n` to one with open vectors or open
heads, or to zero with open vectors, still did not let `Proved` close
it. With both vectors `VNil`, the goal computes and `Proved` accepts.
These are scratch observations, not required refusals of valid proofs.

The closed orthogonal pair `[1, 0]`, `[0, 1]` gives a squared dot of
zero and a self-dot product of one. The closed parallel pair `[1, 2]`,
`[2, 4]` gives one hundred on both sides. Independent computations
establish these values; the closed orthogonal law application checks
use of the theorem. `control_parallel_equality` uses `Proved` for the
closed equality. On a fresh copy of the accepted prefix, the appended
`refuse_orthogonal_equality` changes only the pair and claims the same
form of equality. Its `Proved` refused with `KernelRejected(TypeMismatch)`
within its own declaration, because zero is not one. The seed does not
pin finer spans, diagnostic wording or `GlobalId` values.

With LawfulClasses, Transport, Nat Arithmetic and Vector preloaded,
Architect D0 found identical trusted sets across loading the edited
Order and NatMatrix and after checking the accepted prefix. NatMatrix
owns the Transparent dot law, and Order owns the addition law. All
eight selective imports of individual private helpers refused with
`UnboundName` in scratch.

The §§1–29 roster is twelve operations, seventy-three laws and eighty-five
public names. No operation or law type from §§1–28 changes.

## 30. Cauchy–Schwarz for the trace inner product

> **Section 30 status: DRAFT v0 (SPEC-LINEAR-ALGEBRA-TRACE-CAUCHY-SCHWARZ).**
> Architect AC-0 (`evt_y6fpkasfpy8g`) checked the law in scratch on
> `6f9c80ab1`. This is not assembled AC-T or official conformance evidence.

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem immediately after `matrix_vector_zero_of_gram_vector_zero`.
It ended the public declaration block through §30; §31 extends that block.

```ken
pub theorem trace_cauchy_schwarz
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Bool
        (leq_nat
          (mul
            (trace m (matrix_product m n m a (transpose m n b)))
            (trace m (matrix_product m n m a (transpose m n b))))
          (mul
            (trace m (matrix_product m n m a (transpose m n a)))
            (trace m (matrix_product m n m b (transpose m n b)))))
        True
```

For two natural matrices of the same shape, this bounds the square of
`trace(A Bᵀ)` by `trace(A Aᵀ) · trace(B Bᵀ)`. It needs no premise: neither
positive dimensions nor nonzero self traces are required. It is an
inequality, not a claim that the two products agree.

The proof flattens both matrices in the same row order into vectors of
length `mul n m`. A dot of the flattened vectors is the sum of the dots of
corresponding rows. The trace of the product with the transposed second
matrix is that same sum by `trace_row_dot_sum` and `transpose_invol`.
Apply §29's `dot_cauchy_schwarz` at length `mul n m`; the cross-dot and
both self-dot equalities then let `leq_transport` rewrite the squared dot
and the product of self-dots to the two trace expressions. This reuses the
vector bound rather than combining per-row Cauchy–Schwarz inequalities.

The five NatMatrix helpers `prepend_all`, `flatten_rows`,
`dot_prepend_all`, `flatten_row_dot_sum` and `flatten_dot_trace` remain
private, after `row_dot_sum_transpose` and before `swap_middle`. The empty
prefix case uses the already imported `vec_zero_vnil`; the dot-of-prefix
step uses associativity and commutativity of natural addition. No import,
`Axiom`, kernel rule, surface feature or export outside NatMatrix is added.

The [seed](../../conformance/stdlib/linear-algebra/seed-trace-cauchy-schwarz.md)
uses `trace_cauchy_schwarz m n a b` with all four arguments open. In D0,
bare `Refl` and bare `Proved` did not close that goal; those observations
do not restrict which valid proof terms may establish the bound.

For `[[1, 0]]` and `[[0, 1]]` the two products are `0` and `1`. The
parallel pair `[[1, 2]]` and `[[2, 4]]` gives `100` on both sides and
accepts the closed equality by `Proved`. The same-form orthogonal twin
refuses because `0 ≠ 1`, not because of a proof-form limit. The two-row
pair `[[1], [0]]` and `[[0], [1]]` also gives `0` against `1`, although
each corresponding row pair gives equality at zero. Per-row equality
therefore does not imply equality for the matrices.

With LawfulClasses, Transport, Nat Arithmetic, Vector and Nat Order
preloaded, D0 measured identical exact trusted `GlobalId` sets across
loading NatMatrix (114 → 114) and after checking the accepted prefix.
NatMatrix owned no trusted identity. All five private selective imports
refused in scratch. The assembled candidate still owes AC-T.

The §§1–30 roster is twelve operations, seventy-four laws and eighty-six
public names. No operation or law type from §§1–29 changes.

## 31. The Frobenius bound for a matrix applied to a vector

> **Section 31 status: DRAFT v0.** Architect AC-0 (`evt_5pqk1ck898mht`)
> checked the law in scratch on `3b5e49714`; the relevant inputs are
> unchanged on `0140f8dab`. This is not assembled AC-T or official
> conformance evidence.

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem immediately after `trace_cauchy_schwarz` and before
`matrix_add_assoc_cons`, at the new end of the public declaration block:

```ken
pub theorem matrix_vector_frobenius_bound
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal Bool
        (leq_nat
          (dot m (matrix_vector m n a x) (matrix_vector m n a x))
          (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x x)))
        True
```

The squared length of `a x` is at most `trace(a aᵀ) · dot(x, x)`.
The Gram trace is the sum of the rows' self-dots. The result is an
inequality, not a claim that the squared length equals that product.
There is no premise: zero dimensions, zero matrices and zero vectors
are included. Clients apply `matrix_vector_frobenius_bound m n a x`.

Unlike §30's flattening proof, §31 applies `dot_cauchy_schwarz` to
each row and the same vector `x`. The private `matrix_vector_row_bound`
inducts on the row count `m`. The empty case uses `vec_zero_vnil`;
the successor case destructures the matrix binder and adds the head-row
bound to the inductive bound with `leq_nat_add_mono`. Commutativity of
addition puts the image entries in the required order, and distributivity
factors out the common `dot n x x`. The private `trace_gram_row_dot_sum`
identifies the row self-dot sum with the Gram trace by
`trace_row_dot_sum` and `transpose_invol`. The public proof transports
the resulting upper bound with `leq_transport`.

Both helpers stay private, in the order `trace_gram_row_dot_sum` then
`matrix_vector_row_bound`, immediately after `trace_row_dot_sum` and
before `drop_column_columns_cons`. No new import, `Axiom`, kernel rule,
surface feature or export outside NatMatrix is needed.

The open client cites the public law with all four binders open. A
fresh-prefix twin keeps that application but claims `Equal Nat` between
the two sides; the law supplies a Boolean bound, not a Nat equality.
That twin refused with `KernelRejected(TypeMismatch)` in D0. The bare
open `Refl` and `Proved` refusals are scratch observations only, not
requirements on which proof forms a conforming implementation may accept.

For `a = [[1, 2], [3, 4]]` and `x = [1, 1]`, the image is `[3, 7]`.
Its self-dot is `58`, the Gram trace is `30`, and the right side is
`30 · 2 = 60`. The closed bound is true, but both the equality and the
reversed bound are false. With `a = [[1, 1], [2, 2]]` and the same `x`,
both sides are `20`; the closed `Equal Nat` accepts by `Proved`. This
same-form control shows that the first closed equality fails because
`58 ≠ 60`, not because the proof form cannot establish a closed equality.

Architect's `arch_frob_d0` scratch test passed 1/1. With Vector, Nat
Arithmetic, Transport, LawfulClasses and Nat Order preloaded, the exact
trusted `GlobalId` set stayed unchanged (114 → 114) across the NatMatrix
load and after the accepted client prefix. NatMatrix owned no trusted
identity; the law is owned and Transparent, and selective imports of
both private helpers refused in scratch. This is not execution of the
assembled candidate or the conformance seed.

The §§1–31 roster is twelve operations, seventy-five laws and eighty-seven
public names. No operation or law type from §§1–30 changes.

## 32. Expanding the self-dot of a vector sum

> **Section 32 status: DRAFT v0.** Architect AC-0 (`evt_4k36tazx08s3s`)
> checked the law in scratch on `6693bb1d4`.

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem immediately after `matrix_vector_frobenius_bound` and
before `matrix_add_assoc_cons`, at the new end of the public block:

```ken
pub theorem dot_add_self_expand
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat
        (dot n (vector_add n xs ys) (vector_add n xs ys))
        (add (add (dot n xs xs) (mul (Suc (Suc Zero)) (dot n xs ys))) (dot n ys ys))
```

The self-dot of the sum is the self-dot of `xs`, plus twice the cross dot,
plus the self-dot of `ys`, in that order. There is no premise; the law
includes dimension zero. Clients apply `dot_add_self_expand n xs ys`.

The proof uses bilinearity without a new induction: `dot_distrib` splits
the left argument and `dot_distrib_right` splits both right arguments.
`dot_comm` rewrites `dot n ys xs` to `dot n xs ys`. The existing private
`add_regroup` puts the equal cross terms together; private `mul_suc_left`
and Nat Arithmetic's `one_l` proof for `mul` identify their sum with twice
the cross dot. The helpers stay private and unchanged. The proof does not
use `mul_add_expand`, `dot_two_leq_self_sum` or `two_mul_leq_squares`; these
also stay private and unchanged. No helper, import, `Axiom`, kernel rule,
surface feature or export outside NatMatrix is added.

The open client applies the theorem with `n`, `xs` and `ys` all open. In
D0, bare `Refl` did not close the goal by conversion and bare `Proved`
was rejected by the kernel. Neither result is a conformance requirement.

At `n = 1` with `xs = ys = [1]`, the sum is `[2]` and its self-dot is `4`.
Each individual self-dot and the cross dot are `1`. Dropping the doubled
cross dot leaves `2`, not `4`. On a fresh copy of the accepted prefix,
the closed twin that drops it and uses `Proved` was rejected in D0 with
`KernelRejected(TypeMismatch)` in its own declaration. The same closed
claim with the cross term retained accepted by `Proved`: the twin fails
because its equality is false, not because of a proof-form limit.

With Vector, Nat Arithmetic, Transport, LawfulClasses and Nat Order
preloaded, Architect D0 measured identical exact trusted `GlobalId` sets
(114 → 114) across the NatMatrix load and after the accepted prefix.
NatMatrix owned no trusted identity. This is scratch evidence, not
execution of the assembled candidate or the conformance seed.

The §§1–32 roster is twelve operations, seventy-six laws and eighty-eight
public names. No operation or law type from §§1–31 changes.

## 33. Moving the transpose across a trace pairing

`Algorithm.LinearAlgebra.NatMatrix` must export this public Transparent
checked theorem immediately after `trace_product_comm` and before
`matrix_zero_of_trace_gram_zero` in its §2 definition fence:

```ken
pub theorem trace_transpose_swap
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b))
```

Both matrices have shape `m` by `n`. The pairing is the same whether the
transpose is on the second factor in the `m` by `m` product or on the
first factor in the `n` by `n` product. The law equates the traces, not
the matrices. There is no premise, including when `m` or `n` is zero.
Clients apply `trace_transpose_swap m n a b`.

Let `bt = transpose m n b` and `at = transpose m n a`. The proof first
uses rectangular `trace_product_comm m n a bt` to move from the trace of
`a × bt` to the trace of `bt × a`. The latter product is square of size
`n`, so `sym` of `trace_transpose` permits transposing it under `trace n`.
Then `transpose_product n m n bt a` reverses the factors, yielding
`at × transpose n m bt`. A congruence on the right factor uses
`transpose_invol m n b` to recover `b`; a congruence under `trace n`
carries the product equality to the trace. `trans` composes the steps.
The proof does not use the private `trace_row_dot_sum`. No helper,
import, `Axiom`, kernel rule, surface feature or export outside NatMatrix
is added.

For `m = 1`, `n = 2`, `a = [[1, 2]]` and `b = [[3, 4]]`, the two traces
are both `11`. Replacing `b` by `a` only in the right product gives trace
`5`, so the altered equality is false. Architect D0 accepted the true
closed equality by `Proved` and rejected the altered equality with
`KernelRejected(TypeMismatch)`. Bare `Refl` also refused the true closed
control in scratch, so it does not distinguish the two claims there.
The open client uses the law with all four arguments open. The open twin
uses that same application but pairs `a` with itself on the right; D0
reported `KernelRejected(TypeMismatch)` for that probe. The isolated
acceptance cases must give each twin a fresh copy of the accepted prefix
and require refusal in its own declaration. D0 did not measure that
isolation or span confinement. Bare open `Refl` and `Proved` results are
not refusal requirements.

Architect AC-0 (`evt_19pes05j2bvga`) measured identical exact trusted
`GlobalId` sets (114 → 114) across the NatMatrix load and after the
accepted prefix in scratch on `622aa86e1`. This is not assembled AC-T or
official conformance evidence.

The §§1–33 roster is twelve operations, seventy-seven laws and eighty-nine
public names. No operation or law type from §§1–32 changes.
