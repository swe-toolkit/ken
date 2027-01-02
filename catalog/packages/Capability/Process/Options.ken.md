# The options of a command line

`Capability.Process.Options` reads the arguments of a tool as GNU tools do:
letters that share an argument, long names that may be shortened, values, `--`,
and options after operands. A tool describes its options once, as data, and gets
the reading and the text of `--help` from that.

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
with it. The text of `--help` names the same options once more, and an option
that is added in one place is easily forgotten in the other. What an option means
is the tool's own affair. So a tool gives a list of its options, and this package
goes through the arguments and hands each option and operand to the tool.

## Definition

An option has letters, long names, a rule for its value, lines for the help, and
`a`, the tool's own name for it. `read_described` calls `step` for each option
and each operand, which gives the next state or ends the run. The step gets the
tool's own name, so it never sees a letter. An argument that cannot be read ends
the run with a message, and so does an option that is not described.

An option takes no value, may take one, or must take one. The name in the rule is
for the help. A letter has its value in the rest of its argument, `-w80`, and a
long name behind a `=`, `--width=80`. If the option must take one and none is
there, the next argument is the value, whatever it looks like: `-w 80`,
`--width 80`.

A tool may know an option only to refuse it, because GNU has it. `MkRefused`
describes one by its letters, its long names and its rule. The reader ends the run
there with `unsupported option '-w'`, or `'--width'`, the form that was given. A
shortened name is shown in full. What is wrong with the value is said before that.
The tool gives no name of its own for such an option, and its step never sees it.

```ken
import Capability.Process.Environment (environment_value)

import Core.Classes.LawfulClasses
  (DecEq_instance_UInt8, bool_and, bool_not, bytes_deceq_eq, charToInt)

import Core.Logic.Transport (cong, trans)

import Data.Binary.BytesJoin (around, bytes_join, one_octet)

import Data.Binary.BytesPrefix (starts_with)

import Data.Collections.Derived
  (concat_map, contains, filter, list_append, list_concat, map, reverse, reverse_onto)

import Data.Sums.Combinators (is_some)

-- Why the arguments ended the run: a refusal for standard error, which may have an exit code
-- of its own, or a text for standard output.

pub data Ending = Refusal Bytes | RefusalWith ExitCode Bytes | OwnText Bytes

export Refusal, RefusalWith, OwnText

pub data ValueRule = Valueless | ValueMayFollow Bytes | ValueMustFollow Bytes

pub data Described a =
  MkDescribed (List UInt8) (List Bytes) ValueRule (List Bytes) a
  | MkRefused (List UInt8) (List Bytes) ValueRule

pub data Chosen a = ChosenOption a (Option Bytes) | ChosenOperand Bytes

export Valueless,
  ValueMayFollow,
  ValueMustFollow,
  MkDescribed,
  MkRefused,
  ChosenOption,
  ChosenOperand

-- Goes through the arguments from left to right with a state of the tool, `seen`. `first_ends`:
-- whether the first operand ends the options.

pub fn read_described
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  read_valued_arguments
    a
    s
    tool
    (described_names a options)
    (described_takes a options)
    first_ends
    (on_described a s tool options step)
    seen
    argv

fn described_names (a : Type) (options : List (Described a)) : List (ValuedName a) =
  map (Described a) (ValuedName a) (names_of_one a) options

fn names_of_one (a : Type) (option : Described a) : ValuedName a =
  match option {
    MkDescribed _ longs rule _ meaning ↦ MkValuedNames a longs (takes_by rule) meaning;
    MkRefused _ longs rule ↦ MkRefusedNames a longs (takes_by rule)
  }

fn takes_by (rule : ValueRule) : Takes =
  match rule {
    Valueless ↦ NoValue;
    ValueMayFollow _ ↦ MayTake;
    ValueMustFollow _ ↦ MustTake
  }

fn described_takes (a : Type) (options : List (Described a)) (letter : UInt8) : Takes =
  found_takes a (by_letter a letter options)

fn found_takes (a : Type) (found : Option (Described a)) : Takes =
  match found {
    None ↦ NoValue;
    Some option ↦
      match option {
        MkDescribed _ _ rule _ _ ↦ takes_by rule;
        MkRefused _ _ rule ↦ takes_by rule
      }
  }

pub fn by_letter
      (a : Type) (letter : UInt8) (options : List (Described a))
    : Option (Described a) =
  match options {
    Nil ↦ None (Described a);
    Cons option rest ↦
      match has_letter a letter option {
        True ↦ Some (Described a) option;
        False ↦ by_letter a letter rest
      }
  }

fn has_letter (a : Type) (letter : UInt8) (option : Described a) : Bool =
  match option {
    MkDescribed letters _ _ _ _ ↦ contains UInt8 DecEq_instance_UInt8 letter letters;
    MkRefused letters _ _ ↦ contains UInt8 DecEq_instance_UInt8 letter letters
  }

fn on_described
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (given : Given a)
    : Result Ending s =
  match given {
    GivenLetter letter value ↦
      letter_step a s tool step seen letter value (by_letter a letter options);
    GivenLong meaning value ↦ step seen (ChosenOption a meaning value);
    GivenOperand operand ↦ step seen (ChosenOperand a operand)
  }

fn letter_step
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (letter : UInt8)
      (value : Option Bytes)
      (found : Option (Described a))
    : Result Ending s =
  match found {
    None ↦ Err Ending s (misuse tool (invalid_letter letter));
    Some option ↦
      match option {
        MkDescribed _ _ _ _ meaning ↦ step seen (ChosenOption a meaning value);
        MkRefused _ _ _ ↦ Err Ending s (unsupported (dash_letter letter))
      }
  }
```

Most options have a letter and a name, or one of them, and one line of help. A
letter is given as a character, `'w'`, and a long name with its dashes,
`b"--width"`. `letters_once` tells whether no letter is described twice.

A letter is one octet of an argument, so not every character can be one. Behind the
character stands the evidence that `fits_as_letter` holds for it: a character of
ASCII that can be seen, and not the dash. For a character that fits this is
`Proved`. For `'é'` the checker refuses `Proved`, and with it the description.

```ken
pub fn letter_and_name
      (a : Type)
      (short : Char)
      (fits : Equal Bool (fits_as_letter short) True)
      (long : Bytes)
      (rule : ValueRule)
      (text : Bytes)
      (meaning : a)
    : Described a =
  MkDescribed
    a
    (Cons UInt8 (letter short fits) (Nil UInt8))
    (Cons Bytes long (Nil Bytes))
    rule
    (Cons Bytes text (Nil Bytes))
    meaning

pub fn only_letter
      (a : Type)
      (short : Char)
      (fits : Equal Bool (fits_as_letter short) True)
      (rule : ValueRule)
      (text : Bytes)
      (meaning : a)
    : Described a =
  MkDescribed
    a
    (Cons UInt8 (letter short fits) (Nil UInt8))
    (Nil Bytes)
    rule
    (Cons Bytes text (Nil Bytes))
    meaning

pub fn only_name
      (a : Type) (long : Bytes) (rule : ValueRule) (text : Bytes) (meaning : a)
    : Described a =
  MkDescribed
    a
    (Nil UInt8)
    (Cons Bytes long (Nil Bytes))
    rule
    (Cons Bytes text (Nil Bytes))
    meaning

-- The same three for options that are refused.

pub fn refused
      (a : Type)
      (short : Char)
      (fits : Equal Bool (fits_as_letter short) True)
      (long : Bytes)
      (rule : ValueRule)
    : Described a =
  MkRefused a (Cons UInt8 (letter short fits) (Nil UInt8)) (Cons Bytes long (Nil Bytes)) rule

pub fn refused_letter
      (a : Type)
      (short : Char)
      (fits : Equal Bool (fits_as_letter short) True)
      (rule : ValueRule)
    : Described a =
  MkRefused a (Cons UInt8 (letter short fits) (Nil UInt8)) (Nil Bytes) rule

pub fn refused_name (a : Type) (long : Bytes) (rule : ValueRule) : Described a =
  MkRefused a (Nil UInt8) (Cons Bytes long (Nil Bytes)) rule

pub fn letter (short : Char) (_fits : Equal Bool (fits_as_letter short) True) : UInt8 =
  int_to_uint8_raw (charToInt short)

-- From `!` to `~`, but not `-`.

pub fn fits_as_letter (short : Char) : Bool =
  bool_and
    (bool_and (leq_int 33 (charToInt short)) (leq_int (charToInt short) 126))
    (bool_not (eq_int (charToInt short) 45))

pub fn letters_once (a : Type) (options : List (Described a)) : Bool =
  none_twice (concat_map (Described a) UInt8 (letters_of a) options)

fn letters_of (a : Type) (option : Described a) : List UInt8 =
  match option {
    MkDescribed letters _ _ _ _ ↦ letters;
    MkRefused letters _ _ ↦ letters
  }

fn none_twice (letters : List UInt8) : Bool =
  match letters {
    Nil ↦ True;
    Cons first rest ↦
      match contains UInt8 DecEq_instance_UInt8 first rest {
        True ↦ False;
        False ↦ none_twice rest
      }
  }
```

### The text of `--help`

`options_help` has the options in the order of the description, each with its
letters, its names and its lines. The lines stand in a column that fits the widest
label. A label over 28 octets stands on a line of its own and does not count. An
option without lines is left out, and so is one that is refused.

A tool whose help has several tables, such as one for each topic, takes the lines
of each with `option_lines`, one column for all of them with `help_column`, and
writes each table with `help_text`. A column is at most 30 wide.

```ken
pub data HelpLine = MkHelpLine Bytes (List Bytes)

export MkHelpLine

pub fn options_help (a : Type) (options : List (Described a)) : Bytes =
  let lines =
    option_lines a (filter (Described a) (has_lines a) options)
  in
    help_text (help_column lines) lines

fn has_lines (a : Type) (option : Described a) : Bool =
  match option_text a option {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

pub fn option_lines (a : Type) (options : List (Described a)) : List HelpLine =
  map (Described a) HelpLine (option_line a) options

pub fn option_line (a : Type) (option : Described a) : HelpLine =
  MkHelpLine (option_label a option) (option_text a option)

pub fn help_text (column : Int) (lines : List HelpLine) : Bytes =
  bytes_join (list_concat Bytes (help_pieces (within_thirty column) lines))

fn within_thirty (column : Int) : Int =
  match leq_int column 0 {
    True ↦ 0;
    False ↦
      match leq_int column 30 {
        True ↦ column;
        False ↦ 30
      }
  }

pub fn help_pieces (column : Int) (lines : List HelpLine) : List (List Bytes) =
  map HelpLine (List Bytes) (line_pieces column) lines

pub fn line_pieces (column : Int) (line : HelpLine) : List Bytes =
  match line {
    MkHelpLine label text ↦ Cons Bytes label (beside_label column (bytes_length label) text)
  }

pub fn help_column (lines : List HelpLine) : Int = add_int (widest 0 lines) 2

fn option_text (a : Type) (option : Described a) : List Bytes =
  match option {
    MkDescribed _ _ _ text _ ↦ text;
    MkRefused _ _ _ ↦ Nil Bytes
  }

pub fn option_label (a : Type) (option : Described a) : Bytes =
  match option {
    MkDescribed letters longs rule _ _ ↦ label_of letters longs rule;
    MkRefused letters longs rule ↦ label_of letters longs rule
  }

fn label_of (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) : Bytes =
  bytes_concat
    (match letters {
      Nil ↦ b"      ";
      Cons _ _ ↦ b"  "
    })
    (bytes_concat
      (with_commas (list_append Bytes (map UInt8 Bytes dash_letter letters) longs))
      (match longs {
        Nil ↦ letter_value rule;
        Cons _ _ ↦ name_value rule
      }))

fn dash_letter (letter : UInt8) : Bytes = bytes_concat b"-" (one_octet letter)

fn with_commas (names : List Bytes) : Bytes =
  match names {
    Nil ↦ b"";
    Cons first rest ↦
      match rest {
        Nil ↦ first;
        Cons _ _ ↦ bytes_concat first (bytes_concat b", " (with_commas rest))
      }
  }

fn letter_value (rule : ValueRule) : Bytes =
  match rule {
    Valueless ↦ b"";
    ValueMustFollow name ↦ bytes_concat b" " name;
    ValueMayFollow name ↦ around b"[" name b"]"
  }

fn name_value (rule : ValueRule) : Bytes =
  match rule {
    Valueless ↦ b"";
    ValueMustFollow name ↦ bytes_concat b"=" name;
    ValueMayFollow name ↦ around b"[=" name b"]"
  }

fn widest (so_far : Int) (lines : List HelpLine) : Int =
  match lines {
    Nil ↦ so_far;
    Cons line rest ↦ widest (wider so_far (label_width line)) rest
  }

fn label_width (line : HelpLine) : Int =
  match line {
    MkHelpLine label _ ↦ bytes_length label
  }

fn wider (so_far : Int) (width : Int) : Int =
  match leq_int width 28 {
    False ↦ so_far;
    True ↦
      match leq_int width so_far {
        True ↦ so_far;
        False ↦ width
      }
  }

fn beside_label (column : Int) (width : Int) (text : List Bytes) : List Bytes =
  match leq_int (add_int width 2) column {
    False ↦ Cons Bytes b"\n" (indented column text);
    True ↦
      match text {
        Nil ↦ Cons Bytes b"\n" (Nil Bytes);
        Cons first rest ↦
          Cons Bytes (blanks (sub_int column width))
          (Cons Bytes first
          (Cons Bytes b"\n"
          (indented column rest)))
      }
  }

fn indented (column : Int) (text : List Bytes) : List Bytes =
  concat_map
    Bytes
    Bytes
    (λline. Cons Bytes (blanks column) (Cons Bytes line (Cons Bytes b"\n" (Nil Bytes))))
    text

const thirty_blanks : Bytes = b"                              "

fn blanks (count : Int) : Bytes =
  match bytes_slice thirty_blanks 0 count {
    None ↦ thirty_blanks;
    Some some ↦ some
  }
```

### Subcommands

A tool such as `git` has a name of a subcommand among its arguments, and options
before and after it. It reads its own options with `first_ends` = `True` and keeps
the operands. `read_subcommand` takes the first of them. The rest are the
arguments of the subcommand, for `read_described` with the options of that.

```ken
pub data Subcommand a = MkSubcommand Bytes (List Bytes) a

export MkSubcommand

pub fn read_subcommand
      (a : Type) (tool : Bytes) (commands : List (Subcommand a)) (words : List Bytes)
    : Result Ending (Prod a (List Bytes)) =
  match words {
    Nil ↦ Err Ending (Prod a (List Bytes)) (misuse tool b"missing command");
    Cons word rest ↦
      match find_subcommand a word commands {
        None ↦
          Err
            Ending
            (Prod a (List Bytes))
            (misuse tool (around b"unrecognized command '" word b"'"));
        Some meaning ↦ Ok Ending (Prod a (List Bytes)) (MkProd a (List Bytes) meaning rest)
      }
  }

fn find_subcommand (a : Type) (word : Bytes) (commands : List (Subcommand a)) : Option a =
  match commands {
    Nil ↦ None a;
    Cons command rest ↦
      match command {
        MkSubcommand name _ meaning ↦
          match bytes_deceq_eq name word {
            True ↦ Some a meaning;
            False ↦ find_subcommand a word rest
          }
      }
  }

pub fn subcommands_help (a : Type) (commands : List (Subcommand a)) : Bytes =
  let lines =
    map (Subcommand a) HelpLine (subcommand_line a) commands
  in
    help_text (help_column lines) lines

fn subcommand_line (a : Type) (command : Subcommand a) : HelpLine =
  match command {
    MkSubcommand name text _ ↦ MkHelpLine (bytes_concat b"  " name) text
  }
```

### A step over letters

`read_described` stands on `read_valued_arguments`, which a tool can use itself if
a list of its options does not say enough. It takes the long names, and a function
that says for each letter whether it takes a value. The step gets the letters as
they are, and refuses those that it does not know.

```ken
pub data Takes = NoValue | MayTake | MustTake

-- The long name of an option, or all of them if it has several, or those of one that is
-- refused.

pub data ValuedName a =
  MkValuedName Bytes Takes a
  | MkValuedNames (List Bytes) Takes a
  | MkRefusedNames (List Bytes) Takes

-- A letter or a long option with its value, if it has one, or an operand.

pub data Given a =
  GivenLetter UInt8 (Option Bytes)
  | GivenLong a (Option Bytes)
  | GivenOperand Bytes

export NoValue,
  MayTake,
  MustTake,
  MkValuedName,
  MkValuedNames,
  MkRefusedNames,
  GivenLetter,
  GivenLong,
  GivenOperand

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
            NotSupported name ↦ Err Ending s (unsupported name);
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
data Wants a = LetterWants UInt8 | LongWants Bytes (Option a)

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
      match step_with_next a s step seen option value {
        Err ending ↦ Err Ending s ending;
        Ok later ↦ read_valued_arguments a s tool names takes first_ends step later more
      }
  }

fn step_with_next
      (a : Type)
      (s : Type)
      (step : s → Given a → Result Ending s)
      (seen : s)
      (option : Wants a)
      (value : Bytes)
    : Result Ending s =
  match option {
    LetterWants letter ↦ step seen (GivenLetter a letter (Some Bytes value));
    LongWants name meaning ↦
      match meaning {
        None ↦ Err Ending s (unsupported name);
        Some known ↦ step seen (GivenLong a known (Some Bytes value))
      }
  }

fn lacks_value (a : Type) (option : Wants a) : Bytes =
  match option {
    LetterWants letter ↦ letter_lacks_value letter;
    LongWants name _ ↦ name_lacks_value name
  }

fn letter_lacks_value (letter : UInt8) : Bytes =
  around b"option requires an argument -- '" (one_octet letter) b"'"

fn name_lacks_value (name : Bytes) : Bytes = around b"option '" name b"' requires an argument"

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

The dashes at the start decide what an argument is. Only the octets of an option
become a list. An operand may be long, and a list of it takes far more memory than
the text, which a native program has to get from a fixed amount.

```ken
-- The octets are those after the dash or the two dashes.

pub data Shape = Plain | TwoDashes | LongText (List UInt8) | Letters (List UInt8)

export Plain, TwoDashes, LongText, Letters

pub fn shape_of (argument : Bytes) : Shape =
  match bytes_at argument 0 {
    None ↦ Plain;
    Some first ↦
      match first {
        45 ↦
          match bytes_at argument 1 {
            None ↦ Plain;
            Some second ↦
              match second {
                45 ↦
                  match octets_from 2 argument {
                    Nil ↦ TwoDashes;
                    Cons first_of_name name ↦ LongText (Cons UInt8 first_of_name name)
                  };
                _ ↦ Letters (octets_from 1 argument)
              }
          };
        _ ↦ Plain
      }
  }

fn octets_from (start : Int) (argument : Bytes) : List UInt8 =
  match bytes_slice argument start (sub_int (bytes_length argument) start) {
    None ↦ Nil UInt8;
    Some octets ↦ bytes_to_list octets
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
`read_described_up_to_ending` does the same for described options.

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

pub fn read_described_up_to_ending
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Reading s =
  reading_of
    s
    first_ends
    (read_described a s tool options first_ends step)
    seen
    argv
    (read_described a s tool options first_ends step seen argv)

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
    Err ending ↦ up_to_ending s first_ends read ending seen (None Bytes) argv
  }

-- An option is one argument, or two if the second is its value. `held` is an argument
-- that could not be read by itself, and may be such an option.
fn up_to_ending
      (s : Type)
      (first_ends : Bool)
      (read : s → List Bytes → Result Ending s)
      (ending : Ending)
      (seen : s)
      (held : Option Bytes)
      (argv : List Bytes)
    : Reading s =
  match argv {
    Nil ↦ MkReading s seen (Some Ending ending);
    Cons first rest ↦
      match bool_and (is_none held) (begins_operands first_ends (shape_of first)) {
        True ↦ MkReading s seen (Some Ending ending);
        False ↦
          match read seen (with_held held first) {
            Ok later ↦ up_to_ending s first_ends read ending later (None Bytes) rest;
            Err _ ↦
              match held {
                None ↦ up_to_ending s first_ends read ending seen (Some Bytes first) rest;
                Some _ ↦ MkReading s seen (Some Ending ending)
              }
          }
      }
  }

fn with_held (held : Option Bytes) (next : Bytes) : List Bytes =
  match held {
    None ↦ Cons Bytes next (Nil Bytes);
    Some option ↦ Cons Bytes option (Cons Bytes next (Nil Bytes))
  }

fn is_none (held : Option Bytes) : Bool = bool_not (is_some Bytes held)

fn begins_operands (first_ends : Bool) (shape : Shape) : Bool =
  match shape {
    TwoDashes ↦ True;
    Plain ↦ first_ends;
    LongText _ ↦ False;
    Letters _ ↦ False
  }
```

### An argument of the tool's own form

Some tools take arguments that are no options by these rules, and mean something
all the same: `chmod -w f`, `nice -5 ls`, `sort +1`. `read_described_with_own` shows
each argument to the tool first. `own` answers `None` for one that it does not claim,
and that is then read as always. Or it answers with the next state, or ends the run.

`own` is asked only where an option may stand. It does not see the value of an
option, and nothing that comes after `--`, or from the first operand on if that ends
the options.

`read_described_with_own_operands` hands the operands to the tool in one piece, with
what ended the options. For `sort` that makes a difference: with `POSIXLY_CORRECT`,
`-o` still counts behind the first operand, and behind `--` it does not.

An option that needs the next argument shows that by failing without it. So an
option is read by itself first, and a second time with the next argument if that
failed.

```ken
pub fn read_described_with_own
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  own_first
    s
    first_ends
    own
    (read_described a s tool options first_ends step)
    (operands_to_step a s tool options step)
    seen
    (None Held)
    argv

fn operands_to_step
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (end : OptionsEnd)
    : Result Ending s =
  take_operands a s (on_described a s tool options step) seen (behind end)

-- What ended the options, with the operands behind it: `--`, which is not among them, or an
-- operand, which is the first of them.

pub data OptionsEnd = EndedByDashes (List Bytes) | EndedByOperand (List Bytes)

export EndedByDashes, EndedByOperand

pub fn behind (end : OptionsEnd) : List Bytes =
  match end {
    EndedByDashes operands ↦ operands;
    EndedByOperand operands ↦ operands
  }

-- The same for a tool that reads the operands itself. `operands` is asked once at most, and
-- not if nothing ended the options.

pub fn read_described_with_own_operands
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (step : s → Chosen a → Result Ending s)
      (operands : s → OptionsEnd → Result Ending s)
      (seen : s)
      (argv : List Bytes)
    : Result Ending s =
  own_first
    s
    first_ends
    own
    (read_described a s tool options first_ends step)
    operands
    seen
    (None Held)
    argv

-- An argument that could not be read by itself, and why.
data Held = MkHeld Bytes Ending

fn own_first
      (s : Type)
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (read : s → List Bytes → Result Ending s)
      (read_operands_only : s → OptionsEnd → Result Ending s)
      (seen : s)
      (held : Option Held)
      (argv : List Bytes)
    : Result Ending s =
  match argv {
    Nil ↦
      match held {
        None ↦ Ok Ending s seen;
        Some waiting ↦
          match waiting {
            MkHeld _ ending ↦ Err Ending s ending
          }
      };
    Cons first rest ↦
      match claimed s own seen held first {
        Some answer ↦
          match answer {
            Err ending ↦ Err Ending s ending;
            Ok later ↦ own_first s first_ends own read read_operands_only later (None Held) rest
          };
        None ↦
          match only_operands held first_ends first rest {
            Some operands ↦ read_operands_only seen operands;
            None ↦
              match read seen (with_waiting held first) {
                Ok later ↦
                  own_first s first_ends own read read_operands_only later (None Held) rest;
                Err ending ↦
                  match held {
                    Some _ ↦ Err Ending s ending;
                    None ↦
                      own_first
                        s
                        first_ends
                        own
                        read
                        read_operands_only
                        seen
                        (Some Held (MkHeld first ending))
                        rest
                  }
              }
          }
      }
  }

fn claimed
      (s : Type)
      (own : s → Bytes → Option (Result Ending s))
      (seen : s)
      (held : Option Held)
      (argument : Bytes)
    : Option (Result Ending s) =
  match held {
    None ↦ own seen argument;
    Some _ ↦ None (Result Ending s)
  }

-- The operands, if all that follows is some.
fn only_operands
      (held : Option Held) (first_ends : Bool) (first : Bytes) (rest : List Bytes)
    : Option OptionsEnd =
  match held {
    Some _ ↦ None OptionsEnd;
    None ↦ end_by_shape first_ends first rest (shape_of first)
  }

fn end_by_shape
      (first_ends : Bool) (first : Bytes) (rest : List Bytes) (shape : Shape)
    : Option OptionsEnd =
  match shape {
    TwoDashes ↦ Some OptionsEnd (EndedByDashes rest);
    Plain ↦
      match first_ends {
        True ↦ Some OptionsEnd (EndedByOperand (Cons Bytes first rest));
        False ↦ None OptionsEnd
      };
    LongText _ ↦ None OptionsEnd;
    Letters _ ↦ None OptionsEnd
  }

fn with_waiting (held : Option Held) (next : Bytes) : List Bytes =
  match held {
    None ↦ Cons Bytes next (Nil Bytes);
    Some waiting ↦
      match waiting {
        MkHeld option _ ↦ Cons Bytes option (Cons Bytes next (Nil Bytes))
      }
  }
```

### Long names

A long option may be shortened to any start that fits one option only. It may fit
several names of that option, and then it stands for the first of them. If it fits
several options, the text lists the names that fit, in the order of the tool's own
list. Of the first option that fits it has only the first name, as GNU does:
`date --rfc` names `--rfc-email` and `--rfc-3339`, and not `--rfc-822`.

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

-- What an argument with two dashes names: nothing, with the reason, or an option that is
-- refused, or one with its value, or one whose value has to be the next argument.
data Found a =
  NoSuchName Bytes
  | NotSupported Bytes
  | Named a (Option Bytes)
  | NamedWithout Bytes (Option a)

fn find_long
      (a : Type) (names : List (ValuedName a)) (argument : Bytes) (split : Split)
    : Found a =
  match split {
    MkSplit octets value ↦ found_among a argument value (fitting a names (dashed octets))
  }

fn found_among
      (a : Type) (argument : Bytes) (value : Option Bytes) (fits : List (Fit a))
    : Found a =
  match fits {
    Nil ↦ NoSuchName a (unrecognized argument);
    Cons only more ↦
      match more {
        Nil ↦ with_value a only value;
        Cons _ _ ↦
          NoSuchName
            a
            (bytes_concat
              (around b"option '" argument b"' is ambiguous; possibilities:")
              (possibilities a only more))
      }
  }

-- An option that fits, with the names of it that do, the first one apart. One that is refused
-- has no meaning.

pub data Fit a = MkFit Bytes (List Bytes) Takes (Option a)

export MkFit

-- The option with this whole name, or else all with a name that starts with it.
fn fitting (a : Type) (names : List (ValuedName a)) (start : Bytes) : List (Fit a) =
  match concat_map (ValuedName a) (Fit a) (fit_by a (bytes_deceq_eq start)) names {
    Nil ↦ concat_map (ValuedName a) (Fit a) (fit_by a (starts_with start)) names;
    Cons only _ ↦ Cons (Fit a) only (Nil (Fit a))
  }

fn fit_by (a : Type) (fits : Bytes → Bool) (option : ValuedName a) : List (Fit a) =
  match option {
    MkValuedName name takes meaning ↦
      match fits name {
        False ↦ Nil (Fit a);
        True ↦ Cons (Fit a) (MkFit a name (Nil Bytes) takes (Some a meaning)) (Nil (Fit a))
      };
    MkValuedNames names takes meaning ↦
      fit_of a takes (Some a meaning) (filter Bytes fits names);
    MkRefusedNames names takes ↦ fit_of a takes (None a) (filter Bytes fits names)
  }

fn fit_of (a : Type) (takes : Takes) (meaning : Option a) (names : List Bytes) : List (Fit a) =
  match names {
    Nil ↦ Nil (Fit a);
    Cons first others ↦ Cons (Fit a) (MkFit a first others takes meaning) (Nil (Fit a))
  }

fn possibilities (a : Type) (first : Fit a) (others : List (Fit a)) : Bytes =
  bytes_join
    (map
      Bytes
      Bytes
      around_name
      (Cons Bytes (first_name a first) (concat_map (Fit a) Bytes (fit_names a) others)))

fn around_name (name : Bytes) : Bytes = around b" '" name b"'"

fn first_name (a : Type) (fit : Fit a) : Bytes =
  match fit {
    MkFit first _ _ _ ↦ first
  }

fn fit_names (a : Type) (fit : Fit a) : List Bytes =
  match fit {
    MkFit first others _ _ ↦ Cons Bytes first others
  }

fn with_value (a : Type) (fit : Fit a) (value : Option Bytes) : Found a =
  match fit {
    MkFit name _ takes meaning ↦
      match value {
        Some _ ↦
          match takes {
            NoValue ↦ NoSuchName a (takes_no_value name);
            MayTake ↦ named a name meaning value;
            MustTake ↦ named a name meaning value
          };
        None ↦
          match takes {
            NoValue ↦ named a name meaning value;
            MayTake ↦ named a name meaning value;
            MustTake ↦ NamedWithout a name meaning
          }
      }
  }

fn takes_no_value (name : Bytes) : Bytes =
  around b"option '" name b"' doesn't allow an argument"

fn named (a : Type) (name : Bytes) (meaning : Option a) (value : Option Bytes) : Found a =
  match meaning {
    None ↦ NotSupported a name;
    Some known ↦ Named a known value
  }
```

### Refusals

`misuse` adds GNU's hint to a refusal. `unsupported` is for what GNU does and
the tool does not, so it has no hint.

```ken
pub fn misuse (tool : Bytes) (problem : Bytes) : Ending =
  Refusal (bytes_concat problem (around b"\nTry '" tool b" --help' for more information."))

pub fn unsupported (option : Bytes) : Ending =
  Refusal (around b"unsupported option '" option b"'")

pub fn invalid_letter (letter : UInt8) : Bytes =
  around b"invalid option -- '" (one_octet letter) b"'"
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

This tool writes its operands, loudly if it is asked to. A new option gets a line
in the list and an arm in the step, and the checker asks for the arm. The theorem
says that no letter stands twice in the list, and the checker computes it.

```ken example
data Setting = Loud | Times | PrintsHelp

const settings : List (Described Setting) =
  Cons
    (Described Setting)
    (letter_and_name Setting 'l' Proved b"--loud" Valueless b"write in capitals" Loud)
  (Cons
    (Described Setting)
    (letter_and_name
      Setting
      'n'
      Proved
      b"--times"
      (ValueMustFollow b"COUNT")
      b"write it COUNT times"
      Times)
  (Cons
    (Described Setting)
    (only_name Setting b"--help" Valueless b"print this text" PrintsHelp)
  (Nil (Described Setting))))

theorem each_letter_once : Equal Bool (letters_once Setting settings) True = Proved

-- Whether to be loud, how often as a text, and the operands, the last one first.
data Wish = MkWish Bool Bytes (List Bytes)

fn after_choice (wish : Wish) (chosen : Chosen Setting) : Result Ending Wish =
  match wish {
    MkWish loud times words ↦
      match chosen {
        ChosenOperand word ↦ Ok Ending Wish (MkWish loud times (Cons Bytes word words));
        ChosenOption setting value ↦
          match setting {
            Loud ↦ Ok Ending Wish (MkWish True times words);
            Times ↦
              match value {
                None ↦ Ok Ending Wish wish;
                Some text ↦ Ok Ending Wish (MkWish loud text words)
              };
            PrintsHelp ↦
              Err
                Ending
                Wish
                (OwnText
                  (bytes_concat
                    b"usage: speak [OPTION]... [WORD]...\n"
                    (options_help Setting settings)))
          }
      }
  }

fn read_wish (input : ProcessInput) : Result Ending Wish =
  match input {
    MkProcessInput argv environment _ ↦
      read_described
        Setting
        Wish
        b"speak"
        settings
        (first_operand_ends environment)
        after_choice
        (MkWish False b"1" (Nil Bytes))
        argv
  }
```

The options come in the order of the command line, so the first one that ends the
run is the one that counts. The help text is made from the list, so the list cannot
hold it: the tool's own name for `--help` is a plain `PrintsHelp`.

What a list has to say in some less common cases:

- **A letter and a name with different rules are two entries,** such as `-b` and
  `--backup[=CONTROL]` of `cp`.
- **The order is that of GNU's table,** if the messages have to be the same. GNU
  lists the names that fit a short start in this order. Two names of one option
  can be two entries for that reason: `chmod` has `--reference` between `--quiet`
  and `--silent`. A start that fits both entries is ambiguous then.
- **There are no hidden options.** A name that GNU's help leaves out is described,
  and stands in the help.
- **An option that the tool knows only to refuse** is one of `refused`,
  `refused_letter` and `refused_name`, or a `MkRefused` if it has several letters or
  names. Put it where GNU has it, so that a shortened name fits the same options.

A tool that needs a step over letters gives its long names instead.

```ken example
data Sound = Louder

const sound_names : List (LongName Sound) =
  Cons (LongName Sound) (MkLongName Sound b"--loud" Louder) (Nil (LongName Sound))

-- The state says whether the option was given. `-l` is the same as `--loud`.
fn after_argument (loud : Bool) (argument : Argument Sound) : Result Ending Bool =
  match argument {
    Long sound ↦
      match sound {
        Louder ↦ Ok Ending Bool True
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
        Sound
        Bool
        b"speak"
        sound_names
        (first_operand_ends environment)
        after_argument
        False
        argv
  }
```

## Laws & proofs

Five laws are about described options. `option_lines` has a line for each option
and no other, in the order of the description, and each begins with the label of
its option. So `options_help` has one for each option that has lines. That holds
for any column. If the first letter of an argument is not described, or if its
long name is not, the run ends there with GNU's message. If it is one that is
refused, the run ends there too, and the tool's step is not asked. A letter
further on has no law, but rows in the tests.

The last four have two premises: the shape of the argument, and what the search in
the description finds. A tool can compute the second one for a letter,
because a letter is a number. It cannot for a name, because the kernel does not
compute with `Bytes`.

```ken
pub proof labels_in_order for option_lines
      (a : Type) (column : Int) (options : List (Described a))
    : Equal
        (List (Option Bytes))
        (map
          (List Bytes)
          (Option Bytes)
          first_piece
          (help_pieces column (option_lines a options)))
        (map (Described a) (Option Bytes) (label_as_piece a) options) =
  match options {
    Nil ↦ Proved;
    Cons option rest ↦
      cong
        (List (Option Bytes))
        (List (Option Bytes))
        (map (List Bytes) (Option Bytes) first_piece (help_pieces column (option_lines a rest)))
        (map (Described a) (Option Bytes) (label_as_piece a) rest)
        (Cons (Option Bytes) (Some Bytes (option_label a option)))
        (option_lines::labels_in_order a column rest)
  }

pub fn first_piece (pieces : List Bytes) : Option Bytes =
  match pieces {
    Nil ↦ None Bytes;
    Cons first _ ↦ Some Bytes first
  }

pub fn label_as_piece (a : Type) (option : Described a) : Option Bytes =
  Some Bytes (option_label a option)

pub fn names_for (a : Type) (options : List (Described a)) (text : List UInt8) : List (Fit a) =
  fitting_split a (described_names a options) (split_value text)

fn fitting_split (a : Type) (names : List (ValuedName a)) (split : Split) : List (Fit a) =
  match split {
    MkSplit octets _ ↦ fitting a names (dashed octets)
  }

fn dashed (octets : List UInt8) : Bytes = bytes_concat b"--" (list_to_bytes octets)

pub fn unrecognized (argument : Bytes) : Bytes = around b"unrecognized option '" argument b"'"

theorem not_found
      (a : Type) (names : List (ValuedName a)) (argument : Bytes) (split : Split)
    : Equal (List (Fit a)) (fitting_split a names split) (Nil (Fit a))
      → Equal
        (Found a)
        (find_long a names argument split)
        (NoSuchName a (unrecognized argument)) =
  match split {
    MkSplit octets value ↦
      cong
        (List (Fit a))
        (Found a)
        (fitting a names (dashed octets))
        (Nil (Fit a))
        (found_among a argument value)
  }

pub proof undescribed_name for read_described
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (text : List UInt8)
      (long : Equal Shape (shape_of first) (LongText text))
      (unknown : Equal (List (Fit a)) (names_for a options text) (Nil (Fit a)))
    : Equal
        (Result Ending s)
        (read_described a s tool options first_ends step seen (Cons Bytes first rest))
        (Err Ending s (misuse tool (unrecognized first))) =
  trans
    (Result Ending s)
    (read_described a s tool options first_ends step seen (Cons Bytes first rest))
    (after_found
      a
      s
      tool
      options
      first_ends
      step
      seen
      rest
      (find_long a (described_names a options) first (split_value text)))
    (Err Ending s (misuse tool (unrecognized first)))
    (cong
      Shape
      (Result Ending s)
      (shape_of first)
      (LongText text)
      (read_first
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        seen
        first
        rest)
      long)
    (cong
      (Found a)
      (Result Ending s)
      (find_long a (described_names a options) first (split_value text))
      (NoSuchName a (unrecognized first))
      (after_found a s tool options first_ends step seen rest)
      (not_found a (described_names a options) first (split_value text) unknown))

fn after_found
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (rest : List Bytes)
      (found : Found a)
    : Result Ending s =
  match found {
    NoSuchName problem ↦ Err Ending s (misuse tool problem);
    NotSupported name ↦ Err Ending s (unsupported name);
    Named meaning value ↦
      match on_described a s tool options step seen (GivenLong a meaning value) {
        Err ending ↦ Err Ending s ending;
        Ok later ↦
          read_valued_arguments
            a
            s
            tool
            (described_names a options)
            (described_takes a options)
            first_ends
            (on_described a s tool options step)
            later
            rest
      };
    NamedWithout name meaning ↦
      read_next_as_value
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        seen
        (LongWants a name meaning)
        rest
  }

pub proof undescribed_letter for read_described
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (letter : UInt8)
      (more : List UInt8)
      (letters : Equal Shape (shape_of first) (Letters (Cons UInt8 letter more)))
      (unknown : Equal (Option (Described a)) (by_letter a letter options) (None (Described a)))
    : Equal
        (Result Ending s)
        (read_described a s tool options first_ends step seen (Cons Bytes first rest))
        (Err Ending s (misuse tool (invalid_letter letter))) =
  trans
    (Result Ending s)
    (read_described a s tool options first_ends step seen (Cons Bytes first rest))
    (first_letter
      a
      s
      tool
      options
      first_ends
      step
      seen
      first
      rest
      letter
      more
      (by_letter a letter options))
    (Err Ending s (misuse tool (invalid_letter letter)))
    (cong
      Shape
      (Result Ending s)
      (shape_of first)
      (Letters (Cons UInt8 letter more))
      (read_first
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        seen
        first
        rest)
      letters)
    (cong
      (Option (Described a))
      (Result Ending s)
      (by_letter a letter options)
      (None (Described a))
      (first_letter a s tool options first_ends step seen first rest letter more)
      unknown)

-- What a first argument with this letter comes to, given what the letter was found to be.
fn first_letter
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (letter : UInt8)
      (more : List UInt8)
      (found : Option (Described a))
    : Result Ending s =
  after_letters
    a
    s
    tool
    options
    first_ends
    step
    rest
    (match found_takes a found {
      NoValue ↦
        match letter_step a s tool step seen letter (None Bytes) found {
          Err ending ↦ Stopped s ending;
          Ok later ↦
            read_letters
              a
              s
              (described_takes a options)
              (on_described a s tool options step)
              later
              more
        };
      MayTake ↦ ended s (letter_step a s tool step seen letter (rest_as_value more) found);
      MustTake ↦
        match rest_as_value more {
          None ↦ Lacks s seen letter;
          Some value ↦ ended s (letter_step a s tool step seen letter (Some Bytes value) found)
        }
    })

fn after_letters
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (rest : List Bytes)
      (read : LettersRead s)
    : Result Ending s =
  match read {
    Stopped ending ↦ Err Ending s ending;
    Done later ↦
      read_valued_arguments
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        later
        rest;
    Lacks later wanting ↦
      read_next_as_value
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        later
        (LetterWants a wanting)
        rest
  }
```

A refused option ends the run where it stands, whatever the tool's step would
do: the answer on the right holds no step. `letter_refusal` and `name_refusal`
say which message it is. That is the refusal, unless something is wrong with the
value.

```ken
pub fn letter_refusal
      (tool : Bytes) (letter : UInt8) (rule : ValueRule) (more : List UInt8) (rest : List Bytes)
    : Ending =
  match rule {
    Valueless ↦ unsupported (dash_letter letter);
    ValueMayFollow _ ↦ unsupported (dash_letter letter);
    ValueMustFollow _ ↦
      match more {
        Cons _ _ ↦ unsupported (dash_letter letter);
        Nil ↦
          match rest {
            Nil ↦ misuse tool (letter_lacks_value letter);
            Cons _ _ ↦ unsupported (dash_letter letter)
          }
      }
  }

pub proof refused_by_letter for read_described
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (letter : UInt8)
      (more : List UInt8)
      (letters : List UInt8)
      (longs : List Bytes)
      (rule : ValueRule)
      (shape : Equal Shape (shape_of first) (Letters (Cons UInt8 letter more)))
      (known : Equal
        (Option (Described a))
        (by_letter a letter options)
        (Some (Described a) (MkRefused a letters longs rule)))
    : Equal
        (Result Ending s)
        (read_described a s tool options first_ends step seen (Cons Bytes first rest))
        (Err Ending s (letter_refusal tool letter rule more rest)) =
  trans
    (Result Ending s)
    (read_described a s tool options first_ends step seen (Cons Bytes first rest))
    (first_letter
      a
      s
      tool
      options
      first_ends
      step
      seen
      first
      rest
      letter
      more
      (by_letter a letter options))
    (Err Ending s (letter_refusal tool letter rule more rest))
    (cong
      Shape
      (Result Ending s)
      (shape_of first)
      (Letters (Cons UInt8 letter more))
      (read_first
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        seen
        first
        rest)
      shape)
    (trans
      (Result Ending s)
      (first_letter
        a
        s
        tool
        options
        first_ends
        step
        seen
        first
        rest
        letter
        more
        (by_letter a letter options))
      (first_letter
        a
        s
        tool
        options
        first_ends
        step
        seen
        first
        rest
        letter
        more
        (Some (Described a) (MkRefused a letters longs rule)))
      (Err Ending s (letter_refusal tool letter rule more rest))
      (cong
        (Option (Described a))
        (Result Ending s)
        (by_letter a letter options)
        (Some (Described a) (MkRefused a letters longs rule))
        (first_letter a s tool options first_ends step seen first rest letter more)
        known)
      (refused_first
        a
        s
        tool
        options
        first_ends
        step
        seen
        first
        rest
        letter
        more
        letters
        longs
        rule
        known))

theorem refused_first
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (letter : UInt8)
      (more : List UInt8)
      (letters : List UInt8)
      (longs : List Bytes)
      (rule : ValueRule)
      (known : Equal
        (Option (Described a))
        (by_letter a letter options)
        (Some (Described a) (MkRefused a letters longs rule)))
    : Equal
        (Result Ending s)
        (first_letter
          a
          s
          tool
          options
          first_ends
          step
          seen
          first
          rest
          letter
          more
          (Some (Described a) (MkRefused a letters longs rule)))
        (Err Ending s (letter_refusal tool letter rule more rest)) =
  match rule {
    Valueless ↦ Refl;
    ValueMayFollow _ ↦ Refl;
    ValueMustFollow _ ↦
      match more {
        Cons _ _ ↦ Refl;
        Nil ↦
          match rest {
            Nil ↦ Refl;
            Cons value later ↦
              cong
                (Option (Described a))
                (Result Ending s)
                (by_letter a letter options)
                (Some (Described a) (MkRefused a letters longs rule))
                (after_next a s tool options first_ends step seen letter value later)
                known
          }
      }
  }

-- What a letter comes to that took the next argument, given what it was found to be.
fn after_next
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (letter : UInt8)
      (value : Bytes)
      (later : List Bytes)
      (found : Option (Described a))
    : Result Ending s =
  match letter_step a s tool step seen letter (Some Bytes value) found {
    Err ending ↦ Err Ending s ending;
    Ok next ↦ read_described a s tool options first_ends step next later
  }

pub fn name_refusal
      (tool : Bytes) (name : Bytes) (takes : Takes) (value : Option Bytes) (rest : List Bytes)
    : Ending =
  match takes {
    NoValue ↦
      match value {
        None ↦ unsupported name;
        Some _ ↦ misuse tool (takes_no_value name)
      };
    MayTake ↦ unsupported name;
    MustTake ↦
      match value {
        Some _ ↦ unsupported name;
        None ↦
          match rest {
            Nil ↦ misuse tool (name_lacks_value name);
            Cons _ _ ↦ unsupported name
          }
      }
  }

-- What follows the first `=` of a long option, without its dashes.

pub fn value_in (text : List UInt8) : Option Bytes = split_off (split_value text)

fn split_off (split : Split) : Option Bytes =
  match split {
    MkSplit _ value ↦ value
  }

-- `name` is the one that fits, or the first if `others` of the same option fit too.

pub proof refused_by_name for read_described
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (text : List UInt8)
      (name : Bytes)
      (others : List Bytes)
      (takes : Takes)
      (long : Equal Shape (shape_of first) (LongText text))
      (known : Equal
        (List (Fit a))
        (names_for a options text)
        (Cons (Fit a) (MkFit a name others takes (None a)) (Nil (Fit a))))
    : Equal
        (Result Ending s)
        (read_described a s tool options first_ends step seen (Cons Bytes first rest))
        (Err Ending s (name_refusal tool name takes (value_in text) rest)) =
  trans
    (Result Ending s)
    (read_described a s tool options first_ends step seen (Cons Bytes first rest))
    (after_found
      a
      s
      tool
      options
      first_ends
      step
      seen
      rest
      (find_long a (described_names a options) first (split_value text)))
    (Err Ending s (name_refusal tool name takes (value_in text) rest))
    (cong
      Shape
      (Result Ending s)
      (shape_of first)
      (LongText text)
      (read_first
        a
        s
        tool
        (described_names a options)
        (described_takes a options)
        first_ends
        (on_described a s tool options step)
        seen
        first
        rest)
      long)
    (trans
      (Result Ending s)
      (after_found
        a
        s
        tool
        options
        first_ends
        step
        seen
        rest
        (find_long a (described_names a options) first (split_value text)))
      (after_found
        a
        s
        tool
        options
        first_ends
        step
        seen
        rest
        (with_value a (MkFit a name others takes (None a)) (value_in text)))
      (Err Ending s (name_refusal tool name takes (value_in text) rest))
      (cong
        (Found a)
        (Result Ending s)
        (find_long a (described_names a options) first (split_value text))
        (with_value a (MkFit a name others takes (None a)) (value_in text))
        (after_found a s tool options first_ends step seen rest)
        (found_one
          a
          (described_names a options)
          first
          (MkFit a name others takes (None a))
          (split_value text)
          known))
      (refused_found
        a
        s
        tool
        options
        first_ends
        step
        seen
        rest
        name
        others
        takes
        (value_in text)))

theorem found_one
      (a : Type) (names : List (ValuedName a)) (argument : Bytes) (fit : Fit a) (split : Split)
    : Equal (List (Fit a)) (fitting_split a names split) (Cons (Fit a) fit (Nil (Fit a)))
      → Equal
        (Found a)
        (find_long a names argument split)
        (with_value a fit (split_off split)) =
  match split {
    MkSplit octets value ↦
      cong
        (List (Fit a))
        (Found a)
        (fitting a names (dashed octets))
        (Cons (Fit a) fit (Nil (Fit a)))
        (found_among a argument value)
  }

theorem refused_found
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (rest : List Bytes)
      (name : Bytes)
      (others : List Bytes)
      (takes : Takes)
      (value : Option Bytes)
    : Equal
        (Result Ending s)
        (after_found
          a
          s
          tool
          options
          first_ends
          step
          seen
          rest
          (with_value a (MkFit a name others takes (None a)) value))
        (Err Ending s (name_refusal tool name takes value rest)) =
  match takes {
    NoValue ↦
      match value {
        None ↦ Refl;
        Some _ ↦ Refl
      };
    MayTake ↦
      match value {
        None ↦ Refl;
        Some _ ↦ Refl
      };
    MustTake ↦
      match value {
        Some _ ↦ Refl;
        None ↦
          match rest {
            Nil ↦ Refl;
            Cons _ _ ↦ Refl
          }
      }
  }
```

### Laws of the reading below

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
        NotSupported name ↦ Err Ending s (unsupported name);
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
`read_valued_arguments`, and no ending. So has `read_described_up_to_ending` with the
state of `read_described`.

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

pub proof reads_the_same for read_described_up_to_ending
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (argv : List Bytes)
      (state : s)
    : Equal
        (Result Ending s)
        (read_described a s tool options first_ends step seen argv)
        (Ok Ending s state)
      → Equal
        (Reading s)
        (read_described_up_to_ending a s tool options first_ends step seen argv)
        (MkReading s state (None Ending)) =
  cong
    (Result Ending s)
    (Reading s)
    (read_described a s tool options first_ends step seen argv)
    (Ok Ending s state)
    (reading_of s first_ends (read_described a s tool options first_ends step) seen argv)
```

If the tool claims an argument, `read_described_with_own` goes on after it with the
state of the tool's answer. The rows of `chmod` show the rest: that the value of an
option is not shown to the tool, and what comes after `--` neither.

```ken
pub proof claimed_first for read_described_with_own
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (step : s → Chosen a → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (later : s)
    : Equal
        (Option (Result Ending s))
        (own seen first)
        (Some (Result Ending s) (Ok Ending s later))
      → Equal
        (Result Ending s)
        (read_described_with_own
          a
          s
          tool
          options
          first_ends
          own
          step
          seen
          (Cons Bytes first rest))
        (read_described_with_own a s tool options first_ends own step later rest) =
  cong
    (Option (Result Ending s))
    (Result Ending s)
    (own seen first)
    (Some (Result Ending s) (Ok Ending s later))
    (after_claim
      s
      first_ends
      own
      (read_described a s tool options first_ends step)
      (operands_to_step a s tool options step)
      seen
      first
      rest)

fn after_claim
      (s : Type)
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (read : s → List Bytes → Result Ending s)
      (read_operands_only : s → OptionsEnd → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (claim : Option (Result Ending s))
    : Result Ending s =
  match claim {
    Some answer ↦
      match answer {
        Err ending ↦ Err Ending s ending;
        Ok later ↦ own_first s first_ends own read read_operands_only later (None Held) rest
      };
    None ↦ after_shape s first_ends own read read_operands_only seen first rest (shape_of first)
  }

-- What the first argument comes to if the tool does not claim it.
fn after_shape
      (s : Type)
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (read : s → List Bytes → Result Ending s)
      (read_operands_only : s → OptionsEnd → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (shape : Shape)
    : Result Ending s =
  match end_by_shape first_ends first rest shape {
    Some end ↦ read_operands_only seen end;
    None ↦
      match read seen (Cons Bytes first (Nil Bytes)) {
        Ok later ↦ own_first s first_ends own read read_operands_only later (None Held) rest;
        Err ending ↦
          own_first
            s
            first_ends
            own
            read
            read_operands_only
            seen
            (Some Held (MkHeld first ending))
            rest
      }
  }

pub proof dashes_end_the_options for read_described_with_own_operands
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (first_ends : Bool)
      (own : s → Bytes → Option (Result Ending s))
      (step : s → Chosen a → Result Ending s)
      (operands : s → OptionsEnd → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (unclaimed : Equal (Option (Result Ending s)) (own seen first) (None (Result Ending s)))
      (shape : Equal Shape (shape_of first) TwoDashes)
    : Equal
        (Result Ending s)
        (read_described_with_own_operands
          a
          s
          tool
          options
          first_ends
          own
          step
          operands
          seen
          (Cons Bytes first rest))
        (operands seen (EndedByDashes rest)) =
  trans
    (Result Ending s)
    (read_described_with_own_operands
      a
      s
      tool
      options
      first_ends
      own
      step
      operands
      seen
      (Cons Bytes first rest))
    (after_claim
      s
      first_ends
      own
      (read_described a s tool options first_ends step)
      operands
      seen
      first
      rest
      (None (Result Ending s)))
    (operands seen (EndedByDashes rest))
    (cong
      (Option (Result Ending s))
      (Result Ending s)
      (own seen first)
      (None (Result Ending s))
      (after_claim
        s
        first_ends
        own
        (read_described a s tool options first_ends step)
        operands
        seen
        first
        rest)
      unclaimed)
    (cong
      Shape
      (Result Ending s)
      (shape_of first)
      TwoDashes
      (after_shape
        s
        first_ends
        own
        (read_described a s tool options first_ends step)
        operands
        seen
        first
        rest)
      shape)

pub proof an_operand_ends_the_options for read_described_with_own_operands
      (a : Type)
      (s : Type)
      (tool : Bytes)
      (options : List (Described a))
      (own : s → Bytes → Option (Result Ending s))
      (step : s → Chosen a → Result Ending s)
      (operands : s → OptionsEnd → Result Ending s)
      (seen : s)
      (first : Bytes)
      (rest : List Bytes)
      (unclaimed : Equal (Option (Result Ending s)) (own seen first) (None (Result Ending s)))
      (shape : Equal Shape (shape_of first) Plain)
    : Equal
        (Result Ending s)
        (read_described_with_own_operands
          a
          s
          tool
          options
          True
          own
          step
          operands
          seen
          (Cons Bytes first rest))
        (operands seen (EndedByOperand (Cons Bytes first rest))) =
  trans
    (Result Ending s)
    (read_described_with_own_operands
      a
      s
      tool
      options
      True
      own
      step
      operands
      seen
      (Cons Bytes first rest))
    (after_claim
      s
      True
      own
      (read_described a s tool options True step)
      operands
      seen
      first
      rest
      (None (Result Ending s)))
    (operands seen (EndedByOperand (Cons Bytes first rest)))
    (cong
      (Option (Result Ending s))
      (Result Ending s)
      (own seen first)
      (None (Result Ending s))
      (after_claim
        s
        True
        own
        (read_described a s tool options True step)
        operands
        seen
        first
        rest)
      unclaimed)
    (cong
      Shape
      (Result Ending s)
      (shape_of first)
      Plain
      (after_shape
        s
        True
        own
        (read_described a s tool options True step)
        operands
        seen
        first
        rest)
      shape)
```

## Design notes

**Described once, read by the same loop.** `read_described` is
`read_valued_arguments` with the names and letters of the list. So its laws hold
for described options too.

**Evidence for each letter, and not a check when the tool runs.** With `'é'` a
description would state the octet 233, which is not what `-é` has in UTF-8, and
with `'š'` a number that is no octet. A check while the tool runs would find
that only when somebody runs it. A letter with a refinement type would need no
`Proved`, but `ken run` runs a program in which the condition of such a type is
still open. Who builds a `MkDescribed` or a `MkRefused` from octets of its own gives
no evidence, and has to leave out the NUL and the dash.

**A plain name for each option, not a function.** The list could hold what each
option does. But a native program cannot be built with a list whose elements hold
functions, and a name leaves the meaning in one `match`, where the checker sees
that none is missing.

**A refused option has no meaning.** A tool could describe it like any other and
refuse it in its step. But the message shows the form that was given, which the step
does not see, so `-f` and `--file` would need an entry and a meaning each. With
`MkRefused` the checker asks the step only for what the tool can do.

**All names of an option in one entry.** GNU takes `date --u`, which fits `--utc`
and `--universal`, because both are the same option. The reader sees that from the
entry, and need not compare what the tool calls its options. A tool that gives its
long names itself has `MkValuedName` for an option with one name, and
`MkValuedNames` for one with several.

**A state and a step, not a list of what was read.** A list would be simpler to go
through. But a function that builds one calls itself once for each argument and
adds to the list afterwards, and a native program keeps a stack frame for each
argument. Here each call is the last act of the one before, so the length of the
command line has no bound but the system's.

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
`find_long` and what it calls are private.
These describe their options: `examples/base32`, `examples/base64`,
`examples/basename`, `examples/basenc`, `examples/cat`, `examples/chmod`,
`examples/cp`, `examples/csplit`, `examples/cut`, `examples/date`,
`examples/dirname`, `examples/du`, `examples/env`, `examples/expand`,
`examples/head`, `examples/ln`, `examples/mkdir`, `examples/mktemp`,
`examples/mv`, `examples/nproc`, `examples/numfmt`, `examples/pr`,
`examples/printenv`, `examples/pwd`, `examples/readlink`, `examples/realpath`,
`examples/rm`, `examples/rmdir`, `examples/seq`, `examples/sha256sum`,
`examples/shuf`, `examples/sort`, `examples/split`, `examples/stat`,
`examples/tail`, `examples/tee`, `examples/timeout`, `examples/touch`,
`examples/tr`, `examples/truncate`, `examples/uname`, `examples/unexpand`,
`examples/uniq` and `examples/wc`. The other consumers are `examples/yes`,
`examples/dd`, `examples/sleep`, `examples/id`, `examples/whoami`,
`examples/groups`, `examples/ls`, `examples/install`, `examples/dircolors`,
`examples/nice` and
[`Capability.Filesystem.OwnerChange`](../Filesystem/OwnerChange.ken.md).
