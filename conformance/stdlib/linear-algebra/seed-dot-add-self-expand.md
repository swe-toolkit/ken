# The self-dot of a vector sum expands — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/65-linear-algebra.md` §32, from Spec child
`14fd919c5ff553b3a4981db644eb5eba744bb5ec`.
Architect AC-0: `evt_4k36tazx08s3s`.
Spec child report: `evt_5qv1m29ehyzm3`.

Status: authored expectations, not executed. This seed checks the public
§32 law application and a closed counterexample to dropping the cross term;
it does not verify the generic proof body or trust delta.

## Accepted open application and singleton controls

The accepted source fence is the full prefix. The refusal twin below is not
part of this fence.

```ken
import Data.Vector.Vector (Vec, VNil, VCons)
import Data.Numeric.Nat.Arithmetic (add, mul)
import Algorithm.LinearAlgebra.NatMatrix (vector_add, dot, dot_add_self_expand)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const single : Vec Nat one = VCons Nat zero one (VNil Nat)

theorem dot_add_self_expand_open
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat
        (dot n (vector_add n xs ys) (vector_add n xs ys))
        (add (add (dot n xs xs) (mul (Suc (Suc Zero)) (dot n xs ys))) (dot n ys ys)) =
  dot_add_self_expand n xs ys

theorem single_sum_self_dot_is_four
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        four =
  Proved

theorem single_self_dots_sum_to_two
    : Equal Nat
        (add (dot one single single) (dot one single single))
        two =
  Proved

theorem single_cross_dot_is_one
    : Equal Nat (dot one single single) one =
  Proved

theorem single_expansion_by_law
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        (add
          (add
            (dot one single single)
            (mul (Suc (Suc Zero)) (dot one single single)))
          (dot one single single)) =
  dot_add_self_expand one single single

theorem control_single_expansion_proved
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        (add
          (add
            (dot one single single)
            (mul (Suc (Suc Zero)) (dot one single single)))
          (dot one single single)) =
  Proved
```

### stdlib/linear-algebra/dot-add-self-expand-open-and-singleton-controls

- spec: §32, `dot_add_self_expand`.
- promise class: durable invariant.
- given: the complete source fence above, with `n`, `xs`, and `ys` open in
  `dot_add_self_expand_open`.
- expect: the open law application and all five singleton theorem
  declarations are accepted.
- claimed: the law is premise-free. At `n = 1` with `xs = ys = [1]`, the
  self-dot of the sum is 4, the two self-dots sum to 2, and the cross dot is
  1. The closed instance accepts by `dot_add_self_expand`; the same-form
  expansion with the cross term accepts by `Proved`.
- gap: the open application and closed controls do not establish the generic
  theorem body or its trust delta.
- why: the open client checks public-law usability with all three inputs
  open. The singleton controls ground the values used by the refused twin;
  the same-form control shows that `Proved` can establish the correct closed
  expansion.

## Dropping the cross term is false

Start from a fresh copy of the complete accepted prefix above and append only
this theorem. The source fence for this case contains the prefix and twin.

```ken
theorem refuse_single_dropped_cross
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        (add (dot one single single) (dot one single single)) =
  Proved
```

### stdlib/linear-algebra/dot-add-self-expand-dropped-cross-refused

- spec: §32, `dot_add_self_expand`.
- promise class: durable invariant.
- given: a fresh copy of the accepted prefix followed by the twin alone.
- expect: `refuse_single_dropped_cross` is refused with
  `KernelRejected(TypeMismatch)` in its own declaration. Do not pin a finer
  span or diagnostic wording.
- claimed: omitting the doubled cross dot is not a valid expansion law.
- gap: refusal alone does not show that the equality is false rather than
  merely unproved.
- controls: the accepted prefix establishes 4 for the self-dot of the sum
  and 2 for the two self-dots. Its same-form `control_single_expansion_proved`
  accepts with the cross term retained.
- why: the twin is a closed false equality between 4 and 2. The same proof
  form succeeds for the correct expansion, so the refusal is grounded in the
  value rather than a proof-form limitation.

## Evidence boundary and provenance

Architect AC-0 reports the open law application, singleton controls, and
same-form accepted expansion in scratch. It reports the dropped-cross twin
as `KernelRejected(TypeMismatch)` in its own declaration. These are scratch
observations, not execution of these seed fences or the official conformance
runner. Bare open `Refl` and `Proved` probes are not refusal promises. CV ran
no tests or `ken check`; no CI, publication, or landing is claimed.

Provenance: first-party Spec child
`14fd919c5ff553b3a4981db644eb5eba744bb5ec`, Architect AC-0
`evt_4k36tazx08s3s`, Spec child report `evt_5qv1m29ehyzm3`, and
first-principles singleton arithmetic. No external references,
`local/refs`, or copyleft material were consulted.
