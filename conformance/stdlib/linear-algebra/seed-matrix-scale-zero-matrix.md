# Scaling a zero matrix by a natural factor

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §26.
Architect AC-0: `evt_hqct7wq2e3r`.

The accepted client includes an all-open generic law application and a
second application with the row count `m` open. Closed `Refl` controls
show that scaling the 2 × 2 identity by three yields diagonal entries
three, while the 2 × 2 zero matrix remains all zero. These controls do
not replace the generic law application.

## Accepted client

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Algorithm.LinearAlgebra.NatMatrix
  (identity, matrix_scale, matrix_zero, matrix_scale_zero_matrix)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const three : Nat = Suc two

fn row2 (x : Nat) (y : Nat) : Vec Nat two =
  VCons Nat one x (VCons Nat zero y (VNil Nat))

fn matrix2x2 (r0 : Vec Nat two) (r1 : Vec Nat two)
    : Vec (Vec Nat two) two =
  VCons
    (Vec Nat two)
    one
    r0
    (VCons (Vec Nat two) zero r1 (VNil (Vec Nat two)))

const scaled_identity_expected : Vec (Vec Nat two) two =
  matrix2x2 (row2 three zero) (row2 zero three)

const zero_matrix_expected : Vec (Vec Nat two) two =
  matrix2x2 (row2 zero zero) (row2 zero zero)

theorem matrix_scale_zero_matrix_generic
    (m : Nat) (n : Nat) (factor : Nat)
    : Equal
        (Vec (Vec Nat n) m)
        (matrix_scale m n factor (matrix_zero m n))
        (matrix_zero m n) =
  matrix_scale_zero_matrix m n factor

theorem scale_zero_rows_open (m : Nat)
    : Equal
        (Vec (Vec Nat two) m)
        (matrix_scale m two three (matrix_zero m two))
        (matrix_zero m two) =
  matrix_scale_zero_matrix m two three

theorem scaled_identity_value
    : Equal
        (Vec (Vec Nat two) two)
        (matrix_scale two two three (identity two))
        scaled_identity_expected =
  Refl

theorem zero_matrix_value
    : Equal
        (Vec (Vec Nat two) two)
        (matrix_zero two two)
        zero_matrix_expected =
  Refl
```

### `stdlib/linear-algebra/matrix-scale-zero-matrix-generic-client`

- spec: §26.
- promise class: durable invariant.
- given: arbitrary row count, column count, and natural factor.
- expect: the client applies `matrix_scale_zero_matrix` at all three
  open arguments.
- why: this generic application is distinct from the finite `Refl`
  controls.

### `stdlib/linear-algebra/matrix-scale-zero-matrix-open-rows`

- spec: §26.
- promise class: durable invariant.
- given: the accepted client with `m` open, two columns, factor three,
  and no premise.
- expect: `scale_zero_rows_open` accepts by applying the public law.
- why: with `m` neutral, the equality is not discharged by computation.

### `stdlib/linear-algebra/matrix-scale-zero-matrix-closed-controls`

- spec: §26.
- promise class: durable invariant.
- given: the 2 × 2 identity and zero matrix with successor factor three.
- expect: both closed controls accept by `Refl`; the scaled identity is
  `[[3,0],[0,3]]` and the zero matrix is `[[0,0],[0,0]]`.
- why: the explicit expected matrices establish the nonzero diagonal
  independently of the law application.

## The open row does not close by computation

For each trial, start from a fresh copy of the accepted client and change
only the body of `scale_zero_rows_open` to the indicated terminal. Keep
`m` open and preserve the theorem type.

```ken
theorem scale_zero_rows_open (m : Nat)
    : Equal
        (Vec (Vec Nat two) m)
        (matrix_scale m two three (matrix_zero m two))
        (matrix_zero m two) =
  Proved
```

### `stdlib/linear-algebra/matrix-scale-zero-matrix-open-proved-refusal`

- spec: §26.
- promise class: durable invariant.
- given: a fresh accepted prefix with the open row closed by `Proved`.
- expect: `KernelRejected(TypeMismatch)` at the declaration.
- claimed: computation alone does not establish the open-row equality.
- why: only the proof body changes; the row count remains open.

```ken
theorem scale_zero_rows_open (m : Nat)
    : Equal
        (Vec (Vec Nat two) m)
        (matrix_scale m two three (matrix_zero m two))
        (matrix_zero m two) =
  Refl
```

### `stdlib/linear-algebra/matrix-scale-zero-matrix-open-refl-refusal`

- spec: §26.
- promise class: durable invariant.
- given: a fresh accepted prefix with the open row closed by `Refl`.
- expect: refusal because the two sides are not convertible.
- claimed: the open-row equality is not reflexive by conversion.
- why: `m` stays neutral; changing only the terminal cannot make the
  sides convertible.

## The scaled identity is not the zero matrix

Append the following twin to a fresh copy of the accepted client. It has
the same law-application form as `scale_zero_rows_open`, at a successor
factor, with `identity` replacing `matrix_zero` in the scaled input.
The closed controls establish that this claim is false, not merely
unproved.

```ken
theorem refused_scaled_identity_is_zero
    : Equal
        (Vec (Vec Nat two) two)
        (matrix_scale two two three (identity two))
        (matrix_zero two two) =
  matrix_scale_zero_matrix two two three
```

### `stdlib/linear-algebra/refuse-scaled-identity-as-zero-matrix`

- spec: §26.
- promise class: durable invariant.
- given: the accepted client followed by the twin above.
- expect: `KernelRejected(TypeMismatch)` within the twin's declaration;
  no finer source span is pinned.
- control: the scaled-identity `Refl` control has diagonal entries
  three, while the zero-matrix `Refl` control has only zero entries.
- why: the law proves a claim about scaling `matrix_zero`, not scaling
  `identity`; the successor factor leaves a nonzero diagonal.

## Evidence boundary

Architect AC-0 `evt_hqct7wq2e3r` reports a detached D0 on base
`9d304042b` with the proposed law overlaid. It checked the generic
client, open-row law application, computation-only refusals, closed
controls, and isolated twin in two named tests (2/2). NatMatrix on the
pinned base does not yet export `matrix_scale_zero_matrix`; D0's overlay
is not the catalog child or this authored seed. CV ran no tests. This
seed has not been executed by the official conformance runner. No
assembled check, CI, publication, landing, or landed-trust result is
claimed.
