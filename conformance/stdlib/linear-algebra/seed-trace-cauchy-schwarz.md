# The trace product is bounded by matrix self-traces

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §30,
`trace_cauchy_schwarz`.
Architect AC-0: `evt_y6fpkasfpy8g`.

Status: authored; not executed. The open case applies the public law with
all four binders open. The closed controls delimit the inequality and its
strict case; they do not establish the generic theorem body or its trust
delta. AC-0's `Refl` and bare `Proved` refusals on the open goal are
scratch observations, not refusal promises.

## Accepted open application and closed controls

The accepted source fence is the full prefix. The refusal twin below is
not part of this fence.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Data.Numeric.Nat.Arithmetic (mul)
import Core.Classes.LawfulClasses (leq_nat)
import Algorithm.LinearAlgebra.NatMatrix (dot, trace, transpose, matrix_product, trace_cauchy_schwarz)

theorem trace_cauchy_schwarz_open
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Bool
        (leq_nat
          (mul (trace m (matrix_product m n m a (transpose m n b))) (trace m (matrix_product m n m a (transpose m n b))))
          (mul (trace m (matrix_product m n m a (transpose m n a))) (trace m (matrix_product m n m b (transpose m n b)))))
        True =
  trace_cauchy_schwarz m n a b

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))
const hundred : Nat = mul ten ten

const orthogonal_a : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one one (VCons Nat zero zero (VNil Nat))) (VNil (Vec Nat two))
const orthogonal_b : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one zero (VCons Nat zero one (VNil Nat))) (VNil (Vec Nat two))
const parallel_a : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one one (VCons Nat zero two (VNil Nat))) (VNil (Vec Nat two))
const parallel_b : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one two (VCons Nat zero four (VNil Nat))) (VNil (Vec Nat two))
const split_a : Vec (Vec Nat one) two = VCons (Vec Nat one) one (VCons Nat zero one (VNil Nat)) (VCons (Vec Nat one) zero (VCons Nat zero zero (VNil Nat)) (VNil (Vec Nat one)))
const split_b : Vec (Vec Nat one) two = VCons (Vec Nat one) one (VCons Nat zero zero (VNil Nat)) (VCons (Vec Nat one) zero (VCons Nat zero one (VNil Nat)) (VNil (Vec Nat one)))

theorem orthogonal_cross_square_is_zero
    : Equal Nat (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))) (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b)))) zero =
  Proved

theorem orthogonal_self_product_is_one
    : Equal Nat (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_a))) (trace one (matrix_product one two one orthogonal_b (transpose one two orthogonal_b)))) one =
  Proved

theorem parallel_cross_square_is_hundred
    : Equal Nat (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_b))) (trace one (matrix_product one two one parallel_a (transpose one two parallel_b)))) hundred =
  Proved

theorem parallel_self_product_is_hundred
    : Equal Nat (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_a))) (trace one (matrix_product one two one parallel_b (transpose one two parallel_b)))) hundred =
  Proved

theorem split_cross_square_is_zero
    : Equal Nat (mul (trace two (matrix_product two one two split_a (transpose two one split_b))) (trace two (matrix_product two one two split_a (transpose two one split_b)))) zero =
  Proved

theorem split_self_product_is_one
    : Equal Nat (mul (trace two (matrix_product two one two split_a (transpose two one split_a))) (trace two (matrix_product two one two split_b (transpose two one split_b)))) one =
  Proved

theorem orthogonal_bound_by_law
    : Equal Bool
        (leq_nat
          (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))) (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))))
          (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_a))) (trace one (matrix_product one two one orthogonal_b (transpose one two orthogonal_b)))))
        True =
  trace_cauchy_schwarz one two orthogonal_a orthogonal_b

theorem control_parallel_equality
    : Equal Nat
        (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_b))) (trace one (matrix_product one two one parallel_a (transpose one two parallel_b))))
        (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_a))) (trace one (matrix_product one two one parallel_b (transpose one two parallel_b)))) =
  Proved

const split_a_first : Vec Nat one = VCons Nat zero one (VNil Nat)
const split_a_second : Vec Nat one = VCons Nat zero zero (VNil Nat)
const split_b_first : Vec Nat one = VCons Nat zero zero (VNil Nat)
const split_b_second : Vec Nat one = VCons Nat zero one (VNil Nat)

theorem split_first_row_equality
    : Equal Nat (mul (dot one split_a_first split_b_first) (dot one split_a_first split_b_first)) (mul (dot one split_a_first split_a_first) (dot one split_b_first split_b_first)) =
  Proved

theorem split_second_row_equality
    : Equal Nat (mul (dot one split_a_second split_b_second) (dot one split_a_second split_b_second)) (mul (dot one split_a_second split_a_second) (dot one split_b_second split_b_second)) =
  Proved
```

The accepted source computes the orthogonal pair's cross square as `0`
and self-trace product as `1`, then applies the public bound. The
parallel pair has `100` on both sides and accepts the same-form equality
control. The two-row pair has cross square `0` against self-trace product
`1`, while each corresponding row's own bound is the equality `0 = 0`.

### stdlib/linear-algebra/trace-cauchy-schwarz-open-and-controls

- spec: §30, `trace_cauchy_schwarz`.
- promise class: durable invariant.
- given: the accepted source fence above.
- expect: the open public-law application and every closed value, bound,
  parallel-equality, and row-equality declaration are accepted.
- claimed: the public theorem applies to arbitrary same-shaped matrices;
  the closed controls exhibit a strict orthogonal case, a true equality
  case, and a matrix-level strict case whose individual rows are tight.
- gap: these finite instances and the public application do not establish
  the generic theorem body or the package's trusted-base delta.
- controls: the source proves the orthogonal values before applying the
  law; the parallel same-form equality proves that `Proved` is supported
  for a true closed equality; both split-row equalities are asserted
  separately from their matrix-level values.
- why: the orthogonal pair makes the bound strict, the parallel pair
  accepts the same equality form used by the refusal twin, and the split
  pair shows row-wise tightness does not imply matrix-level equality.

## Orthogonal matrices do not have equal cross square and self-trace product

For this case, use a fresh copy of the full accepted prefix above and
append only the twin. The twin is in a separate source fence.

```ken
theorem refuse_orthogonal_equality
    : Equal Nat
        (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))) (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))))
        (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_a))) (trace one (matrix_product one two one orthogonal_b (transpose one two orthogonal_b)))) =
  Proved
```

### stdlib/linear-algebra/trace-cauchy-schwarz-orthogonal-equality-refusal

- spec: §30, `trace_cauchy_schwarz` and its bound, not equality.
- promise class: durable invariant.
- given: a fresh copy of the accepted prefix followed by the twin alone.
- expect: the twin is refused with `KernelRejected(TypeMismatch)` within
  its declaration. Do not pin a finer span, diagnostic wording, or
  GlobalId.
- claimed: the orthogonal pair's cross square is not equal to its
  self-trace product.
- gap: refusal alone does not distinguish a false equality from an
  unsupported proof form.
- controls: the prefix proves the orthogonal values `0` and `1`; the
  parallel pair proves `100 = 100`, including the same-form equality
  control with `Proved`.
- why: the twin asks for the false equality `0 = 1`; the same proof form
  succeeds for the parallel equality, attributing refusal to the values
  rather than to proof form.

## Evidence boundary and provenance

The open row applies the theorem with unconstrained `m`, `n`, `a`, and
`b`. AC-0's scratch refusals for bare `Refl` and bare `Proved` on that
open goal do not constrain valid client proofs and are not asserted here.
The controls delimit the theorem's behavior but do not prove its generic
body. AC-0's reported measurements are scratch observations; CV did not
independently rerun them or execute this seed or the official conformance
runner. No CI, publication, or landing is claimed.

Provenance: first-party Ken materials only—the Spec Leader assignment
`evt_21rv23c998ch4`, Spec §30 child `b833849a7dd0a0b0c572e8bf0f3cf74cf9438a21`
(context only; not included in this child), and Architect AC-0
`evt_y6fpkasfpy8g`. No external references, `local/refs`, or copyleft
material were consulted.
