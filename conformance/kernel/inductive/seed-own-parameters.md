# Recursive occurrences use their family's own parameters

Format: `../../README.md`. This seed pins the own-parameter admission rule for
recursive occurrences in inductive declarations.

Ground truth: `spec/10-kernel/14-inductive.md` §1 and §6. The recursive family
must appear at its own parameters; only its indices may vary. The constructor
argument is direct, so this seed does not claim coverage of function, pair, or
nested positions.

The refusal is `RED-UNTIL-KERNEL-RECURSIVE-OCCURRENCE-AT-ITS-OWN-PARAMETERS`.
On main `918840bf53695b32ba6863d36f99d91bdcf0bcca`, both programs parsed and
`ken check` exited 0. That is baseline evidence for the current defect, not the
expected conformance result. The repair is expected to make only the first
program reject.

## kernel/inductive/recursive-occurrence-at-other-parameter-rejected

- spec: `14 §1`, `§6`
- given:

  ```ken
  data Bag (b : Bool) (a : Type) : Type where {
    End : Equal Bool b True → Bag b a;
    One : Equal Bool b True → a → Bag b a;
    Join : Bag True a → Bag b a
  }
  ```

- expect: **rejects at declaration** with `IllFormedDecl` (`K0009`)
- why: `b` is a family parameter, not an index. `Join` holds a `Bag True a`
  inside a family over `b`, so the recursive occurrence is not at the family's
  own parameters. The motive for `Bag b a` has no induction hypothesis for
  that child. This case is red until the named kernel repair.

## kernel/inductive/recursive-occurrence-at-own-parameter-accepted

- spec: `14 §1`, `§3`, `§6`
- given: the same declaration, with `Join : Bag b a → Bag b a`
- expect: **accepted**; `Bag` and its dependent eliminator are admitted
- why: the recursive occurrence uses the family's own parameters. This is the
  positive control for the refusal above: the only changed token is `True`
  versus `b` in the recursive `Bag` application.
