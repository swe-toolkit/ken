# The word after an option

`Capability.Process.Word` finds what a word stands for, such as `simple` in
`--backup=simple`, in the list of the words that an option takes.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

An option such as `--update=older` takes one word of a few. GNU tools let the user
shorten it, and answer a wrong one with the list of all words. The rule for a
shortened word has one trap: `none` is a word of `--update`, and `none-fail` begins
with it. A tool that only looks for words with this beginning would call `none`
ambiguous.

## Definition

The tool gives the words with what each stands for. `by_word` answers with that, or
with GNU's message for a word that fits none of them or more than one. The message
ends with GNU's hint, so it is ready for standard error.

```ken
import Core.Classes.LawfulClasses (bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, map)

import Data.Text.OperandQuote (quote_operand_bytes)

-- A word, another one for the same, and what they stand for.

pub data Word a = MkWord Bytes (Option Bytes) a

export MkWord

-- `option` is how the message names the option, as in `for '--update'`.

pub fn by_word
      (a : Type) (tool : Bytes) (words : List (Word a)) (option : Bytes) (given : Bytes)
    : Result Bytes a =
  found_word
    a
    tool
    words
    option
    given
    (filter (Word a) (is_word a given) words)
    (filter (Word a) (starts_word a given) words)

-- `whole` has the entries with exactly this word, and `begun` those that start with it.
fn found_word
      (a : Type)
      (tool : Bytes)
      (words : List (Word a))
      (option : Bytes)
      (given : Bytes)
      (whole : List (Word a))
      (begun : List (Word a))
    : Result Bytes a =
  match whole {
    Cons first _ ↦ Ok Bytes a (word_meaning a first);
    Nil ↦
      match begun {
        Nil ↦ Err Bytes a (no_word a tool b"invalid" words option given);
        Cons only more ↦
          match more {
            Nil ↦ Ok Bytes a (word_meaning a only);
            Cons _ _ ↦ Err Bytes a (no_word a tool b"ambiguous" words option given)
          }
      }
  }

pub fn word_meaning (a : Type) (word : Word a) : a =
  match word {
    MkWord _ _ meaning ↦ meaning
  }

pub fn is_word (a : Type) (given : Bytes) (word : Word a) : Bool =
  fits a (bytes_deceq_eq given) word

fn starts_word (a : Type) (given : Bytes) (word : Word a) : Bool =
  fits a (starts_with given) word

fn fits (a : Type) (test : Bytes → Bool) (word : Word a) : Bool =
  match word {
    MkWord name other _ ↦
      match other {
        None ↦ test name;
        Some second ↦ bool_or (test name) (test second)
      }
  }

fn starts_with (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

fn no_word
      (a : Type)
      (tool : Bytes)
      (fault : Bytes)
      (words : List (Word a))
      (option : Bytes)
      (given : Bytes)
    : Bytes =
  bytes_join
    (Cons Bytes fault
    (Cons Bytes b" argument "
    (Cons Bytes (quote_operand_bytes given)
    (Cons Bytes (around b" for '" option b"'\nValid arguments are:\n")
    (Cons Bytes (bytes_join (map (Word a) Bytes (word_line a) words))
    (Cons Bytes (around b"Try '" tool b" --help' for more information.")
    (Nil Bytes)))))))

fn word_line (a : Type) (word : Word a) : Bytes = around b"  - '" (word_names a word) b"'\n"

fn word_names (a : Type) (word : Word a) : Bytes =
  match word {
    MkWord name other _ ↦
      match other {
        None ↦ name;
        Some second ↦ around name b"', '" second
      }
  }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

## Using it

An option with the words `never`, `auto` and `always`. A user may write
`--color=al`, but not `--color=a`.

```ken example
data Colour = NoColour | OnTerminal | InColour

const colour_words : List (Word Colour) =
  Cons (Word Colour) (MkWord Colour b"never" (Some Bytes b"no") NoColour)
  (Cons (Word Colour) (MkWord Colour b"auto" (None Bytes) OnTerminal)
  (Cons (Word Colour) (MkWord Colour b"always" (Some Bytes b"yes") InColour)
  (Nil (Word Colour))))

fn colour_for (given : Bytes) : Result Bytes Colour =
  by_word Colour b"paint" colour_words b"--color" given
```

## Laws & proofs

`by_word::whole_word_counts` is the rule for the trap above. If an entry has the
word exactly as it was given, the answer is what the first such entry stands for,
whatever longer words there are.

```ken
pub proof whole_word_counts for by_word
      (a : Type)
      (tool : Bytes)
      (words : List (Word a))
      (option : Bytes)
      (given : Bytes)
      (first : Word a)
      (rest : List (Word a))
      (there : Equal
        (List (Word a))
        (filter (Word a) (is_word a given) words)
        (Cons (Word a) first rest))
    : Equal
        (Result Bytes a)
        (by_word a tool words option given)
        (Ok Bytes a (word_meaning a first)) =
  cong
    (List (Word a))
    (Result Bytes a)
    (filter (Word a) (is_word a given) words)
    (Cons (Word a) first rest)
    (λwhole.
      found_word a tool words option given whole (filter (Word a) (starts_word a given) words))
    there
```

## Design notes

**What a word stands for is any type.** `cp` has functions there that change its
settings. A tool with one such option can have a plain type of its own.

**The list is searched, and its order shows only in the message.** With a handful of
words nothing faster is needed.

## References

- [Common options](https://www.gnu.org/software/coreutils/manual/html_node/Common-options.html):
  the GNU manual; long options and what may be shortened.

## Trust & derivation

All declarations are transparent checked terms over `Bytes`, `List` and `Result`.
The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. `found_word` and the functions for the message are private. The consumers
are `examples/cp` and `Capability.Filesystem.Backup`.
