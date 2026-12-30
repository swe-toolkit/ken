# Terminals that show colours

`Capability.Console.Terminals` says whether the terminal that the environment
names is known to show colours.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A sequence that sets a colour is text like any other for a terminal that does
not know it, and spoils what is printed. A program cannot ask the terminal. Its
environment has two variables that help: `COLORTERM` is set by many terminals
that show colours, and `TERM` names the kind of terminal. `ls` and `dircolors`
have to agree about them, since one prepares the colours for the other.

## Definition

`coloured_terminals` has patterns for `TERM`, as `Data.Text.ShellPattern` reads
them. A dot at the start of a name is an octet like any other here.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_or)

import Data.Text.ShellPattern (ByAnyPiece, fits)

pub const coloured_terminals : List Bytes =
  Cons
    Bytes
    b"Eterm"
    (Cons Bytes b"ansi"
    (Cons Bytes b"*color*"
    (Cons Bytes b"con[0-9]*x[0-9]*"
    (Cons Bytes b"cons25"
    (Cons Bytes b"console"
    (Cons Bytes b"cygwin"
    (Cons Bytes b"*direct*"
    (Cons Bytes b"dtterm"
    (Cons Bytes b"gnome"
    (Cons Bytes b"hurd"
    (Cons Bytes b"jfbterm"
    (Cons Bytes b"konsole"
    (Cons Bytes b"kterm"
    (Cons Bytes b"linux"
    (Cons Bytes b"linux-c"
    (Cons Bytes b"mlterm"
    (Cons Bytes b"putty"
    (Cons Bytes b"rxvt*"
    (Cons Bytes b"screen*"
    (Cons Bytes b"st"
    (Cons Bytes b"terminator"
    (Cons Bytes b"tmux*"
    (Cons Bytes b"vt100"
    (Cons Bytes b"vt220"
    (Cons Bytes b"xterm*"
    (Nil Bytes))))))))))))))))))))))))))

-- With the values of `TERM` and `COLORTERM`, which are empty if they are not set.

pub fn shows_colours (term : Bytes) (colorterm : Bytes) : Bool =
  match colorterm {
    b"" ↦ fits_one_of coloured_terminals (bytes_to_list term);
    _ ↦ True
  }

fn fits_one_of (patterns : List Bytes) (name : List UInt8) : Bool =
  match patterns {
    Nil ↦ False;
    Cons first rest ↦
      bool_or (fits ByAnyPiece (bytes_to_list first) name) (fits_one_of rest name)
  }
```

## Using it

| `TERM` | `COLORTERM` | `shows_colours` |
|---|---|---|
| `xterm-256color` | empty | `True` |
| `dumb` | empty | `False` |
| `dumb` | `truecolor` | `True` |

A program that writes to a file should ask first whether its output is a
terminal at all, with `is_terminal` of `Capability.Console.Text`.

## Laws & proofs

The package states no law. Which terminals show colours is a fact about them and
not about Ken.

## Design notes

- **The list is short on purpose.** Most terminals of today set `COLORTERM`, or
  have `color`, `xterm` or `screen` in their names.
- **The library of the C system for terminals, `terminfo`, would know more.** It
  needs a database of files on the machine. A tool would then answer
  differently from one machine to another.

## References

- [terminfo](https://en.wikipedia.org/wiki/Terminfo) on Wikipedia: what `TERM`
  is for.
- [Terminal colors](https://github.com/termstandard/colors), a collection of
  notes on `COLORTERM` and on what terminals set there.
- GNU coreutils 9.7, `dircolors --print-database`: the terminals and their order
  are those that it prints.

## Trust & derivation

- **Public names:** `coloured_terminals`, `shows_colours`.
- **Derivation:** `Data.Text.ShellPattern`, and comparison of `Bytes`.
- **Trust:** the package adds no axiom.
- **Evidence:** the tests of `ls --color` and of `dircolors` compare the answers
  with recorded ones of GNU.
- **Consumers:** `ls` for `--color`, and `dircolors` for its own database.
