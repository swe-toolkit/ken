# A zero Gram product forces a matrix to be zero

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §27; route through §§22 and 24.
Spec child (parallel, not assembled):
`99199c83fa1413f0ef41069d5ecb6b2227d30838`.
Architect AC-0: `evt_4zz19yzac7e8s`.

The §27 premise equates `a × transpose a` with the zero matrix. Taking
traces gives the premise of §22, which concludes that `a` is zero. The
result is structural matrix equality; the dimensions may independently be
zero. This law is not about an arbitrary right factor or the reversed
product of §25.

## Accepted open client and closed controls

The open theorem keeps `a` arbitrary and cites the new public law. The
closed controls use `pick_first = [[1, 0]]` and
`second_column = [[0], [1]]`: their product is `[[0]]`, but `pick_first`
is not zero. Its own Gram trace is one, so it does not satisfy the Gram
premise. The checked controls keep the arbitrary-product counterexample
separate from the valid zero-Gram law.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Core.Logic.Transport (cong)
import Algorithm.LinearAlgebra.NatMatrix
  (matrix_product, transpose, matrix_zero, trace, matrix_zero_of_gram_zero)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn row2 (x : Nat) (y : Nat) : Vec Nat two = VCons Nat one x (VCons Nat Zero y (VNil Nat))

const pick_first : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (row2 one Zero) (VNil (Vec Nat two))

const second_column : Vec (Vec Nat one) two =
  VCons (Vec Nat one) one (VCons Nat Zero Zero (VNil Nat))
    (VCons (Vec Nat one) Zero (VCons Nat Zero one (VNil Nat)) (VNil (Vec Nat one)))

theorem pick_first_second_column_value
    : Equal (Vec (Vec Nat one) one) (matrix_product one two one pick_first second_column) (matrix_zero one one) =
  Refl

theorem pick_first_gram_trace
    : Equal Nat (trace one (matrix_product one two one pick_first (transpose one two pick_first))) one =
  Proved

theorem pick_first_not_zero
    : Equal (Vec (Vec Nat two) one) pick_first (matrix_zero one two) → Equal Nat one Zero =
  λsame.
    cong
      (Vec (Vec Nat two) one)
      Nat
      pick_first
      (matrix_zero one two)
      (λw. trace one (matrix_product one two one w (transpose one two w)))
      same

theorem gram_zero_open_in_a (a : Vec (Vec Nat two) one)
    : Equal (Vec (Vec Nat one) one) (matrix_product one two one a (transpose one two a)) (matrix_zero one one)
      → Equal (Vec (Vec Nat two) one) a (matrix_zero one two) =
  λgram_zero. matrix_zero_of_gram_zero one two a gram_zero
```

### `stdlib/linear-algebra/gram-zero-open-in-a`

- spec: §27, with its proof route through §24 and §22.
- promise class: durable invariant.
- given: the accepted client and closed controls above.
- expect: the block accepts. `gram_zero_open_in_a` applies the public law
  with `a` open and the Gram-zero equality as its premise.
- measured: Architect AC-0 checked this exact block in D0 scratch.
- claimed: for every matrix shape, a zero Gram product implies that the
  matrix is structurally zero.
- gap: the client fixes dimensions to `1 × 2`; it does not establish the
  generic law or all dimensions by itself.
- controls: `pick_first_second_column_value` checks the arbitrary-factor
  product is zero; `pick_first_gram_trace` checks that `pick_first`'s own
  Gram trace is one; `pick_first_not_zero` shows equality with zero would
  imply `Equal Nat one Zero`.
- why: `a` stays open, so computation cannot close the result from the
  supplied premise; the client must cite the checked law.

## The open conclusion does not close by computation

For each trial, start from a fresh copy of the accepted block's imports,
constants and closed controls, omit its final `gram_zero_open_in_a`, and
append the same theorem type with only the closing changed.

```ken
theorem gram_zero_open_in_a (a : Vec (Vec Nat two) one)
    : Equal (Vec (Vec Nat one) one) (matrix_product one two one a (transpose one two a)) (matrix_zero one one)
      → Equal (Vec (Vec Nat two) one) a (matrix_zero one two) =
  λgram_zero. Proved
```

### `stdlib/linear-algebra/gram-zero-proved-refusal`

- spec: §27.
- promise class: durable invariant.
- given: the fresh accepted prefix and the same open theorem type,
  closed with `λgram_zero. Proved`.
- expect: `KernelRejected(TypeMismatch)` at the theorem.
- measured: Architect AC-0 observed this refusal in D0 scratch.
- claimed: computation alone does not establish the open conclusion.
- gap: this does not characterize all proofs of the equality.
- why: the result still depends on open `a` after the Gram premise is
  abstracted.

Use the same fresh prefix for the second trial, changing only the final
proof term to `Refl`.

```ken
theorem gram_zero_open_in_a (a : Vec (Vec Nat two) one)
    : Equal (Vec (Vec Nat one) one) (matrix_product one two one a (transpose one two a)) (matrix_zero one one)
      → Equal (Vec (Vec Nat two) one) a (matrix_zero one two) =
  λgram_zero. Refl
```

### `stdlib/linear-algebra/gram-zero-refl-refusal`

- spec: §27.
- promise class: durable invariant.
- given: a fresh accepted prefix and the same open theorem type,
  closed with `λgram_zero. Refl`.
- expect: elaborator `TypeMismatch` at the `Refl` token because the
  equality sides are not convertible.
- measured: Architect AC-0 observed this refusal in D0 scratch.
- claimed: the open conclusion is not reflexive by conversion.
- gap: no finer diagnostic wording is pinned.
- why: with open `a`, the matrix value does not compute to zero merely
  from an assumed Gram equality.

## Refuse the arbitrary-product twin

Append this theorem to a fresh copy of the full accepted block. It has the
same conclusion as §27 but replaces the transpose factor in the premise
with arbitrary `b`.

```ken
theorem refused_product_zero_forces_left_zero (a : Vec (Vec Nat two) one) (b : Vec (Vec Nat one) two)
    : Equal (Vec (Vec Nat one) one) (matrix_product one two one a b) (matrix_zero one one)
      → Equal (Vec (Vec Nat two) one) a (matrix_zero one two) =
  λproduct_zero. matrix_zero_of_gram_zero one two a product_zero
```

### `stdlib/linear-algebra/gram-zero-arbitrary-product-refusal`

- spec: §27, whose premise specifically requires `a × transpose a`.
- promise class: durable invariant.
- given: the accepted block followed by the arbitrary-product twin.
- expect: `KernelRejected(TypeMismatch)` spanning the twin declaration.
- measured: Architect AC-0 observed this exact refusal in D0 scratch.
- claimed: an arbitrary zero product does not imply that its left factor
  is zero.
- gap: the refusal alone would not show falsity rather than a missing
  proof.
- controls: at `a = pick_first` and `b = second_column`, the premise
  computes to zero by `Refl`, while `pick_first_not_zero` rules out the
  conclusion. The Gram trace control distinguishes this counterexample
  from the valid Gram premise.
- why: the twin's rejection is backed by an independent closed witness,
  not treated as evidence of falsity by itself.

Architect AC-0 also checked a wrong-value control claiming that
`pick_first`'s Gram trace is `Zero`; it refused with
`KernelRejected(TypeMismatch)`. This is supporting D0 evidence, not an
additional seed row.

## Evidence boundary

Architect AC-0 (`evt_4zz19yzac7e8s`) reports that the generic law and
client cases were checked on detached D0 based on `7b356739d`, with no
added `Axiom` and identical exact trusted `GlobalId` sets (109 → 109).
The scratch target `arch_d0_gram_zero` returned rc 0 with 1/1 test.
Those results are Architect-reported measurements, not execution of this
authored Markdown seed. CV ran no tests. The seed has not been executed
by the official conformance runner. No assembled AC-T, CI, publication,
landing or measured landed-trust result is claimed.

Clean-room provenance: no `local/refs/` or external reference
implementations were consulted. This seed is grounded in the accepted
Spec §27 child, Architect AC-0, existing §§22 and 24, and first
principles.
