# The dot product is bounded by the self-products

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §29.
Frame: `docs/program/issues/SPEC-LINEAR-ALGEBRA-DOT-CAUCHY-SCHWARZ.md`.
Architect AC-0: `evt_37wxcre4spftv`; corrected helper transcription:
`evt_13arhz1csq727`.

Status: authored; not executed. The generic row applies the public law with
all three arguments open. The closed controls and the refused twin delimit
the claim; they do not establish the generic law body or its trust delta.

## Accepted open application and closed controls

The accepted source fence is the full prefix. The twin below is not part of
this fence.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Data.Numeric.Nat.Arithmetic (mul)
import Core.Classes.LawfulClasses (leq_nat)
import Algorithm.LinearAlgebra.NatMatrix (dot, dot_cauchy_schwarz)

theorem cauchy_schwarz_open
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Bool (leq_nat (mul (dot n xs ys) (dot n xs ys)) (mul (dot n xs xs) (dot n ys ys))) True =
  dot_cauchy_schwarz n xs ys

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))
const hundred : Nat = mul ten ten

const orthogonal_x : Vec Nat two = VCons Nat one one (VCons Nat zero zero (VNil Nat))
const orthogonal_y : Vec Nat two = VCons Nat one zero (VCons Nat zero one (VNil Nat))
const parallel_x : Vec Nat two = VCons Nat one one (VCons Nat zero two (VNil Nat))
const parallel_y : Vec Nat two = VCons Nat one two (VCons Nat zero four (VNil Nat))

theorem orthogonal_cross_square_is_zero
    : Equal Nat (mul (dot two orthogonal_x orthogonal_y) (dot two orthogonal_x orthogonal_y)) zero =
  Proved

theorem orthogonal_self_product_is_one
    : Equal
        Nat
        (mul (dot two orthogonal_x orthogonal_x) (dot two orthogonal_y orthogonal_y))
        one =
  Proved

theorem parallel_cross_square_is_hundred
    : Equal Nat (mul (dot two parallel_x parallel_y) (dot two parallel_x parallel_y)) hundred =
  Proved

theorem parallel_self_product_is_hundred
    : Equal Nat (mul (dot two parallel_x parallel_x) (dot two parallel_y parallel_y)) hundred =
  Proved

theorem orthogonal_bound_by_law
    : Equal
        Bool
        (leq_nat
          (mul (dot two orthogonal_x orthogonal_y) (dot two orthogonal_x orthogonal_y))
          (mul (dot two orthogonal_x orthogonal_x) (dot two orthogonal_y orthogonal_y)))
        True =
  dot_cauchy_schwarz two orthogonal_x orthogonal_y

theorem control_parallel_equality
    : Equal
        Nat
        (mul (dot two parallel_x parallel_y) (dot two parallel_x parallel_y))
        (mul (dot two parallel_x parallel_x) (dot two parallel_y parallel_y)) =
  Proved
```

### stdlib/linear-algebra/dot-cauchy-schwarz-open

- spec: §29, `dot_cauchy_schwarz`.
- promise class: durable invariant.
- given: the accepted source fence above.
- expect: `cauchy_schwarz_open` is accepted by applying the public law.
  Its `n`, `xs`, and `ys` binders remain open.
- claimed: for every `n` and `xs, ys : Vec Nat n`, the square of their dot
  product is at most the product of their self-dots.
- gap: the client checks public-law usability, not the theorem body or the
  package's trusted-base delta.
- why: the generic theorem applies with all three inputs open; no closed
  instance supplies its result by computation. AC-0's `Refl` and `Proved`
  probes on this open goal are scratch observations, not refusal promises.

### stdlib/linear-algebra/dot-cauchy-schwarz-closed-controls

- spec: §29, `dot_cauchy_schwarz`.
- promise class: durable invariant.
- given: the accepted source fence above.
- expect: all six closed declarations are accepted. The orthogonal pair has
  squared dot zero and self-dot product one; the parallel pair has both sides
  equal to one hundred. `orthogonal_bound_by_law` applies the public law to
  the orthogonal pair. `control_parallel_equality` proves the same equality
  shape as the twin, for the parallel pair.
- claimed: these concrete values and applications are consistent with the
  generic bound.
- gap: closed values and applications do not establish the generic theorem
  body.
- controls: each value is proved independently in the source fence before
  the closed law application and same-form equality control.
- why: the orthogonal values separate the false equality from the bound;
  the parallel values show the same equality form can be true.

## Orthogonal vectors do not have equal squared dot and self-dot product

For this case, start from a fresh copy of the full accepted prefix above and
append only the twin. The source fence for the second case contains only the
twin declaration.

```ken
theorem refuse_orthogonal_equality
    : Equal
        Nat
        (mul (dot two orthogonal_x orthogonal_y) (dot two orthogonal_x orthogonal_y))
        (mul (dot two orthogonal_x orthogonal_x) (dot two orthogonal_y orthogonal_y)) =
  Proved
```

### stdlib/linear-algebra/dot-cauchy-schwarz-orthogonal-equality-refusal

- spec: §29, `dot_cauchy_schwarz` and its bound, not equality.
- promise class: durable invariant.
- given: a fresh copy of the accepted prefix followed by the twin alone.
- expect: the twin is refused with `KernelRejected(TypeMismatch)` within
  its declaration. Do not pin a finer span or diagnostic wording.
- claimed: the squared dot is not always equal to the product of the
  self-dots.
- gap: refusal alone does not show that the equality is false rather than
  merely unproved.
- controls: the accepted prefix proves the orthogonal values zero and one,
  and proves the parallel values one hundred and one hundred. The
  same-form `control_parallel_equality` is accepted with `Proved`.
- why: the twin is a closed false equality between zero and one. Its proof
  form succeeds for the parallel equality control, so the refusal is grounded
  in the concrete values, not an unsupported proof form. The two source
  fences must be checked in separate environments; the twin is not included
  in the accepted prefix.

## Evidence boundary

The assigned base is `89e15e62fac06b79fcda74b640bf262982596d10`.
Architect AC-0 checked the open application, closed values, and false twin
on `be897ec6f`; the Steward verified that the 57 intervening paths do not
change the ruled dependencies. Those are scratch observations, not execution
of this seed or the assembled candidate. CV has not run tests or the official
conformance runner. No CI, publication, or landing is claimed. No
`local/refs/` or external reference implementations were consulted.
