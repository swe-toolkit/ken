# The groups of a process

`Capability.System.Groups` gives the groups of a process or of a user as one
list, in the order in which GNU `id -G` and `groups` print them, and proves that
the list is complete.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The rights of a process depend on its groups. The system tells them in three
parts, the real group, the effective group and a list. The list need not hold
the effective group, and it can hold a number twice. A person who asks for the
groups wants one list, without obvious repetitions, and nothing left out.

## Definition

`process_groups` puts the effective group first and leaves out each number that
is equal to the first one or to the last one kept.

`own_groups_first` begins with the real group and the effective one, and leaves
these two out of the rest. A number that comes twice in the rest, but is neither
of the two, stays there twice.

```ken
import Core.Classes.LawfulClasses (DecEq_instance_Int, bool_or)

import Core.Logic.Transport (cong, trans)

import Data.Collections.Derived (contains)

pub fn process_groups (effective : Int) (groups : List Int) : List Int =
  Cons Int effective (shortened effective effective groups)

fn shortened (first : Int) (last : Int) (groups : List Int) : List Int =
  match groups {
    Nil ↦ Nil Int;
    Cons group rest ↦
      match eq_int group first {
        True ↦ shortened first last rest;
        False ↦
          match eq_int group last {
            True ↦ shortened first last rest;
            False ↦ Cons Int group (shortened first group rest)
          }
      }
  }

pub fn own_groups_first (real : Int) (effective : Int) (groups : List Int) : List Int =
  after_own (eq_int effective real) real effective groups

fn after_own (same : Bool) (real : Int) (effective : Int) (groups : List Int) : List Int =
  match same {
    True ↦ Cons Int real (without real groups);
    False ↦ Cons Int real (Cons Int effective (without real (without effective groups)))
  }

fn without (number : Int) (groups : List Int) : List Int =
  match groups {
    Nil ↦ Nil Int;
    Cons group rest ↦
      match eq_int group number {
        True ↦ without number rest;
        False ↦ Cons Int group (without number rest)
      }
  }
```

## Using it

For a process, `process_groups` comes first, since the list of the system may
lack the effective group. For a user of the account database the user's own
group is both the real one and the effective one, and the list has it already.

```ken example
import Capability.System.Host (identity_effective_group, identity_groups, identity_real_group)

fn groups_of (identity : ProcessIdentity) : List Int =
  own_groups_first
    (identity_real_group identity)
    (identity_effective_group identity)
    (process_groups (identity_effective_group identity) (identity_groups identity))
```

## Laws & proofs

**No group is lost, and none is added.** A number is in the result exactly if it
is one of the process's own groups or in the list that was given. Someone who
reads the result to learn what a process may do can rely on that.

```ken
pub proof are_all for process_groups
      (number : Int) (effective : Int) (groups : List Int)
    : Equal Bool
        (contains Int DecEq_instance_Int number (process_groups effective groups))
        (contains Int DecEq_instance_Int number (Cons Int effective groups)) =
  once_is_enough
    (eq_int number effective)
    (contains Int DecEq_instance_Int number (shortened effective effective groups))
    (contains Int DecEq_instance_Int number groups)
    (shortened_keeps number effective effective groups)

pub proof are_all for own_groups_first
      (number : Int) (real : Int) (effective : Int) (groups : List Int)
    : Equal Bool
        (contains Int DecEq_instance_Int number (own_groups_first real effective groups))
        (contains Int DecEq_instance_Int number (Cons Int real (Cons Int effective groups))) =
  after_own_are_all number real effective groups (eq_int effective real) Refl
```

The proof goes along the list. A number that is left out is equal to one that
stands in the list already, so it changes nothing. Each step takes the answers
of the comparisons as arguments, with the equations that they come from.

```ken
theorem shortened_keeps
      (number : Int) (first : Int) (last : Int) (groups : List Int)
    : Equal Bool
        (with_two number first last (shortened first last groups))
        (with_two number first last groups) =
  match groups {
    Nil ↦ Refl;
    Cons group rest ↦
      shortened_step
        number
        first
        last
        group
        rest
        (shortened first last rest)
        (shortened first group rest)
        (shortened_keeps number first last rest)
        (shortened_keeps number first group rest)
        (eq_int group first)
        (eq_int group last)
        Refl
        Refl
  }

-- Whether the number is one of the two or in the list.
fn with_two (number : Int) (first : Int) (last : Int) (groups : List Int) : Bool =
  bool_or
    (eq_int number first)
    (bool_or (eq_int number last) (contains Int DecEq_instance_Int number groups))

fn shorten_once
      (is_first : Bool) (is_last : Bool) (group : Int) (skipped : List Int) (taken : List Int)
    : List Int =
  match is_first {
    True ↦ skipped;
    False ↦
      match is_last {
        True ↦ skipped;
        False ↦ Cons Int group taken
      }
  }

theorem shortened_step
      (number : Int)
      (first : Int)
      (last : Int)
      (group : Int)
      (rest : List Int)
      (skipped : List Int)
      (taken : List Int)
      (skip : Equal Bool (with_two number first last skipped) (with_two number first last rest))
      (take : Equal Bool (with_two number first group taken) (with_two number first group rest))
      (is_first : Bool)
      (is_last : Bool)
    : Equal Bool (eq_int group first) is_first
      → Equal Bool (eq_int group last) is_last
      → Equal Bool
        (with_two number first last (shorten_once is_first is_last group skipped taken))
        (with_two number first last (Cons Int group rest)) =
  match is_first {
    True ↦
      λsame _.
        first_again
          (eq_int number first)
          (eq_int number last)
          (eq_int number group)
          (contains Int DecEq_instance_Int number skipped)
          (contains Int DecEq_instance_Int number rest)
          (cong Int Bool group first (eq_int number) (int_eq_sound group first same))
          skip;
    False ↦
      match is_last {
        True ↦
          λ_ same.
            last_again
              (eq_int number first)
              (eq_int number last)
              (eq_int number group)
              (contains Int DecEq_instance_Int number skipped)
              (contains Int DecEq_instance_Int number rest)
              (cong Int Bool group last (eq_int number) (int_eq_sound group last same))
              skip;
        False ↦
          λ_ _.
            another
              (eq_int number first)
              (eq_int number last)
              (bool_or (eq_int number group) (contains Int DecEq_instance_Int number taken))
              (bool_or (eq_int number group) (contains Int DecEq_instance_Int number rest))
              take
      }
  }

theorem without_keeps
      (number : Int) (left_out : Int) (groups : List Int)
    : Equal Bool
        (contains Int DecEq_instance_Int number (Cons Int left_out (without left_out groups)))
        (contains Int DecEq_instance_Int number (Cons Int left_out groups)) =
  match groups {
    Nil ↦ Refl;
    Cons group rest ↦
      without_step
        number
        left_out
        group
        rest
        (without left_out rest)
        (without_keeps number left_out rest)
        (eq_int group left_out)
        Refl
  }

fn leave_out (same : Bool) (group : Int) (kept : List Int) : List Int =
  match same {
    True ↦ kept;
    False ↦ Cons Int group kept
  }

theorem without_step
      (number : Int)
      (left_out : Int)
      (group : Int)
      (rest : List Int)
      (kept : List Int)
      (so_far : Equal
        Bool
        (contains Int DecEq_instance_Int number (Cons Int left_out kept))
        (contains Int DecEq_instance_Int number (Cons Int left_out rest)))
      (decision : Bool)
    : Equal Bool (eq_int group left_out) decision
      → Equal Bool
        (contains
          Int
          DecEq_instance_Int
          number
          (Cons Int left_out (leave_out decision group kept)))
        (contains Int DecEq_instance_Int number (Cons Int left_out (Cons Int group rest))) =
  match decision {
    True ↦
      λsame.
        trans
          Bool
          (contains Int DecEq_instance_Int number (Cons Int left_out kept))
          (contains Int DecEq_instance_Int number (Cons Int left_out rest))
          (contains Int DecEq_instance_Int number (Cons Int left_out (Cons Int group rest)))
          so_far
          (repeated_first
            (eq_int number left_out)
            (eq_int number group)
            (contains Int DecEq_instance_Int number rest)
            (cong Int Bool group left_out (eq_int number) (int_eq_sound group left_out same)));
    False ↦
      λ_.
        another
          (eq_int number left_out)
          (eq_int number group)
          (contains Int DecEq_instance_Int number kept)
          (contains Int DecEq_instance_Int number rest)
          so_far
  }

theorem after_own_are_all
      (number : Int) (real : Int) (effective : Int) (groups : List Int) (decision : Bool)
    : Equal Bool (eq_int effective real) decision
      → Equal Bool
        (contains Int DecEq_instance_Int number (after_own decision real effective groups))
        (contains Int DecEq_instance_Int number (Cons Int real (Cons Int effective groups))) =
  match decision {
    True ↦
      λsame.
        trans
          Bool
          (contains Int DecEq_instance_Int number (Cons Int real (without real groups)))
          (contains Int DecEq_instance_Int number (Cons Int real groups))
          (contains Int DecEq_instance_Int number (Cons Int real (Cons Int effective groups)))
          (without_keeps number real groups)
          (repeated_first
            (eq_int number real)
            (eq_int number effective)
            (contains Int DecEq_instance_Int number groups)
            (cong Int Bool effective real (eq_int number) (int_eq_sound effective real same)));
    False ↦
      λ_.
        both_kept
          (eq_int number real)
          (eq_int number effective)
          (contains Int DecEq_instance_Int number (without real (without effective groups)))
          (contains Int DecEq_instance_Int number (without effective groups))
          (contains Int DecEq_instance_Int number groups)
          (without_keeps number real (without effective groups))
          (without_keeps number effective groups)
  }
```

The rest is about `or` alone. Each truth value is tried.

```ken
theorem once_is_enough
      (a : Bool) (kept : Bool) (all : Bool)
    : Equal Bool (bool_or a (bool_or a kept)) (bool_or a (bool_or a all))
      → Equal Bool (bool_or a kept) (bool_or a all) =
  match a {
    True ↦ λ_. Proved;
    False ↦ λsame. same
  }

theorem repeated_first
      (a : Bool) (b : Bool) (rest : Bool)
    : Equal Bool b a → Equal Bool (bool_or a rest) (bool_or a (bool_or b rest)) =
  match a {
    True ↦ λ_. Proved;
    False ↦
      match b {
        True ↦ λsame. absurd same;
        False ↦ λ_. Refl
      }
  }

theorem first_again
      (a : Bool) (b : Bool) (c : Bool) (kept : Bool) (all : Bool)
    : Equal Bool c a
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b all))
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b (bool_or c all))) =
  match a {
    True ↦ λ_ _. Proved;
    False ↦
      match c {
        True ↦ λsame _. absurd same;
        False ↦ λ_ so_far. so_far
      }
  }

theorem last_again
      (a : Bool) (b : Bool) (c : Bool) (kept : Bool) (all : Bool)
    : Equal Bool c b
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b all))
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b (bool_or c all))) =
  match a {
    True ↦ λ_ _. Proved;
    False ↦
      match b {
        True ↦ λ_ _. Proved;
        False ↦
          match c {
            True ↦ λsame _. absurd same;
            False ↦ λ_ so_far. so_far
          }
      }
  }

theorem another
      (a : Bool) (b : Bool) (kept : Bool) (all : Bool)
    : Equal Bool (bool_or a kept) (bool_or a all)
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b all)) =
  match a {
    True ↦ λ_. Proved;
    False ↦
      match b {
        True ↦ λ_. Proved;
        False ↦ λsame. same
      }
  }

theorem both_kept
      (a : Bool) (b : Bool) (twice : Bool) (once : Bool) (all : Bool)
    : Equal Bool (bool_or a twice) (bool_or a once)
      → Equal Bool (bool_or b once) (bool_or b all)
      → Equal Bool (bool_or a (bool_or b twice)) (bool_or a (bool_or b all)) =
  match a {
    True ↦ λ_ _. Proved;
    False ↦
      match b {
        True ↦ λ_ _. Proved;
        False ↦ λfirst second. trans Bool twice once all first second
      }
  }
```

## Design notes

**Repetitions that remain.** A list without any repetition would be tidier.
GNU's tools leave out only those next to each other and those of the two own
groups, and a script may compare the lines. So the rule here is theirs.

**The laws do not speak of the order,** nor of how often a number comes. They say
which numbers are there, since that is what decides about rights.

## References

- [Persona of a process](https://www.gnu.org/software/libc/manual/html_node/Process-Persona.html):
  the GNU C library manual; real and effective groups, and the further ones.
- [`Capability.System.Host`](Host.ken.md) asks the system for the numbers.

## Trust & derivation

All declarations are transparent checked terms over `Int`, `Bool` and `List`. The
package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. The laws rest on `int_eq_sound` of the prelude. `process_groups`,
`own_groups_first` and the two laws `are_all` are public. The consumers
are `examples/id` and `examples/groups`.
