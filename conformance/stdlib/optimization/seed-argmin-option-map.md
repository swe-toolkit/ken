# Mapping candidates commutes with Option selection

Format: `../../README.md`.
Spec: `spec/50-stdlib/72-optimization.md` §4.9.
Frame: `docs/program/issues/SPEC-OPTIMIZATION-ARGMIN-OPTION-MAP.md`.
Architect AC-0: `evt_tk7m1rt9qnm5`.

This seed is authored but unexecuted. No claim is made that the official
conformance runner has executed it.

The fixture uses `a = b = Nat`, identity cost, `xs3 = [0, 1, 2]`, and
`reverse_three` mapping `0 ↦ 2`, `1 ↦ 1`, and `2 ↦ 0`. Selecting from
the mapped candidates and selecting with the composed cost both produce
`Some 0` for argmin. Selecting first with the uncomposed identity cost
then mapping produces `Some 2`. The closed values distinguish these
routes for this fixture; they do not establish the generic laws.

The open claims require the public laws: for arbitrary `xs`, the result
is not decided by computation. The isolated uncomposed-cost twin is
expected to refuse, but that refusal alone is not evidence of falsity.
The closed three-candidate controls in the accepted prefix supply that
evidence by showing the differing results, `Some 0` and `Some 2`.

## Accepted client

The complete block accepts. Its closed claims fix the mapped, composed,
and uncomposed outcomes for the three candidates. The two open claims
apply the corresponding public laws at arbitrary `xs`.

```ken
import Algorithm.Optimization.Argmin
  (argmin_option, argmax_option, argmin_option_map, argmax_option_map)
import Data.Collections.Derived (map)
import Core.Function.Combinators (comp)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn identity_cost (n : Nat) : Nat = n

fn reverse_three (n : Nat) : Nat =
  match n {
    Zero ↦ two;
    Suc m ↦
      match m {
        Zero ↦ one;
        Suc r ↦ Zero
      }
  }

fn image (outcome : Option Nat) : Option Nat =
  match outcome {
    None ↦ None Nat;
    Some y ↦ Some Nat (reverse_three y)
  }

const xs3 : List Nat = Cons Nat Zero (Cons Nat one (Cons Nat two (Nil Nat)))

theorem argmin_mapped_value :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three xs3))
      (Some Nat Zero) = Proved

theorem argmin_composed_value :
    Equal (Option Nat)
      (image (argmin_option Nat (comp Nat Nat Nat identity_cost reverse_three) xs3))
      (Some Nat Zero) = Proved

theorem argmin_uncomposed_value :
    Equal (Option Nat)
      (image (argmin_option Nat identity_cost xs3))
      (Some Nat two) = Proved

theorem argmax_mapped_value :
    Equal (Option Nat)
      (argmax_option Nat identity_cost (map Nat Nat reverse_three xs3))
      (Some Nat two) = Proved

theorem argmax_uncomposed_value :
    Equal (Option Nat)
      (image (argmax_option Nat identity_cost xs3))
      (Some Nat Zero) = Proved

theorem argmin_option_map_open (xs : List Nat) :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three xs))
      (image (argmin_option Nat (comp Nat Nat Nat identity_cost reverse_three) xs)) =
  argmin_option_map Nat Nat reverse_three identity_cost xs

theorem argmax_option_map_open (xs : List Nat) :
    Equal (Option Nat)
      (argmax_option Nat identity_cost (map Nat Nat reverse_three xs))
      (image (argmax_option Nat (comp Nat Nat Nat identity_cost reverse_three) xs)) =
  argmax_option_map Nat Nat reverse_three identity_cost xs
```

### stdlib/optimization/argmin-option-map

- spec: §4.9; mapping candidates before selection agrees with selecting
  under the cost composed with the map.
- promise class: durable invariant.
- given: `[0, 1, 2]`, identity cost, and `reverse_three` mapping the
  candidates to `[2, 1, 0]`.
- expect: the mapped and composed-cost argmin results are `Some 0`; the
  uncomposed-cost route is `Some 2`; the argmin and argmax open law
  applications accept.
- measured: the closed mapped, composed and uncomposed argmin values,
  the mapped and uncomposed argmax values, and both open law applications.
- claimed: for these candidates, argmin after mapping equals the image
  of argmin under the composed cost; the same public mapping relation
  applies to argmax.
- gap: the closed values do not establish either generic theorem. The
  open claims use the public laws and do not establish their proof bodies.
- controls: `argmin_composed_value` and `argmin_uncomposed_value`
  establish the differing `Some 0` and `Some 2` outcomes. The open
  claims expose the law applications for arbitrary lists.
- why: `reverse_three` reverses the candidate values, so selecting under
  the composed cost preserves the correspondence while the uncomposed
  identity cost selects a different candidate.

## Refuse the uncomposed-cost twin

Append the final theorem alone to a fresh full copy of the accepted
prefix. It claims the mapped argmin equals the image of selection under
the uncomposed cost instead of the composed cost. The expected refusal
is `KernelRejected(TypeMismatch)` in this theorem; do not pin a numeric
span or GlobalIds. The refusal is not itself the falsity witness: the
closed controls in the prefix show that the mapped route is `Some 0`
while the uncomposed route is `Some 2`.

```ken
import Algorithm.Optimization.Argmin
  (argmin_option, argmax_option, argmin_option_map, argmax_option_map)
import Data.Collections.Derived (map)
import Core.Function.Combinators (comp)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn identity_cost (n : Nat) : Nat = n

fn reverse_three (n : Nat) : Nat =
  match n {
    Zero ↦ two;
    Suc m ↦
      match m {
        Zero ↦ one;
        Suc r ↦ Zero
      }
  }

fn image (outcome : Option Nat) : Option Nat =
  match outcome {
    None ↦ None Nat;
    Some y ↦ Some Nat (reverse_three y)
  }

const xs3 : List Nat = Cons Nat Zero (Cons Nat one (Cons Nat two (Nil Nat)))

theorem argmin_mapped_value :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three xs3))
      (Some Nat Zero) = Proved

theorem argmin_composed_value :
    Equal (Option Nat)
      (image (argmin_option Nat (comp Nat Nat Nat identity_cost reverse_three) xs3))
      (Some Nat Zero) = Proved

theorem argmin_uncomposed_value :
    Equal (Option Nat)
      (image (argmin_option Nat identity_cost xs3))
      (Some Nat two) = Proved

theorem argmax_mapped_value :
    Equal (Option Nat)
      (argmax_option Nat identity_cost (map Nat Nat reverse_three xs3))
      (Some Nat two) = Proved

theorem argmax_uncomposed_value :
    Equal (Option Nat)
      (image (argmax_option Nat identity_cost xs3))
      (Some Nat Zero) = Proved

theorem argmin_option_map_open (xs : List Nat) :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three xs))
      (image (argmin_option Nat (comp Nat Nat Nat identity_cost reverse_three) xs)) =
  argmin_option_map Nat Nat reverse_three identity_cost xs

theorem argmax_option_map_open (xs : List Nat) :
    Equal (Option Nat)
      (argmax_option Nat identity_cost (map Nat Nat reverse_three xs))
      (image (argmax_option Nat (comp Nat Nat Nat identity_cost reverse_three) xs)) =
  argmax_option_map Nat Nat reverse_three identity_cost xs

theorem refused_uncomposed_cost (xs : List Nat) :
    Equal (Option Nat)
      (argmin_option Nat identity_cost (map Nat Nat reverse_three xs))
      (image (argmin_option Nat identity_cost xs)) =
  argmin_option_map Nat Nat reverse_three identity_cost xs
```

### stdlib/optimization/reject-argmin-option-map-uncomposed-cost

- spec: §4.9; the right-side selection must use the cost composed with
  `reverse_three`.
- promise class: durable invariant.
- given: the accepted prefix and the appended open
  `refused_uncomposed_cost` claim.
- expect: the prefix accepts; the appended law application refuses with
  `KernelRejected(TypeMismatch)`.
- measured: the accepted open argmin application uses the composed cost;
  the twin changes to the uncomposed cost and refuses in its own
  declaration.
- claimed: the generic mapping law does not license selection under an
  uncomposed cost.
- gap: refusal of this open law application does not itself prove that
  its claimed equality is false for any particular list.
- controls: the closed prefix proves the mapped and composed-cost
  argmin outcomes are `Some 0` and the uncomposed-cost outcome is
  `Some 2` for `xs3`.
- why: on this three-candidate fixture, applying the map after choosing
  under identity cost produces a different value than choosing mapped
  candidates under identity cost.

## Evidence boundary

The expected behaviors are grounded in Architect AC-0 Ruling 4. Its
reported scratch measurements are not execution of this Markdown seed.
The seed has not been run through the official conformance runner. No
CI, publication, landing or landed-trust measurement is claimed.
