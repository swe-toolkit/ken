# Matrix-vector Frobenius bound conformance

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §31, in Spec child
`dcfb2fb1308a409472cfdd7a35b74dc37d321b0f`.
Architect AC-0: `evt_5pqk1ck898mht`.

The cases below are authored expectations derived from the first-party Spec
child and Architect ruling. They are not executions of these seed fences or an
official conformance run.

## Accepted prefix

The open client applies the public law with all four binders open. The same
accepted prefix also contains the closed controls and oracles below. The open
law application is not tested with bare `Refl` or `Proved`.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Data.Numeric.Nat.Arithmetic (add, mul)
import Core.Classes.LawfulClasses (leq_nat)
import Algorithm.LinearAlgebra.NatMatrix (dot, matrix_vector, matrix_product, transpose, trace, matrix_vector_frobenius_bound)

theorem frobenius_open (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal Bool
        (leq_nat
          (dot m (matrix_vector m n a x) (matrix_vector m n a x))
          (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x x)))
        True =
  matrix_vector_frobenius_bound m n a x

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const ten : Nat = mul five two

fn vec2 (p : Nat) (q : Nat) : Vec Nat two = VCons Nat one p (VCons Nat Zero q (VNil Nat))
fn mat2 (r : Vec Nat two) (s : Vec Nat two) : Vec (Vec Nat two) two =
  VCons (Vec Nat two) one r (VCons (Vec Nat two) Zero s (VNil (Vec Nat two)))

const ones : Vec Nat two = vec2 one one
const skew : Vec (Vec Nat two) two = mat2 (vec2 one two) (vec2 three four)
const flat : Vec (Vec Nat two) two = mat2 (vec2 one one) (vec2 two two)

theorem skew_image : Equal (Vec Nat two) (matrix_vector two two skew ones) (vec2 three (add three four)) = Refl
theorem skew_left : Equal Nat (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones)) (add (mul five ten) (add five three)) = Proved
theorem skew_gram : Equal Nat (trace two (matrix_product two two two skew (transpose two two skew))) (mul three ten) = Proved
theorem skew_right : Equal Nat (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones)) (mul (add five one) ten) = Proved

theorem skew_bound
    : Equal Bool
        (leq_nat
          (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones))
          (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones)))
        True =
  matrix_vector_frobenius_bound two two skew ones

theorem flat_left : Equal Nat (dot two (matrix_vector two two flat ones) (matrix_vector two two flat ones)) (mul two ten) = Proved
theorem flat_right : Equal Nat (mul (trace two (matrix_product two two two flat (transpose two two flat))) (dot two ones ones)) (mul two ten) = Proved

theorem flat_equal
    : Equal Nat
        (dot two (matrix_vector two two flat ones) (matrix_vector two two flat ones))
        (mul (trace two (matrix_product two two two flat (transpose two two flat))) (dot two ones ones)) =
  Proved
```

### `stdlib/linear-algebra/matrix-vector-frobenius-positive-prefix`

- spec: §31.
- promise class: durable invariant.
- given: the complete accepted prefix above.
- expect: accept the open public-law application and all closed oracles. For
  `skew = [[1, 2], [3, 4]]` and `ones = [1, 1]`, the image is `[3, 7]`,
  the left side is `58`, the Gram trace is `30`, the right side is `60`,
  and the public bound applies. For `flat = [[1, 1], [2, 2]]`, both sides
  are `20`, and the closed equality accepts by `Proved`.
- why: the theorem promises an inequality, not equality; the flat case is a
  positive same-form control for a true closed equality.

## Isolated refused claims

Each claim below is tried in a fresh copy of the complete accepted prefix,
appending only the shown theorem. Require refusal at that theorem, without
pinning diagnostic wording. The reasons are the type and value-level
contracts, not limitations of a particular proof form.

### `stdlib/linear-algebra/matrix-vector-frobenius-open-equality-twin`

- spec: §31.
- promise class: durable invariant.
- given: the accepted prefix above and this open twin.
- expect: refuse the twin; the public law concludes a Boolean bound, not
  `Equal Nat` between the two sides.
- why: changing the result to `Equal Nat` does not preserve the law's
  conclusion type.

```ken
theorem frobenius_twin (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal Nat
        (dot m (matrix_vector m n a x) (matrix_vector m n a x))
        (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x x)) =
  matrix_vector_frobenius_bound m n a x
```

### `stdlib/linear-algebra/matrix-vector-frobenius-skew-equality-refused`

- spec: §31.
- promise class: durable invariant.
- given: a fresh accepted prefix and this skew equality claim.
- expect: refuse the claim that the two sides are equal.
- why: on the stated skew input, the sides are `58` and `60`.

```ken
theorem skew_equal
    : Equal Nat
        (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones))
        (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones)) =
  Proved
```

### `stdlib/linear-algebra/matrix-vector-frobenius-reversed-bound-refused`

- spec: §31.
- promise class: durable invariant.
- given: a fresh accepted prefix and this reversed bound claim.
- expect: refuse the claim that the right side is at most the left side.
- why: on the stated skew input, this asserts `60 ≤ 58`, which is false.

```ken
theorem skew_reversed
    : Equal Bool
        (leq_nat
          (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones))
          (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones)))
        True =
  Proved
```

## Evidence boundary

Architect AC-0 reports corresponding scratch observations, not executions of
the seed fences or the assembled candidate. Its bare open `Refl` and `Proved`
refusals are not conformance expectations here. These cases record authored
input-to-behavior expectations only. No tests, official conformance execution,
CI, publication, or landing are claimed.

## Provenance

This seed is based on Ken's §31 text in Spec child
`dcfb2fb1308a409472cfdd7a35b74dc37d321b0f`, Architect AC-0
`evt_5pqk1ck898mht`, and first-principles arithmetic. No reference material or
`local/refs` content was consulted.
