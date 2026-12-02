# Left cancellation of vector and matrix sums

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §28.

This seed specifies law applications with a shared left summand, both at
closed dimensions and with open dimensions. Its unshared-sum controls are
true, but the operands they would cancel are different.

## Accepted client

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Algorithm.LinearAlgebra.NatMatrix
  (vector_add, matrix_add,
   vector_add_cancel_left, matrix_add_cancel_left)

const n0 : Nat = Zero
const n1 : Nat = Suc n0

fn vector1 (x : Nat) : Vec Nat n1 = VCons Nat n0 x (VNil Nat)
fn matrix1 (x : Nat) : Vec (Vec Nat n1) n1 =
  VCons (Vec Nat n1) n0 (vector1 x) (VNil (Vec Nat n1))

const v0 : Vec Nat n1 = vector1 n0
const v1 : Vec Nat n1 = vector1 n1
const m0 : Vec (Vec Nat n1) n1 = matrix1 n0
const m1 : Vec (Vec Nat n1) n1 = matrix1 n1

theorem vector_left_sum_is_one
  : Equal (Vec Nat n1) (vector_add n1 v1 v0) v1 = Refl
theorem vector_right_sum_is_one
  : Equal (Vec Nat n1) (vector_add n1 v0 v1) v1 = Refl
theorem matrix_left_sum_is_one
  : Equal (Vec (Vec Nat n1) n1) (matrix_add n1 n1 m1 m0) m1 = Refl
theorem matrix_right_sum_is_one
  : Equal (Vec (Vec Nat n1) n1) (matrix_add n1 n1 m0 m1) m1 = Refl

theorem vector_unshared_sums_equal
  : Equal (Vec Nat n1) (vector_add n1 v1 v0) (vector_add n1 v0 v1) = Refl
theorem matrix_unshared_sums_equal
  : Equal (Vec (Vec Nat n1) n1)
      (matrix_add n1 n1 m1 m0) (matrix_add n1 n1 m0 m1) = Refl

theorem vector_cancel_left_closed
  : Equal (Vec Nat n1) v0 v0 =
    vector_add_cancel_left n1 v0 v0 v1 Refl
theorem matrix_cancel_left_closed
  : Equal (Vec (Vec Nat n1) n1) m0 m0 =
    matrix_add_cancel_left n1 n1 m0 m0 m1 Refl

theorem vector_cancel_left_open
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
      (sum_eq : Equal (Vec Nat n) (vector_add n zs xs) (vector_add n zs ys))
    : Equal (Vec Nat n) xs ys =
  vector_add_cancel_left n xs ys zs sum_eq

theorem matrix_cancel_left_open
      (rows : Nat) (cols : Nat)
      (a : Vec (Vec Nat cols) rows)
      (b : Vec (Vec Nat cols) rows)
      (c : Vec (Vec Nat cols) rows)
      (sum_eq : Equal
        (Vec (Vec Nat cols) rows)
        (matrix_add rows cols c a)
        (matrix_add rows cols c b))
    : Equal (Vec (Vec Nat cols) rows) a b =
  matrix_add_cancel_left rows cols a b c sum_eq
```

### `stdlib/linear-algebra/vector-add-cancel-left`

- spec: §28 (`vector_add_cancel_left`).
- promise class: durable invariant.
- given: the open vector client and its closed length-one controls.
- expect: the closed and open law applications accept, including at every
  length represented by the open client.
- control: `vector_left_sum_is_one` and `vector_right_sum_is_one` show
  both unshared sums equal `[1]`; `vector_unshared_sums_equal` shows
  the sums equal each other.
- why: the premise has the same left summand `zs` on both sides and the
  conclusion is structural equality of the right operands.

### `stdlib/linear-algebra/matrix-add-cancel-left`

- spec: §28 (`matrix_add_cancel_left`).
- promise class: durable invariant.
- given: the open matrix client and its closed `1 × 1` controls.
- expect: the closed and open law applications accept, including at every
  row and column dimension represented by the open client.
- control: `matrix_left_sum_is_one` and `matrix_right_sum_is_one` show
  both unshared sums equal `[[1]]`; `matrix_unshared_sums_equal` shows
  the sums equal each other.
- why: the premise has the same left summand `c` on both sides and the
  conclusion is structural equality of the right operands.

## Isolated refusals

For each refusal, start from a fresh copy of the complete accepted client
above and append only its theorem. Each row names its accepted control.
A refusal must occur inside the appended theorem at the described
expression or declaration, not earlier in the prefix.

### `stdlib/linear-algebra/reject-vector-cancel-left-open-refl`

- spec: §28 and `spec/30-surface/39-elaboration.md` §5.6.
- promise class: durable invariant.
- given: the accepted client and the open vector row, closed by `Refl`.
- expect: `ElabError::TypeMismatch` at the appended `Refl` token; do not
  pin the reason string.
- control: `vector_cancel_left_open` accepts the same open shape by the
  public law.
- why: the two open operands are not definitionally equal.

```ken
theorem r1_vector_open_refl
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
      (sum_eq : Equal (Vec Nat n) (vector_add n zs xs) (vector_add n zs ys))
    : Equal (Vec Nat n) xs ys = Refl
```

### `stdlib/linear-algebra/reject-matrix-cancel-left-open-refl`

- spec: §28 and `spec/30-surface/39-elaboration.md` §5.6.
- promise class: durable invariant.
- given: the accepted client and the open matrix row, closed by `Refl`.
- expect: `ElabError::TypeMismatch` at the appended `Refl` token; do not
  pin the reason string.
- control: `matrix_cancel_left_open` accepts the same open shape by the
  public law.
- why: the two open operands are not definitionally equal.

```ken
theorem r2_matrix_open_refl
      (rows : Nat) (cols : Nat)
      (a : Vec (Vec Nat cols) rows)
      (b : Vec (Vec Nat cols) rows)
      (c : Vec (Vec Nat cols) rows)
      (sum_eq : Equal
        (Vec (Vec Nat cols) rows)
        (matrix_add rows cols c a)
        (matrix_add rows cols c b))
    : Equal (Vec (Vec Nat cols) rows) a b = Refl
```

### `stdlib/linear-algebra/reject-vector-cancel-left-unshared-summand`

- spec: §28 (`vector_add_cancel_left`).
- promise class: durable invariant.
- given: the accepted client and the closed unshared-sum control.
- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- control: `vector_unshared_sums_equal` accepts the premise; both sums
  equal `[1]`.
- why: the supplied equality has different left summands, while the
  public law requires one shared left summand. Its conclusion would be
  `v0 = v1`, false for `[0]` and `[1]`.

```ken
theorem r3_vector_unshared
      (sum_eq : Equal (Vec Nat n1)
        (vector_add n1 v1 v0) (vector_add n1 v0 v1))
    : Equal (Vec Nat n1) v0 v1 =
  vector_add_cancel_left n1 v0 v1 v1 sum_eq
```

### `stdlib/linear-algebra/reject-matrix-cancel-left-unshared-summand`

- spec: §28 (`matrix_add_cancel_left`).
- promise class: durable invariant.
- given: the accepted client and the closed unshared-sum control.
- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- control: `matrix_unshared_sums_equal` accepts the premise; both sums
  equal `[[1]]`.
- why: the supplied equality has different left summands, while the
  public law requires one shared left summand. Its conclusion would be
  `m0 = m1`, false for `[[0]]` and `[[1]]`.

```ken
theorem r4_matrix_unshared
      (sum_eq : Equal (Vec (Vec Nat n1) n1)
        (matrix_add n1 n1 m1 m0) (matrix_add n1 n1 m0 m1))
    : Equal (Vec (Vec Nat n1) n1) m0 m1 =
  matrix_add_cancel_left n1 n1 m0 m1 m1 sum_eq
```

### `stdlib/linear-algebra/reject-vector-cancel-left-open-unshared`

- spec: §28 (`vector_add_cancel_left`).
- promise class: durable invariant.
- given: the accepted client and an open sum equality with distinct left
  summands.
- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- control: `vector_cancel_left_open` accepts when the same `zs` is the
  left summand on both sides.
- why: the premise does not have the law's shared-summand type; at
  length one, its closed instance is the r3 twin.

```ken
theorem r5_vector_open_unshared
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
      (zs : Vec Nat n) (ws : Vec Nat n)
      (sum_eq : Equal (Vec Nat n)
        (vector_add n zs xs) (vector_add n ws ys))
    : Equal (Vec Nat n) xs ys =
  vector_add_cancel_left n xs ys zs sum_eq
```

### `stdlib/linear-algebra/reject-matrix-cancel-left-open-unshared`

- spec: §28 (`matrix_add_cancel_left`).
- promise class: durable invariant.
- given: the accepted client and an open matrix sum equality with
  distinct left summands.
- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- control: `matrix_cancel_left_open` accepts when the same `c` is the
  left summand on both sides.
- why: the premise does not have the law's shared-summand type; its
  `1 × 1` instance is the r4 twin.

```ken
theorem r6_matrix_open_unshared
      (rows : Nat) (cols : Nat)
      (a : Vec (Vec Nat cols) rows)
      (b : Vec (Vec Nat cols) rows)
      (c : Vec (Vec Nat cols) rows)
      (d : Vec (Vec Nat cols) rows)
      (sum_eq : Equal (Vec (Vec Nat cols) rows)
        (matrix_add rows cols c a) (matrix_add rows cols d b))
    : Equal (Vec (Vec Nat cols) rows) a b =
  matrix_add_cancel_left rows cols a b c sum_eq
```

### `stdlib/linear-algebra/reject-unshared-conclusion-refl`

- spec: §28 and `spec/30-surface/39-elaboration.md` §5.6.
- promise class: durable invariant.
- given: the accepted client and the closed twin's false conclusion.
- expect: `ElabError::TypeMismatch` at the appended `Refl` token; do not
  pin the reason string.
- control: the accepted controls show both unshared sums equal `[1]`;
  the attempted conclusion `v0 = v1` is false.
- why: the closed vectors have distinct normal forms.

```ken
theorem r7_vector_conclusion_false
  : Equal (Vec Nat n1) v0 v1 = Refl
```

## Honest residual

The open rows also close by the law's own three-step term, written
inline: commute each side of the premise, then apply the corresponding
right-cancellation law. The seed distinguishes the laws from computation
and from claims without a shared summand; it does not show the public
left-cancellation laws are the only proof.

## Evidence boundary

This seed is authored on exact base
`7274dfe4aaf26badb317229bd28d96eb5a999477` from Architect AC-0 and the
existing Ken specification. No external reference was consulted or copied.
The AC-0 scratch checks are not this seed file's execution. The Rust
package test checks corresponding embedded Ken source strings, but does not
read or execute this seed file. No direct Ken-file check or official
conformance-runner execution is claimed. No CI, publication, or landing
result is claimed.
