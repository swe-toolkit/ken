# `head`: write the first part of files

`head [OPTION]... [FILE]...` writes the first 10 lines of each FILE, as GNU
`head` 9.7 does with `LC_ALL=C`. With more than one FILE, a header with its name
comes before each. With no FILE, or where FILE is `-`, it reads standard input.
Run it from the directory that holds the files:

```sh
ken run examples/head/head.ken.md -- [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `-n N`, `--lines=N` | write the first N lines; with `-N`, all but the last N |
| `-c N`, `--bytes=N` | write the first N octets; with `-N`, all but the last N |
| `-q`, `--quiet`, `--silent` | write no headers |
| `-v`, `--verbose` | write a header also for one FILE |
| `-z`, `--zero-terminated` | lines end in NUL instead of LF |
| `--help`, `--version` | print this tool's text and exit |

A line keeps its end, and text after the last end is a line too. N can be of any
size. What is written [does not depend on how the input arrives in
pieces](#where-the-reads-split-does-not-show), and that is proved here.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [The old form](#the-old-form)
4. [Long options](#long-options)
5. [Numbers](#numbers)
6. [What to write](#what-to-write)
7. [Where the reads split does not show](#where-the-reads-split-does-not-show)
8. [The operands in turn](#the-operands-in-turn)
9. [Reading](#reading)
10. [Output and messages](#output-and-messages)
11. [Exit codes](#exit-codes)
12. [Divergences from GNU](#divergences-from-gnu)
13. [Time and memory](#time-and-memory)
14. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial FollowWithinScope`: it
can read files under the working directory and cannot write them, and it follows
a symbolic link that stays under that directory. If `POSIXLY_CORRECT` is in the
environment, even empty, the first operand ends the options.

```ken
program capabilities FS APartial FollowWithinScope

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, freeze)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    io_error_errno,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.IO (readAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (filter, list_append)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_arguments (is_set b"POSIXLY_CORRECT" env) argv {
            Err ending ↦ finish_early ending;
            Ok settings ↦ head_settled cap settings
          }
      }
  }

fn is_set (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦
          match bytes_deceq_eq key name {
            True ↦ True;
            False ↦ is_set name rest
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-n` and
`-c` take the rest of theirs as the value, or else the next argument, so `-qn2`
is `-q -n 2`. The arguments are read in order. The first `--help`, `--version`
or refused option ends the reading, before any file is opened.

The last of `-n` and `-c` counts, and so does the last of `-q` and `-v`.

```ken
-- What N counts.
data Counted = Lines | Octets

-- How much to write: the first so many, or all but the last so many.
data Amount = Leading Int | AllButLast Int

data Headers = IfSeveral | Never | Always

-- What N counts, how much to write, the headers, the octet that ends a line, and
-- the operands, newest first.
data Settings = MkSettings Counted Amount Headers UInt8 (List Bytes)

const no_settings : Settings = MkSettings Lines (Leading 10) IfSeveral 10 (Nil Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

-- What one argument leaves: settings to go on with, an option that still needs
-- its value with the message for a missing one, or the end of the run.
data Step = Continue Settings | WantsValue Counted Settings Bytes | Stop Ending

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Settings (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Ending Settings (with_operands seen rest);
        ShortOptions letters ↦
          match read_letters seen letters {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest;
            WantsValue counted settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings (Refusal missing);
                Cons value more ↦
                  match with_amount counted settings value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok changed ↦ read_options posix changed more
                  }
              }
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest;
            WantsValue counted settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings (Refusal missing);
                Cons value more ↦
                  match with_amount counted settings value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok changed ↦ read_options posix changed more
                  }
              }
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption name
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        99 ↦ letter_value Octets seen letter more;
        110 ↦ letter_value Lines seen letter more;
        113 ↦ read_letters (with_headers Never seen) more;
        118 ↦ read_letters (with_headers Always seen) more;
        122 ↦ read_letters (with_nul seen) more;
        _ ↦
          match is_digit letter {
            True ↦ Stop (bad_trailing letter);
            False ↦ Stop (misuse (around b"invalid option -- '" (one_octet letter) b"'"))
          }
      }
  }

fn letter_value
      (counted : Counted) (seen : Settings) (letter : UInt8) (value : List UInt8)
    : Step =
  match value {
    Nil ↦
      WantsValue
        counted
        seen
        (with_hint (around b"option requires an argument -- '" (one_octet letter) b"'"));
    Cons _ _ ↦ after_value (with_amount counted seen (list_to_bytes value))
  }

fn after_value (read : Result Ending Settings) : Step =
  match read {
    Err ending ↦ Stop ending;
    Ok settings ↦ Continue settings
  }

fn with_amount (counted : Counted) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match seen {
    MkSettings _ _ headers end operands ↦
      match parse_amount value {
        GoodAmount amount ↦ Ok Ending Settings (MkSettings counted amount headers end operands);
        NoAmount shown ↦
          Err
            Ending
            Settings
            (Refusal
              (bytes_concat
                (match counted {
                  Lines ↦ b"invalid number of lines: ";
                  Octets ↦ b"invalid number of bytes: "
                })
                (quote_operand_bytes shown)))
      }
  }

fn with_headers (headers : Headers) (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount _ end operands ↦ MkSettings counted amount headers end operands
  }

fn with_nul (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers _ operands ↦ MkSettings counted amount headers 0 operands
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings counted amount headers end operands ↦
      MkSettings counted amount headers end (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn misuse (problem : Bytes) : Ending = Refusal (with_hint problem)

fn with_hint (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'head --help' for more information."

fn bad_trailing (letter : UInt8) : Ending =
  misuse (bytes_concat b"invalid trailing option -- " (one_octet letter))
```

## The old form

If the first argument is a `-` and a digit, it is the old form: a number and then
letters. `l` counts lines and `c` octets. `b`, `k` and `m` count octets in units
of 512, 1024 and 1048576. An `l` after one of them keeps the unit, and a `c` does
not, so `-1kl` is 1024 lines and `-1kc` one octet. `q`, `v` and `z` are the
options of that name. A digit anywhere else in the options is refused.

```ken
fn read_arguments (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings no_settings;
    Cons first rest ↦
      match old_number first {
        None ↦ read_options posix no_settings argv;
        Some found ↦
          match found {
            MkDigits _ number letters ↦
              match old_letters number 1 no_settings letters {
                Err ending ↦ Err Ending Settings ending;
                Ok settings ↦ read_options posix settings rest
              }
          }
      }
  }

fn old_number (argument : Bytes) : Option Digits =
  match bytes_to_list argument {
    Nil ↦ None Digits;
    Cons dash rest ↦
      match dash {
        45 ↦
          match rest {
            Nil ↦ None Digits;
            Cons first _ ↦
              match is_digit first {
                False ↦ None Digits;
                True ↦ Some Digits (read_digits False 0 rest)
              }
          };
        _ ↦ None Digits
      }
  }

fn old_letters
      (number : Int) (scale : Int) (seen : Settings) (letters : List UInt8)
    : Result Ending Settings =
  match letters {
    Nil ↦ Ok Ending Settings (with_leading (mul_int number scale) seen);
    Cons letter more ↦
      match letter {
        98 ↦ old_letters number 512 (counting Octets seen) more;
        99 ↦ old_letters number 1 (counting Octets seen) more;
        107 ↦ old_letters number 1024 (counting Octets seen) more;
        108 ↦ old_letters number scale (counting Lines seen) more;
        109 ↦ old_letters number 1048576 (counting Octets seen) more;
        113 ↦ old_letters number scale (with_headers Never seen) more;
        118 ↦ old_letters number scale (with_headers Always seen) more;
        122 ↦ old_letters number scale (with_nul seen) more;
        _ ↦ Err Ending Settings (bad_trailing letter)
      }
  }

fn counting (counted : Counted) (seen : Settings) : Settings =
  match seen {
    MkSettings _ amount headers end operands ↦ MkSettings counted amount headers end operands
  }

fn with_leading (number : Int) (seen : Settings) : Settings =
  match seen {
    MkSettings counted _ headers end operands ↦
      MkSettings counted (Leading number) headers end operands
  }
```

## Long options

A long option may be shortened to any prefix that fits one name only, so `--li`
is `--lines`. The table is in the order in which GNU lists the names when a
prefix is ambiguous. GNU also takes `---presume-input-pipe`, which its help does
not name. It changes nothing that can be seen, so it is taken and ignored here.

```ken
data LongKind =
  LongAmount Counted
  | LongHeaders Headers
  | LongNul
  | LongIgnored
  | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--bytes" (LongAmount Octets))
    (Cons LongName (MkLongName b"--lines" (LongAmount Lines))
    (Cons LongName (MkLongName b"---presume-input-pipe" LongIgnored)
    (Cons LongName (MkLongName b"--quiet" (LongHeaders Never))
    (Cons LongName (MkLongName b"--silent" (LongHeaders Never))
    (Cons LongName (MkLongName b"--verbose" (LongHeaders Always))
    (Cons LongName (MkLongName b"--zero-terminated" LongNul)
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"head (Ken examples)\n"))
    (Nil LongName)))))))))

-- A long option's name without its dashes, and what follows the first `=`.
data Long = MkLong (List UInt8) (Option Bytes)

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) (None Bytes);
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) (Some Bytes (list_to_bytes rest));
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

-- No name starts with another, so a full name is a prefix of itself only.
fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Stop (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Stop
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ is_start_of start name
  }

fn is_start_of (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongAmount counted ↦
          match value {
            None ↦
              WantsValue
                counted
                seen
                (with_hint (around b"option '" name b"' requires an argument"));
            Some given ↦ after_value (with_amount counted seen given)
          };
        LongHeaders headers ↦ without_value name value (Continue (with_headers headers seen));
        LongNul ↦ without_value name value (Continue (with_nul seen));
        LongIgnored ↦ without_value name value (Continue seen);
        LongText text ↦ without_value name value (Stop (OwnText text))
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

const help_text : Bytes =
  joined
    (Cons Bytes b"usage: head [OPTION]... [FILE]...\n"
    (Cons
      Bytes
      b"Write the first 10 lines of each FILE, or of standard input for - or no FILE.\n"
    (Cons Bytes b"With more than one FILE, a header with its name comes before each.\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"  -n, --lines=[-]N       write the first N lines; with -, all but the last N\n"
    (Cons
      Bytes
      b"  -c, --bytes=[-]N       write the first N bytes; with -, all but the last N\n"
    (Cons Bytes b"  -q, --quiet, --silent  write no headers\n"
    (Cons Bytes b"  -v, --verbose          always write headers\n"
    (Cons Bytes b"  -z, --zero-terminated  lines end in NUL, not in a newline\n"
    (Cons Bytes b"      --help             print this text\n"
    (Cons Bytes b"      --version          print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n"
    (Nil Bytes))))))))))))))

fn joined (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first more ↦ bytes_concat first (joined more)
  }
```

## Numbers

N is decimal digits, after a `-` for all but the last N. As in GNU, blanks and
one `+` may come before the digits. N may end in a unit, and a unit with nothing
before it means one of it: `b` is 512, a letter is a power of 1024, also written
with `iB`, and a letter with `B` is a power of 1000. `K` and `M` may be small.

Numbers are `Int`, which has no largest value.

```ken
-- A number, or what the message for a bad one shows: the text without its `-`.
data ParsedAmount = GoodAmount Amount | NoAmount Bytes

fn parse_amount (text : Bytes) : ParsedAmount =
  match bytes_to_list text {
    Nil ↦ amount_of (λnumber. Leading number) text;
    Cons first rest ↦
      match first {
        45 ↦ amount_of (λnumber. AllButLast number) (list_to_bytes rest);
        _ ↦ amount_of (λnumber. Leading number) text
      }
  }

fn amount_of (make : Int → Amount) (text : Bytes) : ParsedAmount =
  match parse_size text {
    None ↦ NoAmount text;
    Some number ↦ GoodAmount (make number)
  }

-- Whether there was a digit, the number, and what follows it.
data Digits = MkDigits Bool Int (List UInt8)

fn read_digits (started : Bool) (number : Int) (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits started number text;
    Cons octet rest ↦
      match is_digit octet {
        False ↦ MkDigits started number text;
        True ↦
          read_digits True (add_int (mul_int number 10) (sub_int (uint8_to_int octet) 48)) rest
      }
  }

fn is_digit (octet : UInt8) : Bool =
  match leq_int 48 (uint8_to_int octet) {
    False ↦ False;
    True ↦ leq_int (uint8_to_int octet) 57
  }

fn read_number (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits False 0 text;
    Cons first rest ↦
      match first {
        9 ↦ read_number rest;
        10 ↦ read_number rest;
        11 ↦ read_number rest;
        12 ↦ read_number rest;
        13 ↦ read_number rest;
        32 ↦ read_number rest;
        43 ↦ read_digits False 0 rest;
        _ ↦ read_digits False 0 text
      }
  }

fn parse_size (text : Bytes) : Option Int =
  match read_number (bytes_to_list text) {
    MkDigits started number rest ↦
      match started {
        True ↦
          match rest {
            Nil ↦ Some Int number;
            Cons letter more ↦ in_units number letter (list_to_bytes more)
          };
        False ↦
          match bytes_to_list text {
            Nil ↦ None Int;
            Cons letter more ↦ in_units 1 letter (list_to_bytes more)
          }
      }
  }

fn in_units (number : Int) (letter : UInt8) (ending : Bytes) : Option Int =
  match letter {
    98 ↦
      match ending {
        b"" ↦ Some Int (mul_int number 512);
        _ ↦ None Int
      };
    _ ↦
      match ending {
        b"" ↦ scaled number 1024 letter unit_letters;
        b"iB" ↦ scaled number 1024 letter unit_letters;
        b"B" ↦ scaled number 1000 letter unit_letters;
        _ ↦ None Int
      }
  }

-- The number times the base, once for each unit up to and with the letter's.
fn scaled (number : Int) (base : Int) (letter : UInt8) (units : List Bytes) : Option Int =
  match units {
    Nil ↦ None Int;
    Cons unit larger ↦
      let product : Int =
        mul_int number base
      in
        match has_octet letter (bytes_to_list unit) {
          True ↦ Some Int product;
          False ↦ scaled product base letter larger
        }
  }

fn has_octet (octet : UInt8) (text : List UInt8) : Bool =
  match text {
    Nil ↦ False;
    Cons first rest ↦
      match is_same first octet {
        True ↦ True;
        False ↦ has_octet octet rest
      }
  }

fn is_same (a : UInt8) (b : UInt8) : Bool = eq_int (uint8_to_int a) (uint8_to_int b)

const unit_letters : List Bytes =
  Cons Bytes b"Kk"
  (Cons Bytes b"Mm"
  (Cons Bytes b"G"
  (Cons Bytes b"T"
  (Cons Bytes b"P"
  (Cons Bytes b"E"
  (Cons Bytes b"Z"
  (Cons Bytes b"Y"
  (Cons Bytes b"R"
  (Cons Bytes b"Q"
  (Nil Bytes))))))))))
```

## What to write

The input is a row of *items*. Under `-n` an item is a line, and under `-c` it is
one octet, so both options are one function. `pass` takes a piece of the input
and what is still owed. It gives the octets to write now and what is owed after
them.

- **The first N.** Each octet is written as it comes. The end of an item lowers
  the number that is owed. At 0 nothing is owed, and the reading stops.
- **All but the last N.** An octet that starts a new item shows that the oldest
  of N whole items before it is not among the last N, so that one is written. The
  others are held. At the end of the input the held items are the last ones, and
  they are dropped.

So the tool holds at most N whole items and one that has not ended, and never the
whole input unless N asks for that. The number itself is only compared and
lowered by 1, so a large one costs no more than a small one.

```ken
-- An item is one octet, or a text through the next octet of this value.
data Item = EachOctet | Through UInt8

-- What is owed. AllBut has N, the whole items that are held, and the item that has
-- not ended, its last octet first.
data Owed = Nothing | Everything | First Int | AllBut Int Queue (List UInt8)

-- How many items there are, the older of them oldest first, and the newer ones
-- newest first.
data Queue = MkQueue Int (List (List UInt8)) (List (List UInt8))

data Passed = MkPassed (List UInt8) Owed

fn pass (item : Item) (owed : Owed) (text : List UInt8) : Passed =
  match text {
    Nil ↦ MkPassed (Nil UInt8) owed;
    Cons octet rest ↦ pass_on item (pass_octet item owed octet) rest
  }

-- What follows the octets that are already passed.
fn pass_on (item : Item) (passed : Passed) (rest : List UInt8) : Passed =
  match passed {
    MkPassed written owed ↦
      match written {
        Nil ↦ pass item owed rest;
        Cons _ _ ↦ after written (pass item owed rest)
      }
  }

fn after (written : List UInt8) (passed : Passed) : Passed =
  match passed {
    MkPassed more owed ↦ MkPassed (list_append UInt8 written more) owed
  }

fn pass_octet (item : Item) (owed : Owed) (octet : UInt8) : Passed =
  match owed {
    Nothing ↦ MkPassed (Nil UInt8) Nothing;
    Everything ↦ MkPassed (Cons UInt8 octet (Nil UInt8)) Everything;
    First count ↦
      MkPassed
        (Cons UInt8 octet (Nil UInt8))
        (match ends_item item octet {
          True ↦ first_items (sub_int count 1);
          False ↦ owed
        });
    AllBut count queue current ↦
      match current {
        Cons _ _ ↦ MkPassed (Nil UInt8) (hold (ends_item item octet) octet count queue current);
        Nil ↦
          match without_oldest count queue {
            MkFreed oldest others ↦
              MkPassed oldest (hold (ends_item item octet) octet count others (Nil UInt8))
          }
      }
  }

fn ends_item (item : Item) (octet : UInt8) : Bool =
  match item {
    EachOctet ↦ True;
    Through end ↦ is_same octet end
  }

fn first_items (count : Int) : Owed =
  match leq_int count 0 {
    True ↦ Nothing;
    False ↦ First count
  }

fn all_but_items (count : Int) : Owed =
  match leq_int count 0 {
    True ↦ Everything;
    False ↦ AllBut count (MkQueue 0 (Nil (List UInt8)) (Nil (List UInt8))) (Nil UInt8)
  }

-- The octet joins the current item, and the item the queue if it ends here.
fn hold
      (ends : Bool) (octet : UInt8) (count : Int) (queue : Queue) (current : List UInt8)
    : Owed =
  match ends {
    False ↦ AllBut count queue (Cons UInt8 octet current);
    True ↦
      match queue {
        MkQueue whole older newer ↦
          AllBut
            count
            (MkQueue
              (add_int whole 1)
              older
              (Cons (List UInt8) (turned UInt8 current (Cons UInt8 octet (Nil UInt8))) newer))
            (Nil UInt8)
      }
  }

-- The oldest item of a queue that has N, and the others. Of a shorter queue
-- nothing is taken.
data Freed = MkFreed (List UInt8) Queue

fn without_oldest (count : Int) (queue : Queue) : Freed =
  match queue {
    MkQueue whole older newer ↦
      match leq_int count whole {
        False ↦ MkFreed (Nil UInt8) queue;
        True ↦
          match older {
            Cons oldest later ↦ MkFreed oldest (MkQueue (sub_int whole 1) later newer);
            Nil ↦
              match turned (List UInt8) newer (Nil (List UInt8)) {
                Nil ↦ MkFreed (Nil UInt8) queue;
                Cons oldest later ↦
                  MkFreed oldest (MkQueue (sub_int whole 1) later (Nil (List UInt8)))
              }
          }
      }
  }

-- The items in reverse order, and then the later ones.
fn turned (a : Type) (items : List a) (later : List a) : List a =
  match items {
    Nil ↦ later;
    Cons first rest ↦ turned a rest (Cons a first later)
  }
```

## Where the reads split does not show

`reads_do_not_show` is about any number of reads. Writing chunk by chunk, with
what is owed handed from one to the next, gives the octets that one pass over the
whole input gives. So two ways to split the same input write the same. It holds
for whatever is owed, so for each of the four forms: `first_items` and
`all_but_items` of any N, for lines and for octets.

The proof follows `pass` one octet at a time. It needs nothing about the numbers,
because both sides compare and lower the same ones.

```ken
fn written (passed : Passed) : List UInt8 =
  match passed {
    MkPassed octets _ ↦ octets
  }

fn left (passed : Passed) : Owed =
  match passed {
    MkPassed _ owed ↦ owed
  }

-- What the chunks give in turn.
fn written_by_chunks (item : Item) (owed : Owed) (chunks : List (List UInt8)) : List UInt8 =
  match chunks {
    Nil ↦ Nil UInt8;
    Cons chunk later ↦
      list_append
        UInt8
        (written (pass item owed chunk))
        (written_by_chunks item (left (pass item owed chunk)) later)
  }

fn all_of (chunks : List (List UInt8)) : List UInt8 =
  match chunks {
    Nil ↦ Nil UInt8;
    Cons chunk later ↦ list_append UInt8 chunk (all_of later)
  }

theorem reads_do_not_show
      (item : Item) (chunks : List (List UInt8))
    : (owed : Owed)
      → Equal
        (List UInt8)
        (written_by_chunks item owed chunks)
        (written (pass item owed (all_of chunks))) =
  match chunks {
    Nil ↦ λowed. Proved;
    Cons chunk later ↦
      λowed.
        trans
          (List UInt8)
          (list_append
            UInt8
            (written (pass item owed chunk))
            (written_by_chunks item (left (pass item owed chunk)) later))
          (list_append
            UInt8
            (written (pass item owed chunk))
            (written (pass item (left (pass item owed chunk)) (all_of later))))
          (written (pass item owed (list_append UInt8 chunk (all_of later))))
          (cong
            (List UInt8)
            (List UInt8)
            (written_by_chunks item (left (pass item owed chunk)) later)
            (written (pass item (left (pass item owed chunk)) (all_of later)))
            (list_append UInt8 (written (pass item owed chunk)))
            (reads_do_not_show item later (left (pass item owed chunk))))
          (two_passes item chunk (all_of later) owed)
  }

theorem two_passes
      (item : Item) (a : List UInt8) (b : List UInt8)
    : (owed : Owed)
      → Equal
        (List UInt8)
        (list_append
          UInt8
          (written (pass item owed a))
          (written (pass item (left (pass item owed a)) b)))
        (written (pass item owed (list_append UInt8 a b))) =
  match a {
    Nil ↦ λowed. Refl;
    Cons octet rest ↦
      λowed. after_octet item rest b (two_passes item rest b) (pass_octet item owed octet)
  }

theorem after_octet
      (item : Item)
      (rest : List UInt8)
      (b : List UInt8)
      (later : (owed : Owed)
        → Equal
        (List UInt8)
        (list_append
          UInt8
          (written (pass item owed rest))
          (written (pass item (left (pass item owed rest)) b)))
        (written (pass item owed (list_append UInt8 rest b))))
      (passed : Passed)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (written (pass_on item passed rest))
          (written (pass item (left (pass_on item passed rest)) b)))
        (written (pass_on item passed (list_append UInt8 rest b))) =
  match passed {
    MkPassed octets owed ↦
      match octets {
        Nil ↦ later owed;
        Cons first others ↦
          after_octets
            item
            b
            (Cons UInt8 first others)
            (pass item owed rest)
            (pass item owed (list_append UInt8 rest b))
            (later owed)
      }
  }

theorem after_octets
      (item : Item) (b : List UInt8) (octets : List UInt8) (one : Passed) (both : Passed)
    : Equal
        (List UInt8)
        (list_append UInt8 (written one) (written (pass item (left one) b)))
        (written both)
      → Equal
        (List UInt8)
        (list_append
          UInt8
          (written (after octets one))
          (written (pass item (left (after octets one)) b)))
        (written (after octets both)) =
  match one {
    MkPassed more owed ↦
      match both {
        MkPassed all _ ↦
          λsame.
            trans
              (List UInt8)
              (list_append UInt8 (list_append UInt8 octets more) (written (pass item owed b)))
              (list_append UInt8 octets (list_append UInt8 more (written (pass item owed b))))
              (list_append UInt8 octets all)
              ((proof assoc for list_append) UInt8 octets more (written (pass item owed b)))
              (cong
                (List UInt8)
                (List UInt8)
                (list_append UInt8 more (written (pass item owed b)))
                all
                (list_append UInt8 octets)
                same)
      }
  }
```

Two more facts let the tool do less. Once nothing is owed, no input brings
anything, so the reading can stop. And if everything is owed, `pass` returns its
text, so a chunk is written as it was read.

```ken
theorem nothing_more
      (item : Item) (text : List UInt8)
    : Equal Passed (pass item Nothing text) (MkPassed (Nil UInt8) Nothing) =
  match text {
    Nil ↦ Refl;
    Cons _ rest ↦ nothing_more item rest
  }

theorem everything_passes
      (item : Item) (text : List UInt8)
    : Equal Passed (pass item Everything text) (MkPassed text Everything) =
  match text {
    Nil ↦ Refl;
    Cons octet rest ↦
      cong
        Passed
        Passed
        (pass item Everything rest)
        (MkPassed rest Everything)
        (after (Cons UInt8 octet (Nil UInt8)))
        (everything_passes item rest)
  }

-- What to write of a chunk, and what is owed after it.
data Selected = MkSelected Bytes Owed

fn select (item : Item) (owed : Owed) (chunk : Bytes) : Selected =
  match owed {
    Nothing ↦ MkSelected b"" Nothing;
    Everything ↦ MkSelected chunk Everything;
    First _ ↦ selected (pass item owed (bytes_to_list chunk));
    AllBut _ _ _ ↦ selected (pass item owed (bytes_to_list chunk))
  }

fn selected (passed : Passed) : Selected =
  match passed {
    MkPassed octets owed ↦ MkSelected (list_to_bytes octets) owed
  }
```

## The operands in turn

A file that cannot be opened is reported and has no header. One that opens and
cannot be read, such as a directory, has a header and a message. The run goes on
after both. The first header has no empty line before it.

If nothing is owed from the start, as with `-n 0`, a file is opened and not read.

```ken
-- The item, what is owed at the start of each operand, and whether to write
-- headers.
data Plan = MkPlan Item Owed Bool

-- Whether a header has been written, whether every operand was fine, the record
-- of standard output, and octets of standard input that were read and not used.
data Progress = MkProgress Bool Bool Output Bytes

proc head_settled
      (cap : Cap APartial) (settings : Settings)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings counted amount headers end operands ↦
      let names : List Bytes =
        (match operands {
          Nil ↦ Cons Bytes b"-" (Nil Bytes);
          Cons _ _ ↦ turned Bytes operands (Nil Bytes)
        })
      in
        head_buffered
          cap
          (MkPlan
            (match counted {
              Lines ↦ Through end;
              Octets ↦ EachOctet
            })
            (match amount {
              Leading number ↦ first_items number;
              AllButLast number ↦ all_but_items number
            })
            (match headers {
              Never ↦ False;
              Always ↦ True;
              IfSeveral ↦ is_several names
            }))
          names
  }

fn is_several (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons _ rest ↦
      match rest {
        Nil ↦ False;
        Cons _ _ ↦ True
      }
  }

-- One buffer serves every file.
proc head_buffered
      (cap : Cap APartial) (plan : Plan) (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      APartial
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer.
        as_error
          ExitCode
          (head_each cap plan buffer (MkProgress False True nothing_written b"") names)))
    (λdone.
      match done {
        Err e ↦ complain (resource_reason e);
        Ok bracket ↦
          match bracket_end ExitCode bracket {
            MkEnd code unreleased ↦
              match unreleased {
                Some e ↦ complain (resource_reason e);
                None ↦
                  host_pure
                    APartial
                    ExitCode
                    (match code {
                      None ↦ ExitCode.Failure 1;
                      Some given ↦ given
                    })
              }
          }
      })

proc head_each
      (cap : Cap APartial)
      (plan : Plan)
      (buffer : BufferHandle)
      (progress : Progress)
      (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match names {
    Nil ↦
      match progress {
        MkProgress _ fine output _ ↦ finish fine output
      };
    Cons name rest ↦
      host_bind
        APartial
        Went
        ExitCode
        (head_operand cap plan buffer progress name)
        (λwent.
          match went {
            Halted halt ↦ give_up halt;
            GoneOn next ↦ head_each cap plan buffer next rest
          })
  }

data Went = GoneOn Progress | Halted Halt

proc head_operand
      (cap : Cap APartial)
      (plan : Plan)
      (buffer : BufferHandle)
      (progress : Progress)
      (name : Bytes)
    : HostIO APartial Went
    visits [FS, Console] =
  match name {
    b"-" ↦
      match progress {
        MkProgress headed fine output unused ↦
          head_source
            plan
            (λ_. stdin_chunk)
            b"standard input"
            unused
            (MkProgress headed fine output b"")
      };
    b"" ↦ failed (cannot_open name IOError.NotFound) progress;
    _ ↦
      host_bind
        APartial
        (Result FileError (ResourceBracketResult Went Went))
        Went
        (withResource
          APartial
          Went
          Went
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile. as_error Went (head_file plan name progress (file_chunk file buffer))))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ failed (cannot_open name cause) progress;
            Ok bracket ↦
              match bracket_end Went bracket {
                MkEnd went unreleased ↦
                  match went {
                    Some known ↦ closed name unreleased known;
                    None ↦ closed name unreleased (GoneOn progress)
                  }
              }
          })
  }

-- A file's part of standard input that was not used is kept as it was.
proc head_file
      (plan : Plan) (name : Bytes) (progress : Progress) (source : Source)
    : HostIO APartial Went
    visits [FS, Console] =
  match progress {
    MkProgress headed fine output unused ↦
      host_bind
        APartial
        Went
        Went
        (head_source plan source name b"" progress)
        (λwent.
          host_pure
            APartial
            Went
            (match went {
              Halted halt ↦ Halted halt;
              GoneOn (MkProgress headed1 fine1 output1 _) ↦
                GoneOn (MkProgress headed1 fine1 output1 unused)
            }))
  }

-- Failing to close a file is reported as failing to read it.
proc closed
      (name : Bytes) (unreleased : Option ResourceError) (went : Went)
    : HostIO APartial Went
    visits [Console] =
  match unreleased {
    None ↦ host_pure APartial Went went;
    Some e ↦
      match went {
        Halted halt ↦ host_pure APartial Went (Halted halt);
        GoneOn progress ↦ failed (cannot_read name (resource_reason e)) progress
      }
  }

-- Writes the header and then what is owed of one source. `held` was read before
-- and comes first.
proc head_source
      (plan : Plan) (source : Source) (name : Bytes) (held : Bytes) (progress : Progress)
    : HostIO APartial Went
    visits [FS, Console] =
  match plan {
    MkPlan item owed headers ↦
      match progress {
        MkProgress headed fine output _ ↦
          host_bind
            APartial
            (Result Halt Output)
            Went
            (match headers {
              False ↦ host_pure APartial (Result Halt Output) (Ok Halt Output output);
              True ↦ put (header headed name) output
            })
            (λput_header.
              match put_header {
                Err halt ↦ host_pure APartial Went (Halted halt);
                Ok ready ↦
                  host_bind
                    APartial
                    Copied
                    Went
                    (copy
                      item
                      source
                      endless
                      (MkCopying owed held 0 ready)
                      (λreached. host_pure APartial Copied (too_long reached)))
                    (λcopied.
                      match copied {
                        CopyHalted halt ↦ host_pure APartial Went (Halted halt);
                        MkCopied last unused problem ↦
                          let next : Progress =
                            MkProgress (either headed headers) fine last unused
                          in
                            match problem {
                              None ↦ host_pure APartial Went (GoneOn next);
                              Some why ↦ failed (cannot_read name why) next
                            }
                      })
              })
      }
  }

fn header (headed : Bool) (name : Bytes) : Bytes =
  bytes_concat
    (match headed {
      False ↦ b"";
      True ↦ b"\n"
    })
    (around b"==> " name b" <==\n")

proc failed (problem : Bytes) (progress : Progress) : HostIO APartial Went visits [Console] =
  match progress {
    MkProgress headed _ output unused ↦
      host_bind
        APartial
        (Result IOError Unit)
        Went
        (report problem)
        (λ_.
          host_pure
            APartial
            Went
            (GoneOn (MkProgress headed False (with_message output) unused)))
  }

fn cannot_open (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around b"cannot open " (shell_escape_always_bytes name) b" for reading: ")
    (io_error_text cause)

fn cannot_read (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error reading " (shell_escape_always_bytes name) b": ") why
```

## Reading

A chunk is at most 4096 octets. What `select` gives of it is written before the
next is read, and no read follows the last octet that is owed. So `head -n 1` of
an input that never ends does end.

If the last octet that is owed is not the last of its chunk, the rest of the chunk
is kept, and a second `-` starts with it, as GNU does for a regular file.

`copy` is structural recursion on a closed depth, as in
`Capability.System.IO.readRange`: each level runs the level below it twice, so 54
levels allow `2^54` reads. A `withResource` or `withBuffer` whose release fails
keeps the body's error but not its value, so every body here returns its result
as an error.

```ken
const chunk_capacity : Int = 4096

data Chunk = EndOfInput | Read Bytes | NotRead Bytes

-- Reads the chunk at an offset. Standard input ignores the offset.
const Source : Type = Int → HostIO APartial Chunk

-- What is owed, octets that were read and not used yet, the offset of the next
-- read, and the record of standard output.
data Copying = MkCopying Owed Bytes Int Output

-- The record of standard output, the octets that were read and not used, and why
-- a read failed. Or standard output ended the run.
data Copied = MkCopied Output Bytes (Option Bytes) | CopyHalted Halt

proc copy
      (item : Item)
      (source : Source)
      (depth : Nat)
      (copying : Copying)
      (next : Copying → HostIO APartial Copied)
    : HostIO APartial Copied
    visits [FS, Console] =
  match depth {
    Suc half ↦ copy item source half copying (λreached. copy item source half reached next);
    Zero ↦
      match copying {
        MkCopying owed held offset output ↦
          match owed {
            Nothing ↦ host_pure APartial Copied (MkCopied output held (None Bytes));
            Everything ↦ copy_chunk item source copying next;
            First _ ↦ copy_chunk item source copying next;
            AllBut _ _ _ ↦ copy_chunk item source copying next
          }
      }
  }

proc copy_chunk
      (item : Item)
      (source : Source)
      (copying : Copying)
      (next : Copying → HostIO APartial Copied)
    : HostIO APartial Copied
    visits [FS, Console] =
  match copying {
    MkCopying owed held offset output ↦
      host_bind
        APartial
        Chunk
        Copied
        (match held {
          b"" ↦ source offset;
          _ ↦ host_pure APartial Chunk (Read held)
        })
        (λobserved.
          match observed {
            EndOfInput ↦ host_pure APartial Copied (MkCopied output b"" (None Bytes));
            NotRead why ↦ host_pure APartial Copied (MkCopied output b"" (Some Bytes why));
            Read chunk ↦
              match select item owed chunk {
                MkSelected text still ↦
                  host_bind
                    APartial
                    (Result Halt Output)
                    Copied
                    (put text output)
                    (λsent.
                      match sent {
                        Err halt ↦ host_pure APartial Copied (CopyHalted halt);
                        Ok last ↦
                          next
                            (MkCopying
                              still
                              (unused_part still chunk (bytes_length text))
                              (add_int offset (bytes_length chunk))
                              last)
                      })
              }
          })
  }

-- When nothing more is owed, what was written is the start of the chunk.
fn unused_part (still : Owed) (chunk : Bytes) (used : Int) : Bytes =
  match still {
    Nothing ↦
      match bytes_slice chunk used (sub_int (bytes_length chunk) used) {
        None ↦ b"";
        Some rest ↦ rest
      };
    Everything ↦ b"";
    First _ ↦ b"";
    AllBut _ _ _ ↦ b""
  }

fn too_long (reached : Copying) : Copied =
  match reached {
    MkCopying _ held _ output ↦ MkCopied output held (Some Bytes b"File too large")
  }

const endless : Nat = mul six (Suc (Suc (Suc six)))

const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))

proc stdin_chunk : HostIO APartial Chunk visits [Console] =
  host_bind
    APartial
    (Result IOError ReadResult)
    Chunk
    (host_console
      APartial
      (Result IOError ReadResult)
      (read ConsoleStream.Stdin chunk_capacity))
    (λobserved.
      host_pure
        APartial
        Chunk
        (match observed {
          Err cause ↦ NotRead (io_error_text cause);
          Ok ReadResult.Eof ↦ EndOfInput;
          Ok (ReadResult.Chunk octets) ↦ Read octets
        }))

proc file_chunk
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO APartial Chunk
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError ReadProgress)
    Chunk
    (readAt APartial file offset buffer (MkBufferWindow 0 chunk_capacity))
    (λobserved.
      match observed {
        Err e ↦ host_pure APartial Chunk (NotRead (resource_reason e));
        Ok ReadProgress.ReadEof ↦ host_pure APartial Chunk EndOfInput;
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            APartial
            (Result ResourceError Bytes)
            Chunk
            (freeze APartial buffer span)
            (λfrozen.
              host_pure
                APartial
                Chunk
                (match frozen {
                  Err e ↦ NotRead (resource_reason e);
                  Ok octets ↦ Read octets
                }))
      })

-- The value a body returned, and the error of a failed release.
data End r = MkEnd (Option r) (Option ResourceError)

fn bracket_end (r : Type) (bracket : ResourceBracketResult r r) : End r =
  match bracket {
    ResourceBracketOk value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketBodyError value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketReleaseError e ↦ MkEnd r (None r) (Some ResourceError e);
    ResourceBracketBodyAndReleaseError value e ↦ MkEnd r (Some r value) (Some ResourceError e)
  }

proc as_error
      (r : Type) (action : HostIO APartial r)
    : HostIO APartial (ResourceBodyResult r r)
    visits [FS, Console] =
  host_bind
    APartial
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure APartial (ResourceBodyResult r r) (ResourceBodyErr r r value))
```

## Output and messages

Text that standard output refuses is recorded as in
`Capability.System.ErrorText`, and the run goes on. The end of the run reports
the loss as `head: write error`, with the reason unless a message came after the
last lost text.

GNU collects its output in 4096 octets. When more than that is lost at once, it
says `head: error writing 'standard output'` and ends the run there. So the
record also counts the octets since the last message. If the reader of a pipe has
gone, the run ends at once and nothing is printed.

```ken
-- The octets written since the last message, and what was lost.
data Output = MkOutput Int LostOutput

const nothing_written : Output = MkOutput 0 NoneLost

-- Why standard output ends the run.
data Halt = ReaderGone | Refused IOError

proc put
      (text : Bytes) (output : Output)
    : HostIO APartial (Result Halt Output)
    visits [Console] =
  match text {
    b"" ↦ host_pure APartial (Result Halt Output) (Ok Halt Output output);
    _ ↦
      host_bind
        APartial
        (Result IOError Unit)
        (Result Halt Output)
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λsent.
          host_pure
            APartial
            (Result Halt Output)
            (match output {
              MkOutput before lost ↦
                recorded (add_int before (bytes_length text)) sent (after_write sent lost)
            }))
  }

fn recorded
      (total : Int) (sent : Result IOError Unit) (lost : LostOutput)
    : Result Halt Output =
  match sent {
    Ok _ ↦ Ok Halt Output (MkOutput total lost);
    Err cause ↦
      match is_broken_pipe cause {
        True ↦ Err Halt Output ReaderGone;
        False ↦
          match leq_int 4096 total {
            True ↦ Err Halt Output (Refused cause);
            False ↦ Ok Halt Output (MkOutput total lost)
          }
      }
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno 32
  }

fn with_message (output : Output) : Output =
  match output {
    MkOutput _ lost ↦ MkOutput 0 (after_message lost)
  }

proc finish (fine : Bool) (output : Output) : HostIO APartial ExitCode visits [Console] =
  match output {
    MkOutput _ lost ↦
      match write_error_text lost {
        Some problem ↦ complain problem;
        None ↦
          host_pure
            APartial
            ExitCode
            (match fine {
              True ↦ ExitCode.Success;
              False ↦ ExitCode.Failure 1
            })
      }
  }

proc give_up (halt : Halt) : HostIO APartial ExitCode visits [Console] =
  match halt {
    ReaderGone ↦ host_pure APartial ExitCode (ExitCode.Failure 1);
    Refused cause ↦
      complain (bytes_concat b"error writing 'standard output': " (io_error_text cause))
  }

proc finish_early (ending : Ending) : HostIO APartial ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        APartial
        (Result Halt Output)
        ExitCode
        (put text nothing_written)
        (λsent.
          match sent {
            Err halt ↦ give_up halt;
            Ok output ↦ finish True output
          })
  }

-- Writes `head: ` and the message to stderr.
proc report (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"head: " message b"\n"))

-- Reports the message and exits with 1, whether or not it could be written.
proc complain (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)

fn either (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ True;
    False ↦ b
  }
```

## Exit codes

- **0:** What is owed of every operand was written, or `--help` or `--version`
  was printed.
- **1:** An option was refused, an operand could not be opened or read, or
  standard output refused a write.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last have test rows:

- **What is left on standard input.** `(head -n 1; cat) < f` prints only the
  first line if `f` has up to 8192 octets. GNU sets a regular file back to the end
  of what it used, so there the second command goes on at line 2. Ken has no
  operation for that, and the host takes up to 8192 octets at a time from standard
  input. Within one run nothing is lost: `head -n 1 - -` prints two lines.
- **`head -n N - -` of a pipe** prints the next lines under the second header. GNU
  drops the rest of what it read last, so how much is missing depends on how the
  pipe was filled.
- **Exactly 4096 octets that are lost at once** are reported at once. GNU does
  that too when they are the text of one operand and nothing came before. When
  they include a header or a second operand, it says `write error` at the end.
- **`--help` and `--version`** print this tool's own text.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with
  `Capability denied`. GNU follows them.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **A named pipe** prints `error reading 'p': Illegal seek`, because a file is read
  at an offset. GNU reads it. Standard input may be a pipe.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Sizes out of reach.** After `2^54` reads the tool prints `File too large` and
  exits 1. No file is that long, since a full read has 4096 octets. A pipe can
  give one octet at a time, and then a read takes 0.09 s, so the end is more than
  50 million years away. That is why this one has no row.

## Time and memory

One run each with a debug build of `ken`, on a busy machine, of lines of up to 102
octets. The time is processor time, and about 12 s of each run is checking the
program. Every output equalled GNU's.

| Run | Input | Time | Peak memory |
|---|---|---|---|
| `-n 1` | 256 KiB | 13 s | 81 MiB |
| `-n -0` | 64 KiB | 16 s | 81 MiB |
| `-n 99999999999999999999999` | 64 KiB | 38 s | 87 MiB |
| `-c 65536` | 64 KiB | 38 s | 87 MiB |
| `-c 99999999999999999999999` | 64 KiB | 38 s | 87 MiB |
| `-n -2` | 64 KiB | 47 s | 81 MiB |
| `-n -2` | 256 KiB | 152 s | 81 MiB |
| `-n -99999` | 64 KiB | 43 s | 110 MiB |
| `-c -2` | 64 KiB | 67 s | 86 MiB |
| `-c -99999` | 64 KiB | 53 s | 195 MiB |

The time does not depend on N, and the memory only on what is held. `-n -99999`
holds the whole input here, because N asks for that. An octet that is held costs
about 0.5 ms and one that is written at once 0.4 ms. That is the interpreter's
cost for a list cell and a few calls.

## Authoring findings

- **`Data.Text.Lines` serves `-n N` only.** `head_step` ends a line at an LF, so it
  cannot serve `-z`, and its count is a `Nat`, which would have to be built from
  the digits of N. For all but the last N there is `front_records`, which is
  private and looks at the whole input. So `pass` is written here, for four forms
  and any end of a line.
- **No arithmetic on `Int` can be proved.** The catalog has the order laws of
  `Int` and none for `add_int` or `sub_int`. A tool that writes a whole chunk when
  N is larger than its length is faster, and could not be proved to write the same.
  That is why `-c N` also goes through the chunk one octet at a time.
- **The native build.** `ken native-build` was stopped after 25 minutes, with no
  program and no diagnostic, as with `examples/wc`. The cause is not known. The
  tool runs in the interpreter and makes no native claim.
- **A name of the host's.** A pure function of this file that was called `release`
  was refused with `false purity or effect escape`: the effect check took it for
  the host's operation of that name. Nothing said that the name was in use.
- **`Data.Collections.Derived.reverse` is quadratic.** It appends each item at the
  end. `turned` takes one step for each item.
- **Copied code.** The option loop follows `examples/wc`, the numbers and the
  chunks `examples/split`. No catalog package holds an option parser, a loop over
  standard input or a lookup in an environment.
