# Data.Collections.StepThrough

A pass over a list that goes on from a state, and the law that it does not
matter into which pieces the list is cut.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A tool gets its input in pieces, and where one ends depends on the host: a pipe
gives what it has. The tool passes over each piece with the state that the last
one left, and writes as it goes. What it writes must be what one pass over the
whole input writes. This package proves that once, for every tool whose pass
takes one element at a time.

## Definition

`Stepped` is what a step or a pass comes to: the next state, and what it wrote.
A pass is any function `s → List i → Stepped s o`. `pass_pieces` runs it on each
piece in turn and joins what was written.

```ken
export MkStepped

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (list_concat)

pub data Stepped s o = MkStepped s (List o)

pub fn pass_pieces
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (state : s)
      (pieces : List (List i))
    : Stepped s o =
  match pieces {
    Nil ↦ MkStepped s o state (Nil o);
    Cons piece later ↦ pass_pieces_on s i o pass (pass state piece) later
  }

fn pass_pieces_on
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (stepped : Stepped s o)
      (pieces : List (List i))
    : Stepped s o =
  match stepped {
    MkStepped state written ↦ with_written s o written (pass_pieces s i o pass state pieces)
  }

pub fn pass_onward
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (stepped : Stepped s o)
      (rest : List i)
    : Stepped s o =
  match stepped {
    MkStepped state written ↦
      match written {
        Nil ↦ pass state rest;
        Cons _ _ ↦ with_written s o written (pass state rest)
      }
  }

pub fn with_written
      (s : Type) (o : Type) (written : List o) (later : Stepped s o)
    : Stepped s o =
  match later {
    MkStepped state more ↦ MkStepped s o state (list_append o written more)
  }

pub fn stepped_written (s : Type) (o : Type) (stepped : Stepped s o) : List o =
  match stepped {
    MkStepped _ written ↦ written
  }
```

`step_through` is the plain pass for a given step.

```ken
pub fn step_through
      (s : Type) (i : Type) (o : Type) (step : s → i → Stepped s o) (state : s) (input : List i)
    : Stepped s o =
  match input {
    Nil ↦ MkStepped s o state (Nil o);
    Cons first rest ↦ step_on s i o step (step state first) rest
  }

fn step_on
      (s : Type)
      (i : Type)
      (o : Type)
      (step : s → i → Stepped s o)
      (moved : Stepped s o)
      (input : List i)
    : Stepped s o =
  match moved {
    MkStepped state written ↦
      match written {
        Nil ↦ step_through s i o step state input;
        Cons _ _ ↦ with_written s o written (step_through s i o step state input)
      }
  }
```

## Using it

A pass has to satisfy two equations. It leaves the state as it is at the end of
the list. And it takes one element with its step and goes on with the rest, as
`pass_onward` says. If it is written as `step_through` is, both hold by
computation, and its law is one application:

```ken example
import Data.Collections.List (list_concat)

import Data.Collections.StepThrough
  (MkStepped, Stepped, pass_pieces, pieces_do_not_show, with_written)

-- Every second element. The state says whether the next one is written.
fn every_second (a : Type) (writes : Bool) (xs : List a) : Stepped Bool a =
  match xs {
    Nil ↦ MkStepped Bool a writes (Nil a);
    Cons x rest ↦ second_onward a (one_of_two a writes x) rest
  }

fn one_of_two (a : Type) (writes : Bool) (x : a) : Stepped Bool a =
  match writes {
    True ↦ MkStepped Bool a False (Cons a x (Nil a));
    False ↦ MkStepped Bool a True (Nil a)
  }

fn second_onward (a : Type) (stepped : Stepped Bool a) (rest : List a) : Stepped Bool a =
  match stepped {
    MkStepped writes written ↦
      match written {
        Nil ↦ every_second a writes rest;
        Cons _ _ ↦ with_written Bool a written (every_second a writes rest)
      }
  }

theorem the_cut_does_not_show
      (a : Type) (pieces : List (List a)) (writes : Bool)
    : Equal
        (Stepped Bool a)
        (pass_pieces Bool a a (every_second a) writes pieces)
        (every_second a writes (list_concat a pieces)) =
  pieces_do_not_show
    Bool
    a
    a
    (every_second a)
    (one_of_two a)
    (λ_. Refl)
    (λ_ _ _. Refl)
    pieces
    writes
```

A pass of another shape proves the second equation by cases, as `examples/tr`
does.

## Laws & proofs

`pieces_do_not_show` is the law. `pass_in_parts` is its step: a pass over two
lists that are joined is the pass over the first, which goes on over the second.

```ken
pub theorem pieces_do_not_show
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (step : s → i → Stepped s o)
      (at_end : (state : s)
        → Equal
        (Stepped s o)
        (pass state (Nil i))
        (MkStepped s o state (Nil o)))
      (at_next : (state : s)
        → (first : i)
        → (rest : List i)
        → Equal
        (Stepped s o)
        (pass state (Cons i first rest))
        (pass_onward s i o pass (step state first) rest))
      (pieces : List (List i))
    : (state : s)
      → Equal
        (Stepped s o)
        (pass_pieces s i o pass state pieces)
        (pass state (list_concat i pieces)) =
  match pieces {
    Nil ↦
      λstate.
        sym (Stepped s o) (pass state (Nil i)) (MkStepped s o state (Nil o)) (at_end state);
    Cons piece later ↦
      λstate.
        trans
          (Stepped s o)
          (pass_pieces_on s i o pass (pass state piece) later)
          (pass_onward s i o pass (pass state piece) (list_concat i later))
          (pass state (list_append i piece (list_concat i later)))
          (onward_same
            s
            i
            o
            pass
            later
            (pieces_do_not_show s i o pass step at_end at_next later)
            (pass state piece))
          (sym
            (Stepped s o)
            (pass state (list_append i piece (list_concat i later)))
            (pass_onward s i o pass (pass state piece) (list_concat i later))
            (pass_in_parts s i o pass step at_end at_next piece (list_concat i later) state))
  }

pub theorem pass_in_parts
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (step : s → i → Stepped s o)
      (at_end : (state : s)
        → Equal
        (Stepped s o)
        (pass state (Nil i))
        (MkStepped s o state (Nil o)))
      (at_next : (state : s)
        → (first : i)
        → (rest : List i)
        → Equal
        (Stepped s o)
        (pass state (Cons i first rest))
        (pass_onward s i o pass (step state first) rest))
      (xs : List i)
      (ys : List i)
    : (state : s)
      → Equal
        (Stepped s o)
        (pass state (list_append i xs ys))
        (pass_onward s i o pass (pass state xs) ys) =
  match xs {
    Nil ↦
      λstate.
        sym
          (Stepped s o)
          (pass_onward s i o pass (pass state (Nil i)) ys)
          (pass state ys)
          (cong
            (Stepped s o)
            (Stepped s o)
            (pass state (Nil i))
            (MkStepped s o state (Nil o))
            (λmoved. pass_onward s i o pass moved ys)
            (at_end state));
    Cons x rest ↦
      λstate.
        trans
          (Stepped s o)
          (pass state (Cons i x (list_append i rest ys)))
          (pass_onward s i o pass (step state x) (list_append i rest ys))
          (pass_onward s i o pass (pass state (Cons i x rest)) ys)
          (at_next state x (list_append i rest ys))
          (trans
            (Stepped s o)
            (pass_onward s i o pass (step state x) (list_append i rest ys))
            (pass_onward s i o pass (pass_onward s i o pass (step state x) rest) ys)
            (pass_onward s i o pass (pass state (Cons i x rest)) ys)
            (onward_in_parts
              s
              i
              o
              pass
              rest
              ys
              (pass_in_parts s i o pass step at_end at_next rest ys)
              (step state x))
            (cong
              (Stepped s o)
              (Stepped s o)
              (pass_onward s i o pass (step state x) rest)
              (pass state (Cons i x rest))
              (λmoved. pass_onward s i o pass moved ys)
              (sym
                (Stepped s o)
                (pass state (Cons i x rest))
                (pass_onward s i o pass (step state x) rest)
                (at_next state x rest))))
  }
```

```ken
theorem onward_same
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (later : List (List i))
      (rest : (state : s)
        → Equal
        (Stepped s o)
        (pass_pieces s i o pass state later)
        (pass state (list_concat i later)))
      (stepped : Stepped s o)
    : Equal
        (Stepped s o)
        (pass_pieces_on s i o pass stepped later)
        (pass_onward s i o pass stepped (list_concat i later)) =
  match stepped {
    MkStepped state written ↦
      trans
        (Stepped s o)
        (with_written s o written (pass_pieces s i o pass state later))
        (with_written s o written (pass state (list_concat i later)))
        (pass_onward s i o pass (MkStepped s o state written) (list_concat i later))
        (cong
          (Stepped s o)
          (Stepped s o)
          (pass_pieces s i o pass state later)
          (pass state (list_concat i later))
          (with_written s o written)
          (rest state))
        (join_or_not s i o pass state written (list_concat i later))
  }

theorem join_or_not
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (state : s)
      (written : List o)
      (input : List i)
    : Equal
        (Stepped s o)
        (with_written s o written (pass state input))
        (pass_onward s i o pass (MkStepped s o state written) input) =
  match written {
    Nil ↦ nothing_first s o (pass state input);
    Cons _ _ ↦ Refl
  }

theorem onward_in_parts
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (xs : List i)
      (ys : List i)
      (same : (state : s)
        → Equal
        (Stepped s o)
        (pass state (list_append i xs ys))
        (pass_onward s i o pass (pass state xs) ys))
      (stepped : Stepped s o)
    : Equal
        (Stepped s o)
        (pass_onward s i o pass stepped (list_append i xs ys))
        (pass_onward s i o pass (pass_onward s i o pass stepped xs) ys) =
  match stepped {
    MkStepped state written ↦
      match written {
        Nil ↦ same state;
        Cons first others ↦
          trans
            (Stepped s o)
            (with_written s o (Cons o first others) (pass state (list_append i xs ys)))
            (with_written s o (Cons o first others) (pass_onward s i o pass (pass state xs) ys))
            (pass_onward s i o pass (with_written s o (Cons o first others) (pass state xs)) ys)
            (cong
              (Stepped s o)
              (Stepped s o)
              (pass state (list_append i xs ys))
              (pass_onward s i o pass (pass state xs) ys)
              (with_written s o (Cons o first others))
              (same state))
            (join_before s i o pass first others (pass state xs) ys)
      }
  }

theorem join_before
      (s : Type)
      (i : Type)
      (o : Type)
      (pass : s → List i → Stepped s o)
      (first : o)
      (others : List o)
      (stepped : Stepped s o)
      (input : List i)
    : Equal
        (Stepped s o)
        (with_written s o (Cons o first others) (pass_onward s i o pass stepped input))
        (pass_onward s i o pass (with_written s o (Cons o first others) stepped) input) =
  match stepped {
    MkStepped state written ↦
      match written {
        Nil ↦
          cong
            (List o)
            (Stepped s o)
            others
            (list_append o others (Nil o))
            (λkept. with_written s o (Cons o first kept) (pass state input))
            (sym
              (List o)
              (list_append o others (Nil o))
              others
              ((proof right_unit for list_append) o others));
        Cons next more ↦
          join_twice s o (Cons o first others) (Cons o next more) (pass state input)
      }
  }

theorem nothing_first
      (s : Type) (o : Type) (later : Stepped s o)
    : Equal (Stepped s o) (with_written s o (Nil o) later) later =
  match later {
    MkStepped _ _ ↦ Refl
  }

theorem join_twice
      (s : Type) (o : Type) (first : List o) (second : List o) (later : Stepped s o)
    : Equal
        (Stepped s o)
        (with_written s o first (with_written s o second later))
        (with_written s o (list_append o first second) later) =
  match later {
    MkStepped state more ↦
      cong
        (List o)
        (Stepped s o)
        (list_append o first (list_append o second more))
        (list_append o (list_append o first second) more)
        (MkStepped s o state)
        (sym
          (List o)
          (list_append o (list_append o first second) more)
          (list_append o first (list_append o second more))
          ((proof assoc for list_append) o first second more))
  }
```

## Design notes

**Why the law is about any pass, and not about one loop.** A native program runs
a loop that gets its step as an argument more slowly than one with the step
written into it: `cut`, `head` and `tr` needed between 32 and 87 percent more
time. So a tool keeps its own loop, and the law comes to it. `step_through` is
there for a tool that does not need the speed.

**Why `pass_onward` looks at what was written.** A join costs a copy. Most steps
of many tools write nothing, and then nothing has to be joined.

## References

[Lists](List.ken.md) and [what is derived for them](Derived.ken.md).

## Trust & derivation

Everything here is defined and proved in Ken, by induction on the list. The
module adds no postulate, primitive or trusted-base entry.
