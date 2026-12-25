# `split`: cut a file into pieces

`split [OPTION]... [FILE [PREFIX]]` cuts FILE into pieces of 1000 lines, as GNU
`split` 9.7 does with `LC_ALL=C`. Each piece goes to a file of its own, or with
`--filter` to the standard input of a command of its own. With no FILE, or when
FILE is `-`, it reads standard input. Run it from the filesystem grant root:

```sh
ken run examples/split/split.ken.md -- [OPTION]... [FILE [PREFIX]]
```

| Option | Meaning |
|---|---|
| `-l N`, `--lines=N` | N lines a piece |
| `-b SIZE`, `--bytes=SIZE` | SIZE octets a piece |
| `-a N`, `--suffix-length=N` | suffixes of exactly N; 0 means the default |
| `-d` | suffixes of digits instead of letters |
| `--additional-suffix=S` | S after each name |
| `--filter=COMMAND` | run COMMAND for each piece, with the name in `FILE` |

The pieces are named PREFIX and a suffix, `xaa`, `xab` and so on. PREFIX is `x`
unless it is given.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Long options](#long-options)
4. [Numbers and sizes](#numbers-and-sizes)
5. [Names](#names)
6. [Reading the input](#reading-the-input)
7. [Cutting](#cutting)
8. [One piece after another](#one-piece-after-another)
9. [A piece in a file](#a-piece-in-a-file)
10. [A piece for a command](#a-piece-for-a-command)
11. [How a command ended](#how-a-command-ended)
12. [Loops](#loops)
13. [Messages](#messages)
14. [Exit codes](#exit-codes)
15. [Divergences from GNU](#divergences-from-gnu)
16. [Authoring findings](#authoring-findings)

## The entry point

The program writes files under the working directory and runs commands, so it
declares `program capabilities FS AFull FollowWithinScope, Process`. It reads
and writes through a symbolic link that stays there. A command that it runs is
outside Ken's capability confinement; the declaration acknowledges that.

`main` reads all the options, then opens the input, and only then makes the
first piece.

```ken
program capabilities FS AFull FollowWithinScope, Process

import Capability.Console.Text (read, write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Child
  (ChildInherit,
    ChildPipe,
    SpawnPlan,
    close_pipe_write,
    spawn_plan,
    take_stdin,
    wait_child,
    withChild,
    with_environment,
    with_stderr,
    with_stdin,
    with_stdout,
    write_pipe)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.Process.Signal (signal_name_table)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, freeze, thaw, transfer_count_int)

import Capability.System.ErrorText (errno_text, io_error_text)

import Capability.System.IO (readAt, writeBytesAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (filter, map, reverse)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind)

import Data.Numeric.FixedWidth (intToUInt8)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

import Data.Text.Translate (byte_member)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Process, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match invocation argv {
            Err refusal ↦ complain refusal (ExitCode.Failure 1);
            Ok job ↦ with_buffer (split_input cap env job)
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
is an operand. Letters may share a cluster, and a letter with a value takes the
rest of its cluster or the next argument. The arguments are read in order, so
the first one that is refused is the one reported. `-l` and `-b` may be given
once in all. The other options may be repeated, and the last one counts.

```ken
data Measure = LinesLeft Int | OctetsLeft Int

-- The measure, the suffix length with 0 for the default, whether suffixes are
-- digits, the additional suffix, the command, and the operands, newest first.
data Settings = MkSettings (Option Measure) Int Bool Bytes (Option Bytes) (List Bytes)

const no_settings : Settings = MkSettings (None Measure) 0 False b"" (None Bytes) (Nil Bytes)

data Valued = LinesOption | BytesOption | LengthOption | SuffixOption | FilterOption

-- What one argument leaves: settings to go on with, an option that still needs
-- its value with the message for a missing one, or a message.
data Step = Continue Settings | WantsValue Valued Settings Bytes | Stop Bytes

-- The measure, the names, the prefix, the additional suffix, the command and
-- FILE.
data Job = MkJob Measure Names Bytes Bytes (Option Bytes) Bytes

fn invocation (argv : List Bytes) : Result Bytes Job =
  match read_options no_settings argv {
    Err refusal ↦ Err Bytes Job refusal;
    Ok settings ↦ settled settings
  }

fn read_options (seen : Settings) (argv : List Bytes) : Result Bytes Settings =
  match argv {
    Nil ↦ Ok Bytes Settings seen;
    Cons first rest ↦
      match first {
        b"--" ↦ Ok Bytes Settings (with_operands seen rest);
        _ ↦
          match read_argument seen first {
            Stop refusal ↦ Err Bytes Settings refusal;
            Continue settings ↦ read_options settings rest;
            WantsValue option settings missing ↦
              match rest {
                Nil ↦ Err Bytes Settings missing;
                Cons value more ↦
                  match with_value option settings value {
                    Err refusal ↦ Err Bytes Settings refusal;
                    Ok changed ↦ read_options changed more
                  }
              }
          }
      }
  }

fn read_argument (seen : Settings) (argument : Bytes) : Step =
  match bytes_to_list argument {
    Nil ↦ Continue (with_operand seen argument);
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Continue (with_operand seen argument);
            Cons second name ↦
              match second {
                45 ↦ read_long seen argument (split_value name);
                _ ↦ read_letters seen rest
              }
          };
        _ ↦ Continue (with_operand seen argument)
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        97 ↦ read_valued LengthOption seen letter more;
        98 ↦ read_valued BytesOption seen letter more;
        100 ↦ read_letters (with_digits seen) more;
        108 ↦ read_valued LinesOption seen letter more;
        _ ↦
          match byte_member (bytes_to_list b"0123456789Centux") letter {
            True ↦ Stop (unsupported_option (bytes_concat b"-" (single letter)));
            False ↦ Stop (with_help (around b"invalid option -- '" (single letter) b"'"))
          }
      }
  }

fn read_valued
      (option : Valued) (seen : Settings) (letter : UInt8) (attached : List UInt8)
    : Step =
  match attached {
    Nil ↦
      WantsValue
        option
        seen
        (with_help (around b"option requires an argument -- '" (single letter) b"'"));
    Cons _ _ ↦ continued (with_value option seen (list_to_bytes attached))
  }

fn continued (changed : Result Bytes Settings) : Step =
  match changed {
    Err refusal ↦ Stop refusal;
    Ok settings ↦ Continue settings
  }

fn single (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))
```

A value is checked as soon as it is read. A second `-l` or `-b` is refused
before its value is looked at.

```ken
fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Bytes Settings =
  match seen {
    MkSettings measure width digits extra command operands ↦
      match option {
        LinesOption ↦ measured b"lines" LinesLeft (parse_count value) seen value;
        BytesOption ↦ measured b"bytes" OctetsLeft (parse_size value) seen value;
        LengthOption ↦
          match parse_count value {
            None ↦ Err Bytes Settings (invalid b"invalid suffix length: " value b"");
            Some length ↦
              match leq_int length length_limit {
                False ↦
                  Err
                    Bytes
                    Settings
                    (invalid b"invalid suffix length: " value b": more than the limit of 255");
                True ↦
                  Ok Bytes Settings (MkSettings measure length digits extra command operands)
              }
          };
        SuffixOption ↦
          match byte_member (bytes_to_list value) 47 {
            True ↦
              Err
                Bytes
                Settings
                (with_help
                  (around
                    b"invalid suffix "
                    (quote_operand_bytes value)
                    b", contains directory separator"));
            False ↦ Ok Bytes Settings (MkSettings measure width digits value command operands)
          };
        FilterOption ↦
          Ok Bytes Settings (MkSettings measure width digits extra (Some Bytes value) operands)
      }
  }

fn measured
      (what : Bytes)
      (measure_of : Int → Measure)
      (parsed : Option Int)
      (seen : Settings)
      (value : Bytes)
    : Result Bytes Settings =
  match seen {
    MkSettings measure width digits extra command operands ↦
      match measure {
        Some _ ↦ Err Bytes Settings (with_help b"cannot split in more than one way");
        None ↦
          match positive parsed {
            None ↦
              Err Bytes Settings (invalid (around b"invalid number of " what b": ") value b"");
            Some number ↦
              Ok
                Bytes
                Settings
                (MkSettings
                  (Some Measure (measure_of number))
                  width
                  digits
                  extra
                  command
                  operands)
          }
      }
  }

fn positive (parsed : Option Int) : Option Int =
  match parsed {
    None ↦ None Int;
    Some number ↦
      match leq_int number 0 {
        True ↦ None Int;
        False ↦ Some Int number
      }
  }

fn invalid (before : Bytes) (value : Bytes) (after : Bytes) : Bytes =
  message (around before (quote_operand_bytes value) after)

fn with_digits (seen : Settings) : Settings =
  match seen {
    MkSettings measure width _ extra command operands ↦
      MkSettings measure width True extra command operands
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings measure width digits extra command operands ↦
      MkSettings measure width digits extra command (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }
```

The operands are counted when all the options have been read.

```ken
fn settled (settings : Settings) : Result Bytes Job =
  match settings {
    MkSettings measure width digits extra command operands ↦
      let job : Bytes → Bytes → Job =
        λfile prefix.
          MkJob
            (match measure {
              None ↦ LinesLeft 1000;
              Some given ↦ given
            })
            (first_names digits width)
            prefix
            extra
            command
            file
      in
        match reverse Bytes operands {
          Nil ↦ Ok Bytes Job (job b"-" b"x");
          Cons file more ↦
            match more {
              Nil ↦ Ok Bytes Job (job file b"x");
              Cons prefix others ↦
                match others {
                  Nil ↦ Ok Bytes Job (job file prefix);
                  Cons other _ ↦
                    Err
                      Bytes
                      Job
                      (with_help (bytes_concat b"extra operand " (quote_operand_bytes other)))
                }
            }
        }
  }
```

## Long options

A long option may be shortened to any prefix that fits one name only, so
`--by=3` is `--bytes=3`. The table also holds GNU's other names, so that a
prefix is as ambiguous here as it is in GNU, and so that each is refused by
name. It is in the order in which GNU lists the names when a prefix is
ambiguous.

```ken
data LongKind = LongValued Valued | LongDigits | LongUnsupported

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--bytes" (LongValued BytesOption))
    (Cons LongName (MkLongName b"--lines" (LongValued LinesOption))
    (Cons LongName (MkLongName b"--line-bytes" LongUnsupported)
    (Cons LongName (MkLongName b"--number" LongUnsupported)
    (Cons LongName (MkLongName b"--elide-empty-files" LongUnsupported)
    (Cons LongName (MkLongName b"--unbuffered" LongUnsupported)
    (Cons LongName (MkLongName b"--suffix-length" (LongValued LengthOption))
    (Cons LongName (MkLongName b"--additional-suffix" (LongValued SuffixOption))
    (Cons LongName (MkLongName b"--numeric-suffixes" LongDigits)
    (Cons LongName (MkLongName b"--hex-suffixes" LongUnsupported)
    (Cons LongName (MkLongName b"--filter" (LongValued FilterOption))
    (Cons LongName (MkLongName b"--verbose" LongUnsupported)
    (Cons LongName (MkLongName b"--separator" LongUnsupported)
    (Cons LongName (MkLongName b"--help" LongUnsupported)
    (Cons LongName (MkLongName b"--version" LongUnsupported)
    (Nil LongName)))))))))))))))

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

fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      let name : Bytes =
        bytes_concat b"--" (list_to_bytes octets)
      in
        match filter LongName (is_named name) long_names {
          Cons exact _ ↦ chosen seen exact value;
          Nil ↦
            match filter LongName (is_shortened name) long_names {
              Nil ↦ Stop (with_help (around b"unrecognized option '" argument b"'"));
              Cons only more ↦
                match more {
                  Nil ↦ chosen seen only value;
                  Cons _ _ ↦
                    Stop
                      (with_help
                        (bytes_concat
                          (around b"option '" argument b"' is ambiguous; possibilities:")
                          (possibilities (Cons LongName only more))))
                }
            }
        }
  }

fn chosen (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongUnsupported ↦ Stop (unsupported_option name);
        LongDigits ↦
          match value {
            None ↦ Continue (with_digits seen);
            Some _ ↦ Stop (unsupported_option (bytes_concat name b"=FROM"))
          };
        LongValued option ↦
          match value {
            Some given ↦ continued (with_value option seen given);
            None ↦
              WantsValue
                option
                seen
                (with_help (around b"option '" name b"' requires an argument"))
          }
      }
  }

fn is_named (name : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName known _ ↦ bytes_deceq_eq known name
  }

fn is_shortened (name : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName known _ ↦ bytes_deceq_eq (part known 0 (bytes_length name)) name
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }
```

## Numbers and sizes

A number is decimal digits. As in GNU, blanks and one `+` may come before them.
A SIZE may end in a unit, and a unit with nothing before it means one of it: `b`
is 512, a letter is a power of 1024, also written with `iB`, and a letter with
`B` is a power of 1000. `K` and `M` may be small.

Numbers are `Int`, which has no largest value, so a large count or size needs no
limit. Only the suffix length becomes a list. It is compared with
`length_limit` before that. The limit is the length of the longest file name
that Linux takes.

```ken
const length_limit : Int = 255

-- Whether there was a digit, the number, and what follows it.
data Digits = MkDigits Bool Int (List UInt8)

fn read_digits (started : Bool) (number : Int) (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits started number text;
    Cons octet rest ↦
      let digit : Int =
        sub_int (uint8_to_int octet) 48
      in
        match leq_int 0 digit {
          False ↦ MkDigits started number text;
          True ↦
            match leq_int digit 9 {
              False ↦ MkDigits started number text;
              True ↦ read_digits True (add_int (mul_int number 10) digit) rest
            }
        }
  }

fn read_number (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits False 0 text;
    Cons first rest ↦
      match byte_member (bytes_to_list b" \t\n\x0b\x0c\r") first {
        True ↦ read_number rest;
        False ↦
          match first {
            43 ↦ read_digits False 0 rest;
            _ ↦ read_digits False 0 text
          }
      }
  }

fn parse_count (text : Bytes) : Option Int =
  match read_number (bytes_to_list text) {
    MkDigits started number rest ↦
      match started {
        False ↦ None Int;
        True ↦
          match rest {
            Nil ↦ Some Int number;
            Cons _ _ ↦ None Int
          }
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
        match byte_member (bytes_to_list unit) letter {
          True ↦ Some Int product;
          False ↦ scaled product base letter larger
        }
  }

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

## Names

A suffix is a number written in the letters `a` to `z`, or in digits. With `-a`
it has a fixed length, and the names run out after the last one.

Without `-a` a suffix starts with two letters and grows, in such a way that the
names still sort in the order of the pieces. The first letter of the growing
part never becomes `z`. When it would, that `z` joins a fixed lead, and the
growing part starts again from `a`, one letter longer. So `yz` is followed by
`zaaa`, and `zyzz` by `zzaaaa`.

```ken
-- The alphabet, whether suffixes grow, the lead, and the index of each letter
-- after it, the last letter first.
data Names = MkNames Bytes Bool Bytes (List Int)

fn first_names (digits : Bool) (width : Int) : Names =
  let alphabet : Bytes =
    match digits {
      True ↦ b"0123456789";
      False ↦ b"abcdefghijklmnopqrstuvwxyz"
    }
  in
    match width {
      0 ↦ MkNames alphabet True b"" (Cons Int 0 (Cons Int 0 (Nil Int)));
      _ ↦ MkNames alphabet False b"" (zeros length_places width)
    }

-- A list of `width` zeros, for a width that is not above `places`.
fn zeros (places : Nat) (width : Int) : List Int =
  match places {
    Zero ↦ Nil Int;
    Suc fewer ↦
      match leq_int width 0 {
        True ↦ Nil Int;
        False ↦ Cons Int 0 (zeros fewer (sub_int width 1))
      }
  }

-- 256, which is not below `length_limit`.
const length_places : Nat = mul sixteen sixteen

const sixteen : Nat = mul four four

const four : Nat = Suc (Suc (Suc (Suc Zero)))

fn suffix_text (names : Names) : Bytes =
  match names {
    MkNames alphabet _ lead indices ↦ bytes_concat lead (letters alphabet indices b"")
  }

fn letters (alphabet : Bytes) (indices : List Int) (after : Bytes) : Bytes =
  match indices {
    Nil ↦ after;
    Cons index rest ↦ letters alphabet rest (bytes_concat (part alphabet index 1) after)
  }

-- The names after this one, or None when there are no more.
fn next_names (names : Names) : Option Names =
  match names {
    MkNames alphabet grows lead indices ↦
      let last : Int =
        sub_int (bytes_length alphabet) 1
      in
        match increased last indices {
          None ↦ None Names;
          Some following ↦
            match grows {
              False ↦ Some Names (MkNames alphabet grows lead following);
              True ↦
                match starts_at last following {
                  False ↦ Some Names (MkNames alphabet grows lead following);
                  True ↦
                    Some
                      Names
                      (MkNames
                        alphabet
                        grows
                        (bytes_concat lead (part alphabet last 1))
                        (Cons Int 0 (map Int Int (λ_. 0) following)))
                }
            }
        }
  }

fn increased (last : Int) (indices : List Int) : Option (List Int) =
  match indices {
    Nil ↦ None (List Int);
    Cons index rest ↦
      match eq_int index last {
        False ↦ Some (List Int) (Cons Int (add_int index 1) rest);
        True ↦
          match increased last rest {
            None ↦ None (List Int);
            Some carried ↦ Some (List Int) (Cons Int 0 carried)
          }
      }
  }

-- Whether the first letter, which is the last of the indices, is `index`.
fn starts_at (index : Int) (indices : List Int) : Bool =
  match reverse Int indices {
    Nil ↦ False;
    Cons first _ ↦ eq_int first index
  }
```

## Reading the input

The input arrives in chunks of at most 4096 octets. A chunk that crosses the end
of a piece is cut there, and its rest is held for the next piece. So the tool
holds one chunk of input and never a whole piece, however long a piece or a line
is.

```ken
const chunk_capacity : Int = 4096

data Chunk = EndOfInput | Octets Bytes | ReadFailed Bytes

-- Reads the chunk at an offset. Standard input ignores the offset.
const Source : Type = Int → HostIO AFull Chunk

-- Octets that were read and are not used yet, and the offset of the next read.
data Supply = MkSupply Bytes Int

data Pull = Drained | Pulled Bytes Int | PullFailed Bytes

proc pull (source : Source) (supply : Supply) : HostIO AFull Pull visits [FS, Console] =
  match supply {
    MkSupply held offset ↦
      match held {
        b"" ↦
          host_bind
            AFull
            Chunk
            Pull
            (source offset)
            (λobserved.
              host_pure
                AFull
                Pull
                (match observed {
                  EndOfInput ↦ Drained;
                  ReadFailed why ↦ PullFailed why;
                  Octets octets ↦ Pulled octets (add_int offset (bytes_length octets))
                }));
        _ ↦ host_pure AFull Pull (Pulled held offset)
      }
  }

proc stdin_chunk (_offset : Int) : HostIO AFull Chunk visits [Console] =
  host_bind
    AFull
    (Result IOError ReadResult)
    Chunk
    (host_console AFull (Result IOError ReadResult) (read ConsoleStream.Stdin chunk_capacity))
    (λobserved.
      host_pure
        AFull
        Chunk
        (match observed {
          Err cause ↦ ReadFailed (io_error_text cause);
          Ok ReadResult.Eof ↦ EndOfInput;
          Ok (ReadResult.Chunk octets) ↦ Octets octets
        }))

proc file_chunk
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO AFull Chunk
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError ReadProgress)
    Chunk
    (readAt AFull file offset buffer (MkBufferWindow 0 chunk_capacity))
    (λobserved.
      match observed {
        Err e ↦ host_pure AFull Chunk (ReadFailed (resource_reason e));
        Ok ReadProgress.ReadEof ↦ host_pure AFull Chunk EndOfInput;
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            AFull
            (Result ResourceError Bytes)
            Chunk
            (freeze AFull buffer span)
            (λfrozen.
              host_pure
                AFull
                Chunk
                (match frozen {
                  Err e ↦ ReadFailed (resource_reason e);
                  Ok octets ↦ Octets octets
                }))
      })
```

One buffer serves every read and every write, because a chunk leaves it as
`Bytes` before it is used again. A `withResource` or `withBuffer` whose release
fails keeps the body's error but not its value, so every body here returns its
result as an error.

GNU opens a directory and fails when it reads it, so that message has no
`cannot open`. The host refuses an empty name differently from GNU, so the tool
answers for one itself.

```ken
proc with_buffer
      (body : BufferHandle → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Process, Console] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      AFull
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer. as_error ExitCode (body buffer)))
    (λdone.
      match done {
        Err e ↦ complain (message (resource_reason e)) (ExitCode.Failure 1);
        Ok bracket ↦
          match bracket_end ExitCode bracket {
            MkEnd code _ ↦
              match code {
                None ↦ host_pure AFull ExitCode (ExitCode.Failure 1);
                Some given ↦ host_pure AFull ExitCode given
              }
          }
      })

proc split_input
      (cap : Cap AFull) (env : Env) (job : Job) (buffer : BufferHandle)
    : HostIO AFull ExitCode
    visits [FS, Process, Console] =
  match job {
    MkJob _ _ _ _ _ file ↦
      match file {
        b"-" ↦ split_source cap env job buffer (λoffset. stdin_chunk offset) (None FileKey);
        b"" ↦ complain (cannot_open file IOError.NotFound) (ExitCode.Failure 1);
        _ ↦
          host_bind
            AFull
            (Result FileError (ResourceBracketResult ExitCode ExitCode))
            ExitCode
            (withResource
              AFull
              ExitCode
              ExitCode
              cap
              file
              ResourceOpenMode.ResourceRead
              (λopened. as_error ExitCode (split_file cap env job file buffer opened)))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦
                  complain (cannot_open file cause) (ExitCode.Failure 1);
                Ok bracket ↦ input_closed file (bracket_end ExitCode bracket)
              })
      }
  }

proc input_closed
      (file : Bytes) (ended : End ExitCode)
    : HostIO AFull ExitCode
    visits [Console] =
  match ended {
    MkEnd code unreleased ↦
      match unreleased {
        None ↦
          host_pure
            AFull
            ExitCode
            (match code {
              None ↦ ExitCode.Failure 1;
              Some given ↦ given
            });
        Some e ↦ complain (about file (resource_reason e)) (ExitCode.Failure 1)
      }
  }

proc split_file
      (cap : Cap AFull)
      (env : Env)
      (job : Job)
      (name : Bytes)
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
    : HostIO AFull ExitCode
    visits [FS, Process, Console] =
  host_bind
    AFull
    (Result IOError FileKey)
    ExitCode
    (key_of cap name)
    (λidentified.
      match identified {
        Err cause ↦ complain (about name (io_error_text cause)) (ExitCode.Failure 1);
        Ok key ↦ split_source cap env job buffer (file_chunk file buffer) (Some FileKey key)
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
      (r : Type) (action : HostIO AFull r)
    : HostIO AFull (ResourceBodyResult r r)
    visits [FS, Process, Console] =
  host_bind
    AFull
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure AFull (ResourceBodyResult r r) (ResourceBodyErr r r value))
```

## Cutting

`cut` finds where the current piece ends in a chunk. `CutAfter n` says that the
first `n` octets end the piece. `Uncut` says that the whole chunk belongs to it
and how much is left. A line is counted at its LF, so an input that does not end
in one has a last line all the same.

```ken
data Cut = CutAfter Int | Uncut Measure

fn cut (left : Measure) (chunk : Bytes) : Cut =
  match left {
    LinesLeft lines ↦ cut_lines (bytes_length chunk) lines (bytes_to_list chunk);
    OctetsLeft octets ↦
      match leq_int octets (bytes_length chunk) {
        True ↦ CutAfter octets;
        False ↦ Uncut (OctetsLeft (sub_int octets (bytes_length chunk)))
      }
  }

-- `length` is the whole chunk's.
fn cut_lines (length : Int) (lines : Int) (octets : List UInt8) : Cut =
  match octets {
    Nil ↦ Uncut (LinesLeft lines);
    Cons octet rest ↦
      match octet {
        10 ↦
          match lines {
            1 ↦ CutAfter (sub_int length (bytes_length (list_to_bytes rest)));
            _ ↦ cut_lines length (sub_int lines 1) rest
          };
        _ ↦ cut_lines length lines rest
      }
  }

fn part (octets : Bytes) (start : Int) (length : Int) : Bytes =
  match bytes_slice octets start length {
    None ↦ octets;
    Some found ↦ found
  }
```

`feed` gives one piece its octets, through a writer that takes the offset in the
piece and the octets. A writer that answers `ReaderGone` is not called again,
and the rest of the piece is read and dropped.

```ken
data Written = Kept | ReaderGone | Lost Bytes

const Writer : Type = Int → Bytes → HostIO AFull Written

-- Where the next piece starts, or the message that ends the run.
data Feed = Fed Supply | FeedFailed Bytes

-- What is left of the piece, how much of it is written, whether the writer
-- still takes octets, and the supply.
data Feeding = MkFeeding Measure Int Bool Supply

proc feed
      (input : Bytes)
      (name : Bytes)
      (source : Source)
      (writer : Writer)
      (left : Measure)
      (supply : Supply)
    : HostIO AFull Feed
    visits [FS, Process, Console] =
  repeat
    Feeding
    Feed
    (feed_chunk input name source writer)
    endless
    (MkFeeding left 0 True supply)
    (λ_. host_pure AFull Feed (FeedFailed (about input (errno_text 27))))

proc feed_chunk
      (input : Bytes) (name : Bytes) (source : Source) (writer : Writer) (feeding : Feeding)
    : HostIO AFull (Turn Feeding Feed)
    visits [FS, Process, Console] =
  match feeding {
    MkFeeding left offset listening supply ↦
      host_bind
        AFull
        Pull
        (Turn Feeding Feed)
        (pull source supply)
        (λpulled.
          match pulled {
            Drained ↦ done Feeding Feed (Fed supply);
            PullFailed why ↦ done Feeding Feed (FeedFailed (about input why));
            Pulled chunk after ↦
              match cut left chunk {
                CutAfter length ↦
                  feed_part
                    name
                    writer
                    offset
                    listening
                    (part chunk 0 length)
                    (λ_.
                      Done
                        Feeding
                        Feed
                        (Fed
                          (MkSupply
                            (part chunk length (sub_int (bytes_length chunk) length))
                            after)));
                Uncut still ↦
                  feed_part
                    name
                    writer
                    offset
                    listening
                    chunk
                    (λlistens.
                      Again
                        Feeding
                        Feed
                        (MkFeeding
                          still
                          (add_int offset (bytes_length chunk))
                          listens
                          (MkSupply b"" after)))
              }
          })
  }

proc feed_part
      (name : Bytes)
      (writer : Writer)
      (offset : Int)
      (listening : Bool)
      (octets : Bytes)
      (after : Bool → Turn Feeding Feed)
    : HostIO AFull (Turn Feeding Feed)
    visits [FS, Process, Console] =
  match listening {
    False ↦ host_pure AFull (Turn Feeding Feed) (after False);
    True ↦
      host_bind
        AFull
        Written
        (Turn Feeding Feed)
        (writer offset octets)
        (λwritten.
          host_pure
            AFull
            (Turn Feeding Feed)
            (match written {
              Kept ↦ after True;
              ReaderGone ↦ after False;
              Lost why ↦ Done Feeding Feed (FeedFailed (about name why))
            }))
  }
```

## One piece after another

A piece is started only when there is an octet for it, so an empty input makes
no piece. Its name is taken then too, so names that run out are an error only if
there is more input.

```ken
-- The names from the next piece on, or None when they have run out.
data Splitting = MkSplitting (Option Names) Supply

data Piece = PieceDone Supply | PieceFailed Bytes ExitCode

proc split_source
      (cap : Cap AFull)
      (env : Env)
      (job : Job)
      (buffer : BufferHandle)
      (source : Source)
      (origin : Option FileKey)
    : HostIO AFull ExitCode
    visits [FS, Process, Console] =
  match job {
    MkJob measure names prefix extra command file ↦
      repeat
        Splitting
        ExitCode
        (split_piece
          prefix
          extra
          file
          source
          (λname supply.
            match command {
              None ↦ piece_to_file cap buffer origin file source measure name supply;
              Some text ↦ piece_to_command cap env buffer text file source measure name supply
            }))
        endless
        (MkSplitting (Some Names names) (MkSupply b"" 0))
        (λ_. complain (about file (errno_text 27)) (ExitCode.Failure 1))
  }

proc split_piece
      (prefix : Bytes)
      (extra : Bytes)
      (file : Bytes)
      (source : Source)
      (make : Bytes → Supply → HostIO AFull Piece)
      (splitting : Splitting)
    : HostIO AFull (Turn Splitting ExitCode)
    visits [FS, Process, Console] =
  match splitting {
    MkSplitting names supply ↦
      host_bind
        AFull
        Pull
        (Turn Splitting ExitCode)
        (pull source supply)
        (λpulled.
          match pulled {
            Drained ↦ done Splitting ExitCode ExitCode.Success;
            PullFailed why ↦ stopped (about file why) (ExitCode.Failure 1);
            Pulled chunk after ↦
              match names {
                None ↦ stopped (message b"output file suffixes exhausted") (ExitCode.Failure 1);
                Some current ↦
                  host_bind
                    AFull
                    Piece
                    (Turn Splitting ExitCode)
                    (make (around prefix (suffix_text current) extra) (MkSupply chunk after))
                    (λpiece.
                      match piece {
                        PieceFailed refusal code ↦ stopped refusal code;
                        PieceDone rest ↦
                          host_pure
                            AFull
                            (Turn Splitting ExitCode)
                            (Again Splitting ExitCode (MkSplitting (next_names current) rest))
                      })
              }
          })
  }

proc stopped
      (refusal : Bytes) (code : ExitCode)
    : HostIO AFull (Turn Splitting ExitCode)
    visits [Console] =
  host_bind
    AFull
    ExitCode
    (Turn Splitting ExitCode)
    (complain refusal code)
    (λgiven. done Splitting ExitCode given)
```

## A piece in a file

Opening a piece's file empties it, so a piece's name must not belong to the
input. Before each piece the tool compares the inode and device of the two, and
stops if they are equal. It also stops if it cannot tell: only a name that does
not exist yet is taken to be free without a comparison. A program cannot ask for
the inode of its standard input, so there the check is left out.

Both files are looked up by name: the input once, after it is opened, and the
piece just before it is opened. A name that is a symbolic link stands for the
file that it leads to: if `xaa` leads to `f`, then `split f` stops. The host has no operation that compares the open
input with the file that is about to be emptied. So the check holds only while
no other process changes these names. If one renames or links a file between the
opening of the input and its lookup, or between the lookup of the piece and its
opening, the piece's name can lead to the input without the tool noticing, and
the input is emptied.

```ken
-- The inode, then the device major and minor.
data FileKey = MkFileKey Int Int Int

fn file_key (metadata : FileMetadata) : Result IOError FileKey =
  match metadata_inode metadata {
    None ↦ Err IOError FileKey IOError.Unsupported;
    Some number ↦
      Ok
        IOError
        FileKey
        (MkFileKey number (metadata_device_major metadata) (metadata_device_minor metadata))
  }

proc key_of
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError FileKey)
    visits [FS] =
  host_bind
    AFull
    (Result FileError FileMetadata)
    (Result IOError FileKey)
    (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap path))
    (λobserved.
      match observed {
        Err (MkFileError _ _ cause) ↦
          host_pure AFull (Result IOError FileKey) (Err IOError FileKey cause);
        Ok metadata ↦
          match is_link (metadata_kind metadata) {
            False ↦ host_pure AFull (Result IOError FileKey) (file_key metadata);
            True ↦ key_of_target cap path
          }
      })

fn is_link (kind : FileKind) : Bool =
  match kind {
    FileKind.KFile ↦ False;
    FileKind.KDirectory ↦ False;
    FileKind.KSymlink ↦ True;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

-- `file_metadata` describes a link itself. An open for metadata follows it.
proc key_of_target
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError FileKey)
    visits [FS] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult (Option FileMetadata) (Option FileMetadata)))
    (Result IOError FileKey)
    (withResource
      AFull
      (Option FileMetadata)
      (Option FileMetadata)
      cap
      path
      ResourceOpenMode.ResourceMetadata
      described)
    (λdone_with.
      host_pure
        AFull
        (Result IOError FileKey)
        (match done_with {
          Err (MkFileError _ _ cause) ↦ Err IOError FileKey cause;
          Ok bracket ↦
            match bracket_end (Option FileMetadata) bracket {
              MkEnd found _ ↦
                match found {
                  Some (Some metadata) ↦ file_key metadata;
                  Some None ↦ Err IOError FileKey (IOError.Other 5);
                  None ↦ Err IOError FileKey (IOError.Other 5)
                }
            }
        }))

proc described
      (file : Resource ResourceKind.FsHandle)
    : HostIO AFull (ResourceBodyResult (Option FileMetadata) (Option FileMetadata))
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError FileMetadata)
    (ResourceBodyResult (Option FileMetadata) (Option FileMetadata))
    (resourceMetadata AFull file)
    (λobserved.
      host_pure
        AFull
        (ResourceBodyResult (Option FileMetadata) (Option FileMetadata))
        (ResourceBodyErr
          (Option FileMetadata)
          (Option FileMetadata)
          (match observed {
            Err _ ↦ None FileMetadata;
            Ok metadata ↦ Some FileMetadata metadata
          })))

fn same_file (left : FileKey) (right : FileKey) : Bool =
  match left {
    MkFileKey inode major minor ↦
      match right {
        MkFileKey inode1 major1 minor1 ↦
          match eq_int inode inode1 {
            False ↦ False;
            True ↦
              match eq_int major major1 {
                False ↦ False;
                True ↦ eq_int minor minor1
              }
          }
      }
  }

-- Why a piece may not be written, or None.
fn objection (origin : FileKey) (name : Bytes) (found : Result IOError FileKey) : Option Bytes =
  match found {
    Ok key ↦
      match same_file origin key {
        False ↦ None Bytes;
        True ↦
          Some
            Bytes
            (message
              (bytes_concat
                (shell_escape_always_bytes name)
                b" would overwrite input; aborting"))
      };
    Err cause ↦
      match cause_kind cause {
        Missing ↦ None Bytes;
        Directory ↦ Some Bytes (about name (io_error_text cause));
        ClosedPipe ↦ Some Bytes (about name (io_error_text cause));
        OtherCause ↦ Some Bytes (about name (io_error_text cause))
      }
  }

proc piece_to_file
      (cap : Cap AFull)
      (buffer : BufferHandle)
      (origin : Option FileKey)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
    : HostIO AFull Piece
    visits [FS, Process, Console] =
  match origin {
    None ↦ write_piece cap buffer input source measure name supply;
    Some key ↦
      host_bind
        AFull
        (Result IOError FileKey)
        Piece
        (key_of cap name)
        (λfound.
          match objection key name found {
            Some refusal ↦ host_pure AFull Piece (failed refusal);
            None ↦ write_piece cap buffer input source measure name supply
          })
  }

proc write_piece
      (cap : Cap AFull)
      (buffer : BufferHandle)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
    : HostIO AFull Piece
    visits [FS, Process, Console] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult Feed Feed))
    Piece
    (withResource
      AFull
      Feed
      Feed
      cap
      name
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
      (λfile.
        as_error Feed (feed input name source (write_file_part buffer file) measure supply)))
    (λdone_with.
      host_pure
        AFull
        Piece
        (match done_with {
          Err (MkFileError _ _ cause) ↦ failed (about name (io_error_text cause));
          Ok bracket ↦ file_piece name (bracket_end Feed bracket)
        }))

fn file_piece (name : Bytes) (ended : End Feed) : Piece =
  match ended {
    MkEnd fed unreleased ↦
      match unreleased {
        Some e ↦ failed (about name (resource_reason e));
        None ↦
          match fed {
            None ↦ failed (about name (errno_text 5));
            Some (Fed supply) ↦ PieceDone supply;
            Some (FeedFailed refusal) ↦ failed refusal
          }
      }
  }

fn failed (refusal : Bytes) : Piece = PieceFailed refusal (ExitCode.Failure 1)

proc write_file_part
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
      (offset : Int)
      (octets : Bytes)
    : HostIO AFull Written
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    Written
    (writeBytesAt AFull file offset buffer octets)
    (λwritten.
      host_pure
        AFull
        Written
        (match written {
          Err e ↦ Lost (resource_reason e);
          Ok _ ↦ Kept
        }))
```

## A piece for a command

The command runs as `$SHELL -c COMMAND`, or under `/bin/sh` when `SHELL` is not
set. It gets the tool's environment with `FILE` set to the piece's name. Every
`FILE` that was there before is left out, so there is only one. The command
writes to the tool's own standard output and error. The next command starts only
after this one has ended.

The command's standard input is a pipe. The tool writes the piece to it, closes
it so that the command sees its end, and waits. While the pipe is full the write
waits too, so a command may print as much as it likes before it reads.

```ken
proc piece_to_command
      (cap : Cap AFull)
      (env : Env)
      (buffer : BufferHandle)
      (command : Bytes)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
    : HostIO AFull Piece
    visits [FS, Process, Console] =
  let shell : Bytes =
    match lookup b"SHELL" env {
      None ↦ b"/bin/sh";
      Some path ↦ path
    }
  in
    host_bind
      AFull
      (Result ResourceError (ResourceBracketResult Piece Piece))
      Piece
      (withChild
        AFull
        Piece
        Piece
        cap
        (shell_plan shell command (with_file name env))
        (λchild.
          as_error Piece (feed_command buffer command input source measure name supply child)))
      (λspawned.
        host_pure
          AFull
          Piece
          (match spawned {
            Err e ↦
              failed
                (message
                  (bytes_concat
                    (around b"failed to run command: \"" shell b" -c ")
                    (around command b"\": " (resource_reason e))));
            Ok bracket ↦
              match bracket_end Piece bracket {
                MkEnd piece unreleased ↦
                  match unreleased {
                    Some e ↦ failed (about name (resource_reason e));
                    None ↦
                      match piece {
                        None ↦ failed (about name (errno_text 5));
                        Some given ↦ given
                      }
                  }
              }
          }))

fn shell_plan (shell : Bytes) (command : Bytes) (env : Env) : SpawnPlan =
  with_stderr
    (with_stdout
      (with_stdin
        (with_environment
          (spawn_plan
            shell
            (Cons
              Bytes
              (list_to_bytes (after_last_slash (bytes_to_list shell) (bytes_to_list shell)))
            (Cons Bytes b"-c"
            (Cons Bytes command
            (Nil Bytes)))))
          env)
        ChildPipe)
      (ChildInherit ConsoleStream.Stdout))
    (ChildInherit ConsoleStream.Stderr)

-- `name` is what follows the last slash seen so far.
fn after_last_slash (name : List UInt8) (path : List UInt8) : List UInt8 =
  match path {
    Nil ↦ name;
    Cons octet rest ↦
      match octet {
        47 ↦ after_last_slash rest rest;
        _ ↦ after_last_slash name rest
      }
  }

fn with_file (name : Bytes) (env : Env) : Env =
  Cons
    (Prod Bytes Bytes)
    (MkProd Bytes Bytes b"FILE" name)
    (filter (Prod Bytes Bytes) is_not_file env)

fn is_not_file (entry : Prod Bytes Bytes) : Bool =
  match entry {
    MkProd key _ ↦
      match key {
        b"FILE" ↦ False;
        _ ↦ True
      }
  }

fn lookup (name : Bytes) (env : Env) : Option Bytes =
  match env {
    Nil ↦ None Bytes;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          match bytes_deceq_eq key name {
            True ↦ Some Bytes value;
            False ↦ lookup name rest
          }
      }
  }

proc feed_command
      (buffer : BufferHandle)
      (command : Bytes)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
      (child : Resource ResourceKind.ChildProcess)
    : HostIO AFull Piece
    visits [FS, Process, Console] =
  host_bind
    AFull
    (Result ResourceError (Resource ResourceKind.PipeWrite))
    Piece
    (take_stdin AFull child)
    (λtaken.
      match taken {
        Err e ↦ host_pure AFull Piece (failed (about name (resource_reason e)));
        Ok pipe ↦
          host_bind
            AFull
            Feed
            Piece
            (feed input name source (write_pipe_part buffer pipe) measure supply)
            (λfed.
              match fed {
                FeedFailed refusal ↦ host_pure AFull Piece (failed refusal);
                Fed rest ↦
                  host_bind
                    AFull
                    (Result ResourceError Unit)
                    Piece
                    (close_pipe_write AFull pipe)
                    (λ_.
                      host_bind
                        AFull
                        (Result ResourceError ChildExit)
                        Piece
                        (wait_child AFull child)
                        (λwaited.
                          host_pure
                            AFull
                            Piece
                            (match waited {
                              Err e ↦ failed (about name (resource_reason e));
                              Ok status ↦ command_piece command name rest status
                            })))
              })
      })
```

A command may stop reading before the end of its piece, as `head -c1` does. The
write then reports `BrokenPipe`. That is not an error: the rest of the piece is
skipped, and the command's own exit status decides.

One write may take only a part of the octets, so the tool writes what is left
until nothing is. Each write takes at least one octet, and a chunk has at most
4096, so 12 doublings are enough.

```ken
proc write_pipe_part
      (buffer : BufferHandle)
      (pipe : Resource ResourceKind.PipeWrite)
      (_offset : Int)
      (octets : Bytes)
    : HostIO AFull Written
    visits [FS, Process, Console] =
  repeat
    Bytes
    Written
    (write_pipe_once buffer pipe)
    twelve
    octets
    (λ_. host_pure AFull Written Kept)

proc write_pipe_once
      (buffer : BufferHandle) (pipe : Resource ResourceKind.PipeWrite) (octets : Bytes)
    : HostIO AFull (Turn Bytes Written)
    visits [FS, Process] =
  host_bind
    AFull
    (Result ResourceError BufferSpan)
    (Turn Bytes Written)
    (thaw AFull buffer 0 octets)
    (λstaged.
      match staged {
        Err e ↦ done Bytes Written (Lost (resource_reason e));
        Ok span ↦
          host_bind
            AFull
            (Result ResourceError WriteProgress)
            (Turn Bytes Written)
            (write_pipe AFull pipe buffer span)
            (λwritten.
              host_pure
                AFull
                (Turn Bytes Written)
                (match written {
                  Err e ↦ Done Bytes Written (pipe_failure e);
                  Ok (WriteProgress.Wrote count) ↦ after_write octets (transfer_count_int count)
                }))
      })

fn after_write (octets : Bytes) (count : Int) : Turn Bytes Written =
  let left : Int =
    sub_int (bytes_length octets) count
  in
    match leq_int left 0 {
      True ↦ Done Bytes Written Kept;
      False ↦ Again Bytes Written (part octets count left)
    }

fn pipe_failure (failure : ResourceError) : Written =
  match failure {
    ResourceError.ResourceHostIO cause ↦
      match cause_kind cause {
        ClosedPipe ↦ ReaderGone;
        Missing ↦ Lost (resource_reason failure);
        Directory ↦ Lost (resource_reason failure);
        OtherCause ↦ Lost (resource_reason failure)
      };
    ResourceError.Closed ↦ Lost (resource_reason failure);
    ResourceError.MalformedResource ↦ Lost (resource_reason failure);
    ResourceError.RightNotHeld _ _ ↦ Lost (resource_reason failure);
    ResourceError.ReleaseFailed _ _ _ ↦ Lost (resource_reason failure);
    ResourceError.ResourceKindMismatch _ _ ↦ Lost (resource_reason failure);
    ResourceError.BufferLimit ↦ Lost (resource_reason failure);
    ResourceError.AllocationFailed ↦ Lost (resource_reason failure);
    ResourceError.InvalidOffset ↦ Lost (resource_reason failure);
    ResourceError.InvalidBounds ↦ Lost (resource_reason failure);
    ResourceError.NoProgress ↦ Lost (resource_reason failure);
    ResourceError.MappingLimit ↦ Lost (resource_reason failure)
  }
```

## How a command ended

A command that exits 0 ends its piece. One that SIGPIPE killed does too, because
it has written to a reader that went away. Any other end stops the run with a
message, and there is no further piece. The exit code is the command's, or
128 + N for a command that signal N killed.

```ken
fn command_piece (command : Bytes) (name : Bytes) (rest : Supply) (status : ChildExit) : Piece =
  match status {
    ChildExit.Exited code ↦
      match code {
        0 ↦ PieceDone rest;
        _ ↦
          PieceFailed
            (command_failed command name (bytes_concat b"exit " (decimal (uint8_to_int code))))
            (ExitCode.Failure code)
      };
    ChildExit.Signaled signal ↦
      match signal {
        13 ↦ PieceDone rest;
        _ ↦
          let number : Int =
            uint8_to_int signal
          in
            PieceFailed
              (command_failed command name (bytes_concat b"signal " (signal_name number)))
              (match intToUInt8 (add_int 128 number) {
                None ↦ ExitCode.Failure 255;
                Some code ↦ ExitCode.Failure code
              })
      }
  }

fn command_failed (command : Bytes) (name : Bytes) (how : Bytes) : Bytes =
  message
    (bytes_concat
      (around b"with FILE=" (shell_escape_bytes name) b", ")
      (around how b" from command: " command))
```

A signal's name comes from `Capability.Process.Signal`. Where two names share a
number the table's first is GNU's, except for 29, where GNU says `POLL`. The
real-time signals 34 to 64 are not in the table. GNU names them from the nearer
end, and prints the number for the two that the C library keeps for itself.

```ken
fn signal_name (number : Int) : Bytes =
  match number {
    29 ↦ b"POLL";
    34 ↦ b"RTMIN";
    64 ↦ b"RTMAX";
    _ ↦
      match filter (Prod (List UInt8) Nat) (is_numbered number) signal_name_table {
        Cons (MkProd name _) _ ↦ list_to_bytes name;
        Nil ↦
          match leq_int number 34 {
            True ↦ decimal number;
            False ↦
              match leq_int number 49 {
                True ↦ bytes_concat b"RTMIN+" (decimal (sub_int number 34));
                False ↦ bytes_concat b"RTMAX-" (decimal (sub_int 64 number))
              }
          }
      }
  }

fn is_numbered (number : Int) (entry : Prod (List UInt8) Nat) : Bool =
  match entry {
    MkProd _ known ↦ eq_int number (nat_int known)
  }

fn nat_int (n : Nat) : Int =
  match n {
    Zero ↦ 0;
    Suc smaller ↦ add_int 1 (nat_int smaller)
  }

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

## Loops

The pieces, the chunks of a piece and the writes of a chunk have no known
number. `repeat` runs a step until it says `Done`. It is structural recursion on
a depth, as in `Capability.System.IO.readRange`: each level runs the level below
it twice, so 54 levels allow `2^54` steps. Every step but the last uses at least
one octet, so an input shorter than `2^54` octets never gets there.

```ken
data Turn s r = Again s | Done r

proc repeat
      (s : Type)
      (r : Type)
      (step : s → HostIO AFull (Turn s r))
      (depth : Nat)
      (state : s)
      (next : s → HostIO AFull r)
    : HostIO AFull r
    visits [FS, Process, Console] =
  match depth {
    Suc half ↦ repeat s r step half state (λreached. repeat s r step half reached next);
    Zero ↦
      host_bind
        AFull
        (Turn s r)
        r
        (step state)
        (λturn.
          match turn {
            Done value ↦ host_pure AFull r value;
            Again reached ↦ next reached
          })
  }

fn done (s : Type) (r : Type) (value : r) : HostIO AFull (Turn s r) =
  host_pure AFull (Turn s r) (Done s r value)

const endless : Nat = mul six nine

const twelve : Nat = mul six two

const two : Nat = Suc (Suc Zero)

const six : Nat = Suc (Suc four)

const nine : Nat = Suc (Suc (Suc six))
```

## Messages

Every message is one line that starts with `split: `. The output file's name, or
FILE after a failed read, is quoted only when a shell would need it, by
`shell_escape_bytes`. The names in `cannot open` and `would overwrite input` are
always quoted, by `shell_escape_always_bytes`. An option's value and an extra
operand are quoted by `Data.Text.OperandQuote`. A message that cannot be written
does not change the exit code.

```ken
proc complain (text : Bytes) (code : ExitCode) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stderr text))
    (λ_. host_pure AFull ExitCode code)

fn message (text : Bytes) : Bytes = around b"split: " text b"\n"

fn with_help (text : Bytes) : Bytes =
  bytes_concat (message text) b"Try 'split --help' for more information.\n"

fn unsupported_option (name : Bytes) : Bytes =
  message (around b"unsupported option '" name b"'")

fn about (name : Bytes) (why : Bytes) : Bytes =
  message (around (shell_escape_bytes name) b": " why)

fn cannot_open (file : Bytes) (cause : IOError) : Bytes =
  let refusal : Bytes =
    message
      (bytes_concat
        (around b"cannot open " (shell_escape_always_bytes file) b" for reading: ")
        (io_error_text cause))
  in
    match cause_kind cause {
      Directory ↦ about file (io_error_text cause);
      Missing ↦ refusal;
      ClosedPipe ↦ refusal;
      OtherCause ↦ refusal
    }

-- The causes that the tool tells apart.
data CauseKind = Missing | Directory | ClosedPipe | OtherCause

fn cause_kind (cause : IOError) : CauseKind =
  match cause {
    IOError.NotFound ↦ Missing;
    IOError.NotDirectory ↦ OtherCause;
    IOError.PermissionDenied ↦ OtherCause;
    IOError.CapabilityDenied ↦ OtherCause;
    IOError.BrokenPipe ↦ ClosedPipe;
    IOError.Interrupted ↦ OtherCause;
    IOError.AlreadyExists ↦ OtherCause;
    IOError.InvalidInput ↦ OtherCause;
    IOError.IsDirectory ↦ Directory;
    IOError.NotEmpty ↦ OtherCause;
    IOError.Unsupported ↦ OtherCause;
    IOError.Revoked ↦ OtherCause;
    IOError.Other _ ↦ OtherCause
  }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

-- A host error and a failed release carry the host's IOError. Every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO cause ↦ io_error_text cause;
    ResourceError.Closed ↦ b"Unrecognized error";
    ResourceError.MalformedResource ↦ b"Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ b"Unrecognized error";
    ResourceError.ReleaseFailed _ _ cause ↦ io_error_text cause;
    ResourceError.ResourceKindMismatch _ _ ↦ b"Unrecognized error";
    ResourceError.BufferLimit ↦ b"Unrecognized error";
    ResourceError.AllocationFailed ↦ b"Unrecognized error";
    ResourceError.InvalidOffset ↦ b"Unrecognized error";
    ResourceError.InvalidBounds ↦ b"Unrecognized error";
    ResourceError.NoProgress ↦ b"Unrecognized error";
    ResourceError.MappingLimit ↦ b"Unrecognized error"
  }
```

## Exit codes

- **0:** The whole input was cut, and every command exited 0 or was killed by
  SIGPIPE. An empty input makes no piece.
- **1:** An option or operand was refused, and nothing was read or written. Or
  the input could not be opened or read, a piece could not be written, the names
  ran out, or a shell could not be started. The pieces before that stay, and
  stderr says why.
- **The command's code:** A command failed. There is no further piece.
- **128 + N:** Signal N killed a command. There is no further piece.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. The first four, and the negative
suffix length, have test rows:

- **Other options are refused**, before any output, with one line such as
  `split: unsupported option '-n'` and exit 1. They are `-n`, `-C`, `-e`, `-t`,
  `-u`, `-x`, `-NUMBER`, a start value in `--numeric-suffixes=FROM`, and the
  long names in the table. GNU has a use for each.
- **A shell that cannot be started** is one line, `split: failed to run command:
  "/none -c cat": No such file or directory`, and exit 1. GNU prints that line
  from its child and then `split: with FILE=xaa, exit 1 from command: cat`.
- **A suffix length above 255** is refused with the limit in the message. GNU
  fails later, when it makes the first name.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leaves that directory fail with `Capability
  denied`, for FILE and for a piece. GNU follows them.
- **Standard input that is also a piece.** `split < xaa` empties `xaa` before it
  has read it, because a program cannot ask which file its standard input is.
  GNU prints `'xaa' would overwrite input; aborting`.
- **A name that another process changes during the run.** `split xaa` stops as
  GNU does, but the tool compares names that it looked up, and then opens and
  empties the piece in one step. The input is emptied if its file takes the
  piece's name in between. GNU does not have this gap: it opens the piece
  without emptying it, compares the two open files, and only then empties it.
- **FILE that is a pipe** fails with `Illegal seek`. GNU reads it. Standard
  input may be a pipe.
- **A negative suffix length** is only `invalid suffix length: '-1'`. GNU adds
  `Value too large for defined data type`.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand.
- **A closed standard input** reads as empty and the exit is 0. GNU prints
  `split: -: Bad file descriptor` and exits 1.

## Authoring findings

- **A nested pattern can make a lookup exponential.** `lookup` was first written
  with the arm `Cons (MkProd key value) rest`. In `ken run` each further entry
  before the one it looks for doubled its time: 13 entries took about 9 s, and a
  normal environment did not finish. The same function with one pattern in each
  `match` takes no time that could be measured. The two mean the same.
- **A handle opened for reading does not say which file it is.**
  `resourceMetadata` needs the metadata right, and `ResourceRead` does not give
  it: the answer is `RightNotHeld`. So the input's inode is looked up by its
  name.
- **There is no native program.** `ken native-build` checks the tool and then
  refuses `repeat`, which takes its step as an argument:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression lowering
  for decl:native-program::main [host_answer_member_not_performed]:
  decl:native-program::repeat requires a host-lowered closure at formal
  parameter 3
  ```

- **What it costs in `ken run`.** With a debug build, on a busy machine, an
  octet took about 0.08 ms with `-b` and about 0.2 ms with `-l`, which looks at
  each one, and a piece in a file about 0.17 s. The peak resident size was 79 MB
  for an input of 9 octets and 82 MB for one piece of 256 KiB. No catalog
  function finds an octet in a `Bytes` without making a list of it.
- **`thaw` for every write.** A pipe takes a span of a buffer, and a span cannot
  be shortened from the front. After a short write the octets that are left go
  into the buffer again.
- **`signal_name_table` starts at the wrong end for one name.** It lists `IO`
  before `POLL` for 29, so a program that wants GNU's name has to know that.
  It has no real-time signals.
- **Copied code.** The option loop follows `examples/cat`, `resource_reason` and
  `as_error` follow `examples/tee`, and `lookup` is the one in `examples/env`.
  No catalog package holds an option parser, a loop over standard input or a
  lookup in an environment.
