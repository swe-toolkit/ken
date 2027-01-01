# `dd`: copy a file in blocks

`dd [OPERAND]...` copies a file in blocks and can convert it on the way, as GNU
`dd` 9.7 does with `LC_ALL=C`. It reads and writes at the places that the
operands name, and says at the end how many blocks went in and out. Without `if`
it reads standard input, and without `of` it writes standard output. Run it from
the directory that holds the files:

```sh
ken run examples/dd/dd.ken.md -- [OPERAND]...
```

| Operand | Effect |
|---|---|
| `if=FILE`, `of=FILE` | read from FILE, write to FILE |
| `ibs=N`, `obs=N` | read, and write, N octets at a time; 512 without it |
| `bs=N` | both, and write each block as it was read |
| `count=N` | copy only N input blocks |
| `skip=N`, `iseek=N` | leave out N input blocks at the start |
| `seek=N`, `oseek=N` | leave out N output blocks at the start |
| `cbs=N` | the length of a record for `block` and `unblock` |
| `conv=CONV[,CONV]...` | convert, or treat the files in another way |
| `iflag=FLAG[,FLAG]...` | `fullblock`, `count_bytes`, `skip_bytes` |
| `oflag=FLAG[,FLAG]...` | `append`, `seek_bytes` |
| `status=LEVEL` | `noxfer` leaves out the last line, `none` all but errors |
| `--help`, `--version` | print this tool's text and exit |

| CONV | Effect |
|---|---|
| `lcase`, `ucase` | change letters to small, or to large ones |
| `swab` | swap every two octets |
| `block` | make each line a record of `cbs` octets, filled up with spaces |
| `unblock` | make each record of `cbs` octets a line without spaces at its end |
| `sync` | fill up every short input block with NUL, or with spaces for the two above |
| `notrunc` | do not cut the output file |
| `nocreat`, `excl` | the output file must exist, or must not |
| `sparse` | pass over output blocks that hold only NUL |
| `fsync`, `fdatasync` | wait until the output file is on the disk |

N is a number, with a unit after it if wanted: `c` is 1, `w` 2, `b` 512, `kB`
1000, `K` 1024, and so on for `M`, `G`, `T`, `P` and `E`. Factors are joined
with `x`, as in `2x512`. With a `B` in it, as in `count=100B`, the N of `count`,
`skip` and `seek` counts octets.

Without a conversion, what is written is what was read. That is [proved
here](#joining-reads-into-blocks), for every size of a block.

## Contents

1. [The entry point](#the-entry-point)
2. [Operands](#operands)
3. [Numbers](#numbers)
4. [What is refused](#what-is-refused)
5. [Joining reads into blocks](#joining-reads-into-blocks)
6. [Conversions](#conversions)
7. [Opening the files](#opening-the-files)
8. [Reading a block](#reading-a-block)
9. [Writing a block](#writing-a-block)
10. [The copy](#the-copy)
11. [The closing lines](#the-closing-lines)
12. [Messages](#messages)
13. [Exit codes](#exit-codes)
14. [Divergences from GNU](#divergences-from-gnu)
15. [Time and memory](#time-and-memory)
16. [Authoring findings](#authoring-findings)

## The entry point

All operands are read before any file is touched. An operand that is refused
leaves every file as it was and makes none.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (append_file, file_metadata)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_fs, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, thaw, transfer_count_int)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readAt,
    readFileChunk,
    readNextUpTo,
    readStdinUpTo,
    repeat_turns,
    setLength,
    spanBytes,
    sync,
    writeAt,
    writeNext)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resourceMetadata,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Capability.Time.Monotonic (monotonic_now)

import Core.Classes.LawfulClasses
  (DecEq_instance_UInt8, bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (contains, list_append, list_concat, map)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind, metadata_size)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_operand_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match sort_arguments
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            (Nil Bytes)
            argv {
            Refused problem ↦ complain problem;
            OwnText text ↦ print_text text;
            Operands operands ↦
              match read_operands (MkRead (Nil Bytes) (Nil Setting)) operands {
                BadOperand warnings problem ↦
                  host_bind
                    FullAccess
                    (Result IOError Unit)
                    ExitCode
                    (report_each warnings)
                    (λ_. complain problem);
                GoodOperands warnings settings ↦
                  host_bind
                    FullAccess
                    (Result IOError Unit)
                    ExitCode
                    (report_each warnings)
                    (λ_.
                      match refusal settings {
                        Some problem ↦ complain problem;
                        None ↦ open_files cap settings
                      })
              }
          }
      }
  }
```

## Operands

Options may stand between the operands, until `--`. If `POSIXLY_CORRECT` is in
the environment, the first operand ends them.

```ken
data Sorted = Refused Bytes | OwnText Bytes | Operands (List Bytes)

-- `found` has the operands so far, newest first.
fn sort_arguments (posix : Bool) (found : List Bytes) (argv : List Bytes) : Sorted =
  match argv {
    Nil ↦ Operands (turned Bytes found argv);
    Cons first rest ↦
      match option_of first {
        NoOption ↦
          match posix {
            True ↦ Operands argv;
            False ↦ sort_arguments posix (Cons Bytes first found) rest
          };
        OptionsEnd ↦ Operands (turned Bytes found rest);
        BadOption problem ↦ Refused (with_hint problem);
        PrintText text ↦ OwnText text
      }
  }

data OptionRead = NoOption | OptionsEnd | BadOption Bytes | PrintText Bytes

fn option_of (argument : Bytes) : OptionRead =
  match bytes_to_list argument {
    Nil ↦ NoOption;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ NoOption;
            Cons second name ↦
              match second {
                45 ↦ long_option argument name;
                _ ↦ BadOption (around b"invalid option -- '" (one_octet second) b"'")
              }
          };
        _ ↦ NoOption
      }
  }

fn long_option (argument : Bytes) (name : List UInt8) : OptionRead =
  match name {
    Nil ↦ OptionsEnd;
    Cons _ _ ↦
      match split_at 61 name {
        MkSplit before after_it ↦
          match is_start_of before b"help" {
            True ↦ text_option b"--help" help_text after_it;
            False ↦
              match is_start_of before b"version" {
                True ↦ text_option b"--version" b"dd (Ken examples)\n" after_it;
                False ↦ BadOption (around b"unrecognized option '" argument b"'")
              }
          }
      }
  }

fn text_option (name : Bytes) (text : Bytes) (value : Option Bytes) : OptionRead =
  match value {
    None ↦ PrintText text;
    Some _ ↦ BadOption (around b"option '" name b"' doesn't allow an argument")
  }

fn is_start_of (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

-- The text before the first such octet, and the text after it, if there is one.
data Split = MkSplit Bytes (Option Bytes)

fn split_at (mark : UInt8) (text : List UInt8) : Split = split_run mark (Nil UInt8) text

fn split_run (mark : UInt8) (run : List UInt8) (text : List UInt8) : Split =
  match text {
    Nil ↦ MkSplit (list_to_bytes (turned UInt8 run text)) (None Bytes);
    Cons octet rest ↦
      match is_same octet mark {
        True ↦
          MkSplit
            (list_to_bytes (turned UInt8 run (Nil UInt8)))
            (Some Bytes (list_to_bytes rest));
        False ↦ split_run mark (Cons UInt8 octet run) rest
      }
  }

fn is_same (a : UInt8) (b : UInt8) : Bool = eq_int (uint8_to_int a) (uint8_to_int b)

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))
```

An operand is a name, `=` and a value. Each one becomes settings in a list, the
newest first, so the last operand of a name counts. `conv` and the flags add up.

```ken
data Size = Ibs | Obs | Bs | Cbs

-- The operands that count blocks.
data Place = CountOf | SkipOf | SeekOf

data Switch =
  LowerCase
  | UpperCase
  | Swap
  | Block
  | Unblock
  | FillUp
  | KeepLength
  | MustExist
  | MustNotExist
  | Sparse
  | ToDisk
  | FullBlock
  | CountOctets
  | SkipOctets
  | SeekOctets
  | Append

data Status = AllLines | NoTransferLine | ErrorsOnly

data Setting =
  InputFile Bytes
  | OutputFile Bytes
  | SizeIs Size Int
  | PlaceIs Place Int Bool
  | On Switch
  | StatusIs Status
  | Unsupported Bytes

-- The warnings so far, in their order, and the settings, newest first.
data Read = MkRead (List Bytes) (List Setting)

data OperandsRead = BadOperand (List Bytes) Bytes | GoodOperands (List Bytes) (List Setting)

fn read_operands (read : Read) (operands : List Bytes) : OperandsRead =
  match read {
    MkRead warnings settings ↦
      match operands {
        Nil ↦ GoodOperands warnings settings;
        Cons operand rest ↦
          match read_operand operand {
            MkOutcome more problem found ↦
              let all_warnings : List Bytes =
                list_append Bytes warnings more
              in
                match problem {
                  Some why ↦ BadOperand all_warnings why;
                  None ↦
                    read_operands
                      (MkRead all_warnings (list_append Setting found settings))
                      rest
                }
          }
      }
  }

-- The warnings, the message if the operand is refused, and the settings, newest first.
data Outcome = MkOutcome (List Bytes) (Option Bytes) (List Setting)

fn found_one (setting : Setting) : Outcome =
  MkOutcome (Nil Bytes) (None Bytes) (Cons Setting setting (Nil Setting))

fn found_none (problem : Bytes) : Outcome =
  MkOutcome (Nil Bytes) (Some Bytes problem) (Nil Setting)

fn read_operand (operand : Bytes) : Outcome =
  match split_at 61 (bytes_to_list operand) {
    MkSplit name given ↦
      match given {
        None ↦ unknown_operand operand;
        Some value ↦
          match name {
            b"if" ↦ found_one (InputFile value);
            b"of" ↦ found_one (OutputFile value);
            b"ibs" ↦ size_operand Ibs value;
            b"obs" ↦ size_operand Obs value;
            b"bs" ↦ size_operand Bs value;
            b"cbs" ↦ size_operand Cbs value;
            b"count" ↦ place_operand CountOf value;
            b"skip" ↦ place_operand SkipOf value;
            b"iseek" ↦ place_operand SkipOf value;
            b"seek" ↦ place_operand SeekOf value;
            b"oseek" ↦ place_operand SeekOf value;
            b"conv" ↦ words_operand b"conv" b"conversion" conversions value;
            b"iflag" ↦ words_operand b"iflag" b"input flag" input_flags value;
            b"oflag" ↦ words_operand b"oflag" b"output flag" output_flags value;
            b"status" ↦ status_operand value;
            _ ↦ unknown_operand operand
          }
      }
  }

fn unknown_operand (operand : Bytes) : Outcome =
  found_none
    (with_hint (bytes_concat b"unrecognized operand " (shell_escape_always_bytes operand)))

fn status_operand (value : Bytes) : Outcome =
  match value {
    b"none" ↦ found_one (StatusIs ErrorsOnly);
    b"noxfer" ↦ found_one (StatusIs NoTransferLine);
    b"progress" ↦ found_one (Unsupported b"status=progress");
    _ ↦
      found_none
        (with_hint (bytes_concat b"invalid status level: " (quote_operand_bytes value)))
  }

-- What a word after `conv=`, `iflag=` or `oflag=` switches on. None is a word that GNU
-- takes and this tool does not.
data Word = MkWord Bytes (Option Switch)

const conversions : List Word =
  Cons Word (word b"lcase" LowerCase)
  (Cons Word (word b"ucase" UpperCase)
  (Cons Word (word b"swab" Swap)
  (Cons Word (word b"block" Block)
  (Cons Word (word b"unblock" Unblock)
  (Cons Word (word b"sync" FillUp)
  (Cons Word (word b"notrunc" KeepLength)
  (Cons Word (word b"nocreat" MustExist)
  (Cons Word (word b"excl" MustNotExist)
  (Cons Word (word b"sparse" Sparse)
  (Cons Word (word b"fsync" ToDisk)
  (Cons Word (word b"fdatasync" ToDisk)
  (Cons Word (no_word b"ascii")
  (Cons Word (no_word b"ebcdic")
  (Cons Word (no_word b"ibm")
  (Cons Word (no_word b"noerror")
  (Nil Word))))))))))))))))

const input_flags : List Word =
  Cons Word (word b"fullblock" FullBlock)
  (Cons Word (word b"count_bytes" CountOctets)
  (Cons Word (word b"skip_bytes" SkipOctets)
  (Cons Word (no_word b"append")
  (Cons Word (no_word b"seek_bytes")
  other_flags))))

const output_flags : List Word =
  Cons Word (word b"append" Append)
  (Cons Word (word b"seek_bytes" SeekOctets)
  (Cons Word (no_word b"count_bytes")
  (Cons Word (no_word b"skip_bytes")
  other_flags)))

const other_flags : List Word =
  Cons Word (no_word b"direct")
  (Cons Word (no_word b"directory")
  (Cons Word (no_word b"dsync")
  (Cons Word (no_word b"noatime")
  (Cons Word (no_word b"nocache")
  (Cons Word (no_word b"noctty")
  (Cons Word (no_word b"nofollow")
  (Cons Word (no_word b"nonblock")
  (Cons Word (no_word b"sync")
  (Nil Word)))))))))

fn word (name : Bytes) (switch : Switch) : Word = MkWord name (Some Switch switch)

fn no_word (name : Bytes) : Word = MkWord name (None Switch)

fn words_operand
      (operand : Bytes) (what : Bytes) (known : List Word) (value : Bytes)
    : Outcome =
  read_words operand what known (Nil Setting) (words_of 44 (Nil UInt8) (bytes_to_list value))

fn read_words
      (operand : Bytes)
      (what : Bytes)
      (known : List Word)
      (found : List Setting)
      (words : List Bytes)
    : Outcome =
  match words {
    Nil ↦ MkOutcome (Nil Bytes) (None Bytes) found;
    Cons name rest ↦
      match setting_of (around operand b"=" name) name known {
        None ↦
          found_none
            (with_hint
              (bytes_concat (around b"invalid " what b": ") (quote_operand_bytes name)));
        Some setting ↦ read_words operand what known (Cons Setting setting found) rest
      }
  }

fn setting_of (operand : Bytes) (name : Bytes) (known : List Word) : Option Setting =
  match known {
    Nil ↦ None Setting;
    Cons (MkWord text switch) rest ↦
      match bytes_deceq_eq text name {
        False ↦ setting_of operand name rest;
        True ↦
          Some
            Setting
            (match switch {
              Some to_do ↦ On to_do;
              None ↦ Unsupported operand
            })
      }
  }

-- The words between the marks. There is always one, which can be empty.
fn words_of (mark : UInt8) (run : List UInt8) (text : List UInt8) : List Bytes =
  match text {
    Nil ↦ Cons Bytes (list_to_bytes (turned UInt8 run text)) (Nil Bytes);
    Cons octet rest ↦
      match is_same octet mark {
        True ↦
          Cons
            Bytes
            (list_to_bytes (turned UInt8 run (Nil UInt8)))
            (words_of mark (Nil UInt8) rest);
        False ↦ words_of mark (Cons UInt8 octet run) rest
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: dd [OPERAND]...\n"
    (Cons Bytes b"Copy a file in blocks and convert it on the way.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  if=FILE, of=FILE       read from FILE, write to FILE\n"
    (Cons Bytes b"  ibs=N, obs=N           octets in a block that is read, or written; 512\n"
    (Cons Bytes b"  bs=N                   both; each block is written as it was read\n"
    (Cons Bytes b"  count=N                copy only N input blocks\n"
    (Cons Bytes b"  skip=N, iseek=N        leave out N input blocks\n"
    (Cons Bytes b"  seek=N, oseek=N        leave out N output blocks\n"
    (Cons Bytes b"  cbs=N                  length of a record for block and unblock\n"
    (Cons Bytes b"  conv=CONV[,CONV]...    lcase, ucase, swab, block, unblock, sync, notrunc,\n"
    (Cons Bytes b"                         nocreat, excl, sparse, fsync, fdatasync\n"
    (Cons Bytes b"  iflag=FLAG[,FLAG]...   fullblock, count_bytes, skip_bytes\n"
    (Cons Bytes b"  oflag=FLAG[,FLAG]...   append, seek_bytes\n"
    (Cons Bytes b"  status=LEVEL           noxfer: no last line; none: errors only\n"
    (Cons Bytes b"      --help             print this text\n"
    (Cons Bytes b"      --version          print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"N may end in c (1), w (2), b (512), kB (1000), K (1024), MB, M, and so on for\n"
    (Cons Bytes b"G T P E, and be a product as in 2x512. With a B in it, count, skip and seek\n"
    (Cons Bytes b"are in octets.\n"
    (Nil Bytes))))))))))))))))))))))
```

## Numbers

A number is one factor or several with `x` between them. A factor is decimal
digits with a unit after them, and a unit alone counts once. As in GNU, blanks
and one `+` may come before the digits, and `0x` gives a warning, since it is a
factor of 0 and no hexadecimal number.

Numbers are `Int`, which has no largest value. So the limit of 2^63 - 1 is asked
for at the end, and a factor of 0 makes any number 0.

```ken
-- Not a number; a number that is too large; or the number.
data Number = NoNumber | TooLarge | IsNumber Int

fn size_operand (size : Size) (value : Bytes) : Outcome =
  match number_of value {
    MkParsed warnings number ↦
      match in_range (smallest size) (largest size) number {
        IsNumber count ↦
          MkOutcome warnings (None Bytes) (Cons Setting (SizeIs size count) (Nil Setting));
        NoNumber ↦ bad_number warnings value b"";
        TooLarge ↦ bad_number warnings value too_large
      }
  }

fn smallest (size : Size) : Int = 1

fn largest (size : Size) : Int =
  match size {
    Ibs ↦ sub_int largest_offset 1;
    Obs ↦ sub_int largest_offset 1;
    Bs ↦ sub_int largest_offset 1;
    Cbs ↦ largest_offset
  }

fn place_operand (place : Place) (value : Bytes) : Outcome =
  match number_of value {
    MkParsed warnings number ↦
      match in_range 0 largest_offset number {
        IsNumber count ↦
          MkOutcome
            warnings
            (None Bytes)
            (Cons
              Setting
              (PlaceIs
                place
                count
                (contains UInt8 DecEq_instance_UInt8 66 (bytes_to_list value)))
              (Nil Setting));
        NoNumber ↦ bad_number warnings value b"";
        TooLarge ↦ bad_number warnings value too_large
      }
  }

fn bad_number (warnings : List Bytes) (value : Bytes) (why : Bytes) : Outcome =
  MkOutcome
    warnings
    (Some
      Bytes
      (bytes_concat (bytes_concat b"invalid number: " (shell_escape_always_bytes value)) why))
    (Nil Setting)

const too_large : Bytes = b": Value too large for defined data type"

-- 2^63 - 1.
const largest_offset : Int = 9223372036854775807

fn in_range (low : Int) (high : Int) (number : Number) : Number =
  match number {
    NoNumber ↦ number;
    TooLarge ↦ number;
    IsNumber count ↦
      match leq_int count high {
        False ↦ TooLarge;
        True ↦
          match leq_int low count {
            False ↦ NoNumber;
            True ↦ number
          }
      }
  }

data Parsed = MkParsed (List Bytes) Number

fn number_of (text : Bytes) : Parsed =
  product (Nil Bytes) 1 (words_of 120 (Nil UInt8) (bytes_to_list text))

fn product (warnings : List Bytes) (so_far : Int) (factors : List Bytes) : Parsed =
  match factors {
    Nil ↦ MkParsed warnings (IsNumber so_far);
    Cons factor rest ↦
      match factor_of factor {
        NoFactor ↦ MkParsed (Nil Bytes) NoNumber;
        LastFactor number ↦ MkParsed warnings (IsNumber (mul_int so_far number));
        IsFactor number ↦
          product
            (list_append Bytes warnings (zero_warning factor rest))
            (mul_int so_far number)
            rest
      }
  }

-- One for a `0` before an `x`.
fn zero_warning (factor : Bytes) (rest : List Bytes) : List Bytes =
  match rest {
    Nil ↦ Nil Bytes;
    Cons _ _ ↦
      match factor {
        b"0" ↦
          Cons
            Bytes
            b"warning: '0x' is a zero multiplier; use '00x' if that is intended"
            (Nil Bytes);
        _ ↦ Nil Bytes
      }
  }

-- A factor with a wrong ending is no factor. But if it is too large before that ending, it
-- is the last one, and GNU does not look at the rest.
data Factor = NoFactor | LastFactor Int | IsFactor Int

fn factor_of (text : Bytes) : Factor =
  match read_number (bytes_to_list text) {
    MkDigits started number rest ↦
      match started {
        True ↦
          match rest {
            Nil ↦ IsFactor number;
            Cons letter more ↦ in_units number letter more
          };
        False ↦
          match bytes_to_list text {
            Nil ↦ NoFactor;
            Cons letter more ↦
              match is_same letter 66 {
                True ↦ NoFactor;
                False ↦ in_units 1 letter more
              }
          }
      }
  }

fn wrong_ending (number : Int) : Factor =
  match leq_int number largest_offset {
    True ↦ NoFactor;
    False ↦ LastFactor number
  }

-- Whether there was a digit, the number, and what follows it.
data Digits = MkDigits Bool Int (List UInt8)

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
  bool_and (leq_int 48 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 57)

fn in_units (number : Int) (letter : UInt8) (ending : List UInt8) : Factor =
  match letter {
    66 ↦ and_nothing_more ending number;
    98 ↦ and_a_b ending (mul_int number 512);
    99 ↦ and_a_b ending number;
    119 ↦ and_a_b ending (mul_int number 2);
    _ ↦ scaled number letter ending
  }

fn and_nothing_more (ending : List UInt8) (number : Int) : Factor =
  match ending {
    Nil ↦ IsFactor number;
    Cons _ _ ↦ wrong_ending number
  }

fn and_a_b (ending : List UInt8) (number : Int) : Factor =
  match ending {
    Nil ↦ IsFactor number;
    Cons first rest ↦
      match is_same first 66 {
        True ↦ and_nothing_more rest number;
        False ↦ wrong_ending number
      }
  }

fn scaled (number : Int) (letter : UInt8) (ending : List UInt8) : Factor =
  match power_of Zero letter unit_letters {
    None ↦ wrong_ending number;
    Some power ↦
      match ending {
        Nil ↦ IsFactor (mul_int number (power_int 1024 power));
        Cons first rest ↦
          match first {
            66 ↦ and_nothing_more rest (mul_int number (power_int 1000 power));
            68 ↦ and_nothing_more rest (mul_int number (power_int 1000 power));
            _ ↦
              let large : Int =
                mul_int number (power_int 1024 power)
              in
                match list_to_bytes ending {
                  b"iB" ↦ IsFactor large;
                  _ ↦ wrong_ending large
                }
          }
      }
  }

fn power_int (base : Int) (power : Nat) : Int =
  match power {
    Zero ↦ 1;
    Suc fewer ↦ mul_int base (power_int base fewer)
  }

-- `K` is 1, `M` is 2, and so on.
fn power_of (before : Nat) (letter : UInt8) (units : List Bytes) : Option Nat =
  match units {
    Nil ↦ None Nat;
    Cons unit larger ↦
      match contains UInt8 DecEq_instance_UInt8 letter (bytes_to_list unit) {
        True ↦ Some Nat (Suc before);
        False ↦ power_of (Suc before) letter larger
      }
  }

const unit_letters : List Bytes =
  Cons Bytes b"Kk"
  (Cons Bytes b"M"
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

## What is refused

Some conversions exclude each other. Some words are GNU's and not this tool's.
And some operands need a file name:

- **`seek` and `fsync` need `of`.** The host has no way to move in standard
  output, or to wait for the disk there.
- **A large block of standard input** needs `iflag=fullblock` in some cases. The
  host reads at most 65,536 octets of standard input at once, and cannot say
  whether it is a file or a pipe. GNU's one read gives a whole block of a file,
  but only what is there of a pipe. So with a larger `ibs` the tool does not
  know where a block would end. That changes what is written with `count`,
  `skip`, `conv=sync` and `conv=sparse`. In a plain copy it changes only the
  numbers of blocks at the end. `RT-CONSOLE-STANDARD-INPUT-METADATA` would lift
  this.

A block of more than 1 GiB is refused, unless `count=0`.

```ken
fn refusal (settings : List Setting) : Option Bytes =
  first_that_holds
    (Cons
      Refusal
      (MkRefusal
        (bool_and (has LowerCase settings) (has UpperCase settings))
        b"cannot combine lcase and ucase")
    (Cons
      Refusal
      (MkRefusal
        (bool_and (has MustExist settings) (has MustNotExist settings))
        b"cannot combine excl and nocreat")
    (Cons
      Refusal
      (MkRefusal
        (bool_and (has Block settings) (has Unblock settings))
        b"cannot combine block and unblock")
    (Cons
      Refusal
      (match unsupported (None Bytes) settings {
        None ↦ MkRefusal False b"";
        Some operand ↦ MkRefusal True (bytes_concat operand b" is not supported")
      })
    (Cons
      Refusal
      (MkRefusal
        (bool_and (bool_not (has_output settings)) (seeks settings))
        b"seek needs of=FILE")
    (Cons
      Refusal
      (MkRefusal
        (bool_and (bool_not (has_output settings)) (has ToDisk settings))
        b"conv=fsync and conv=fdatasync need of=FILE")
    (Cons
      Refusal
      (MkRefusal
        (is_too_large_a_block settings)
        b"a block of more than 1073741824 bytes is not supported")
    (Cons
      Refusal
      (MkRefusal
        (has_unknown_block_ends settings)
        b"ibs above 65536 on standard input needs iflag=fullblock with count, skip, conv=sync or conv=sparse")
    (Nil Refusal)))))))))

data Refusal = MkRefusal Bool Bytes

fn first_that_holds (refusals : List Refusal) : Option Bytes =
  match refusals {
    Nil ↦ None Bytes;
    Cons (MkRefusal holds problem) rest ↦
      match holds {
        True ↦ Some Bytes problem;
        False ↦ first_that_holds rest
      }
  }

-- The first in the order of the operands, which is the last of the list.
fn unsupported (found : Option Bytes) (settings : List Setting) : Option Bytes =
  match settings {
    Nil ↦ found;
    Cons setting rest ↦
      match setting {
        Unsupported operand ↦ unsupported (Some Bytes operand) rest;
        InputFile _ ↦ unsupported found rest;
        OutputFile _ ↦ unsupported found rest;
        SizeIs _ _ ↦ unsupported found rest;
        PlaceIs _ _ _ ↦ unsupported found rest;
        On _ ↦ unsupported found rest;
        StatusIs _ ↦ unsupported found rest
      }
  }

fn seeks (settings : List Setting) : Bool =
  match place_of SeekOf settings {
    None ↦ False;
    Some (MkAmount number _) ↦ bool_not (eq_int number 0)
  }

const largest_block : Int = 1073741824

fn is_too_large_a_block (settings : List Setting) : Bool =
  bool_and
    (bool_not (copies_nothing settings))
    (bool_or
      (bool_not (leq_int (input_size settings) largest_block))
      (bool_or
        (bool_not (leq_int (output_size settings) largest_block))
        (bool_and
          (has Block settings)
          (bool_not (leq_int (size_or 0 Cbs settings) largest_block)))))

fn copies_nothing (settings : List Setting) : Bool =
  match place_of CountOf settings {
    None ↦ False;
    Some (MkAmount number _) ↦ eq_int number 0
  }

const console_limit : Int = 65536

fn has_unknown_block_ends (settings : List Setting) : Bool =
  bool_and
    (bool_and
      (bool_not (is_some Bytes (input_name settings)))
      (bool_and
        (bool_not (leq_int (input_size settings) console_limit))
        (bool_not (has FullBlock settings))))
    (bool_or
      (bool_or (is_some Amount (place_of CountOf settings)) (skips settings))
      (bool_or (has FillUp settings) (has Sparse settings)))

fn skips (settings : List Setting) : Bool =
  match place_of SkipOf settings {
    None ↦ False;
    Some (MkAmount number _) ↦ bool_not (eq_int number 0)
  }
```

The settings answer these questions, each by the newest one that fits:

```ken
fn has (switch : Switch) (settings : List Setting) : Bool =
  match settings {
    Nil ↦ False;
    Cons setting rest ↦
      match setting {
        On other ↦
          match eq_int (switch_number switch) (switch_number other) {
            True ↦ True;
            False ↦ has switch rest
          };
        InputFile _ ↦ has switch rest;
        OutputFile _ ↦ has switch rest;
        SizeIs _ _ ↦ has switch rest;
        PlaceIs _ _ _ ↦ has switch rest;
        StatusIs _ ↦ has switch rest;
        Unsupported _ ↦ has switch rest
      }
  }

fn switch_number (switch : Switch) : Int =
  match switch {
    LowerCase ↦ 1;
    UpperCase ↦ 2;
    Swap ↦ 3;
    Block ↦ 4;
    Unblock ↦ 5;
    FillUp ↦ 6;
    KeepLength ↦ 7;
    MustExist ↦ 8;
    MustNotExist ↦ 9;
    Sparse ↦ 10;
    ToDisk ↦ 11;
    FullBlock ↦ 12;
    CountOctets ↦ 13;
    SkipOctets ↦ 14;
    SeekOctets ↦ 15;
    Append ↦ 16
  }

fn input_name (settings : List Setting) : Option Bytes =
  match settings {
    Nil ↦ None Bytes;
    Cons setting rest ↦
      match setting {
        InputFile name ↦ Some Bytes name;
        OutputFile _ ↦ input_name rest;
        SizeIs _ _ ↦ input_name rest;
        PlaceIs _ _ _ ↦ input_name rest;
        On _ ↦ input_name rest;
        StatusIs _ ↦ input_name rest;
        Unsupported _ ↦ input_name rest
      }
  }

fn output_name (settings : List Setting) : Option Bytes =
  match settings {
    Nil ↦ None Bytes;
    Cons setting rest ↦
      match setting {
        OutputFile name ↦ Some Bytes name;
        InputFile _ ↦ output_name rest;
        SizeIs _ _ ↦ output_name rest;
        PlaceIs _ _ _ ↦ output_name rest;
        On _ ↦ output_name rest;
        StatusIs _ ↦ output_name rest;
        Unsupported _ ↦ output_name rest
      }
  }

fn has_output (settings : List Setting) : Bool = is_some Bytes (output_name settings)

fn status_of (settings : List Setting) : Status =
  match settings {
    Nil ↦ AllLines;
    Cons setting rest ↦
      match setting {
        StatusIs status ↦ status;
        InputFile _ ↦ status_of rest;
        OutputFile _ ↦ status_of rest;
        SizeIs _ _ ↦ status_of rest;
        PlaceIs _ _ _ ↦ status_of rest;
        On _ ↦ status_of rest;
        Unsupported _ ↦ status_of rest
      }
  }

fn size_or (otherwise : Int) (size : Size) (settings : List Setting) : Int =
  match settings {
    Nil ↦ otherwise;
    Cons setting rest ↦
      match setting {
        SizeIs other number ↦
          match eq_int (size_number size) (size_number other) {
            True ↦ number;
            False ↦ size_or otherwise size rest
          };
        InputFile _ ↦ size_or otherwise size rest;
        OutputFile _ ↦ size_or otherwise size rest;
        PlaceIs _ _ _ ↦ size_or otherwise size rest;
        On _ ↦ size_or otherwise size rest;
        StatusIs _ ↦ size_or otherwise size rest;
        Unsupported _ ↦ size_or otherwise size rest
      }
  }

fn size_number (size : Size) : Int =
  match size {
    Ibs ↦ 1;
    Obs ↦ 2;
    Bs ↦ 3;
    Cbs ↦ 4
  }

-- `bs` counts, also if `ibs` or `obs` comes after it.
fn input_size (settings : List Setting) : Int = size_or (size_or 512 Ibs settings) Bs settings

fn output_size (settings : List Setting) : Int = size_or (size_or 512 Obs settings) Bs settings

-- A number, and whether it counts octets.
data Amount = MkAmount Int Bool

fn place_of (place : Place) (settings : List Setting) : Option Amount =
  match settings {
    Nil ↦ None Amount;
    Cons setting rest ↦
      match setting {
        PlaceIs other number octets ↦
          match eq_int (place_number place) (place_number other) {
            True ↦ Some Amount (MkAmount number octets);
            False ↦ place_of place rest
          };
        InputFile _ ↦ place_of place rest;
        OutputFile _ ↦ place_of place rest;
        SizeIs _ _ ↦ place_of place rest;
        On _ ↦ place_of place rest;
        StatusIs _ ↦ place_of place rest;
        Unsupported _ ↦ place_of place rest
      }
  }

fn place_number (place : Place) : Int =
  match place {
    CountOf ↦ 1;
    SkipOf ↦ 2;
    SeekOf ↦ 3
  }

-- Whole blocks and the octets after them.
data Extent = MkExtent Int Int

fn extent_of (size : Int) (in_octets : Bool) (amount : Option Amount) : Option Extent =
  match amount {
    None ↦ None Extent;
    Some (MkAmount number octets) ↦
      Some
        Extent
        (match bool_or octets in_octets {
          True ↦ MkExtent (div_int number size) (mod_int number size);
          False ↦ MkExtent number 0
        })
  }

fn octets_in (size : Int) (extent : Option Extent) : Int =
  match extent {
    None ↦ 0;
    Some (MkExtent blocks octets) ↦ add_int (mul_int blocks size) octets
  }
```

## Joining reads into blocks

`dd` reads pieces and writes blocks of `obs` octets. `feed` takes one piece. It
gives the blocks that the piece fills, and what waits for the next one. While a
block fills, its pieces are only kept, so nothing is copied twice. A piece that
ends just where the block ends is joined with them at once.

A piece that goes past the end of a block is cut octet by octet, which is slow.
Only a piece from standard input, or one that a conversion made, can do that.
For a file the tool asks for no more than the block still needs.

```ken
-- The pieces that wait for a block to fill, the newest first, and how many octets the
-- block still needs.
data Held = MkHeld (List Bytes) Int

-- The blocks that are full, in their order, and what waits now.
data Fed = MkFed (List Bytes) Held

fn feed (size : Int) (held : Held) (piece : Bytes) : Fed =
  match held {
    MkHeld pieces left ↦
      feed_as
        (leq_int left (bytes_length piece))
        (eq_int left (bytes_length piece))
        size
        pieces
        left
        piece
  }

fn feed_as
      (fills : Bool)
      (fits : Bool)
      (size : Int)
      (pieces : List Bytes)
      (left : Int)
      (piece : Bytes)
    : Fed =
  match fills {
    False ↦
      MkFed (Nil Bytes) (MkHeld (Cons Bytes piece pieces) (sub_int left (bytes_length piece)));
    True ↦
      match fits {
        True ↦
          MkFed
            (Cons Bytes (block_of (Cons Bytes piece pieces)) (Nil Bytes))
            (MkHeld (Nil Bytes) size);
        False ↦ cut size (Nil Bytes) pieces left (Nil UInt8) (bytes_to_list piece)
      }
  }

fn block_of (pieces : List Bytes) : Bytes = bytes_join (turned Bytes pieces (Nil Bytes))

fn turned (a : Type) (items : List a) (later : List a) : List a =
  match items {
    Nil ↦ later;
    Cons first rest ↦ turned a rest (Cons a first later)
  }

-- `full` has the blocks so far and `run` the octets since the last piece, both newest
-- first.
fn cut
      (size : Int)
      (full : List Bytes)
      (pieces : List Bytes)
      (left : Int)
      (run : List UInt8)
      (text : List UInt8)
    : Fed =
  match text {
    Nil ↦ MkFed (turned Bytes full (Nil Bytes)) (MkHeld (with_run run pieces) left);
    Cons octet rest ↦
      cut_octet (leq_int left 1) size full pieces left (Cons UInt8 octet run) rest
  }

fn cut_octet
      (is_last : Bool)
      (size : Int)
      (full : List Bytes)
      (pieces : List Bytes)
      (left : Int)
      (run : List UInt8)
      (rest : List UInt8)
    : Fed =
  match is_last {
    True ↦
      cut
        size
        (Cons Bytes (block_of (with_run run pieces)) full)
        (Nil Bytes)
        size
        (Nil UInt8)
        rest;
    False ↦ cut size full pieces (sub_int left 1) run rest
  }

fn with_run (run : List UInt8) (pieces : List Bytes) : List Bytes =
  Cons Bytes (list_to_bytes (turned UInt8 run (Nil UInt8))) pieces

-- What is written for these pieces, one after another, and at the end of the input.
fn written (size : Int) (held : Held) (pieces : List Bytes) : List Bytes =
  match pieces {
    Nil ↦ Cons Bytes (last_block held) (Nil Bytes);
    Cons piece rest ↦ written_after size (feed size held piece) rest
  }

fn written_after (size : Int) (fed : Fed) (rest : List Bytes) : List Bytes =
  match fed {
    MkFed blocks held ↦ list_append Bytes blocks (written size held rest)
  }

fn last_block (held : Held) : Bytes =
  match held {
    MkHeld pieces _ ↦ block_of pieces
  }
```

**Without a conversion, the octets that are written are the octets that were
read.** That is `nothing_is_lost`. It holds for every size of a block and for
every row of pieces, so also for every `ibs` and for reads that come back short.
The tool calls `feed` for each piece that it reads, writes the blocks that it
gives, and writes `last_block` at the end. With `bs` and no conversion there is
even less to it: each piece is written as it is.

```ken
theorem nothing_is_lost
      (size : Int) (pieces : List Bytes)
    : Equal
        (List UInt8)
        (octets_of (written size (MkHeld (Nil Bytes) size) pieces))
        (octets_of pieces) =
  written_keeps size pieces (MkHeld (Nil Bytes) size)

fn octets_of (parts : List Bytes) : List UInt8 =
  match parts {
    Nil ↦ Nil UInt8;
    Cons first more ↦ list_append UInt8 (bytes_to_list first) (octets_of more)
  }

fn held_octets (held : Held) : List UInt8 =
  match held {
    MkHeld pieces _ ↦ octets_of (turned Bytes pieces (Nil Bytes))
  }

fn fed_octets (fed : Fed) : List UInt8 =
  match fed {
    MkFed blocks held ↦ list_append UInt8 (octets_of blocks) (held_octets held)
  }

theorem written_keeps
      (size : Int) (pieces : List Bytes)
    : (held : Held)
      → Equal
        (List UInt8)
        (octets_of (written size held pieces))
        (list_append UInt8 (held_octets held) (octets_of pieces)) =
  match pieces {
    Nil ↦
      λheld.
        match held {
          MkHeld waiting left ↦
            cong
              (List UInt8)
              (List UInt8)
              (bytes_to_list (block_of waiting))
              (octets_of (turned Bytes waiting (Nil Bytes)))
              (λtext. list_append UInt8 text (Nil UInt8))
              (block_octets waiting)
        };
    Cons piece rest ↦
      λheld.
        trans
          (List UInt8)
          (octets_of (written_after size (feed size held piece) rest))
          (list_append UInt8 (fed_octets (feed size held piece)) (octets_of rest))
          (list_append
            UInt8
            (held_octets held)
            (list_append UInt8 (bytes_to_list piece) (octets_of rest)))
          (after_keeps size rest (written_keeps size rest) (feed size held piece))
          (trans
            (List UInt8)
            (list_append UInt8 (fed_octets (feed size held piece)) (octets_of rest))
            (list_append
              UInt8
              (list_append UInt8 (held_octets held) (bytes_to_list piece))
              (octets_of rest))
            (list_append
              UInt8
              (held_octets held)
              (list_append UInt8 (bytes_to_list piece) (octets_of rest)))
            (cong
              (List UInt8)
              (List UInt8)
              (fed_octets (feed size held piece))
              (list_append UInt8 (held_octets held) (bytes_to_list piece))
              (λtext. list_append UInt8 text (octets_of rest))
              (feed_keeps size held piece))
            (list_append::assoc
              UInt8
              (held_octets held)
              (bytes_to_list piece)
              (octets_of rest)))
  }

theorem after_keeps
      (size : Int)
      (rest : List Bytes)
      (later : (held : Held)
        → Equal
        (List UInt8)
        (octets_of (written size held rest))
        (list_append UInt8 (held_octets held) (octets_of rest)))
      (fed : Fed)
    : Equal
        (List UInt8)
        (octets_of (written_after size fed rest))
        (list_append UInt8 (fed_octets fed) (octets_of rest)) =
  match fed {
    MkFed blocks held ↦
      trans
        (List UInt8)
        (octets_of (list_append Bytes blocks (written size held rest)))
        (list_append UInt8 (octets_of blocks) (octets_of (written size held rest)))
        (list_append
          UInt8
          (list_append UInt8 (octets_of blocks) (held_octets held))
          (octets_of rest))
        (octets_append blocks (written size held rest))
        (trans
          (List UInt8)
          (list_append UInt8 (octets_of blocks) (octets_of (written size held rest)))
          (list_append
            UInt8
            (octets_of blocks)
            (list_append UInt8 (held_octets held) (octets_of rest)))
          (list_append
            UInt8
            (list_append UInt8 (octets_of blocks) (held_octets held))
            (octets_of rest))
          (cong
            (List UInt8)
            (List UInt8)
            (octets_of (written size held rest))
            (list_append UInt8 (held_octets held) (octets_of rest))
            (list_append UInt8 (octets_of blocks))
            (later held))
          (sym
            (List UInt8)
            (list_append
              UInt8
              (list_append UInt8 (octets_of blocks) (held_octets held))
              (octets_of rest))
            (list_append
              UInt8
              (octets_of blocks)
              (list_append UInt8 (held_octets held) (octets_of rest)))
            (list_append::assoc UInt8 (octets_of blocks) (held_octets held) (octets_of rest))))
  }

theorem feed_keeps
      (size : Int) (held : Held) (piece : Bytes)
    : Equal
        (List UInt8)
        (fed_octets (feed size held piece))
        (list_append UInt8 (held_octets held) (bytes_to_list piece)) =
  match held {
    MkHeld pieces left ↦
      feed_as_keeps
        (leq_int left (bytes_length piece))
        (eq_int left (bytes_length piece))
        size
        pieces
        left
        piece
  }

theorem feed_as_keeps
      (fills : Bool)
      (fits : Bool)
      (size : Int)
      (pieces : List Bytes)
      (left : Int)
      (piece : Bytes)
    : Equal
        (List UInt8)
        (fed_octets (feed_as fills fits size pieces left piece))
        (list_append
          UInt8
          (octets_of (turned Bytes pieces (Nil Bytes)))
          (bytes_to_list piece)) =
  match fills {
    False ↦ one_more_octets piece pieces;
    True ↦
      match fits {
        True ↦
          trans
            (List UInt8)
            (list_append
              UInt8
              (list_append
                UInt8
                (bytes_to_list (block_of (Cons Bytes piece pieces)))
                (Nil UInt8))
              (Nil UInt8))
            (bytes_to_list (block_of (Cons Bytes piece pieces)))
            (list_append
              UInt8
              (octets_of (turned Bytes pieces (Nil Bytes)))
              (bytes_to_list piece))
            (nothing_twice (bytes_to_list (block_of (Cons Bytes piece pieces))))
            (trans
              (List UInt8)
              (bytes_to_list (block_of (Cons Bytes piece pieces)))
              (octets_of (turned Bytes (Cons Bytes piece pieces) (Nil Bytes)))
              (list_append
                UInt8
                (octets_of (turned Bytes pieces (Nil Bytes)))
                (bytes_to_list piece))
              (block_octets (Cons Bytes piece pieces))
              (one_more_octets piece pieces));
        False ↦ cut_keeps size (bytes_to_list piece) (Nil Bytes) pieces left (Nil UInt8)
      }
  }

theorem nothing_twice
      (text : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (list_append UInt8 text (Nil UInt8)) (Nil UInt8))
        text =
  trans
    (List UInt8)
    (list_append UInt8 (list_append UInt8 text (Nil UInt8)) (Nil UInt8))
    (list_append UInt8 text (Nil UInt8))
    text
    (list_append::right_unit UInt8 (list_append UInt8 text (Nil UInt8)))
    (list_append::right_unit UInt8 text)
```

The cut keeps the octets as well, in the order: the full blocks, the pieces that
waited, the run, and the rest of the text.

```ken
fn in_four
      (full : List Bytes) (pieces : List Bytes) (run : List UInt8) (text : List UInt8)
    : List UInt8 =
  list_append
    UInt8
    (octets_of (turned Bytes full (Nil Bytes)))
    (list_append
      UInt8
      (octets_of (turned Bytes pieces (Nil Bytes)))
      (list_append UInt8 (turned UInt8 run (Nil UInt8)) text))

theorem cut_keeps
      (size : Int) (text : List UInt8)
    : (full : List Bytes)
      → (pieces : List Bytes)
      → (left : Int)
      → (run : List UInt8)
      → Equal
        (List UInt8)
        (fed_octets (cut size full pieces left run text))
        (in_four full pieces run text) =
  match text {
    Nil ↦
      λfull pieces left run.
        cong
          (List UInt8)
          (List UInt8)
          (octets_of (turned Bytes (with_run run pieces) (Nil Bytes)))
          (list_append
            UInt8
            (octets_of (turned Bytes pieces (Nil Bytes)))
            (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Nil UInt8)))
          (list_append UInt8 (octets_of (turned Bytes full (Nil Bytes))))
          (trans
            (List UInt8)
            (octets_of (turned Bytes (with_run run pieces) (Nil Bytes)))
            (list_append
              UInt8
              (octets_of (turned Bytes pieces (Nil Bytes)))
              (turned UInt8 run (Nil UInt8)))
            (list_append
              UInt8
              (octets_of (turned Bytes pieces (Nil Bytes)))
              (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Nil UInt8)))
            (run_octets run pieces)
            (cong
              (List UInt8)
              (List UInt8)
              (turned UInt8 run (Nil UInt8))
              (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Nil UInt8))
              (list_append UInt8 (octets_of (turned Bytes pieces (Nil Bytes))))
              (sym
                (List UInt8)
                (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Nil UInt8))
                (turned UInt8 run (Nil UInt8))
                (list_append::right_unit UInt8 (turned UInt8 run (Nil UInt8))))));
    Cons octet rest ↦
      λfull pieces left run.
        trans
          (List UInt8)
          (fed_octets
            (cut_octet (leq_int left 1) size full pieces left (Cons UInt8 octet run) rest))
          (in_four full pieces (Cons UInt8 octet run) rest)
          (in_four full pieces run (Cons UInt8 octet rest))
          (cut_octet_keeps
            (leq_int left 1)
            size
            rest
            (cut_keeps size rest)
            full
            pieces
            left
            (Cons UInt8 octet run))
          (cong
            (List UInt8)
            (List UInt8)
            (list_append UInt8 (turned UInt8 (Cons UInt8 octet run) (Nil UInt8)) rest)
            (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Cons UInt8 octet rest))
            (λlast.
              list_append
                UInt8
                (octets_of (turned Bytes full (Nil Bytes)))
                (list_append UInt8 (octets_of (turned Bytes pieces (Nil Bytes))) last))
            (one_octet_over octet run rest))
  }

theorem cut_octet_keeps
      (is_last : Bool)
      (size : Int)
      (rest : List UInt8)
      (later : (full : List Bytes)
        → (pieces : List Bytes)
        → (left : Int)
        → (run : List UInt8)
        → Equal
        (List UInt8)
        (fed_octets (cut size full pieces left run rest))
        (in_four full pieces run rest))
      (full : List Bytes)
      (pieces : List Bytes)
      (left : Int)
      (run : List UInt8)
    : Equal
        (List UInt8)
        (fed_octets (cut_octet is_last size full pieces left run rest))
        (in_four full pieces run rest) =
  match is_last {
    False ↦ later full pieces (sub_int left 1) run;
    True ↦
      let
        block : Bytes = block_of (with_run run pieces);
        done : List UInt8 = octets_of (turned Bytes full (Nil Bytes));
        waiting : List UInt8 = octets_of (turned Bytes pieces (Nil Bytes));
        last : List UInt8 = turned UInt8 run (Nil UInt8)
      in
        trans
          (List UInt8)
          (fed_octets (cut size (Cons Bytes block full) (Nil Bytes) size (Nil UInt8) rest))
          (list_append
            UInt8
            (octets_of (turned Bytes (Cons Bytes block full) (Nil Bytes)))
            rest)
          (list_append UInt8 done (list_append UInt8 waiting (list_append UInt8 last rest)))
          (later (Cons Bytes block full) (Nil Bytes) size (Nil UInt8))
          (trans
            (List UInt8)
            (list_append
              UInt8
              (octets_of (turned Bytes (Cons Bytes block full) (Nil Bytes)))
              rest)
            (list_append UInt8 (list_append UInt8 done (list_append UInt8 waiting last)) rest)
            (list_append UInt8 done (list_append UInt8 waiting (list_append UInt8 last rest)))
            (cong
              (List UInt8)
              (List UInt8)
              (octets_of (turned Bytes (Cons Bytes block full) (Nil Bytes)))
              (list_append UInt8 done (list_append UInt8 waiting last))
              (λtext. list_append UInt8 text rest)
              (trans
                (List UInt8)
                (octets_of (turned Bytes (Cons Bytes block full) (Nil Bytes)))
                (list_append UInt8 done (bytes_to_list block))
                (list_append UInt8 done (list_append UInt8 waiting last))
                (one_more_octets block full)
                (cong
                  (List UInt8)
                  (List UInt8)
                  (bytes_to_list block)
                  (list_append UInt8 waiting last)
                  (list_append UInt8 done)
                  (trans
                    (List UInt8)
                    (bytes_to_list block)
                    (octets_of (turned Bytes (with_run run pieces) (Nil Bytes)))
                    (list_append UInt8 waiting last)
                    (block_octets (with_run run pieces))
                    (run_octets run pieces)))))
            (three_and_rest done waiting last rest))
  }

theorem three_and_rest
      (a : List UInt8) (b : List UInt8) (c : List UInt8) (rest : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (list_append UInt8 a (list_append UInt8 b c)) rest)
        (list_append UInt8 a (list_append UInt8 b (list_append UInt8 c rest))) =
  trans
    (List UInt8)
    (list_append UInt8 (list_append UInt8 a (list_append UInt8 b c)) rest)
    (list_append UInt8 a (list_append UInt8 (list_append UInt8 b c) rest))
    (list_append UInt8 a (list_append UInt8 b (list_append UInt8 c rest)))
    (list_append::assoc UInt8 a (list_append UInt8 b c) rest)
    (cong
      (List UInt8)
      (List UInt8)
      (list_append UInt8 (list_append UInt8 b c) rest)
      (list_append UInt8 b (list_append UInt8 c rest))
      (list_append UInt8 a)
      (list_append::assoc UInt8 b c rest))

-- What the run adds to the pieces.
theorem run_octets
      (run : List UInt8) (pieces : List Bytes)
    : Equal
        (List UInt8)
        (octets_of (turned Bytes (with_run run pieces) (Nil Bytes)))
        (list_append
          UInt8
          (octets_of (turned Bytes pieces (Nil Bytes)))
          (turned UInt8 run (Nil UInt8))) =
  trans
    (List UInt8)
    (octets_of (turned Bytes (with_run run pieces) (Nil Bytes)))
    (list_append
      UInt8
      (octets_of (turned Bytes pieces (Nil Bytes)))
      (bytes_to_list (list_to_bytes (turned UInt8 run (Nil UInt8)))))
    (list_append
      UInt8
      (octets_of (turned Bytes pieces (Nil Bytes)))
      (turned UInt8 run (Nil UInt8)))
    (one_more_octets (list_to_bytes (turned UInt8 run (Nil UInt8))) pieces)
    (cong
      (List UInt8)
      (List UInt8)
      (bytes_to_list (list_to_bytes (turned UInt8 run (Nil UInt8))))
      (turned UInt8 run (Nil UInt8))
      (list_append UInt8 (octets_of (turned Bytes pieces (Nil Bytes))))
      (list_bytes_roundtrip (turned UInt8 run (Nil UInt8))))

theorem one_octet_over
      (octet : UInt8) (run : List UInt8) (rest : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (turned UInt8 (Cons UInt8 octet run) (Nil UInt8)) rest)
        (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Cons UInt8 octet rest)) =
  trans
    (List UInt8)
    (list_append UInt8 (turned UInt8 run (Cons UInt8 octet (Nil UInt8))) rest)
    (list_append
      UInt8
      (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Cons UInt8 octet (Nil UInt8)))
      rest)
    (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Cons UInt8 octet rest))
    (cong
      (List UInt8)
      (List UInt8)
      (turned UInt8 run (Cons UInt8 octet (Nil UInt8)))
      (list_append UInt8 (turned UInt8 run (Nil UInt8)) (Cons UInt8 octet (Nil UInt8)))
      (λtext. list_append UInt8 text rest)
      (turned_onto UInt8 run (Cons UInt8 octet (Nil UInt8))))
    (list_append::assoc
      UInt8
      (turned UInt8 run (Nil UInt8))
      (Cons UInt8 octet (Nil UInt8))
      rest)

theorem one_more_octets
      (piece : Bytes) (pieces : List Bytes)
    : Equal
        (List UInt8)
        (octets_of (turned Bytes (Cons Bytes piece pieces) (Nil Bytes)))
        (list_append
          UInt8
          (octets_of (turned Bytes pieces (Nil Bytes)))
          (bytes_to_list piece)) =
  trans
    (List UInt8)
    (octets_of (turned Bytes pieces (Cons Bytes piece (Nil Bytes))))
    (octets_of
      (list_append Bytes (turned Bytes pieces (Nil Bytes)) (Cons Bytes piece (Nil Bytes))))
    (list_append UInt8 (octets_of (turned Bytes pieces (Nil Bytes))) (bytes_to_list piece))
    (cong
      (List Bytes)
      (List UInt8)
      (turned Bytes pieces (Cons Bytes piece (Nil Bytes)))
      (list_append Bytes (turned Bytes pieces (Nil Bytes)) (Cons Bytes piece (Nil Bytes)))
      octets_of
      (turned_onto Bytes pieces (Cons Bytes piece (Nil Bytes))))
    (trans
      (List UInt8)
      (octets_of
        (list_append Bytes (turned Bytes pieces (Nil Bytes)) (Cons Bytes piece (Nil Bytes))))
      (list_append
        UInt8
        (octets_of (turned Bytes pieces (Nil Bytes)))
        (list_append UInt8 (bytes_to_list piece) (Nil UInt8)))
      (list_append UInt8 (octets_of (turned Bytes pieces (Nil Bytes))) (bytes_to_list piece))
      (octets_append (turned Bytes pieces (Nil Bytes)) (Cons Bytes piece (Nil Bytes)))
      (cong
        (List UInt8)
        (List UInt8)
        (list_append UInt8 (bytes_to_list piece) (Nil UInt8))
        (bytes_to_list piece)
        (list_append UInt8 (octets_of (turned Bytes pieces (Nil Bytes))))
        (list_append::right_unit UInt8 (bytes_to_list piece))))

theorem turned_onto
      (a : Type) (items : List a)
    : (later : List a)
      → Equal (List a) (turned a items later) (list_append a (turned a items (Nil a)) later) =
  match items {
    Nil ↦ λlater. Refl;
    Cons first rest ↦
      λlater.
        trans
          (List a)
          (turned a rest (Cons a first later))
          (list_append a (turned a rest (Nil a)) (Cons a first later))
          (list_append a (turned a rest (Cons a first (Nil a))) later)
          (turned_onto a rest (Cons a first later))
          (trans
            (List a)
            (list_append a (turned a rest (Nil a)) (Cons a first later))
            (list_append a (list_append a (turned a rest (Nil a)) (Cons a first (Nil a))) later)
            (list_append a (turned a rest (Cons a first (Nil a))) later)
            (sym
              (List a)
              (list_append
                a
                (list_append a (turned a rest (Nil a)) (Cons a first (Nil a)))
                later)
              (list_append a (turned a rest (Nil a)) (Cons a first later))
              (list_append::assoc a (turned a rest (Nil a)) (Cons a first (Nil a)) later))
            (cong
              (List a)
              (List a)
              (list_append a (turned a rest (Nil a)) (Cons a first (Nil a)))
              (turned a rest (Cons a first (Nil a)))
              (λtext. list_append a text later)
              (sym
                (List a)
                (turned a rest (Cons a first (Nil a)))
                (list_append a (turned a rest (Nil a)) (Cons a first (Nil a)))
                (turned_onto a rest (Cons a first (Nil a))))))
  }

theorem octets_append
      (first : List Bytes) (later : List Bytes)
    : Equal
        (List UInt8)
        (octets_of (list_append Bytes first later))
        (list_append UInt8 (octets_of first) (octets_of later)) =
  match first {
    Nil ↦ Refl;
    Cons part more ↦
      trans
        (List UInt8)
        (list_append UInt8 (bytes_to_list part) (octets_of (list_append Bytes more later)))
        (list_append
          UInt8
          (bytes_to_list part)
          (list_append UInt8 (octets_of more) (octets_of later)))
        (list_append
          UInt8
          (list_append UInt8 (bytes_to_list part) (octets_of more))
          (octets_of later))
        (cong
          (List UInt8)
          (List UInt8)
          (octets_of (list_append Bytes more later))
          (list_append UInt8 (octets_of more) (octets_of later))
          (list_append UInt8 (bytes_to_list part))
          (octets_append more later))
        (sym
          (List UInt8)
          (list_append
            UInt8
            (list_append UInt8 (bytes_to_list part) (octets_of more))
            (octets_of later))
          (list_append
            UInt8
            (bytes_to_list part)
            (list_append UInt8 (octets_of more) (octets_of later)))
          (list_append::assoc UInt8 (bytes_to_list part) (octets_of more) (octets_of later)))
  }

theorem block_octets
      (pieces : List Bytes)
    : Equal
        (List UInt8)
        (bytes_to_list (block_of pieces))
        (octets_of (turned Bytes pieces (Nil Bytes))) =
  joined_octets (turned Bytes pieces (Nil Bytes))

theorem joined_octets
      (parts : List Bytes)
    : Equal (List UInt8) (bytes_to_list (bytes_join parts)) (octets_of parts) =
  trans
    (List UInt8)
    (bytes_to_list (bytes_join parts))
    (list_concat UInt8 (map Bytes (List UInt8) bytes_to_list parts))
    (octets_of parts)
    (bytes_join::octets parts)
    (same_octets parts)

theorem same_octets
      (parts : List Bytes)
    : Equal
        (List UInt8)
        (list_concat UInt8 (map Bytes (List UInt8) bytes_to_list parts))
        (octets_of parts) =
  match parts {
    Nil ↦ Proved;
    Cons first more ↦
      cong
        (List UInt8)
        (List UInt8)
        (list_concat UInt8 (map Bytes (List UInt8) bytes_to_list more))
        (octets_of more)
        (list_append UInt8 (bytes_to_list first))
        (same_octets more)
  }
```

## Conversions

A conversion takes the octets one by one, so where a read ends does not show.
`swab` comes first, then the case, then `block` or `unblock`. Without `cbs`, the
last two do nothing, but the reads are still joined into blocks.

- **`swab`** keeps an octet until the next one comes, also over the end of a
  block. The last one of an odd number stays as it is.
- **`block`** counts the octets of a line. At its end it adds spaces up to
  `cbs`. What goes beyond `cbs` is dropped, and the line is counted as
  truncated.
- **`unblock`** ends a line after every `cbs` octets. Spaces are held back until
  another octet comes, and dropped at the end of the record.

```ken
data LetterCase = AnyCase | SmallCase | LargeCase

data Records = NoRecords | FromLines Int | ToLines Int

data Convert = MkConvert Bool LetterCase Records

fn convert_of (settings : List Setting) : Convert =
  let length : Int =
    size_or 0 Cbs settings
  in
    MkConvert
      (has Swap settings)
      (match has LowerCase settings {
        True ↦ SmallCase;
        False ↦
          match has UpperCase settings {
            True ↦ LargeCase;
            False ↦ AnyCase
          }
      })
      (match eq_int length 0 {
        True ↦ NoRecords;
        False ↦
          match has Block settings {
            True ↦ FromLines length;
            False ↦
              match has Unblock settings {
                True ↦ ToLines length;
                False ↦ NoRecords
              }
          }
      })

-- Whether any octet can change.
fn converts (convert : Convert) : Bool =
  match convert {
    MkConvert swap letters records ↦
      bool_or
        swap
        (bool_or
          (match letters {
            AnyCase ↦ False;
            SmallCase ↦ True;
            LargeCase ↦ True
          })
          (match records {
            NoRecords ↦ False;
            FromLines _ ↦ True;
            ToLines _ ↦ True
          }))
  }

-- The octet that waits for its pair, the octets in this record so far, the spaces that are
-- held back, and how many lines were truncated.
data Carry = MkCarry (Option UInt8) Int Int Int

const no_carry : Carry = MkCarry (None UInt8) 0 0 0

-- What came out: the parts and then the last octets, both newest first.
data Made = MkMade (List Bytes) (List UInt8)

data Converted = MkConverted Made Carry

-- Converts a piece. The parts come out in their order.
fn converted (convert : Convert) (carry : Carry) (piece : Bytes) : Converted =
  each_octet convert (bytes_to_list piece) (MkConverted (MkMade (Nil Bytes) (Nil UInt8)) carry)

fn each_octet (convert : Convert) (text : List UInt8) (so_far : Converted) : Converted =
  match text {
    Nil ↦ so_far;
    Cons octet rest ↦ each_octet convert rest (paired convert octet so_far)
  }

fn paired (convert : Convert) (octet : UInt8) (so_far : Converted) : Converted =
  match convert {
    MkConvert swap letters records ↦
      match swap {
        False ↦ recorded records (in_case letters octet) so_far;
        True ↦
          match so_far {
            MkConverted made (MkCarry waiting column spaces truncated) ↦
              match waiting {
                None ↦ MkConverted made (MkCarry (Some UInt8 octet) column spaces truncated);
                Some first ↦
                  recorded
                    records
                    (in_case letters first)
                    (recorded
                      records
                      (in_case letters octet)
                      (MkConverted made (MkCarry (None UInt8) column spaces truncated)))
              }
          }
      }
  }

-- What is left at the end of the input.
fn last_converted (convert : Convert) (carry : Carry) : Converted =
  match convert {
    MkConvert _ letters records ↦
      match carry {
        MkCarry waiting column spaces truncated ↦
          let nothing : Converted =
            MkConverted
              (MkMade (Nil Bytes) (Nil UInt8))
              (MkCarry (None UInt8) column spaces truncated)
          in
            end_record
              records
              (match waiting {
                None ↦ nothing;
                Some octet ↦ recorded records (in_case letters octet) nothing
              })
      }
  }

fn in_case (letters : LetterCase) (octet : UInt8) : UInt8 =
  match letters {
    AnyCase ↦ octet;
    SmallCase ↦ moved_letter 65 90 32 octet;
    LargeCase ↦ moved_letter 97 122 (sub_int 0 32) octet
  }

fn moved_letter (first : Int) (last : Int) (by : Int) (octet : UInt8) : UInt8 =
  let code : Int =
    uint8_to_int octet
  in
    match bool_and (leq_int first code) (leq_int code last) {
      False ↦ octet;
      True ↦ int_to_uint8_raw (add_int code by)
    }

fn recorded (records : Records) (octet : UInt8) (so_far : Converted) : Converted =
  match records {
    NoRecords ↦ put_out octet so_far;
    FromLines length ↦ in_line length octet so_far;
    ToLines length ↦ in_record length octet so_far
  }

fn put_out (octet : UInt8) (so_far : Converted) : Converted =
  match so_far {
    MkConverted (MkMade parts run) carry ↦
      MkConverted (MkMade parts (Cons UInt8 octet run)) carry
  }

fn put_spaces (count : Int) (so_far : Converted) : Converted =
  match leq_int count 0 {
    True ↦ so_far;
    False ↦
      match so_far {
        MkConverted (MkMade parts run) carry ↦
          MkConverted
            (MkMade (Cons Bytes (filled 32 count) (with_run run parts)) (Nil UInt8))
            carry
      }
  }

fn at_column (column : Int) (so_far : Converted) : Converted =
  match so_far {
    MkConverted made (MkCarry waiting _ spaces truncated) ↦
      MkConverted made (MkCarry waiting column spaces truncated)
  }

fn in_line (length : Int) (octet : UInt8) (so_far : Converted) : Converted =
  match so_far {
    MkConverted made (MkCarry waiting column spaces truncated) ↦
      match is_same octet 10 {
        True ↦ at_column 0 (put_spaces (sub_int length column) so_far);
        False ↦
          match leq_int length column {
            False ↦ at_column (add_int column 1) (put_out octet so_far);
            True ↦
              MkConverted
                made
                (MkCarry
                  waiting
                  (add_int length 1)
                  spaces
                  (match eq_int column length {
                    True ↦ add_int truncated 1;
                    False ↦ truncated
                  }))
          }
      }
  }

fn in_record (length : Int) (octet : UInt8) (so_far : Converted) : Converted =
  match so_far {
    MkConverted _ (MkCarry _ column _ _) ↦
      let started : Converted =
        (match leq_int length column {
          True ↦ end_of_line so_far;
          False ↦ so_far
        })
      in
        in_this_record octet started
  }

fn end_of_line (so_far : Converted) : Converted =
  match put_out 10 so_far {
    MkConverted made (MkCarry waiting _ _ truncated) ↦
      MkConverted made (MkCarry waiting 0 0 truncated)
  }

fn in_this_record (octet : UInt8) (so_far : Converted) : Converted =
  match so_far {
    MkConverted made (MkCarry waiting column spaces truncated) ↦
      match is_same octet 32 {
        True ↦
          MkConverted made (MkCarry waiting (add_int column 1) (add_int spaces 1) truncated);
        False ↦
          put_out
            octet
            (put_spaces
              spaces
              (MkConverted made (MkCarry waiting (add_int column 1) 0 truncated)))
      }
  }

fn end_record (records : Records) (so_far : Converted) : Converted =
  match so_far {
    MkConverted _ (MkCarry _ column _ _) ↦
      match eq_int column 0 {
        True ↦ so_far;
        False ↦
          match records {
            NoRecords ↦ so_far;
            FromLines length ↦ at_column 0 (put_spaces (sub_int length column) so_far);
            ToLines _ ↦ end_of_line so_far
          }
      }
  }

fn parts_made (made : Made) : List Bytes =
  match made {
    MkMade parts run ↦ turned Bytes (with_run run parts) (Nil Bytes)
  }

-- As many of this octet.
fn filled (octet : UInt8) (count : Int) : Bytes = doubled fill_rounds count (one_octet octet)

fn doubled (rounds : Nat) (count : Int) (text : Bytes) : Bytes =
  match leq_int count (bytes_length text) {
    True ↦ first_octets count text;
    False ↦
      match rounds {
        Zero ↦ text;
        Suc fewer ↦ doubled fewer count (bytes_concat text text)
      }
  }

-- More rounds than there are bits in the largest block.
const fill_rounds : Nat = loop_doublings

fn first_octets (count : Int) (text : Bytes) : Bytes =
  match bytes_slice text 0 count {
    None ↦ text;
    Some found ↦ found
  }
```

## Opening the files

The input is opened first and then the output, as in GNU. So an input that is
missing leaves the output as it was. A named pipe waits for its other end. The
output file is cut where the writing starts, unless `notrunc` is
given. If that is inside the first block, GNU cuts the file at 0.

```ken
-- Which file, and its size if it is a regular one.
data Identity = MkIdentity Int Int (Option Int)

data Facts = MkFacts FileKind Identity Int

const File : Type = Resource ResourceKind.FsHandle

proc open_files
      (cap : Cap FullAccess) (settings : List Setting)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match input_name settings {
    None ↦ open_output cap settings (None Input);
    Some name ↦
      with_file
        cap
        name
        ResourceOpenMode.ResourceRead
        (λfile. open_output cap settings (Some Input (MkInput name file)))
  }

data Input = MkInput Bytes File

-- The last part says whether the file is written in order.
data Output = MkOutput (Cap FullAccess) Bytes File Bool

-- Whether a file has no offsets. Such a file is read and written in order.
fn has_no_offsets (facts : Facts) : Bool =
  match facts {
    MkFacts kind _ _ ↦
      match kind {
        FileKind.KFifo ↦ True;
        FileKind.KSocket ↦ True;
        FileKind.KCharDevice ↦ True;
        FileKind.KFile ↦ False;
        FileKind.KDirectory ↦ False;
        FileKind.KBlockDevice ↦ False;
        FileKind.KSymlink ↦ False;
        FileKind.KOther ↦ False
      }
  }

proc with_file
      (cap : Cap FullAccess)
      (name : Bytes)
      (mode : ResourceOpenMode)
      (body : File → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match name {
    b"" ↦ complain (cannot_open name IOError.NotFound);
    _ ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult ExitCode ExitCode))
        ExitCode
        (withResource
          FullAccess
          ExitCode
          ExitCode
          cap
          name
          mode
          (λfile. resource_as_error FullAccess ExitCode (body file)))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ complain (cannot_open name cause);
            Ok bracket ↦ closed name (resource_bracket_end ExitCode bracket)
          })
  }

proc closed
      (name : Bytes) (ending : ResourceEnd ExitCode)
    : HostIO FullAccess ExitCode
    visits [Console] =
  match ending {
    ResourceReleased code ↦ host_pure FullAccess ExitCode code;
    ResourceUnreleased _ e ↦ complain (not_closed name e);
    ResourceNoValue e ↦ complain (not_closed name e)
  }

fn not_closed (name : Bytes) (e : ResourceError) : Bytes =
  bytes_concat
    (around b"closing file " (shell_escape_always_bytes name) b": ")
    (resource_reason e)

fn failed_to_open (name : Bytes) : Bytes =
  bytes_concat b"failed to open " (shell_escape_always_bytes name)

fn cannot_open (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat (around (failed_to_open name) b": " b"") (io_error_text cause)

proc open_output
      (cap : Cap FullAccess) (settings : List Setting) (input : Option Input)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match output_name settings {
    None ↦ with_two_buffers (copy_all settings input (None Output));
    Some name ↦
      match cut_too_far settings {
        Some problem ↦ complain problem;
        None ↦
          match bool_and (ends_in_slash name) (bool_not (has MustExist settings)) {
            True ↦ refuse_folder cap name;
            False ↦
              with_file
                cap
                name
                (output_mode settings)
                (λfile. cut_output cap settings input name file)
          }
      }
  }

-- Linux does not make a file for a name with a slash at its end. The reason is the slash,
-- unless the folder that the name is in cannot be reached.
proc refuse_folder
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError FileMetadata)
    ExitCode
    (host_fs
      FullAccess
      (Result FileError FileMetadata)
      (file_metadata FullAccess cap (inside_of name)))
    (λfound.
      complain
        (cannot_open
          name
          (match found {
            Ok _ ↦ IOError.IsDirectory;
            Err (MkFileError _ _ cause) ↦ cause
          })))

-- The folder that the last component is in, as a name that only a folder can have.
fn inside_of (name : Bytes) : Bytes =
  match skip_component (skip_slashes (turned UInt8 (bytes_to_list name) (Nil UInt8))) {
    Nil ↦ b".";
    Cons slash rest ↦ bytes_concat (list_to_bytes (turned UInt8 rest (Nil UInt8))) b"/."
  }

fn ends_in_slash (name : Bytes) : Bool =
  match turned UInt8 (bytes_to_list name) (Nil UInt8) {
    Nil ↦ False;
    Cons last _ ↦ is_same last 47
  }

fn skip_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match is_same first 47 {
        True ↦ skip_slashes rest;
        False ↦ octets
      }
  }

fn skip_component (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match is_same first 47 {
        True ↦ octets;
        False ↦ skip_component rest
      }
  }

fn output_mode (settings : List Setting) : ResourceOpenMode =
  match has MustNotExist settings {
    True ↦ ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNew;
    False ↦
      match has MustExist settings {
        True ↦ ResourceOpenMode.ResourceWriteExisting;
        False ↦ ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrKeep
      }
  }

fn seek_offset (settings : List Setting) : Int =
  octets_in
    (output_size settings)
    (extent_of (output_size settings) (has SeekOctets settings) (place_of SeekOf settings))

fn cut_offset (settings : List Setting) : Int =
  match extent_of (output_size settings) (has SeekOctets settings) (place_of SeekOf settings) {
    None ↦ 0;
    Some (MkExtent blocks _) ↦
      match blocks {
        0 ↦ 0;
        _ ↦ seek_offset settings
      }
  }

fn cut_too_far (settings : List Setting) : Option Bytes =
  match bool_or (has KeepLength settings) (leq_int (seek_offset settings) largest_offset) {
    True ↦ None Bytes;
    False ↦
      Some
        Bytes
        (bytes_join
          (Cons Bytes b"offset too large: cannot truncate to a length of seek="
          (Cons Bytes (decimal (number_or_0 (place_of SeekOf settings)))
          (Cons Bytes b" ("
          (Cons Bytes (decimal (output_size settings))
          (Cons Bytes b"-byte) blocks"
          (Nil Bytes)))))))
  }

fn number_or_0 (amount : Option Amount) : Int =
  match amount {
    None ↦ 0;
    Some (MkAmount number _) ↦ number
  }

-- A file that cannot be cut there is reported, and the copy goes on, as in GNU. But the
-- exit code is 1 then, whatever follows. Only a regular file has a length to cut.
proc cut_output
      (cap : Cap FullAccess)
      (settings : List Setting)
      (input : Option Input)
      (name : Bytes)
      (file : File)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    Facts
    ExitCode
    (facts_of file)
    (λfacts.
      let output : Output =
        MkOutput cap name file (has_no_offsets facts)
      in
        match bool_or (has KeepLength settings) (has_no_offsets facts) {
          True ↦ copy_to settings input output;
          False ↦
            host_bind
              FullAccess
              (Result ResourceError Unit)
              ExitCode
              (setLength FullAccess file (cut_offset settings))
              (λcut_there.
                match cut_there {
                  Ok _ ↦ copy_to settings input output;
                  Err e ↦
                    host_bind
                      FullAccess
                      (Result IOError Unit)
                      ExitCode
                      (report
                        (bytes_join
                          (Cons Bytes b"failed to truncate to "
                          (Cons Bytes (decimal (cut_offset settings))
                          (Cons Bytes b" bytes in output file "
                          (Cons Bytes (shell_escape_always_bytes name)
                          (Cons Bytes b": "
                          (Cons Bytes (resource_reason e)
                          (Nil Bytes)))))))))
                      (λ_.
                        host_bind
                          FullAccess
                          ExitCode
                          ExitCode
                          (copy_to settings input output)
                          (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 1)))
                })
        })

proc copy_to
      (settings : List Setting) (input : Option Input) (output : Output)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  with_two_buffers (copy_all settings input (Some Output output))

-- One buffer to read into, and one to write from.
data Buffers = MkBuffers BufferHandle BufferHandle

proc with_two_buffers
      (body : Buffers → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  with_buffer (λfirst. with_buffer (λsecond. body (MkBuffers first second)))

proc with_buffer
      (body : BufferHandle → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      FullAccess
      ExitCode
      ExitCode
      buffer_size
      (λbuffer. resource_as_error FullAccess ExitCode (body buffer)))
    (λdone.
      match done {
        Err e ↦ complain (resource_reason e);
        Ok bracket ↦
          match resource_bracket_end ExitCode bracket {
            ResourceReleased code ↦ host_pure FullAccess ExitCode code;
            ResourceUnreleased _ e ↦ complain (resource_reason e);
            ResourceNoValue e ↦ complain (resource_reason e)
          }
      })

-- 1 MiB, the most that the host gives.
const buffer_size : Int = 1048576

proc facts_of (file : File) : HostIO FullAccess Facts visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError FileMetadata)
    Facts
    (resourceMetadata FullAccess file)
    (λdescribed.
      host_pure
        FullAccess
        Facts
        (match described {
          Err _ ↦ MkFacts FileKind.KOther (MkIdentity 0 0 (None Int)) 0;
          Ok metadata ↦
            MkFacts
              (metadata_kind metadata)
              (MkIdentity
                (metadata_device_major metadata)
                (metadata_device_minor metadata)
                (metadata_inode metadata))
              (metadata_size metadata)
        }))

fn is_file (facts : Facts) : Bool =
  match facts {
    MkFacts kind _ _ ↦
      match kind {
        FileKind.KFile ↦ True;
        FileKind.KDirectory ↦ False;
        FileKind.KFifo ↦ False;
        FileKind.KSocket ↦ False;
        FileKind.KBlockDevice ↦ False;
        FileKind.KCharDevice ↦ False;
        FileKind.KSymlink ↦ False;
        FileKind.KOther ↦ False
      }
  }

fn size_of (facts : Facts) : Int =
  match facts {
    MkFacts _ _ size ↦ size
  }
```

## Reading a block

One read of GNU's gives a whole block of a file, or what is left of it. The host
gives at most 1 MiB of a file and 65,536 octets of standard input at once. So a
block can take several reads. They go on as long as each gives all that it asked
for. With `fullblock` they go on until the block is full or the input ends.

If the blocks that are written have another size, a file is read so that a piece
ends where a block does. Then `feed` never has to cut.

```ken
data Source = FromStream | FromFile File BufferHandle | InOrder File BufferHandle

-- Reads at most so many octets, of a file with offsets at one.
proc read_some
      (source : Source) (offset : Int) (count : Int)
    : HostIO FullAccess InputChunk
    visits [FS, Console] =
  match source {
    FromStream ↦ readStdinUpTo FullAccess count;
    FromFile file buffer ↦ read_file file buffer offset count;
    InOrder file buffer ↦ readNextUpTo FullAccess file buffer count
  }

proc read_file
      (file : File) (buffer : BufferHandle) (offset : Int) (count : Int)
    : HostIO FullAccess InputChunk
    visits [FS] =
  match leq_int buffer_size count {
    True ↦ readFileChunk FullAccess file buffer offset;
    False ↦
      host_bind
        FullAccess
        (Result ResourceError ReadProgress)
        InputChunk
        (readAt FullAccess file offset buffer (MkBufferWindow 0 count))
        (λobserved.
          match observed {
            Err error ↦ host_pure FullAccess InputChunk (InputFailed error);
            Ok ReadProgress.ReadEof ↦ host_pure FullAccess InputChunk InputEnd;
            Ok (ReadProgress.ReadSome span _) ↦
              host_bind
                FullAccess
                (Result ResourceError Bytes)
                InputChunk
                (spanBytes FullAccess buffer span)
                (λfrozen.
                  host_pure
                    FullAccess
                    InputChunk
                    (match frozen {
                      Err error ↦ InputFailed error;
                      Ok octets ↦ InputOctets octets
                    }))
          })
  }

-- The source, the most that one read can give, whether to read until the block is full, and
-- the size of the blocks to end the pieces at, or 0.
data Reading = MkReading Source Int Bool Int

-- The pieces of a block in their order, and how many octets they have. Or there was
-- nothing left, or a read failed.
data Got = MkGot (List Bytes) Int | NothingLeft | NotRead Bytes

-- The pieces so far, newest first; the octets in them; and how many the output block
-- still needs.
data Gathered = MkGathered (List Bytes) Int Int

-- Reads a block of `wanted` octets. `needed` is what the output block still needs.
proc read_block
      (reading : Reading) (offset : Int) (wanted : Int) (needed : Int)
    : HostIO FullAccess Got
    visits [FS, Console] =
  host_bind
    FullAccess
    (Turn Gathered Got)
    Got
    (repeat_growing
      Gathered
      Got
      (read_piece reading offset wanted)
      (MkGathered (Nil Bytes) 0 needed))
    (λturn.
      host_pure
        FullAccess
        Got
        (match turn {
          Done got ↦ got;
          Again _ ↦ NotRead b"too many reads"
        }))

fn all_got (pieces : List Bytes) (count : Int) : Got =
  match eq_int count 0 {
    True ↦ NothingLeft;
    False ↦ MkGot (turned Bytes pieces (Nil Bytes)) count
  }

proc read_piece
      (reading : Reading) (offset : Int) (wanted : Int) (gathered : Gathered)
    : HostIO FullAccess (Turn Gathered Got)
    visits [FS, Console] =
  match reading {
    MkReading source most until_full size ↦
      match gathered {
        MkGathered pieces count needed ↦
          let asked : Int =
            piece_size size (at_most most (sub_int wanted count)) needed
          in
            host_bind
              FullAccess
              InputChunk
              (Turn Gathered Got)
              (read_some source (add_int offset count) asked)
              (λobserved.
                host_pure
                  FullAccess
                  (Turn Gathered Got)
                  (match observed {
                    InputEnd ↦ Done Gathered Got (all_got pieces count);
                    InputFailed e ↦
                      match eq_int count 0 {
                        True ↦ Done Gathered Got (NotRead (resource_reason e));
                        False ↦ Done Gathered Got (all_got pieces count)
                      };
                    InputOctets octets ↦
                      let
                        more : Int = bytes_length octets;
                        all_pieces : List Bytes = Cons Bytes octets pieces;
                        total : Int = add_int count more
                      in
                        match bool_and
                          (bool_not (leq_int wanted total))
                          (bool_or until_full (eq_int more asked)) {
                          False ↦ Done Gathered Got (all_got all_pieces total);
                          True ↦
                            Again
                              Gathered
                              Got
                              (MkGathered
                                all_pieces
                                total
                                (still_needed size (sub_int needed more)))
                        }
                  }))
      }
  }

fn piece_size (size : Int) (count : Int) (needed : Int) : Int =
  match eq_int size 0 {
    True ↦ count;
    False ↦ at_most needed count
  }

fn still_needed (size : Int) (needed : Int) : Int =
  match leq_int needed 0 {
    True ↦ size;
    False ↦ needed
  }

fn at_most (limit : Int) (number : Int) : Int =
  match leq_int number limit {
    True ↦ number;
    False ↦ limit
  }
```

The loops here make one turn, then 2, then 4, and so on, so that a short one
stays quick. After 2^54 - 1 turns they give up, with a message and exit code 1.

```ken
fn repeat_growing
      (s : Type) (r : Type) (step : s → HostIO FullAccess (Turn s r)) (state : s)
    : HostIO FullAccess (Turn s r) =
  repeat_more s r step loop_doublings Zero state

-- `doublings` more times twice as many turns, from 2 to the power `made` on.
fn repeat_more
      (s : Type)
      (r : Type)
      (step : s → HostIO FullAccess (Turn s r))
      (doublings : Nat)
      (made : Nat)
      (state : s)
    : HostIO FullAccess (Turn s r) =
  match doublings {
    Zero ↦ host_pure FullAccess (Turn s r) (Again s r state);
    Suc fewer ↦
      host_bind
        FullAccess
        (Turn s r)
        (Turn s r)
        (repeat_turns FullAccess s r step made state)
        (λturn.
          match turn {
            Done value ↦ host_pure FullAccess (Turn s r) turn;
            Again reached ↦ repeat_more s r step fewer (Suc made) reached
          })
  }
```

## Writing a block

With `sparse`, a block that holds only NUL is not written to a file. The place
moves on, and a new file reads as NUL there.

Under `append`, `append_file` puts each block at the end that the file has at
that moment. So what another program appends meanwhile stays, and a block that
`sparse` passed over leaves no gap between two others. An open file cannot be
used for this, since the host opens none for appending. `append_file` finds the
file by its name each time, as `examples/tee` does with `-a`.

```ken
-- A file is written in order or at an offset, and then blocks of NUL may be passed over.
data Target =
  ToStream
  | ToFile File BufferHandle Bool Bool
  | ToEnd (Cap FullAccess) Bytes File Bool

-- The offset of the next block, and whether the last block was passed over.
data Spot = MkSpot Int Bool

-- The next place, or the place, how many octets were written before the write that
-- failed, and why it failed.
data Wrote = MkWrote Spot | NotWrote Spot Int IOError

proc write_block
      (target : Target) (spot : Spot) (block : Bytes)
    : HostIO FullAccess Wrote
    visits [FS, Console] =
  match target {
    ToStream ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        Wrote
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout block))
        (λsent.
          host_pure
            FullAccess
            Wrote
            (match sent {
              Ok _ ↦ MkWrote spot;
              Err cause ↦ NotWrote spot 0 cause
            }));
    ToFile file buffer in_order passes ↦
      match spot {
        MkSpot offset _ ↦
          match bool_and passes (only_nul block) {
            True ↦ passed_over offset block;
            False ↦ write_from in_order file buffer offset block
          }
      };
    ToEnd cap name file passes ↦
      match spot {
        MkSpot offset _ ↦
          match bool_and passes (only_nul block) {
            True ↦ passed_over offset block;
            False ↦ write_at_end cap name file offset block
          }
      }
  }

fn passed_over (offset : Int) (block : Bytes) : HostIO FullAccess Wrote =
  host_pure FullAccess Wrote (MkWrote (MkSpot (add_int offset (bytes_length block)) True))

-- The size before the write tells the place of the next block for `sparse`, and with the
-- size after a write that failed how many octets it wrote.
proc write_at_end
      (cap : Cap FullAccess) (name : Bytes) (file : File) (offset : Int) (block : Bytes)
    : HostIO FullAccess Wrote
    visits [FS] =
  host_bind
    FullAccess
    Facts
    Wrote
    (facts_of file)
    (λbefore.
      host_bind
        FullAccess
        (Result FileError Unit)
        Wrote
        (host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap name block))
        (λsent.
          match sent {
            Ok _ ↦
              host_pure
                FullAccess
                Wrote
                (MkWrote (spot_after (size_of before) (bytes_length block)));
            Err (MkFileError _ _ cause) ↦
              host_bind
                FullAccess
                Facts
                Wrote
                (facts_of file)
                (λafter_it.
                  host_pure
                    FullAccess
                    Wrote
                    (NotWrote
                      (MkSpot offset False)
                      (at_most
                        (bytes_length block)
                        (at_least_0 (sub_int (size_of after_it) (size_of before))))
                      cause))
          }))

fn at_least_0 (number : Int) : Int =
  match leq_int number 0 {
    True ↦ 0;
    False ↦ number
  }

fn only_nul (block : Bytes) : Bool =
  match bool_and (is_nul_at 0 block) (is_nul_at (sub_int (bytes_length block) 1) block) {
    False ↦ False;
    True ↦ all_nul (bytes_to_list block)
  }

fn is_nul_at (place : Int) (block : Bytes) : Bool =
  match bytes_at block place {
    None ↦ False;
    Some octet ↦ is_same octet 0
  }

fn all_nul (text : List UInt8) : Bool =
  match text {
    Nil ↦ True;
    Cons octet rest ↦
      match is_same octet 0 {
        False ↦ False;
        True ↦ all_nul rest
      }
  }

proc write_from
      (in_order : Bool) (file : File) (buffer : BufferHandle) (offset : Int) (block : Bytes)
    : HostIO FullAccess Wrote
    visits [FS] =
  host_bind
    FullAccess
    (Turn Int Wrote)
    Wrote
    (repeat_growing Int Wrote (write_some in_order file buffer offset block) 0)
    (λturn.
      host_pure
        FullAccess
        Wrote
        (match turn {
          Done wrote ↦ wrote;
          Again count ↦ NotWrote (spot_after offset count) count (IOError.Other 27)
        }))

fn spot_after (offset : Int) (count : Int) : Spot = MkSpot (add_int offset count) False

-- Writes what is left after `count` octets, as much as one write takes.
proc write_some
      (in_order : Bool)
      (file : File)
      (buffer : BufferHandle)
      (offset : Int)
      (block : Bytes)
      (count : Int)
    : HostIO FullAccess (Turn Int Wrote)
    visits [FS] =
  match bytes_slice block count (at_most buffer_size (sub_int (bytes_length block) count)) {
    None ↦ wrote (MkWrote (spot_after offset count));
    Some part ↦
      match eq_int (bytes_length part) 0 {
        True ↦ wrote (MkWrote (spot_after offset count));
        False ↦
          host_bind
            FullAccess
            (Result ResourceError BufferSpan)
            (Turn Int Wrote)
            (thaw FullAccess buffer 0 part)
            (λstaged.
              match staged {
                Err e ↦ wrote (failed_write offset count e);
                Ok span ↦
                  host_bind
                    FullAccess
                    (Result ResourceError WriteProgress)
                    (Turn Int Wrote)
                    (match in_order {
                      True ↦ writeNext FullAccess file buffer span;
                      False ↦ writeAt FullAccess file (add_int offset count) buffer span
                    })
                    (λprogress.
                      match progress {
                        Err e ↦ wrote (failed_write offset count e);
                        Ok (WriteProgress.Wrote more) ↦
                          host_pure
                            FullAccess
                            (Turn Int Wrote)
                            (Again Int Wrote (add_int count (transfer_count_int more)))
                      })
              })
      }
  }

fn wrote (value : Wrote) : HostIO FullAccess (Turn Int Wrote) =
  host_pure FullAccess (Turn Int Wrote) (Done Int Wrote value)

fn failed_write (offset : Int) (count : Int) (e : ResourceError) : Wrote =
  NotWrote
    (spot_after offset count)
    count
    (match resource_io_error e {
      Some cause ↦ cause;
      None ↦ IOError.InvalidInput
    })
```

## The copy

A block is read, counted, filled up with `sync` if it is short, converted,
joined and written. With `bs` and no conversion it is written as it was read.

```ken
-- What stays the same during the copy: how to read, the size of a block that is read, the
-- blocks and octets to copy, the size of a block that is written, whether each block is
-- written as it was read, the conversion, the octet to fill up with, whether a short read
-- gives a warning, where to write, and the names of the two files.
data Job =
  MkJob Reading Int (Option Extent) Int Bool Convert (Option UInt8) Bool Target Bytes Bytes

-- The full and the short blocks that were read, those that were written, and the octets that
-- were written.
data Tally = MkTally Int Int Int Int Int

-- The offset of the next read, the blocks and octets still to copy, the octets of the
-- block before if it was short, the counts, the conversion, what waits for a full
-- block, and where to write.
data State = MkState Int (Option Extent) Int Tally Carry Held Spot

-- How the loop ended: at the end of the input or of the count, or with a message, or
-- because the reader of standard output has gone.
data Stop = AtEnd State | WithProblem Bytes State | CannotRead Bytes State | ReaderGone

proc copy_step
      (job : Job) (state : State)
    : HostIO FullAccess (Turn State Stop)
    visits [FS, Console] =
  match job {
    MkJob reading size _ _ _ _ _ _ _ _ _ ↦
      match state {
        MkState offset left short _ _ held _ ↦
          let wanted : Int =
            next_size size left
          in
            match eq_int wanted 0 {
              True ↦ stopped (AtEnd state);
              False ↦
                host_bind
                  FullAccess
                  Got
                  (Turn State Stop)
                  (read_block reading offset wanted (still_free held))
                  (λgot.
                    match got {
                      NothingLeft ↦ stopped (AtEnd state);
                      NotRead why ↦ stopped (CannotRead why state);
                      MkGot pieces count ↦
                        host_bind
                          FullAccess
                          Unit
                          (Turn State Stop)
                          (warn_if_short job wanted short)
                          (λ_. write_got job state wanted pieces count)
                    })
            }
      }
  }

fn stopped (stop : Stop) : HostIO FullAccess (Turn State Stop) =
  host_pure FullAccess (Turn State Stop) (Done State Stop stop)

-- The octets to ask for: a block, or what is left after the last block, or 0.
fn next_size (size : Int) (left : Option Extent) : Int =
  match left {
    None ↦ size;
    Some (MkExtent blocks octets) ↦
      match eq_int blocks 0 {
        True ↦ octets;
        False ↦ size
      }
  }

fn one_less (left : Option Extent) : Option Extent =
  match left {
    None ↦ None Extent;
    Some (MkExtent blocks octets) ↦
      Some
        Extent
        (match eq_int blocks 0 {
          True ↦ MkExtent 0 0;
          False ↦ MkExtent (sub_int blocks 1) octets
        })
  }

fn still_free (held : Held) : Int =
  match held {
    MkHeld _ left ↦ left
  }

-- GNU says once that a block was short, when it reads the next whole one.
proc warn_if_short
      (job : Job) (wanted : Int) (short : Int)
    : HostIO FullAccess Unit
    visits [Console] =
  match job {
    MkJob _ size _ _ _ _ _ warns _ _ _ ↦
      match bool_and warns (bool_and (eq_int wanted size) (leq_int 1 short)) {
        False ↦ host_pure FullAccess Unit MkUnit;
        True ↦
          ignored
            (report
              (bytes_join
                (Cons Bytes b"warning: partial read ("
                (Cons Bytes (decimal short)
                (Cons
                  Bytes
                  (match eq_int short 1 {
                    True ↦ b" byte";
                    False ↦ b" bytes"
                  })
                (Cons Bytes b"); suggest iflag=fullblock"
                (Nil Bytes)))))))
      }
  }

-- -1 once the warning was given, and else the octets of this read if it gave less than was
-- asked for.
fn short_after (size : Int) (wanted : Int) (short : Int) (count : Int) : Int =
  match bool_or
    (leq_int short (sub_int 0 1))
    (bool_and (leq_int 1 short) (eq_int wanted size)) {
    True ↦ sub_int 0 1;
    False ↦
      match leq_int wanted count {
        True ↦ 0;
        False ↦ count
      }
  }

proc write_got
      (job : Job) (state : State) (wanted : Int) (pieces : List Bytes) (count : Int)
    : HostIO FullAccess (Turn State Stop)
    visits [FS, Console] =
  match job {
    MkJob _ size _ _ whole convert fill _ _ _ _ ↦
      match state {
        MkState offset left short tally carry held spot ↦
          let
            next : State =
              MkState
                (add_int offset count)
                (one_less left)
                (short_after size wanted short count)
                (one_read size count tally)
                carry
                held
                spot;
            all_pieces : List Bytes = with_fill fill (sub_int size count) pieces
          in
            match whole {
              True ↦
                host_bind
                  FullAccess
                  Stop
                  (Turn State Stop)
                  (write_each job (Cons Bytes (bytes_join all_pieces) (Nil Bytes)) next)
                  (λstop. host_pure FullAccess (Turn State Stop) (go_on stop));
              False ↦
                host_bind
                  FullAccess
                  Stop
                  (Turn State Stop)
                  (feed_each job all_pieces next)
                  (λstop. host_pure FullAccess (Turn State Stop) (go_on stop))
            }
      }
  }

fn go_on (stop : Stop) : Turn State Stop =
  match stop {
    AtEnd state ↦ Again State Stop state;
    WithProblem _ _ ↦ Done State Stop stop;
    CannotRead _ _ ↦ Done State Stop stop;
    ReaderGone ↦ Done State Stop stop
  }

fn one_read (size : Int) (count : Int) (tally : Tally) : Tally =
  match tally {
    MkTally full_in short_in full_out short_out octets ↦
      match leq_int size count {
        True ↦ MkTally (add_int full_in 1) short_in full_out short_out octets;
        False ↦ MkTally full_in (add_int short_in 1) full_out short_out octets
      }
  }

fn with_fill (fill : Option UInt8) (count : Int) (pieces : List Bytes) : List Bytes =
  match fill {
    None ↦ pieces;
    Some octet ↦
      match leq_int count 0 {
        True ↦ pieces;
        False ↦ list_append Bytes pieces (Cons Bytes (filled octet count) (Nil Bytes))
      }
  }

-- Converts and joins the pieces, and writes the blocks that they fill.
proc feed_each
      (job : Job) (pieces : List Bytes) (state : State)
    : HostIO FullAccess Stop
    visits [FS, Console] =
  match pieces {
    Nil ↦ host_pure FullAccess Stop (AtEnd state);
    Cons piece rest ↦
      host_bind
        FullAccess
        Stop
        Stop
        (feed_one job piece state)
        (λstop.
          match stop {
            AtEnd next ↦ feed_each job rest next;
            WithProblem _ _ ↦ host_pure FullAccess Stop stop;
            CannotRead _ _ ↦ host_pure FullAccess Stop stop;
            ReaderGone ↦ host_pure FullAccess Stop stop
          })
  }

proc feed_one
      (job : Job) (piece : Bytes) (state : State)
    : HostIO FullAccess Stop
    visits [FS, Console] =
  match job {
    MkJob _ _ _ size _ convert _ _ _ _ _ ↦
      match converts convert {
        False ↦ join_each job size (Cons Bytes piece (Nil Bytes)) state;
        True ↦
          match state {
            MkState offset left short tally carry held spot ↦
              match converted convert carry piece {
                MkConverted made next_carry ↦
                  join_each
                    job
                    size
                    (parts_made made)
                    (MkState offset left short tally next_carry held spot)
              }
          }
      }
  }

proc join_each
      (job : Job) (size : Int) (pieces : List Bytes) (state : State)
    : HostIO FullAccess Stop
    visits [FS, Console] =
  match pieces {
    Nil ↦ host_pure FullAccess Stop (AtEnd state);
    Cons piece rest ↦
      match state {
        MkState offset left short tally carry held spot ↦
          match feed size held piece {
            MkFed blocks now ↦
              host_bind
                FullAccess
                Stop
                Stop
                (write_each job blocks (MkState offset left short tally carry now spot))
                (λstop.
                  match stop {
                    AtEnd next ↦ join_each job size rest next;
                    WithProblem _ _ ↦ host_pure FullAccess Stop stop;
                    CannotRead _ _ ↦ host_pure FullAccess Stop stop;
                    ReaderGone ↦ host_pure FullAccess Stop stop
                  })
          }
      }
  }

proc write_each
      (job : Job) (blocks : List Bytes) (state : State)
    : HostIO FullAccess Stop
    visits [FS, Console] =
  match blocks {
    Nil ↦ host_pure FullAccess Stop (AtEnd state);
    Cons block rest ↦
      match job {
        MkJob _ _ _ size whole _ _ _ target _ name ↦
          match state {
            MkState offset left short tally carry held spot ↦
              host_bind
                FullAccess
                Wrote
                Stop
                (write_block target spot block)
                (λdone.
                  match done {
                    MkWrote next ↦
                      write_each
                        job
                        rest
                        (MkState
                          offset
                          left
                          short
                          (one_write size (bytes_length block) tally)
                          carry
                          held
                          next);
                    NotWrote next count cause ↦
                      host_pure
                        FullAccess
                        Stop
                        (match is_errno 32 cause {
                          True ↦ ReaderGone;
                          False ↦
                            WithProblem
                              (cannot_write
                                (bool_or whole (bool_not (leq_int size (bytes_length block))))
                                name
                                cause)
                              (MkState
                                offset
                                left
                                short
                                (part_written whole count tally)
                                carry
                                held
                                next)
                        })
                  })
          }
      }
  }

fn one_write (size : Int) (count : Int) (tally : Tally) : Tally =
  match tally {
    MkTally full_in short_in full_out short_out octets ↦
      match leq_int size count {
        True ↦ MkTally full_in short_in (add_int full_out 1) short_out (add_int octets count);
        False ↦ MkTally full_in short_in full_out (add_int short_out 1) (add_int octets count)
      }
  }

-- GNU counts the octets of a write that failed after some of them, and the block only if
-- reads are joined.
fn part_written (whole : Bool) (count : Int) (tally : Tally) : Tally =
  match tally {
    MkTally full_in short_in full_out short_out octets ↦
      MkTally
        full_in
        short_in
        full_out
        (match bool_or whole (eq_int count 0) {
          True ↦ short_out;
          False ↦ add_int short_out 1
        })
        (add_int octets count)
  }

-- GNU has another text for a block that the last read did not fill.
fn cannot_write (at_once : Bool) (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around
      (match at_once {
        True ↦ b"error writing ";
        False ↦ b"writing to "
      })
      (shell_escape_always_bytes name)
      b": ")
    (io_error_text cause)
```

At the end of the input, what the conversion still keeps comes out, and then the
last block, which is short. The same is done after a read that failed.

```ken
proc copy_from (job : Job) (state : State) : HostIO FullAccess Stop visits [FS, Console] =
  host_bind
    FullAccess
    (Turn State Stop)
    Stop
    (repeat_growing State Stop (copy_step job) state)
    (λturn.
      match turn {
        Again reached ↦ host_pure FullAccess Stop (WithProblem b"too many blocks" reached);
        Done stop ↦
          match stop {
            WithProblem _ _ ↦ host_pure FullAccess Stop stop;
            ReaderGone ↦ host_pure FullAccess Stop stop;
            AtEnd reached ↦ last_blocks job reached;
            CannotRead why reached ↦
              host_bind
                FullAccess
                Stop
                Stop
                (last_blocks job reached)
                (λlast.
                  host_pure
                    FullAccess
                    Stop
                    (match last {
                      AtEnd ended ↦ WithProblem (cannot_read (input_file_of job) why) ended;
                      WithProblem _ _ ↦ last;
                      CannotRead _ _ ↦ last;
                      ReaderGone ↦ last
                    }))
          }
      })

fn input_file_of (job : Job) : Bytes =
  match job {
    MkJob _ _ _ _ _ _ _ _ _ name _ ↦ name
  }

proc last_blocks (job : Job) (state : State) : HostIO FullAccess Stop visits [FS, Console] =
  match job {
    MkJob _ _ _ size _ convert _ _ _ _ _ ↦
      match state {
        MkState offset left short tally carry held spot ↦
          match last_converted convert carry {
            MkConverted made next_carry ↦
              host_bind
                FullAccess
                Stop
                Stop
                (match converts convert {
                  False ↦ host_pure FullAccess Stop (AtEnd state);
                  True ↦
                    join_each
                      job
                      size
                      (parts_made made)
                      (MkState offset left short tally next_carry held spot)
                })
                (λstop.
                  match stop {
                    AtEnd reached ↦ last_held job reached;
                    WithProblem _ _ ↦ host_pure FullAccess Stop stop;
                    CannotRead _ _ ↦ host_pure FullAccess Stop stop;
                    ReaderGone ↦ host_pure FullAccess Stop stop
                  })
          }
      }
  }

proc last_held (job : Job) (state : State) : HostIO FullAccess Stop visits [FS, Console] =
  match state {
    MkState _ _ _ _ _ held _ ↦
      match eq_int (bytes_length (last_block held)) 0 {
        True ↦ host_pure FullAccess Stop (AtEnd state);
        False ↦ write_each job (Cons Bytes (last_block held) (Nil Bytes)) state
      }
  }
```

Before that, the input blocks of `skip` are left out: of a file by the offset,
and of standard input by reading them. A short read counts as a block there too.
If the input ends before that, there is a message, and nothing is copied.

```ken
proc copy_all
      (settings : List Setting)
      (input : Option Input)
      (output : Option Output)
      (buffers : Buffers)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    Int
    ExitCode
    clock_now
    (λstarted.
      host_bind
        FullAccess
        Facts
        ExitCode
        (match input {
          None ↦ host_pure FullAccess Facts no_facts;
          Some (MkInput _ file) ↦ facts_of file
        })
        (λinput_facts.
          copy_after_skip
            settings
            started
            (job_of settings input input_facts output buffers)
            (bool_and (is_some Input input) (bool_not (has_no_offsets input_facts)))
            input_facts))

const no_facts : Facts = MkFacts FileKind.KOther (MkIdentity 0 0 (None Int)) 0

proc clock_now : HostIO FullAccess Int visits [Clock] =
  host_bind
    FullAccess
    MonotonicInstant
    Int
    (host_clock FullAccess MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦ host_pure FullAccess Int reading
      })

fn writes_whole (settings : List Setting) : Bool =
  match size_or 0 Bs settings {
    0 ↦ False;
    _ ↦
      bool_not
        (bool_or
          (bool_or (has LowerCase settings) (has UpperCase settings))
          (bool_or (has Swap settings) (bool_or (has Block settings) (has Unblock settings))))
  }

fn job_of
      (settings : List Setting)
      (input : Option Input)
      (facts : Facts)
      (output : Option Output)
      (buffers : Buffers)
    : Job =
  match buffers {
    MkBuffers first second ↦
      let
        size : Int = input_size settings;
        whole : Bool = writes_whole settings;
        convert : Convert = convert_of settings;
        shapes : Int =
          (match bool_or whole (converts convert) {
            True ↦ 0;
            False ↦ output_size settings
          });
        most : Int =
          (match converts convert {
            True ↦ console_limit;
            False ↦ buffer_size
          })
      in
        MkJob
          (match input {
            None ↦ MkReading FromStream console_limit (has FullBlock settings) 0;
            Some (MkInput _ file) ↦
              match has_no_offsets facts {
                False ↦ MkReading (FromFile file first) most True shapes;
                True ↦ MkReading (InOrder file first) most (has FullBlock settings) 0
              }
          })
          size
          (extent_of size (has CountOctets settings) (place_of CountOf settings))
          (output_size settings)
          whole
          convert
          (match has FillUp settings {
            False ↦ None UInt8;
            True ↦
              Some
                UInt8
                (match convert {
                  MkConvert _ _ records ↦
                    match records {
                      NoRecords ↦ 0;
                      FromLines _ ↦ 32;
                      ToLines _ ↦ 32
                    }
                })
          })
          (bool_and
            (bool_and whole (bool_not (has FullBlock settings)))
            (bool_and
              (bool_not (is_quiet settings))
              (bool_or
                (has_whole_blocks
                  (extent_of size (has CountOctets settings) (place_of CountOf settings)))
                (has_whole_blocks
                  (extent_of size (has SkipOctets settings) (place_of SkipOf settings))))))
          (match output {
            None ↦ ToStream;
            Some (MkOutput cap name file in_order) ↦
              match has Append settings {
                True ↦ ToEnd cap name file (has Sparse settings);
                False ↦
                  ToFile
                    file
                    second
                    in_order
                    (bool_and (has Sparse settings) (bool_not in_order))
              }
          })
          (match input {
            None ↦ b"standard input";
            Some (MkInput name _) ↦ name
          })
          (match output {
            None ↦ b"standard output";
            Some (MkOutput _ name _ _) ↦ name
          })
  }

fn has_whole_blocks (extent : Option Extent) : Bool =
  match extent {
    None ↦ False;
    Some (MkExtent blocks _) ↦ bool_not (eq_int blocks 0)
  }

fn is_quiet (settings : List Setting) : Bool =
  match status_of settings {
    ErrorsOnly ↦ True;
    NoTransferLine ↦ False;
    AllLines ↦ False
  }

proc copy_after_skip
      (settings : List Setting) (started : Int) (job : Job) (by_offset : Bool) (facts : Facts)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match job {
    MkJob _ size count output_block _ _ _ _ _ input_file output_file ↦
      let
        extent : Option Extent =
          extent_of size (has SkipOctets settings) (place_of SkipOf settings);
        skipped : Int = octets_in size extent;
        at_first : (Int → Int → State) =
          λoffset short.
            MkState
              offset
              count
              short
              (MkTally 0 0 0 0 0)
              no_carry
              (MkHeld (Nil Bytes) output_block)
              (MkSpot (seek_offset settings) False);
        quiet : Bool = is_quiet settings;
        name : Bytes = shell_escape_operand_bytes input_file
      in
        match leq_int (seek_offset settings) largest_offset {
          False ↦
            stop_at_once
              settings
              started
              job
              (bytes_concat
                (shell_escape_operand_bytes output_file)
                b": cannot seek: Value too large for defined data type")
              (at_first 0 0);
          True ↦
            match by_offset {
              True ↦
                match leq_int skipped largest_offset {
                  False ↦
                    stop_at_once
                      settings
                      started
                      job
                      (bytes_concat
                        name
                        b": cannot skip: Value too large for defined data type")
                      (at_first 0 0);
                  True ↦
                    host_bind
                      FullAccess
                      Unit
                      ExitCode
                      (say_if
                        (bool_and
                          (bool_not quiet)
                          (bool_and
                            (is_file facts)
                            (bool_and
                              (leq_int 1 (size_of facts))
                              (bool_not (leq_int skipped (size_of facts))))))
                        (bytes_concat name b": cannot skip to specified offset"))
                      (λ_.
                        copy_and_end
                          settings
                          started
                          job
                          (at_first (place_to_read (size_of facts) skipped) 0))
                };
              False ↦
                host_bind
                  FullAccess
                  Skipping
                  ExitCode
                  (skip_stream job extent)
                  (λreached.
                    match reached {
                      MkSkipping _ gone short failed ↦
                        match failed {
                          Some why ↦
                            stop_at_once
                              settings
                              started
                              job
                              (cannot_read input_file why)
                              (at_first 0 0);
                          None ↦
                            host_bind
                              FullAccess
                              Unit
                              ExitCode
                              (say_if
                                (bool_and (bool_not quiet) (bool_not (leq_int skipped gone)))
                                (bytes_concat name b": cannot skip to specified offset"))
                              (λ_. copy_and_end settings started job (at_first 0 short))
                        }
                    })
            }
        }
  }

-- The host refuses a read that could pass the largest offset. After the end of the file
-- every place gives nothing, so a place that far is moved back.
fn place_to_read (size : Int) (skipped : Int) : Int =
  match leq_int size far_away {
    True ↦ at_most far_away skipped;
    False ↦ at_most size skipped
  }

-- 2^62.
const far_away : Int = 4611686018427387904

fn cannot_read (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error reading " (shell_escape_always_bytes name) b": ") why

-- What is still to skip, the octets that were skipped, the last short read as in a
-- `State`, and why a read failed.
data Skipping = MkSkipping (Option Extent) Int Int (Option Bytes)

proc skip_stream
      (job : Job) (extent : Option Extent)
    : HostIO FullAccess Skipping
    visits [FS, Console] =
  match extent {
    None ↦ host_pure FullAccess Skipping (MkSkipping extent 0 0 (None Bytes));
    Some _ ↦
      host_bind
        FullAccess
        (Turn Skipping Skipping)
        Skipping
        (repeat_growing Skipping Skipping (skip_step job) (MkSkipping extent 0 0 (None Bytes)))
        (λturn.
          host_pure
            FullAccess
            Skipping
            (match turn {
              Done reached ↦ reached;
              Again (MkSkipping left gone short _) ↦
                MkSkipping left gone short (Some Bytes b"too many blocks")
            }))
  }

proc skip_step
      (job : Job) (skipping : Skipping)
    : HostIO FullAccess (Turn Skipping Skipping)
    visits [FS, Console] =
  match job {
    MkJob reading size _ _ _ _ _ _ _ _ _ ↦
      match skipping {
        MkSkipping left gone short _ ↦
          let wanted : Int =
            next_size size left
          in
            match eq_int wanted 0 {
              True ↦
                host_pure FullAccess (Turn Skipping Skipping) (Done Skipping Skipping skipping);
              False ↦
                host_bind
                  FullAccess
                  Got
                  (Turn Skipping Skipping)
                  (read_block reading 0 wanted 0)
                  (λgot.
                    match got {
                      NothingLeft ↦
                        host_pure
                          FullAccess
                          (Turn Skipping Skipping)
                          (Done Skipping Skipping skipping);
                      NotRead why ↦
                        host_pure
                          FullAccess
                          (Turn Skipping Skipping)
                          (Done
                            Skipping
                            Skipping
                            (MkSkipping left gone short (Some Bytes why)));
                      MkGot _ count ↦
                        host_bind
                          FullAccess
                          Unit
                          (Turn Skipping Skipping)
                          (warn_if_short job wanted short)
                          (λ_.
                            host_pure
                              FullAccess
                              (Turn Skipping Skipping)
                              (Again
                                Skipping
                                Skipping
                                (MkSkipping
                                  (one_less left)
                                  (add_int gone count)
                                  (short_after size wanted short count)
                                  (None Bytes))))
                    })
            }
      }
  }

proc copy_and_end
      (settings : List Setting) (started : Int) (job : Job) (state : State)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    Stop
    ExitCode
    (copy_from job state)
    (λstop.
      match stop {
        ReaderGone ↦ host_pure FullAccess ExitCode (ExitCode.Failure 1);
        AtEnd reached ↦ end_output settings started job reached True;
        WithProblem why reached ↦ stop_at_once settings started job why reached;
        CannotRead why reached ↦ stop_at_once settings started job why reached
      })
```

## The closing lines

At the end the output file is made as long as the last place that was passed
over, and `fsync` waits for the disk. Then the counts go to standard error.

```ken
proc stop_at_once
      (settings : List Setting) (started : Int) (job : Job) (problem : Bytes) (state : State)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (report problem)
    (λ_. end_output settings started job state False)

proc end_output
      (settings : List Setting) (started : Int) (job : Job) (state : State) (fine : Bool)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match job {
    MkJob _ _ _ _ _ _ _ _ target _ name ↦
      match state {
        MkState _ _ _ tally carry _ spot ↦
          match target {
            ToStream ↦ closing_lines settings started tally carry fine;
            ToFile file _ _ _ ↦
              finish
                settings
                started
                tally
                carry
                fine
                (lengthened name file spot)
                (on_disk (has ToDisk settings) name file);
            ToEnd cap _ file _ ↦
              finish
                settings
                started
                tally
                carry
                fine
                (lengthened name file spot)
                (first_problem
                  (on_disk (has ToDisk settings) name file)
                  (named_on_disk (has ToDisk settings) cap name))
          }
      }
  }

proc finish
      (settings : List Setting)
      (started : Int)
      (tally : Tally)
      (carry : Carry)
      (fine : Bool)
      (lengthening : HostIO FullAccess (Option Bytes))
      (syncing : HostIO FullAccess (Option Bytes))
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    (Option Bytes)
    ExitCode
    lengthening
    (λproblem.
      host_bind
        FullAccess
        (Option Bytes)
        ExitCode
        syncing
        (λother_problem.
          host_bind
            FullAccess
            Bool
            ExitCode
            (report_any problem)
            (λgood.
              host_bind
                FullAccess
                Bool
                ExitCode
                (report_any other_problem)
                (λgood_too.
                  closing_lines
                    settings
                    started
                    tally
                    carry
                    (bool_and fine (bool_and good good_too))))))

proc first_problem
      (first : HostIO FullAccess (Option Bytes)) (second : HostIO FullAccess (Option Bytes))
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Option Bytes)
    (Option Bytes)
    first
    (λproblem.
      match problem {
        Some _ ↦ host_pure FullAccess (Option Bytes) problem;
        None ↦ second
      })

proc report_any (problem : Option Bytes) : HostIO FullAccess Bool visits [Console] =
  match problem {
    None ↦ host_pure FullAccess Bool True;
    Some why ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        Bool
        (report why)
        (λ_. host_pure FullAccess Bool False)
  }

proc lengthened
      (name : Bytes) (file : File) (spot : Spot)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match spot {
    MkSpot offset last_passed ↦
      match last_passed {
        False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
        True ↦
          host_bind
            FullAccess
            Facts
            (Option Bytes)
            (facts_of file)
            (λfacts.
              match leq_int offset (size_of facts) {
                True ↦ host_pure FullAccess (Option Bytes) (None Bytes);
                False ↦
                  host_bind
                    FullAccess
                    (Result ResourceError Unit)
                    (Option Bytes)
                    (setLength FullAccess file offset)
                    (λdone.
                      host_pure
                        FullAccess
                        (Option Bytes)
                        (file_problem b"failed to extend " name done))
              })
      }
  }

proc on_disk
      (wanted : Bool) (name : Bytes) (file : File)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match wanted {
    False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
    True ↦
      host_bind
        FullAccess
        (Result ResourceError Unit)
        (Option Bytes)
        (sync FullAccess file)
        (λdone.
          host_pure FullAccess (Option Bytes) (file_problem b"fsync failed for " name done))
  }

-- The file that has the name now, which the last blocks went to.
proc named_on_disk
      (wanted : Bool) (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match wanted {
    False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
    True ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult (Option Bytes) (Option Bytes)))
        (Option Bytes)
        (withResource
          FullAccess
          (Option Bytes)
          (Option Bytes)
          cap
          name
          ResourceOpenMode.ResourceWriteExisting
          (λfile. resource_as_error FullAccess (Option Bytes) (on_disk True name file)))
        (λdone.
          host_pure
            FullAccess
            (Option Bytes)
            (match done {
              Err (MkFileError _ _ cause) ↦ Some Bytes (cannot_open name cause);
              Ok bracket ↦
                match resource_bracket_end (Option Bytes) bracket {
                  ResourceReleased problem ↦ problem;
                  ResourceUnreleased _ e ↦ Some Bytes (not_closed name e);
                  ResourceNoValue e ↦ Some Bytes (not_closed name e)
                }
            }))
  }

fn file_problem
      (what : Bytes) (name : Bytes) (done : Result ResourceError Unit)
    : Option Bytes =
  match done {
    Ok _ ↦ None Bytes;
    Err e ↦
      Some
        Bytes
        (bytes_concat (around what (shell_escape_always_bytes name) b": ") (resource_reason e))
  }

-- Lines that cannot be written make the exit code 1, as in GNU.
proc closing_lines
      (settings : List Setting) (started : Int) (tally : Tally) (carry : Carry) (fine : Bool)
    : HostIO FullAccess ExitCode
    visits [Console, Clock] =
  match status_of settings {
    ErrorsOnly ↦ host_pure FullAccess ExitCode (code_of fine);
    NoTransferLine ↦ say_lines (block_lines tally carry) fine;
    AllLines ↦
      host_bind
        FullAccess
        Int
        ExitCode
        clock_now
        (λended.
          say_lines
            (bytes_concat
              (block_lines tally carry)
              (bytes_concat
                (transfer_line (octets_written tally) (sub_int ended started))
                b"\n"))
            fine)
  }

proc say_lines (text : Bytes) (fine : Bool) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stderr text))
    (λsaid.
      host_pure
        FullAccess
        ExitCode
        (match said {
          Ok _ ↦ code_of fine;
          Err _ ↦ ExitCode.Failure 1
        }))

fn code_of (fine : Bool) : ExitCode =
  match fine {
    True ↦ ExitCode.Success;
    False ↦ ExitCode.Failure 1
  }

fn octets_written (tally : Tally) : Int =
  match tally {
    MkTally _ _ _ _ octets ↦ octets
  }

fn block_lines (tally : Tally) (carry : Carry) : Bytes =
  match tally {
    MkTally full_in short_in full_out short_out _ ↦
      bytes_join
        (Cons Bytes (block_line full_in short_in b" records in\n")
        (Cons Bytes (block_line full_out short_out b" records out\n")
        (Cons Bytes (truncated_line carry)
        (Nil Bytes))))
  }

fn block_line (full : Int) (short : Int) (what : Bytes) : Bytes =
  bytes_concat (around (decimal full) b"+" (decimal short)) what

fn truncated_line (carry : Carry) : Bytes =
  match carry {
    MkCarry _ _ _ truncated ↦
      match truncated {
        0 ↦ b"";
        1 ↦ b"1 truncated record\n";
        _ ↦ bytes_concat (decimal truncated) b" truncated records\n"
      }
  }
```

The last line has the octets, the time and the speed. `transfer_line` makes it
from the octets and the nanoseconds alone.

- **An amount** has one digit after the point below 10, and none from 10 on. A
  half goes to the even neighbour. It is given in units of 1000 from 1000 octets
  on, and also in units of 1024 from 1024 on.
- **The time** has six digits. Before the point, or after the first digits,
  zeros are not written, as C does it with `%g`.
- **The speed** is written like an amount if it is exact: if the nanoseconds
  divide a second, or are whole seconds. Else it has one digit after the point
  below 100, and never a unit smaller than `kB`. So GNU says `100 B/s`, but `0.1
  kB/s` for a little less.

```ken
fn transfer_line (octets : Int) (nanoseconds : Int) : Bytes =
  bytes_join
    (Cons Bytes (decimal octets)
    (Cons
      Bytes
      (match octets {
        1 ↦ b" byte";
        _ ↦ b" bytes"
      })
    (Cons Bytes (in_units_of octets)
    (Cons Bytes b" copied, "
    (Cons Bytes (seconds_text nanoseconds)
    (Cons Bytes b" s, "
    (Cons Bytes (speed octets nanoseconds)
    (Nil Bytes))))))))

fn in_units_of (octets : Int) : Bytes =
  match leq_int 1000 octets {
    False ↦ b"";
    True ↦
      match leq_int 1024 octets {
        False ↦ around b" (" (amount_text 1000 decimal_units octets 1) b")";
        True ↦
          bytes_join
            (Cons Bytes b" ("
            (Cons Bytes (amount_text 1000 decimal_units octets 1)
            (Cons Bytes b", "
            (Cons Bytes (amount_text 1024 binary_units octets 1)
            (Cons Bytes b")"
            (Nil Bytes))))))
      }
  }

const decimal_units : List Bytes =
  Cons Bytes b" B"
  (Cons Bytes b" kB"
  (Cons Bytes b" MB"
  (Cons Bytes b" GB"
  (Cons Bytes b" TB"
  (Cons Bytes b" PB"
  (Cons Bytes b" EB"
  (Cons Bytes b" ZB"
  (Cons Bytes b" YB"
  (Cons Bytes b" RB"
  (Cons Bytes b" QB"
  (Nil Bytes)))))))))))

const binary_units : List Bytes =
  Cons
    Bytes
    b" B"
    (Cons Bytes b" KiB"
    (Cons Bytes b" MiB"
    (Cons Bytes b" GiB"
    (Cons Bytes b" TiB"
    (Cons Bytes b" PiB"
    (Cons Bytes b" EiB"
    (Cons Bytes b" ZiB"
    (Cons Bytes b" YiB"
    (Cons Bytes b" RiB"
    (Cons Bytes b" QiB"
    (Nil Bytes)))))))))))

-- The amount `number / divisor`, in the largest unit in which it is at least 1.
fn amount_text (base : Int) (units : List Bytes) (number : Int) (divisor : Int) : Bytes =
  match units {
    Nil ↦ decimal (nearest number divisor);
    Cons unit larger ↦
      match larger {
        Nil ↦ bytes_concat (decimal (nearest number divisor)) unit;
        Cons _ _ ↦
          match leq_int (mul_int base divisor) number {
            True ↦ amount_in_units base larger number (mul_int base divisor);
            False ↦ bytes_concat (decimal (nearest number divisor)) unit
          }
      }
  }

-- The same from the second unit on, where there can be a digit after the point.
fn amount_in_units (base : Int) (units : List Bytes) (number : Int) (divisor : Int) : Bytes =
  match units {
    Nil ↦ decimal (nearest number divisor);
    Cons unit larger ↦
      match leq_int (mul_int base divisor) number {
        True ↦ amount_in_units base larger number (mul_int base divisor);
        False ↦
          let
            tenths : Int = nearest (mul_int number 10) divisor;
            whole : Int = nearest number divisor
          in
            match leq_int 100 tenths {
              False ↦ bytes_concat (with_tenth tenths) unit;
              True ↦
                match leq_int base whole {
                  False ↦ bytes_concat (decimal whole) unit;
                  True ↦
                    match larger {
                      Nil ↦ bytes_concat (decimal whole) unit;
                      Cons next _ ↦ bytes_concat b"1.0" next
                    }
                }
            }
      }
  }

fn with_tenth (tenths : Int) : Bytes =
  around (decimal (div_int tenths 10)) b"." (decimal (mod_int tenths 10))

-- `number / divisor` to the nearest whole number, and from the middle to the even one.
fn nearest (number : Int) (divisor : Int) : Int =
  let
    below : Int = div_int number divisor;
    twice : Int = mul_int 2 (mod_int number divisor)
  in
    match eq_int twice divisor {
      True ↦ add_int below (mod_int below 2);
      False ↦
        match leq_int twice divisor {
          True ↦ below;
          False ↦ add_int below 1
        }
    }

const one_second : Int = 1000000000

fn speed (octets : Int) (nanoseconds : Int) : Bytes =
  match eq_int nanoseconds 0 {
    True ↦ b"Infinity B/s";
    False ↦
      bytes_concat
        (match bool_or
          (eq_int (mod_int one_second nanoseconds) 0)
          (eq_int (mod_int nanoseconds one_second) 0) {
          True ↦ amount_text 1000 decimal_units (mul_int octets one_second) nanoseconds;
          False ↦
            match decimal_units {
              Nil ↦ b"";
              Cons _ units ↦
                rough_amount units (mul_int octets one_second) (mul_int 1000 nanoseconds)
            }
        })
        b"/s"
  }

fn rough_amount (units : List Bytes) (number : Int) (divisor : Int) : Bytes =
  match units {
    Nil ↦ decimal (nearest number divisor);
    Cons unit larger ↦
      match leq_int (mul_int 1000 divisor) number {
        True ↦ rough_amount larger number (mul_int 1000 divisor);
        False ↦
          let tenths : Int =
            nearest (mul_int number 10) divisor
          in
            bytes_concat
              (match leq_int 1000 tenths {
                False ↦ with_tenth tenths;
                True ↦ decimal (nearest number divisor)
              })
              unit
      }
  }

-- The nanoseconds as seconds with six digits. C first makes a binary number of 53 digits
-- of them, and this decides where six decimal digits would lie just in the middle.
fn seconds_text (nanoseconds : Int) : Bytes =
  match eq_int nanoseconds 0 {
    True ↦ b"0";
    False ↦ in_binary digit_rounds nanoseconds 1
  }

const digit_rounds : Nat = mul loop_doublings (Suc (Suc Zero))

-- `scale` is a power of 2, and the seconds times `scale` get 53 binary digits.
fn in_binary (rounds : Nat) (nanoseconds : Int) (scale : Int) : Bytes =
  match rounds {
    Zero ↦ six_digits digit_rounds nanoseconds 1 0;
    Suc fewer ↦
      match leq_int (mul_int 4503599627370496 one_second) (mul_int nanoseconds scale) {
        False ↦ in_binary fewer nanoseconds (mul_int scale 2);
        True ↦
          six_digits
            digit_rounds
            (mul_int (nearest (mul_int nanoseconds scale) one_second) one_second)
            scale
            0
      }
  }

-- The number is `number / divisor`, times 10 to the power `exponent`. It is brought to six
-- digits before the point.
fn six_digits (rounds : Nat) (number : Int) (divisor : Int) (exponent : Int) : Bytes =
  match rounds {
    Zero ↦ b"0";
    Suc fewer ↦
      match leq_int (mul_int 1000000 divisor) number {
        True ↦ six_digits fewer number (mul_int 10 divisor) (add_int exponent 1);
        False ↦
          match leq_int (mul_int 100000 divisor) number {
            False ↦ six_digits fewer (mul_int number 10) divisor (sub_int exponent 1);
            True ↦
              let digits : Int =
                nearest number divisor
              in
                match eq_int digits 1000000 {
                  True ↦ general 100000 (add_int exponent 1);
                  False ↦ general digits exponent
                }
          }
      }
  }

-- Six digits times 10 to the power `exponent` nanoseconds, as C writes it with `%g`. The
-- first digit stands for 10 to the power `exponent` + 5 - 9 seconds.
fn general (digits : Int) (exponent : Int) : Bytes =
  let first : Int =
    sub_int exponent 4
  in
    match bool_or (leq_int first (sub_int 0 5)) (leq_int 6 first) {
      True ↦
        bytes_join
          (Cons Bytes (first_octets 1 (decimal digits))
          (Cons Bytes (after_point (rest_from 1 (decimal digits)))
          (Cons Bytes (power_text first)
          (Nil Bytes))));
      False ↦
        match leq_int 0 first {
          True ↦
            bytes_concat
              (first_octets (add_int first 1) (decimal digits))
              (after_point (rest_from (add_int first 1) (decimal digits)));
          False ↦
            bytes_concat
              b"0"
              (after_point
                (bytes_concat (filled 48 (sub_int (sub_int 0 first) 1)) (decimal digits)))
        }
    }

fn power_text (power : Int) : Bytes =
  match leq_int 0 power {
    True ↦ bytes_concat b"e+" (two_digits power);
    False ↦ bytes_concat b"e-" (two_digits (sub_int 0 power))
  }

fn two_digits (number : Int) : Bytes =
  match leq_int number 9 {
    True ↦ bytes_concat b"0" (decimal number);
    False ↦ decimal number
  }

fn rest_from (count : Int) (text : Bytes) : Bytes =
  match bytes_slice text count (sub_int (bytes_length text) count) {
    None ↦ b"";
    Some rest ↦ rest
  }

-- The digits after the point without the zeros at their end, and the point if any is left.
fn after_point (digits : Bytes) : Bytes =
  match without_zeros (turned UInt8 (bytes_to_list digits) (Nil UInt8)) {
    Nil ↦ b"";
    Cons last more ↦
      bytes_concat b"." (list_to_bytes (turned UInt8 (Cons UInt8 last more) (Nil UInt8)))
  }

fn without_zeros (digits : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ digits;
    Cons first rest ↦
      match is_same first 48 {
        True ↦ without_zeros rest;
        False ↦ digits
      }
  }

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

## Messages

```ken
proc print_text (text : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λsent.
      match sent {
        Ok _ ↦ host_pure FullAccess ExitCode ExitCode.Success;
        Err cause ↦
          match is_errno 32 cause {
            True ↦ host_pure FullAccess ExitCode (ExitCode.Failure 1);
            False ↦ complain (bytes_concat b"write error: " (io_error_text cause))
          }
      })

proc report (message : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console
    FullAccess
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"dd: " message b"\n"))

proc report_each
      (messages : List Bytes)
    : HostIO FullAccess (Result IOError Unit)
    visits [Console] =
  match messages {
    Nil ↦ host_pure FullAccess (Result IOError Unit) (Ok IOError Unit MkUnit);
    Cons first rest ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        (Result IOError Unit)
        (report first)
        (λ_. report_each rest)
  }

proc ignored
      (saying : HostIO FullAccess (Result IOError Unit))
    : HostIO FullAccess Unit
    visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit saying (λ_. host_pure FullAccess Unit MkUnit)

proc say_if (wanted : Bool) (message : Bytes) : HostIO FullAccess Unit visits [Console] =
  match wanted {
    False ↦ host_pure FullAccess Unit MkUnit;
    True ↦ ignored (report message)
  }

proc complain (message : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 1))

fn with_hint (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'dd --help' for more information."

fn is_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)
```

## Exit codes

- **0:** The copy was made, or `--help` or `--version` was printed.
- **1:** An operand was refused, or a file could not be opened, read or written.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C` on ext4. All but the last have
test rows:

- **`conv=ascii`, `ebcdic`, `ibm` and `noerror`, `status=progress`,** and the
  flags `direct`, `directory`, `dsync`, `noatime`, `nocache`, `noctty`,
  `nofollow`, `nonblock` and `sync` are refused, and so are `append` and
  `seek_bytes` for the input and `count_bytes` and `skip_bytes` for the output.
  The message names the operand, the exit code is 1, and no file is touched.
- **`seek`, `fsync` and `fdatasync` without `of`** are refused. The host cannot
  move in standard output or wait for the disk there.
- **`ibs` above 65,536 on standard input.** [What is refused](#what-is-refused)
  says why `count`, `skip`, `conv=sync` and `conv=sparse` need `iflag=fullblock`
  then. In a plain copy the octets are GNU's, but the numbers of blocks at the
  end can differ.
- **A block of more than 1 GiB** is refused, unless `count=0`. GNU takes it if
  the system has the memory.
- **An offset that the file system does not have,** which on ext4 is one above
  about 2^44. GNU moves there, reports `cannot seek: Invalid argument` or
  `cannot skip: Invalid argument`, and exits 1. The host has no such move and
  does not name the limit. If there are octets to write, the write fails. With
  `count=0` the file cannot be cut there, which is reported with exit 1, and
  only GNU's second message is missing. With `count=0 conv=notrunc` there is no
  message and the exit code is 0. A `skip` that far prints
  `cannot skip to specified offset` and exits 0.
- **A file that cannot be cut at `seek`** makes the exit code 1. GNU exits 0 if
  it can still move there, as when `ulimit -f` sets the limit.
- **`skip` of 2^63 octets or more on standard input** prints
  `cannot skip to specified offset`, as GNU does for a pipe. For a file GNU says
  `cannot skip: Value too large for defined data type` and exits 1.
  `RT-CONSOLE-STANDARD-INPUT-METADATA` would lift this.
- **`oflag=append` looks for the name at every block.** GNU goes on with the file
  that it opened. If the name goes to another file while the tool runs, the
  blocks after that go to the other file. If the file is removed, a new one is
  made. No octet that the tool reports as written is lost by that. If the file
  may no longer be written, or was made read-only by the `umask`, the tool says
  `Permission denied` and exits 1. With `fsync` it waits for the file that it
  opened and for the one that has the name at the end, and reports it if there
  is none.
- **`skip_bytes` with a part of a block, from a pipe.** GNU then warns of a
  `partial read` if a whole block follows, although no more was asked for. It
  does not warn if standard input is a file. The tool cannot tell which it has
  and warns only if a read gives less than was asked for. `RT-CONSOLE-STANDARD-INPUT-METADATA` would lift this.
- **`of` as a pipe or a terminal.** With `seek` the tool begins to write at
  once. GNU reads from a pipe what it is to skip, and so waits for ever if
  nobody else writes to it. With `oflag=append` the tool prints `Illegal seek`
  and exits 1, since the host appends only to a file with offsets. GNU writes.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool stops and exits 1.
- **Closed standard streams.** A closed standard input reads as empty, and a
  closed standard output is not reported. GNU reports both.
- **`--help` and `--version`** print this tool's own text.
- **Sizes out of reach.** After 2^54 - 1 blocks the tool gives up with a message
  and exit code 1. A block takes about 23 ms, so that is 13 million years away,
  and it has no row.

## Time and memory

One run each with a debug build of `ken`, on a busy machine, from one file to
another. The time is processor time, and about 14 s of each run is checking the
program.

| Operands | File | Time | Peak memory |
|---|---|---:|---:|
| `bs=1` | 1 octet | 15 s | 102 MiB |
| `bs=1` | 1 KiB | 38 s | 102 MiB |
| `bs=512` | 64 KiB | 22 s | 102 MiB |
| `bs=512` | 256 KiB | 43 s | 102 MiB |
| `bs=64K` | 256 KiB | 31 s | 169 MiB |
| `bs=64K` | 1 MiB | 80 s | 182 MiB |
| `ibs=512 obs=64K` | 64 KiB | 21 s | 157 MiB |
| `bs=512 conv=ucase` | 64 KiB | 45 s | 105 MiB |
| `bs=512 cbs=80 conv=block` | 64 KiB | 42 s | 105 MiB |

A block costs about 23 ms, and each octet about 60 µs more. A conversion adds
about 350 µs for each octet. The memory depends on the size of a block. The
length of the file adds only the levels of the loop, one each time it doubles
and at most 54. A level keeps a state that can hold a block.

## Authoring findings

- **A transfer costs time for each octet in the interpreter.** The host answers
  each read and write with a count that is built one step at a time. So large
  blocks are not much faster than small ones, and `examples/cp` is as slow.
- **The host has no way to move in a file without reading or writing,** and does
  not name the largest offset of a file system. So the tool cannot give GNU's
  answer for an offset beyond it.
- **No open file can append.** No `ResourceOpenMode` opens for appending, and
  `append_file` takes a name. So the tool holds the file open and still has to
  find it again for every block.
- **Standard input has neither a kind nor a size.** A file and a pipe look the
  same to the tool. `RT-CONSOLE-STANDARD-INPUT-METADATA` brings that.
- **`sync` waits for all of a file.** There is no form for the octets alone, so
  `fdatasync` does the same as `fsync` here.
- **A function without effects may not name a procedure,** not even to put it
  into a value. So `Source` says what is read, and `read_some` looks at it.
- **The law about joining needs no axiom of its own,** since
  `Data.Binary.BytesJoin` proves what `bytes_join` gives. No package has a law
  about `bytes_slice`. So a piece that is cut goes octet by octet, where the
  proof can follow it.
- **The tool builds natively.** `ken native-build` took 62 s of processor time. The
  program gives what GNU `dd` gave in the 565 recorded rows that need no other
  program, no limit of their own and one piece of input at most: output, messages,
  files, modes and exit status. The seconds and the rate in the last line were not
  compared. The rows of this tool's test run it in the interpreter only.
- **Copied code.** The loop that starts with one turn and doubles, and the
  reader of numbers with units, follow `examples/tail`. No catalog package holds
  them.
