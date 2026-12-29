---
id: KERNEL-RECURSIVE-OCCURRENCE-AT-ITS-OWN-PARAMETERS
title: "Soundness: the kernel accepts a proof of Bottom, because a data type that holds itself at another parameter gets a wrong induction hypothesis"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [KERNEL-METHOD-TYPES-ARE-WELL-FORMED]
github: null
origin: "Adversary evt_2mmnayvk3xdwz (hunt of UNION-42; not caused by it, UNION-16 accepts the proof too). Repeated by the Steward with a compiler of UNION-41 the same hour. Steward-framed 2026-12-28. Built by the Language ring; the kernel ring is down."
---

# An induction hypothesis for the family that is matched

## Objective

The kernel gives an induction hypothesis only for a value of the family that the
match is about. `Bottom` has no proof without an axiom.

## Fixed inputs

`ken check` accepts this with exit 0, with no axiom and no hole:

```ken
data Bag (b : Bool) (a : Type) : Type where {
  End : Equal Bool b True → Bag b a;
  One : Equal Bool b True → a → Bag b a;
  Join : Bag True a → Bag b a }
data Tree = Node (Bag False Tree)
theorem wrong (t : Tree) : Bottom =
  match t { Node bag ↦ match bag {
    End p ↦ p; One p _ ↦ p;
    Join inner ↦ induction hypothesis for inner } }
theorem nothing : Bottom = wrong (Node (Join False Tree (End True Tree Proved)))
```

- **Cause.** In `derive_recursive_shape` (`crates/ken-kernel/src/inductive.rs`), the
  arm for the family itself checks that there are enough arguments, then drops the
  parameters without comparing them with the family's own. `method_type_in` builds
  the hypothesis from that shape, and nothing checks that the type of the hypothesis
  is well formed. Here the motive expects a `Bag False Tree` and gets a `Bag True
  Tree`.
- **Spec.** `14-inductive.md` §1: parameters are "fixed across the whole family". §3:
  a recursive occurrence is `D` applied to its parameters. Only an index may vary.
- **Second effect.** `ken run` panics on every match over such a type
  (`match-panics.ken`), and a native build refuses it.
- **Controls:** `Join : Bag b a → Bag b a` is refused (K0004), and so is the false
  equation by `Proved` alone.
- **In use today:** `WalkRepeat` in `Data/Collections/Map.ken.md` recurs at other
  parameters; its theorem calls itself and asks for no hypothesis. The row
  `a_family_that_grows` of `rt_native_kept_function_match_answer` declares one too.
- The same arm ignores the level arguments of the occurrence. Not tested.
- **Programs:**
  `/workspaces/ken/tmp/adversary-scratch/data-at-another-parameter-proves-false/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## AC-0 (Architect), before code

- What the kernel does with such an occurrence: refuse the declaration, as §3 reads
  today, or admit it without an induction hypothesis. In the second case: why
  matching and the termination check stay sound, and what §3 then says.
- How the parameters are compared, under binders and through a definition, and the
  level arguments too.
- Every other place that takes a recursive occurrence as being at the family's own
  parameters: the shape, the generated `All`, the reduction of a match, the
  elaborator, the erasure, the interpreter.
- Whether the type of a method is checked for being well formed, as a second guard.

## Acceptance

- **AC-1.** `bottom.ken`, `false-is-true.ken` and `number-as-bytes.ken` are refused
  by the kernel itself. The rows build their terms without the elaborator, so that
  its refusals do not hide the kernel's.
- **AC-2.** The class: the occurrence directly, in a container, in a function's
  result, in a pair, at a parameter that is a value, a type, or a term with a bound
  variable, behind a definition, and at another level. Each has a row, and each has a
  twin at the family's own parameters that stays accepted.
- **AC-3.** The catalog checks in full. `WalkRepeat` keeps its theorem.
- **AC-4.** `match-panics.ken` no longer panics: it is refused at its declaration, or
  runs and gives the right answer.
- **AC-5.** No axiom is added, and `trusted_base` does not grow.
- **Mutation.** Without the comparison `bottom.ken` is accepted. CI is green.

## Stop

- A catalog package or an example needs the hypothesis at another parameter.

Checks: 7 fired: the control with the same parameter is refused, so the parameter is
what opens the hole. 8 fired: the kernel's test goes around the elaborator, which
refuses the direct spellings by accident.
