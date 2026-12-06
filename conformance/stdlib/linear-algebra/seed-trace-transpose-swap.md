# The trace pairing moves its transpose

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §33, in Spec child
`1f1da8fb49cc751c00f40e8a1c37184180a58c75`.
Frame: `SPEC-LINEAR-ALGEBRA-TRACE-TRANSPOSE-SWAP`.
Architect AC-0: `evt_19pes05j2bvga`.
Authoring base: `cf6b6858452d0d532270eea3519cd2009d40cf0f`.

Status: authored expectations, not executed by CV. The seed checks the
open public-law application, zero-dimension applications, and selected
closed trace values; it does not verify the generic proof body. CV ran no
tests, `ken check`, or seed fences. No assembled AC-T, official
conformance, CI, publication, or landing is claimed.

## Accepted prefix

The generic client leaves `m`, `n`, `a`, and `b` open. Two clients apply
the law with `m = Zero` and `n = Zero`. The closed fixture uses
`matrix_a = [[1, 2]]` and `matrix_b = [[3, 4]]`; closed trace rows use
`Proved`, as measured in D0.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Algorithm.LinearAlgebra.NatMatrix
  (matrix_product, transpose, trace, trace_transpose_swap)

theorem open_trace_transpose_swap
      (m : Nat) (n : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b)) =
  trace_transpose_swap m n a b

theorem trace_transpose_swap_zero_m
      (n : Nat)
      (a : Vec (Vec Nat n) Zero) (b : Vec (Vec Nat n) Zero)
    : Equal Nat
        (trace Zero (matrix_product Zero n Zero a (transpose Zero n b)))
        (trace n (matrix_product n Zero n (transpose Zero n a) b)) =
  trace_transpose_swap Zero n a b

theorem trace_transpose_swap_zero_n
      (m : Nat)
      (a : Vec (Vec Nat Zero) m) (b : Vec (Vec Nat Zero) m)
    : Equal Nat
        (trace m (matrix_product m Zero m a (transpose m Zero b)))
        (trace Zero (matrix_product Zero m Zero (transpose m Zero a) b)) =
  trace_transpose_swap m Zero a b

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const eleven : Nat = Suc (Suc (Suc (Suc (Suc (Suc five)))))

fn vec2 (x : Nat) (y : Nat) : Vec Nat two =
  VCons Nat one x (VCons Nat Zero y (VNil Nat))

const matrix_a : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 one two) (VNil (Vec Nat two))
const matrix_b : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 three four) (VNil (Vec Nat two))

theorem trace_left_value
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        eleven =
  Proved

theorem trace_right_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b))
        eleven =
  Proved

theorem trace_right_self_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_a))
        five =
  Proved

theorem same_form_trace_control
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  Proved

theorem closed_law_application
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  trace_transpose_swap one two matrix_a matrix_b
```

### `stdlib/linear-algebra/trace-transpose-swap-open-and-zero-dimensions`

- spec: §33, `trace_transpose_swap`.
- promise class: durable invariant.
- given: the accepted prefix, with `m`, `n`, `a`, and `b` open in the
  generic client; the two other clients set one dimension to `Zero`.
- expect: accept all three applications of the public law.
- measured: Architect AC-0 reports the generic and both zero-dimension
  applications accepted in scratch; it did not execute this seed fence.
- claimed: the public law applies at arbitrary well-typed dimensions,
  including either zero dimension.
- gap: these applications do not independently verify the generic
  proof body.
- why: the generic client leaves all four arguments open, and the zero
  dimension clients use the public law rather than relying on closed
  computation.

### `stdlib/linear-algebra/trace-transpose-swap-closed-controls`

- spec: §33, `trace_transpose_swap`.
- promise class: durable invariant.
- given: `matrix_a = [[1, 2]]`, `matrix_b = [[3, 4]]`, `one = 1`, and
  `two = 2` in the accepted prefix.
- expect: accept the left trace value `11`, the right trace value `11`,
  the right trace with `matrix_a` paired with itself as `5`, the
  same-form `11 = 11` control, and the closed law application. These
  closed Nat trace rows use `Proved`.
- measured: Architect AC-0 reports these rows accepted in scratch; it
  did not execute this seed fence.
- claimed: the same-shape trace pairing is unchanged when the transpose
  moves across the product.
- gap: these finite controls do not establish the generic law.
- why: `matrix_a * transpose(matrix_b)` has trace `1×3 + 2×4 = 11`;
  `transpose(matrix_a) * matrix_b` has diagonal `1×3` and `2×4`,
  again totaling `11`. Pairing `matrix_a` with itself on the right
  instead has diagonal `1×1` and `2×2`, totaling `5`.

## Refuse the closed self-pair twin

Append only the false theorem below to a fresh copy of the complete
accepted prefix. The same-form `11 = 11` control above accepts with the
same `Proved` terminal.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Algorithm.LinearAlgebra.NatMatrix
  (matrix_product, transpose, trace, trace_transpose_swap)

theorem open_trace_transpose_swap
      (m : Nat) (n : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b)) =
  trace_transpose_swap m n a b

theorem trace_transpose_swap_zero_m
      (n : Nat)
      (a : Vec (Vec Nat n) Zero) (b : Vec (Vec Nat n) Zero)
    : Equal Nat
        (trace Zero (matrix_product Zero n Zero a (transpose Zero n b)))
        (trace n (matrix_product n Zero n (transpose Zero n a) b)) =
  trace_transpose_swap Zero n a b

theorem trace_transpose_swap_zero_n
      (m : Nat)
      (a : Vec (Vec Nat Zero) m) (b : Vec (Vec Nat Zero) m)
    : Equal Nat
        (trace m (matrix_product m Zero m a (transpose m Zero b)))
        (trace Zero (matrix_product Zero m Zero (transpose m Zero a) b)) =
  trace_transpose_swap m Zero a b

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const eleven : Nat = Suc (Suc (Suc (Suc (Suc (Suc five)))))

fn vec2 (x : Nat) (y : Nat) : Vec Nat two =
  VCons Nat one x (VCons Nat Zero y (VNil Nat))

const matrix_a : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 one two) (VNil (Vec Nat two))
const matrix_b : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 three four) (VNil (Vec Nat two))

theorem trace_left_value
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        eleven =
  Proved

theorem trace_right_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b))
        eleven =
  Proved

theorem trace_right_self_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_a))
        five =
  Proved

theorem same_form_trace_control
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  Proved

theorem closed_law_application
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  trace_transpose_swap one two matrix_a matrix_b

theorem closed_self_pair_twin
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_a)) =
  Proved
```

### `stdlib/linear-algebra/trace-transpose-swap-closed-self-pair-refusal`

- spec: §33, the false `11 = 5` self-pair equality.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `closed_self_pair_twin`
  alone.
- expect: refuse with `KernelRejected(TypeMismatch)` within this
  theorem's declaration. Do not pin a message, exact span, or `GlobalId`.
- measured: Architect AC-0 reports the false closed equality refused
  with `KernelRejected(TypeMismatch)` in scratch; it did not execute
  this seed fence.
- claimed: the trace equality does not survive pairing `matrix_a`
  with itself on the right.
- gap: this finite fixture does not characterize all matrices.
- controls: `same_form_trace_control` accepts the `11 = 11` equality
  by the same `Proved` terminal; `trace_right_self_value` establishes
  that the altered right trace is `5`.
- why: the same prefix proves the two trace values independently, so
  refusal is attributable to the false `11 = 5` equation.

## Refuse the open self-pair law application

Append only the false theorem below to another fresh copy of the complete
accepted prefix. It keeps the law's four open binders but pairs `a` with
itself on the right.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Algorithm.LinearAlgebra.NatMatrix
  (matrix_product, transpose, trace, trace_transpose_swap)

theorem open_trace_transpose_swap
      (m : Nat) (n : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b)) =
  trace_transpose_swap m n a b

theorem trace_transpose_swap_zero_m
      (n : Nat)
      (a : Vec (Vec Nat n) Zero) (b : Vec (Vec Nat n) Zero)
    : Equal Nat
        (trace Zero (matrix_product Zero n Zero a (transpose Zero n b)))
        (trace n (matrix_product n Zero n (transpose Zero n a) b)) =
  trace_transpose_swap Zero n a b

theorem trace_transpose_swap_zero_n
      (m : Nat)
      (a : Vec (Vec Nat Zero) m) (b : Vec (Vec Nat Zero) m)
    : Equal Nat
        (trace m (matrix_product m Zero m a (transpose m Zero b)))
        (trace Zero (matrix_product Zero m Zero (transpose m Zero a) b)) =
  trace_transpose_swap m Zero a b

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const eleven : Nat = Suc (Suc (Suc (Suc (Suc (Suc five)))))

fn vec2 (x : Nat) (y : Nat) : Vec Nat two =
  VCons Nat one x (VCons Nat Zero y (VNil Nat))

const matrix_a : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 one two) (VNil (Vec Nat two))
const matrix_b : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 three four) (VNil (Vec Nat two))

theorem trace_left_value
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        eleven =
  Proved

theorem trace_right_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b))
        eleven =
  Proved

theorem trace_right_self_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_a))
        five =
  Proved

theorem same_form_trace_control
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  Proved

theorem closed_law_application
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  trace_transpose_swap one two matrix_a matrix_b

theorem open_self_pair_twin
      (m : Nat) (n : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) a)) =
  trace_transpose_swap m n a b
```

### `stdlib/linear-algebra/trace-transpose-swap-open-self-pair-refusal`

- spec: §33, the open self-pair counterexample.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `open_self_pair_twin`
  alone.
- expect: refuse with `KernelRejected(TypeMismatch)` within this
  theorem's declaration. Do not pin a message, exact span, or `GlobalId`.
- measured: Architect AC-0 reports this open law application refused
  with `KernelRejected(TypeMismatch)` in scratch; it did not execute
  this seed fence.
- claimed: the generic law pairs distinct arbitrary matrices; it does
  not prove the self-pair substitution for arbitrary `a` and `b`.
- gap: the open refusal does not replace the finite closed control.
- why: `b` is an open matrix in the proof application but the target
  substitutes `a` for `b` only on the right.

## Refuse the wrong closed value

Append only the false theorem below to a third fresh copy of the complete
accepted prefix. It uses `Proved`, like the same-form true control.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Algorithm.LinearAlgebra.NatMatrix
  (matrix_product, transpose, trace, trace_transpose_swap)

theorem open_trace_transpose_swap
      (m : Nat) (n : Nat)
      (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b)) =
  trace_transpose_swap m n a b

theorem trace_transpose_swap_zero_m
      (n : Nat)
      (a : Vec (Vec Nat n) Zero) (b : Vec (Vec Nat n) Zero)
    : Equal Nat
        (trace Zero (matrix_product Zero n Zero a (transpose Zero n b)))
        (trace n (matrix_product n Zero n (transpose Zero n a) b)) =
  trace_transpose_swap Zero n a b

theorem trace_transpose_swap_zero_n
      (m : Nat)
      (a : Vec (Vec Nat Zero) m) (b : Vec (Vec Nat Zero) m)
    : Equal Nat
        (trace m (matrix_product m Zero m a (transpose m Zero b)))
        (trace Zero (matrix_product Zero m Zero (transpose m Zero a) b)) =
  trace_transpose_swap m Zero a b

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const eleven : Nat = Suc (Suc (Suc (Suc (Suc (Suc five)))))

fn vec2 (x : Nat) (y : Nat) : Vec Nat two =
  VCons Nat one x (VCons Nat Zero y (VNil Nat))

const matrix_a : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 one two) (VNil (Vec Nat two))
const matrix_b : Vec (Vec Nat two) one =
  VCons (Vec Nat two) Zero (vec2 three four) (VNil (Vec Nat two))

theorem trace_left_value
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        eleven =
  Proved

theorem trace_right_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b))
        eleven =
  Proved

theorem trace_right_self_value
    : Equal Nat
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_a))
        five =
  Proved

theorem same_form_trace_control
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  Proved

theorem closed_law_application
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        (trace two
          (matrix_product two one two (transpose one two matrix_a) matrix_b)) =
  trace_transpose_swap one two matrix_a matrix_b

theorem wrong_closed_value
    : Equal Nat
        (trace one
          (matrix_product one two one matrix_a (transpose one two matrix_b)))
        five =
  Proved
```

### `stdlib/linear-algebra/trace-transpose-swap-wrong-closed-value`

- spec: §33, the closed left-trace value.
- promise class: durable invariant.
- given: a fresh accepted prefix followed by `wrong_closed_value` alone.
- expect: refuse within this theorem's declaration. Do not pin a
  diagnostic class or message; the same-terminal `11 = 11` control
  accepts.
- measured: Architect AC-0 reports the `11 = 5` wrong-value claim
  refused by `Proved` in scratch; it did not execute this seed fence.
- claimed: the left trace is `11`, not `5`.
- gap: this finite value does not establish the generic theorem.
- controls: `trace_left_value` and `same_form_trace_control` accept by
  `Proved` in the same prefix.
- why: the closed expected values are computed independently below.

## Independent expected-result derivation

For `matrix_a = [[1, 2]]` and `matrix_b = [[3, 4]]`,
`matrix_a × transpose(matrix_b)` is the `1 × 1` matrix `[[11]]`,
so its trace is `11`. `transpose(matrix_a) × matrix_b` is
`[[3, 4], [6, 8]]`; its diagonal is `3, 8`, so its trace is also
`11`. Pairing `matrix_a` with itself on the right instead gives
`transpose(matrix_a) × matrix_a = [[1, 2], [2, 4]]`, whose diagonal
sums to `5`. Thus the law's equality is true for the fixture, while
both the self-pair twin and the wrong-value claim are false.

## Evidence boundary and provenance

Architect AC-0 reports the open clients, zero-dimension applications,
closed values, and refusal outcomes from scratch on `622aa86e1`. Those
observations are not execution of these seed fences, assembled AC-T, or
the official conformance runner. CV ran no tests, `ken check`, or seed
fences. No CI, publication, or landing is claimed.

Provenance: first-party Ken materials only—the Steward frame, Spec child
`1f1da8fb49cc751c00f40e8a1c37184180a58c75`, Architect AC-0
`evt_19pes05j2bvga`, existing NatMatrix seeds and package tests, and the
explicit arithmetic derivation above. No external references,
`local/refs`, or copyleft material were consulted.
