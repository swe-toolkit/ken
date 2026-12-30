# The options of a command line

`Capability.Process.Options` reads the arguments of a tool as GNU tools do:
letters that share an argument, long names that may be shortened, values, `--`,
and options after operands.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Which argument is an option is the same question for every tool, and the answer
has more cases than it seems. `--` ends the options, a lone `-` is an operand,
`--hel` stands for `--help`, and a whole name wins over a longer one that begins
with it. What an option means is the tool's own affair. So this package goes
through the arguments and hands each option and operand to the tool.

## Definition

`read_valued_arguments` goes through the arguments from left to right with a
state of the tool, `seen`. For each letter, long option and operand it calls
`step`, which gives the next state or ends the run. The long names come with
what each stands for, in a type that the tool chooses. An argument that cannot
be read ends the run with a message.

An option takes no value, may take one, or must take one. A letter has its value
in the rest of its argument, `-w80`, and a long name behind a `=`, `--width=80`.
If the option must take one and none is there, the next argument is the value,
whatever it looks like: `-w 80`, `--width 80`.

```ken
import Capability.Process.Environment (environment_value)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Core.Logic.Transport (cong, trans)

import Data.Collections.Derived (filter, map, reverse, reverse_onto)

import Data.Sums.Combinators (is_some)

pub data Takes = NoValue | MayTake | MustTake

pub data ValuedName a = MkValuedName Bytes Takes a

-- A letter or a long option with its value, if it has one, or an operand.

pub data Given a =
  GivenLetter UInt8 (Option Bytes)
  | GivenLong a (Option Bytes)
  | GivenOperand Bytes

-- Why the arguments ended the run: a refusal for standard error, which may have an exit code
-- of its own, or a text for standard output.

pub data Ending = Refusal Bytes | RefusalWith ExitCode Bytes | OwnText Bytes

export NoValue,
  MayTake,
  MustTake,
  MkValuedName,
  GivenLetter,
  GivenLong,
  GivenOperand,
  Refusal,
  RefusalWith,
  OwnText

-- `takes` says it for each letter. `first_ends`: whether the first operand ends the options.

pub fn read_valued_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  match argv {
    Nil ↦ Ok Ending s seen;
    Cons first rest ↦
      match shape_of first {
        TwoDashes ↦ take_operands a s step seen rest;
        Plain ↦
          match first_ends {
            True ↦ take_operands a s step seen argv;
            False ↦
              match step seen (GivenOperand a first) {
                Err ending ↦ Err Ending s ending;
                Ok later ↦ read_valued_arguments a s tool names takes first_ends step later rest
              }
          };
        Letters letters ↦
          match read_letters a s takes step seen letters {
            Stopped ending ↦ Err Ending s ending;
            Done later ↦ read_valued_arguments a s tool names takes first_ends step later rest;
            Lacks later letter ↦
              read_next_as_value
                a
                s
                tool
                names
                takes
                first_ends
                step
                later
                (LetterWants a letter)
                rest
          };
        LongText text ↦
          match find_long a names first (split_value text) {
            NoSuchName problem ↦ Err Ending s (misuse tool problem);
            Named meaning value ↦
              match step seen (GivenLong a meaning value) {
                Err ending ↦ Err Ending s ending;
                Ok later ↦ read_valued_arguments a s tool names takes first_ends step later rest
              };
            NamedWithout name meaning ↦
              read_next_as_value
                a
                s
                tool
                names
                takes
                first_ends
                step
                seen
                (LongWants a name meaning)
                rest
          }
      }
  }

-- An option that has to take the next argument.
data Wants a = LetterWants UInt8 | LongWants Bytes a

fn read_next_as_value
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (option : Wants a)
      (rest : List Bytes)
    : Result Ending s =
  match rest {
    Nil ↦ Err Ending s (misuse tool (lacks_value a option));
    Cons value more ↦
      match step seen (with_next a option value) {
        Err ending ↦ Err Ending s ending;
        Ok later ↦ read_valued_arguments a s tool names takes first_ends step later more
      }
  }

fn with_next (a : Type) (option : Wants a) (value : Bytes) : Given a =
  match option {
    LetterWants letter ↦ GivenLetter a letter (Some Bytes value);
    LongWants _ meaning ↦ GivenLong a meaning (Some Bytes value)
  }

fn lacks_value (a : Type) (option : Wants a) : Bytes =
  match option {
    LetterWants letter ↦ around b"option requires an argument -- '" (one_octet letter) b"'";
    LongWants name _ ↦ around b"option '" name b"' requires an argument"
  }

-- Takes every argument as an operand, whatever it looks like.

pub fn take_operands
      (a : Type)
      (s : Type)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  match argv {
    Nil ↦ Ok Ending s seen;
    Cons first rest ↦
      match step seen (GivenOperand a first) {
        Err ending ↦ Err Ending s ending;
        Ok later ↦ take_operands a s step later rest
      }
  }

-- What the letters of one argument came to. The last letter may lack its value.
data LettersRead s = Stopped Ending | Done s | Lacks s UInt8

fn read_letters
      (a : Type)
      (s : Type)
      (takes : UInt8 → Takes)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (letters : List UInt8)
    : LettersRead s =
  match letters {
    Nil ↦ Done s seen;
    Cons letter more ↦
      match takes letter {
        NoValue ↦
          match step seen (GivenLetter a letter (None Bytes)) {
            Err ending ↦ Stopped s ending;
            Ok later ↦ read_letters a s takes step later more
          };
        MayTake ↦ ended s (step seen (GivenLetter a letter (rest_as_value more)));
        MustTake ↦
          match rest_as_value more {
            None ↦ Lacks s seen letter;
            Some value ↦ ended s (step seen (GivenLetter a letter (Some Bytes value)))
          }
      }
  }

fn ended (s : Type) (read : Result Ending s) : LettersRead s =
  match read {
    Err ending ↦ Stopped s ending;
    Ok later ↦ Done s later
  }

fn rest_as_value (more : List UInt8) : Option Bytes =
  match more {
    Nil ↦ None Bytes;
    Cons _ _ ↦ Some Bytes (list_to_bytes more)
  }

-- By GNU's rule the first operand ends the options if this variable is set, even to
-- nothing.

pub fn first_operand_ends (environment : List (Prod Bytes Bytes)) : Bool =
  is_some Bytes (environment_value b"POSIXLY_CORRECT" environment)
```

The dashes at the start decide what an argument is.

```ken
-- The octets are those after the dash or the two dashes.

pub data Shape = Plain | TwoDashes | LongText (List UInt8) | Letters (List UInt8)

export Plain, TwoDashes, LongText, Letters

pub fn shape_of (argument : Bytes) : Shape =
  match bytes_to_list argument {
    Nil ↦ Plain;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Plain;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ TwoDashes;
                    Cons _ _ ↦ LongText name
                  };
                _ ↦ Letters rest
              }
          };
        _ ↦ Plain
      }
  }
```

### Tools without values

A tool whose options take no value need not speak of them. `read_arguments` is
the same reading, and its step sees only letters, long options and operands.

```ken
pub data LongName a = MkLongName Bytes a

pub data Argument a = Letter UInt8 | Long a | Operand Bytes

export MkLongName, Letter, Long, Operand

pub fn read_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (LongName a))
      (first_ends : Bool)
      (step : s → Argument a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  read_valued_arguments
    a
    s
    tool
    (without_values a names)
    no_letter_takes
    first_ends
    (on_argument a s step)
    seen
    argv

pub fn read_as_operands
      (a : Type)
      (s : Type)
      (step : s → Argument a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  take_operands a s (on_argument a s step) seen argv

fn without_values (a : Type) (names : List (LongName a)) : List (ValuedName a) =
  map (LongName a) (ValuedName a) (has_no_value a) names

fn has_no_value (a : Type) (entry : LongName a) : ValuedName a =
  match entry {
    MkLongName name meaning ↦ MkValuedName a name NoValue meaning
  }

fn no_letter_takes (_letter : UInt8) : Takes = NoValue

fn on_argument
      (a : Type)
      (s : Type)
      (step : s → Argument a → Result Ending s)
      (seen : s)
      (given : Given a)
    : Result Ending s =
  match given {
    GivenLetter letter _ ↦ step seen (Letter a letter);
    GivenLong meaning _ ↦ step seen (Long a meaning);
    GivenOperand operand ↦ step seen (Operand a operand)
  }
```

### What was read before the end

Some options do something at once, such as printing a warning, also if a later
argument ends the run. `read_up_to_ending` gives the ending and the state before
the argument that brings it. It reads the arguments as `read_valued_arguments`
does, and once more, one at a time, if they end the run.

```ken
pub data Reading s = MkReading s (Option Ending)

export MkReading

pub fn read_up_to_ending
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Reading s =
  reading_of
    s
    first_ends
    (read_valued_arguments a s tool names takes first_ends step)
    seen
    argv
    (read_valued_arguments a s tool names takes first_ends step seen argv)

fn reading_of
      (s : Type)
      (first_ends : Bool)
      (read : s → List Bytes → Result Ending s)
      (seen : s)
      (argv : List Bytes)
      (whole : Result Ending s)
    : Reading s =
  match whole {
    Ok state ↦ MkReading s state (None Ending);
    Err ending ↦ up_to_ending s first_ends read ending seen argv
  }

-- An option is one argument, or two if the second is its value. `read` tells which.
fn up_to_ending
      (s : Type)
      (first_ends : Bool)
      (read : s → List Bytes → Result Ending s)
      (ending : Ending)
      (seen : s)
      (argv : List Bytes)
    : Reading s =
  match argv {
    Nil ↦ MkReading s seen (Some Ending ending);
    Cons first rest ↦
      match begins_operands first_ends (shape_of first) {
        True ↦ MkReading s seen (Some Ending ending);
        False ↦
          match read seen (Cons Bytes first (Nil Bytes)) {
            Ok later ↦ up_to_ending s first_ends read ending later rest;
            Err _ ↦
              match rest {
                Nil ↦ MkReading s seen (Some Ending ending);
                Cons value more ↦
                  match read seen (Cons Bytes first (Cons Bytes value (Nil Bytes))) {
                    Ok later ↦ up_to_ending s first_ends read ending later more;
                    Err _ ↦ MkReading s seen (Some Ending ending)
                  }
              }
          }
      }
  }

fn begins_operands (first_ends : Bool) (shape : Shape) : Bool =
  match shape {
    TwoDashes ↦ True;
    Plain ↦ first_ends;
    LongText _ ↦ False;
    Letters _ ↦ False
  }
```

### Long names

A long option may be shortened to any start that fits one name only. If a start
fits several, the text lists them in the order of the tool's own list.

```ken
-- A long option's name without its dashes, and what follows a `=`.
data Split = MkSplit (List UInt8) (Option Bytes)

fn split_value (octets : List UInt8) : Split = split_after (Nil UInt8) octets

-- `taken` holds the octets of the name so far, the last one first.
fn split_after (taken : List UInt8) (octets : List UInt8) : Split =
  match octets {
    Nil ↦ MkSplit (reverse UInt8 taken) (None Bytes);
    Cons first rest ↦
      match first {
        61 ↦ MkSplit (reverse UInt8 taken) (Some Bytes (list_to_bytes rest));
        _ ↦ split_after (Cons UInt8 first taken) rest
      }
  }

-- What an argument with two dashes names: nothing, with the reason, or an option with its
-- value, or one whose value has to be the next argument.
data Found a = NoSuchName Bytes | Named a (Option Bytes) | NamedWithout Bytes a

fn find_long
      (a : Type) (names : List (ValuedName a)) (argument : Bytes) (split : Split)
    : Found a =
  match split {
    MkSplit octets value ↦
      match fitting a names (bytes_concat b"--" (list_to_bytes octets)) {
        Nil ↦ NoSuchName a (around b"unrecognized option '" argument b"'");
        Cons only more ↦
          match more {
            Nil ↦ with_value a only value;
            Cons _ _ ↦
              NoSuchName
                a
                (bytes_concat
                  (around b"option '" argument b"' is ambiguous; possibilities:")
                  (possibilities a (Cons (ValuedName a) only more)))
          }
      }
  }

-- The entry with this whole name, or else all that start with it.
fn fitting (a : Type) (names : List (ValuedName a)) (start : Bytes) : List (ValuedName a) =
  match filter (ValuedName a) (is_named a start) names {
    Nil ↦ filter (ValuedName a) (starts_with a start) names;
    Cons only _ ↦ Cons (ValuedName a) only (Nil (ValuedName a))
  }

fn is_named (a : Type) (whole : Bytes) (entry : ValuedName a) : Bool =
  match entry {
    MkValuedName name _ _ ↦ bytes_deceq_eq name whole
  }

fn starts_with (a : Type) (start : Bytes) (entry : ValuedName a) : Bool =
  match entry {
    MkValuedName name _ _ ↦
      match bytes_slice name 0 (bytes_length start) {
        None ↦ False;
        Some found ↦ bytes_deceq_eq found start
      }
  }

fn possibilities (a : Type) (names : List (ValuedName a)) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkValuedName name _ _ ↦ bytes_concat (around b" '" name b"'") (possibilities a more)
      }
  }

fn with_value (a : Type) (entry : ValuedName a) (value : Option Bytes) : Found a =
  match entry {
    MkValuedName name takes meaning ↦
      match value {
        Some _ ↦
          match takes {
            NoValue ↦ NoSuchName a (around b"option '" name b"' doesn't allow an argument");
            MayTake ↦ Named a meaning value;
            MustTake ↦ Named a meaning value
          };
        None ↦
          match takes {
            NoValue ↦ Named a meaning value;
            MayTake ↦ Named a meaning value;
            MustTake ↦ NamedWithout a name meaning
          }
      }
  }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

### Refusals

`misuse` adds GNU's hint to a refusal.

```ken
pub fn misuse (tool : Bytes) (problem : Bytes) : Ending =
  Refusal (bytes_concat problem (around b"\nTry '" tool b" --help' for more information."))

pub fn invalid_letter (letter : UInt8) : Bytes =
  around b"invalid option -- '" (one_octet letter) b"'"

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))
```

### Tools with operands only

Many tools have no options but `--help` and `--version`. For them `read_operands`
does it all, given the two texts.

```ken
pub fn read_operands
      (tool : Bytes) (help : Bytes) (version : Bytes) (first_ends : Bool) (argv : List Bytes)
    : Result Ending (List Bytes) =
  in_order
    (read_arguments
      Bytes
      (List Bytes)
      tool
      (help_and_version help version)
      first_ends
      (keep_operand tool)
      (Nil Bytes)
      argv)

fn help_and_version (help : Bytes) (version : Bytes) : List (LongName Bytes) =
  Cons
    (LongName Bytes)
    (MkLongName Bytes b"--help" help)
    (Cons (LongName Bytes) (MkLongName Bytes b"--version" version) (Nil (LongName Bytes)))

-- `kept` holds the operands so far, the last one first.
fn keep_operand
      (tool : Bytes) (kept : List Bytes) (argument : Argument Bytes)
    : Result Ending (List Bytes) =
  match argument {
    Letter letter ↦ Err Ending (List Bytes) (misuse tool (invalid_letter letter));
    Long text ↦ Err Ending (List Bytes) (OwnText text);
    Operand operand ↦ Ok Ending (List Bytes) (Cons Bytes operand kept)
  }

fn in_order (read : Result Ending (List Bytes)) : Result Ending (List Bytes) =
  match read {
    Err ending ↦ Err Ending (List Bytes) ending;
    Ok kept ↦ Ok Ending (List Bytes) (reverse Bytes kept)
  }
```

## Using it

A tool with options of its own gives its long names, a state to begin with, and
the step. The options come in the order of the command line, so the first one
that ends the run is the one that counts.

```ken example
data Setting = Loud

const setting_names : List (LongName Setting) =
  Cons (LongName Setting) (MkLongName Setting b"--loud" Loud) (Nil (LongName Setting))

-- The state says whether the option was given. `-l` is the same as `--loud`.
fn after_argument (loud : Bool) (argument : Argument Setting) : Result Ending Bool =
  match argument {
    Long setting ↦
      match setting {
        Loud ↦ Ok Ending Bool True
      };
    Letter letter ↦
      match letter {
        108 ↦ Ok Ending Bool True;
        _ ↦ Err Ending Bool (misuse b"speak" (invalid_letter letter))
      };
    Operand _ ↦ Ok Ending Bool loud
  }

fn asked_to_be_loud (input : ProcessInput) : Result Ending Bool =
  match input {
    MkProcessInput argv environment _ ↦
      read_arguments
        Setting
        Bool
        b"speak"
        setting_names
        (first_operand_ends environment)
        after_argument
        False
        argv
  }
```

## Laws & proofs

Three laws say what becomes of an operand and of all that stands behind it, for
every tool, every step and any values. After `--` every argument is an operand,
however many dashes it begins with. If the first operand ends the options, the
same holds from there on. Otherwise the operand is taken, and the rest is read
as before.

A script can rely on the first law: a file name behind `--` is never taken for
an option.

```ken
pub proof after_two_dashes for read_valued_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (dashes : Equal Shape (shape_of first) TwoDashes)
    : Equal
        (Result Ending s)
        (read_valued_arguments
          a
          s
          tool
          names
          takes
          first_ends
          step
          seen
          (Cons Bytes first rest))
        (take_operands a s step seen rest) =
  cong
    Shape
    (Result Ending s)
    (shape_of first)
    TwoDashes
    (read_first a s tool names takes first_ends step seen first rest)
    dashes

pub proof from_first_operand for read_valued_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (plain : Equal Shape (shape_of first) Plain)
    : Equal
        (Result Ending s)
        (read_valued_arguments a s tool names takes True step seen (Cons Bytes first rest))
        (take_operands a s step seen (Cons Bytes first rest)) =
  cong
    Shape
    (Result Ending s)
    (shape_of first)
    Plain
    (read_first a s tool names takes True step seen first rest)
    plain

pub proof operand_between_options for read_valued_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (plain : Equal Shape (shape_of first) Plain)
    : Equal
        (Result Ending s)
        (read_valued_arguments a s tool names takes False step seen (Cons Bytes first rest))
        (go_on a s tool names takes False step (step seen (GivenOperand a first)) rest) =
  cong
    Shape
    (Result Ending s)
    (shape_of first)
    Plain
    (read_first a s tool names takes False step seen first rest)
    plain

-- Reads the rest of the arguments after `read`, unless the run has ended there.

pub fn go_on
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (read : Result Ending s)
      (rest : List Bytes)
    : Result Ending s =
  match read {
    Err ending ↦ Err Ending s ending;
    Ok later ↦ read_valued_arguments a s tool names takes first_ends step later rest
  }

-- `read_valued_arguments` for a first argument of this shape.
fn read_first
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (shape : Shape)
    : Result Ending s =
  match shape {
    TwoDashes ↦ take_operands a s step seen rest;
    Plain ↦
      match first_ends {
        True ↦ take_operands a s step seen (Cons Bytes first rest);
        False ↦
          match step seen (GivenOperand a first) {
            Err ending ↦ Err Ending s ending;
            Ok later ↦ read_valued_arguments a s tool names takes first_ends step later rest
          }
      };
    Letters letters ↦
      match read_letters a s takes step seen letters {
        Stopped ending ↦ Err Ending s ending;
        Done later ↦ read_valued_arguments a s tool names takes first_ends step later rest;
        Lacks later letter ↦
          read_next_as_value
            a
            s
            tool
            names
            takes
            first_ends
            step
            later
            (LetterWants a letter)
            rest
      };
    LongText text ↦
      match find_long a names first (split_value text) {
        NoSuchName problem ↦ Err Ending s (misuse tool problem);
        Named meaning value ↦
          match step seen (GivenLong a meaning value) {
            Err ending ↦ Err Ending s ending;
            Ok later ↦ read_valued_arguments a s tool names takes first_ends step later rest
          };
        NamedWithout name meaning ↦
          read_next_as_value
            a
            s
            tool
            names
            takes
            first_ends
            step
            seen
            (LongWants a name meaning)
            rest
      }
  }
```

A tool without values has the same three laws.

```ken
pub proof after_two_dashes for read_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (LongName a))
      (first_ends : Bool)
      (step : s → Argument a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (dashes : Equal Shape (shape_of first) TwoDashes)
    : Equal
        (Result Ending s)
        (read_arguments a s tool names first_ends step seen (Cons Bytes first rest))
        (read_as_operands a s step seen rest) =
  read_valued_arguments::after_two_dashes
    a
    s
    tool
    (without_values a names)
    no_letter_takes
    first_ends
    (on_argument a s step)
    seen
    first
    rest
    dashes

pub proof from_first_operand for read_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (LongName a))
      (step : s → Argument a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (plain : Equal Shape (shape_of first) Plain)
    : Equal
        (Result Ending s)
        (read_arguments a s tool names True step seen (Cons Bytes first rest))
        (read_as_operands a s step seen (Cons Bytes first rest)) =
  read_valued_arguments::from_first_operand
    a
    s
    tool
    (without_values a names)
    no_letter_takes
    (on_argument a s step)
    seen
    first
    rest
    plain

pub proof operand_between_options for read_arguments
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (LongName a))
      (step : s → Argument a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (plain : Equal Shape (shape_of first) Plain)
    : Equal
        (Result Ending s)
        (read_arguments a s tool names False step seen (Cons Bytes first rest))
        (read_on a s tool names False step (step seen (Operand a first)) rest) =
  read_valued_arguments::operand_between_options
    a
    s
    tool
    (without_values a names)
    no_letter_takes
    (on_argument a s step)
    seen
    first
    rest
    plain

-- Reads the rest of the arguments after `read`, unless the run has ended there.

pub fn read_on
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (LongName a))
      (first_ends : Bool)
      (step : s → Argument a → Result Ending s)
      (read : Result Ending s)
      (rest : List Bytes)
    : Result Ending s =
  match read {
    Err ending ↦ Err Ending s ending;
    Ok later ↦ read_arguments a s tool names first_ends step later rest
  }
```

For a tool with operands only, the first law reads: `--` and any arguments give
exactly these arguments, in their order. Nothing is refused and nothing is lost.
The operands are collected in reverse, and turning them round twice gives the
list back.

```ken
pub proof after_two_dashes for read_operands
      (tool : Bytes)
      (help : Bytes)
      (version : Bytes)
      (first_ends : Bool)
      (first : Bytes)
      (rest : List Bytes)
      (dashes : Equal Shape (shape_of first) TwoDashes)
    : Equal
        (Result Ending (List Bytes))
        (read_operands tool help version first_ends (Cons Bytes first rest))
        (Ok Ending (List Bytes) rest) =
  trans
    (Result Ending (List Bytes))
    (read_operands tool help version first_ends (Cons Bytes first rest))
    (in_order (Ok Ending (List Bytes) (reverse Bytes rest)))
    (Ok Ending (List Bytes) rest)
    (cong
      (Result Ending (List Bytes))
      (Result Ending (List Bytes))
      (read_arguments
        Bytes
        (List Bytes)
        tool
        (help_and_version help version)
        first_ends
        (keep_operand tool)
        (Nil Bytes)
        (Cons Bytes first rest))
      (Ok Ending (List Bytes) (reverse Bytes rest))
      in_order
      (trans
        (Result Ending (List Bytes))
        (read_arguments
          Bytes
          (List Bytes)
          tool
          (help_and_version help version)
          first_ends
          (keep_operand tool)
          (Nil Bytes)
          (Cons Bytes first rest))
        (read_as_operands Bytes (List Bytes) (keep_operand tool) (Nil Bytes) rest)
        (Ok Ending (List Bytes) (reverse Bytes rest))
        (read_arguments::after_two_dashes
          Bytes
          (List Bytes)
          tool
          (help_and_version help version)
          first_ends
          (keep_operand tool)
          (Nil Bytes)
          first
          rest
          dashes)
        (operands_are_kept tool rest (Nil Bytes))))
    (cong
      (List Bytes)
      (Result Ending (List Bytes))
      (reverse Bytes (reverse Bytes rest))
      rest
      (Ok Ending (List Bytes))
      (reverse::involutive Bytes rest))

theorem operands_are_kept
      (tool : Bytes) (argv : List Bytes) (kept : List Bytes)
    : Equal
        (Result Ending (List Bytes))
        (read_as_operands Bytes (List Bytes) (keep_operand tool) kept argv)
        (Ok Ending (List Bytes) (reverse_onto Bytes argv kept)) =
  match argv {
    Nil ↦ Refl;
    Cons first rest ↦ operands_are_kept tool rest (Cons Bytes first kept)
  }
```

If no argument ends the run, `read_up_to_ending` has the state of
`read_valued_arguments`, and no ending.

```ken
pub proof reads_the_same for read_up_to_ending
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (names : List (ValuedName a))
      (takes : UInt8 → Takes)
      (first_ends : Bool)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
      (state : s)
    : Equal
        (Result Ending s)
        (read_valued_arguments a s tool names takes first_ends step seen argv)
        (Ok Ending s state)
      → Equal
        (Reading s)
        (read_up_to_ending a s tool names takes first_ends step seen argv)
        (MkReading s state (None Ending)) =
  cong
    (Result Ending s)
    (Reading s)
    (read_valued_arguments a s tool names takes first_ends step seen argv)
    (Ok Ending s state)
    (reading_of
      s
      first_ends
      (read_valued_arguments a s tool names takes first_ends step)
      seen
      argv)
```

## Design notes

**A state and a step, not a list of options.** A list would be simpler to go
through. But a function that builds one calls itself once for each argument and
adds to the list afterwards, and a native program runs out of stack at some
17,000 arguments. Here each call is the last act of the one before, so the
length of the command line has no bound but the system's.

**One reading for both kinds of tool.** `read_arguments` is the reading with
values, for options that take none. So the laws are proved once, and a tool that
gets its first option with a value changes its step, not its reader.

**A value is text.** What `80` or `never` means, and whether it is allowed, is
for the step to say. It can end the run with a message of its own.

**The laws ask for the shape, not for the text.** The kernel does not compute
with `Bytes`, so `shape_of b"--"` is not `TwoDashes` by computation. The shape is
a hypothesis, and the tests of the tools show that `--` has it.

## References

- [Utility Syntax Guidelines](https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap12.html):
  POSIX; letters, `--` and the lone `-`.
- [Using Getopt](https://www.gnu.org/software/libc/manual/html_node/Using-Getopt.html):
  the GNU C library manual; options after operands, and `POSIXLY_CORRECT`.

## Trust & derivation

All declarations are transparent checked terms over `List`, `Bytes` and
`Result`. The package adds no postulate and no primitive, so its
`trusted_base()` delta is empty. The types `Split`, `Found` and `LettersRead`,
`find_long` and what it calls are private. The consumers are `examples/id`,
`examples/whoami`, `examples/groups`, `examples/ls`, `examples/install` and
[`Capability.Filesystem.OwnerChange`](../Filesystem/OwnerChange.ken.md).
