# `split`: cut a file into pieces

`split [OPTION]... [FILE [PREFIX]]` cuts FILE into pieces of 1000 lines, as GNU
`split` 9.7 does with `LC_ALL=C`. Each piece goes to a file of its own, or with
`--filter` to the standard input of a command of its own. With no FILE, or when
FILE is `-`, it reads standard input. Names count from the directory where the
tool starts:

```sh
ken run examples/split/split.ken.md -- [OPTION]... [FILE [PREFIX]]
```

| Option | Meaning |
|---|---|
| `-l N`, `--lines=N`, `-N` | N lines a piece |
| `-b SIZE`, `--bytes=SIZE` | SIZE octets a piece |
| `-a N`, `--suffix-length=N` | suffixes of exactly N; 0 means the default |
| `-d`, `--numeric-suffixes` | suffixes of digits instead of letters |
| `--additional-suffix=S` | S after each name |
| `--filter=COMMAND` | run COMMAND for each piece, with the name in `FILE` |
| `--help`, `--version` | print this tool's text and exit |

The pieces are named PREFIX and a suffix, `xaa`, `xab` and so on. PREFIX is `x`
unless it is given.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Numbers and sizes](#numbers-and-sizes)
4. [Names](#names)
5. [Reading the input](#reading-the-input)
6. [Cutting](#cutting)
7. [One piece after another](#one-piece-after-another)
8. [A piece in a file](#a-piece-in-a-file)
9. [A piece for a command](#a-piece-for-a-command)
10. [How a command ended](#how-a-command-ended)
11. [Loops](#loops)
12. [Messages](#messages)
13. [Exit codes](#exit-codes)
14. [Divergences from GNU](#divergences-from-gnu)
15. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS FullAccess "/" FollowWithinScope,
Process`: it reads and writes files wherever its user may, follows every
symbolic link, and runs commands. A command that it runs is outside Ken's
capability confinement; the declaration acknowledges that. `RootExecution Allow`
lets root run it.

`main` reads all the options, then opens the input, and only then makes the
first piece.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, Process, RootExecution Allow

import Capability.Parsing.Numeric (decimal_text)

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

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMayFollow,
    ValueMustFollow,
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_letter,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (finish_early, stop, stop_with)

import Capability.Process.Signal (signal_name_table)

import Capability.System.Buffer (BufferHandle, thaw, transfer_count_int)

import Capability.System.ErrorText (errno_text, io_error_text, resource_error_text)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readNextChunk,
    readStdinChunk,
    repeat_turns,
    setLength,
    writeNextBytes)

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

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (filter, list_append, map, reverse)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind)

import Data.Numeric.FixedWidth (intToUInt8)

import Data.Numeric.Nat.Arithmetic (mul, nat_to_int)

import Data.Text.CountText
  (MkCounted, MkSigned, leading_digits, signed_count, size_units, whole_count, whole_size)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

import Data.Text.Translate (byte_member)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match invocation (first_operand_ends env) argv {
            Err ending ↦ finish_early FullAccess b"split" ending;
            Ok job ↦ with_buffer (split_input cap env job)
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
is an operand. If `POSIXLY_CORRECT` is set, the first operand ends the options too.
Letters may share a cluster, and a letter with a value takes the rest of its cluster
or the next argument. A long name may be shortened. The arguments are read in order,
so the first one that is refused is the one reported. `-l` and `-b` may be given
once in all. The other options may be repeated, and the last one counts.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several. The options that the tool does not have are among them, without a line for
the help, so that each is refused by its name.

**The old form.** A number may be an option itself, so `-5` is `-l 5`, and `-d5` is
`-d -l 5`. Each such argument replaces the one before. Each digit is described as an
option, and the rest of its argument follows it. So the number has to end the
argument: `-5d` is refused, which GNU takes.

```ken
data Measure = LinesLeft Int | OctetsLeft Int

-- How the measure was given: not at all, with `-l` or `-b`, or as a number of lines in the
-- old form.
data Way = NoWay | ByOption Measure | ByNumber Int

-- The measure, the suffix length with 0 for the default, whether suffixes are
-- digits, the additional suffix, the command, and the operands, newest first.
data Settings = MkSettings Way Int Bool Bytes (Option Bytes) (List Bytes)

const no_settings : Settings = MkSettings NoWay 0 False b"" (None Bytes) (Nil Bytes)

data Valued = LinesOption | BytesOption | LengthOption | SuffixOption | FilterOption

-- The tool's own name for each option. `Unsupported` holds what the message shows.
data Meaning =
  Takes Valued
  | Digits
  | NumberFrom UInt8
  | Unsupported Bytes
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  list_append (Described Meaning) named_options digit_options

const named_options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'b'
      Proved
      b"--bytes"
      (ValueMustFollow b"SIZE")
      b"SIZE bytes in each piece"
      (Takes BytesOption))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'l'
      Proved
      b"--lines"
      (ValueMustFollow b"N")
      b"N lines in each piece; 1000 without an option"
      (Takes LinesOption))
  (Cons
    (Described Meaning)
    (unsupported
      (Cons UInt8 (letter 'C' Proved) (Nil UInt8))
      (Nil Bytes)
      (ValueMustFollow b"SIZE")
      b"-C")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--line-bytes" (Nil Bytes))
      (ValueMustFollow b"SIZE")
      b"--line-bytes")
  (Cons
    (Described Meaning)
    (unsupported
      (Cons UInt8 (letter 'n' Proved) (Nil UInt8))
      (Nil Bytes)
      (ValueMustFollow b"CHUNKS")
      b"-n")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--number" (Nil Bytes))
      (ValueMustFollow b"CHUNKS")
      b"--number")
  (Cons
    (Described Meaning)
    (unsupported (Cons UInt8 (letter 'e' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-e")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--elide-empty-files" (Nil Bytes))
      Valueless
      b"--elide-empty-files")
  (Cons
    (Described Meaning)
    (unsupported (Cons UInt8 (letter 'u' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-u")
  (Cons
    (Described Meaning)
    (unsupported (Nil UInt8) (Cons Bytes b"--unbuffered" (Nil Bytes)) Valueless b"--unbuffered")
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'a'
      Proved
      b"--suffix-length"
      (ValueMustFollow b"N")
      b"suffixes of N characters; 0 for as many as needed"
      (Takes LengthOption))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--additional-suffix"
      (ValueMustFollow b"S")
      b"put S after each name"
      (Takes SuffixOption))
  (Cons
    (Described Meaning)
    (only_letter Meaning 'd' Proved Valueless b"suffixes of digits instead of letters" Digits)
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--numeric-suffixes"
      (ValueMayFollow b"FROM")
      b"the same; FROM is not supported"
      Digits)
  (Cons
    (Described Meaning)
    (unsupported (Cons UInt8 (letter 'x' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-x")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--hex-suffixes" (Nil Bytes))
      (ValueMayFollow b"FROM")
      b"--hex-suffixes")
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--filter"
      (ValueMustFollow b"COMMAND")
      b"run COMMAND for each piece, with its name in FILE"
      (Takes FilterOption))
  (Cons
    (Described Meaning)
    (unsupported (Nil UInt8) (Cons Bytes b"--verbose" (Nil Bytes)) Valueless b"--verbose")
  (Cons
    (Described Meaning)
    (unsupported
      (Cons UInt8 (letter 't' Proved) (Nil UInt8))
      (Nil Bytes)
      (ValueMustFollow b"C")
      b"-t")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--separator" (Nil Bytes))
      (ValueMustFollow b"C")
      b"--separator")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"---io-blksize" (Nil Bytes))
      (ValueMustFollow b"N")
      b"---io-blksize")
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))))))))))))))))))))

fn unsupported
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const digit_options : List (Described Meaning) =
  map UInt8 (Described Meaning) digit_option (bytes_to_list b"0123456789")

fn digit_option (digit : UInt8) : Described Meaning =
  MkDescribed
    Meaning
    (Cons UInt8 digit (Nil UInt8))
    (Nil Bytes)
    (ValueMayFollow b"N")
    (Nil Bytes)
    (NumberFrom digit)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: split [OPTION]... [FILE [PREFIX]]\n"
    (Cons
      Bytes
      b"Cut FILE, or standard input for - or no FILE, into pieces PREFIXaa, PREFIXab\n"
    (Cons Bytes b"and so on. PREFIX is x if it is not given.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning named_options)
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"-N is the same as -l N. SIZE may end in b (512), K (1024), KB (1000), M, MB,\n"
    (Cons Bytes b"and so on for G T P E Z Y R Q.\n"
    (Nil Bytes)))))))))

-- The measure, the names, the prefix, the additional suffix, the command and
-- FILE.
data Job = MkJob Measure Names Bytes Bytes (Option Bytes) Bytes

fn invocation (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Settings b"split" options posix after_argument no_settings argv {
    Err ending ↦ Err Ending Job ending;
    Ok settings ↦ settled settings
  }

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand operand ↦ Ok Ending Settings (with_operand seen operand);
    ChosenOption meaning value ↦
      match meaning {
        Takes option ↦
          match value {
            Some text ↦ with_value option seen text;
            -- Not reached: these options come with a value, by their rule.
            None ↦ Ok Ending Settings seen
          };
        Digits ↦
          match value {
            None ↦ Ok Ending Settings (with_digits seen);
            Some _ ↦ refused_option b"--numeric-suffixes=FROM"
          };
        NumberFrom digit ↦
          with_number
            seen
            (Cons
              UInt8
              digit
              (match value {
                None ↦ Nil UInt8;
                Some rest ↦ bytes_to_list rest
              }));
        Unsupported shown ↦ refused_option shown;
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"split (Ken examples)\n")
      }
  }

fn refused_option (shown : Bytes) : Result Ending Settings =
  Err Ending Settings (Refusal (around b"unsupported option '" shown b"'"))

fn with_number (seen : Settings) (text : List UInt8) : Result Ending Settings =
  match leading_digits text {
    -- Not reached: the text begins with a digit.
    None ↦ Ok Ending Settings seen;
    Some read ↦
      match read {
        MkCounted number rest ↦
          match rest {
            Cons _ _ ↦ refused_option (bytes_concat b"-" (list_to_bytes text));
            Nil ↦
              match seen {
                MkSettings way width digits extra command operands ↦
                  match way {
                    ByOption _ ↦ Err Ending Settings two_ways;
                    NoWay ↦
                      Ok
                        Ending
                        Settings
                        (MkSettings (ByNumber number) width digits extra command operands);
                    ByNumber _ ↦
                      Ok
                        Ending
                        Settings
                        (MkSettings (ByNumber number) width digits extra command operands)
                  }
              }
          }
      }
  }

const two_ways : Ending = misuse b"split" b"cannot split in more than one way"
```

A value is checked as soon as it is read. A second `-l` or `-b` is refused
before its value is looked at.

```ken
fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match seen {
    MkSettings way width digits extra command operands ↦
      match option {
        LinesOption ↦ measured b"lines" LinesLeft (whole_count value) seen value;
        BytesOption ↦ measured b"bytes" OctetsLeft (whole_size size_units value) seen value;
        LengthOption ↦
          match suffix_length value {
            Err ending ↦ Err Ending Settings ending;
            Ok length ↦ Ok Ending Settings (MkSettings way length digits extra command operands)
          };
        SuffixOption ↦
          match byte_member (bytes_to_list value) 47 {
            True ↦
              Err
                Ending
                Settings
                (misuse
                  b"split"
                  (around
                    b"invalid suffix "
                    (quote_operand_bytes value)
                    b", contains directory separator"));
            False ↦ Ok Ending Settings (MkSettings way width digits value command operands)
          };
        FilterOption ↦
          Ok Ending Settings (MkSettings way width digits extra (Some Bytes value) operands)
      }
  }

fn measured
      (what : Bytes)
      (measure_of : Int → Measure)
      (parsed : Option Int)
      (seen : Settings)
      (value : Bytes)
    : Result Ending Settings =
  match seen {
    MkSettings way width digits extra command operands ↦
      match way {
        ByOption _ ↦ Err Ending Settings two_ways;
        ByNumber _ ↦ Err Ending Settings two_ways;
        NoWay ↦
          match positive parsed {
            None ↦
              Err Ending Settings (invalid (around b"invalid number of " what b": ") value b"");
            Some number ↦
              Ok
                Ending
                Settings
                (MkSettings (ByOption (measure_of number)) width digits extra command operands)
          }
      }
  }

-- GNU has a word of its own for a number below 0.
fn suffix_length (value : Bytes) : Result Ending Int =
  let bad : Bytes → Result Ending Int =
    λreason. Err Ending Int (invalid b"invalid suffix length: " value reason)
  in
    match signed_count value {
      None ↦ bad b"";
      Some read ↦
        match read {
          MkSigned _ length ↦
            match leq_int 0 length {
              False ↦ bad b": Value too large for defined data type";
              True ↦
                match leq_int length length_limit {
                  False ↦ bad b": more than the limit of 255";
                  True ↦ Ok Ending Int length
                }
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

fn invalid (before : Bytes) (value : Bytes) (after : Bytes) : Ending =
  Refusal (around before (quote_operand_bytes value) after)

fn with_digits (seen : Settings) : Settings =
  match seen {
    MkSettings way width _ extra command operands ↦
      MkSettings way width True extra command operands
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings way width digits extra command operands ↦
      MkSettings way width digits extra command (Cons Bytes operand operands)
  }
```

What the options say together, and the number of operands, is looked at when all
arguments have been read.

```ken
fn settled (settings : Settings) : Result Ending Job =
  match settings {
    MkSettings way width digits extra command operands ↦
      match measure_of_way way {
        Err ending ↦ Err Ending Job ending;
        Ok measure ↦
          let job : Bytes → Bytes → Job =
            λfile prefix. MkJob measure (first_names digits width) prefix extra command file
          in
            match reverse Bytes operands {
              Nil ↦ Ok Ending Job (job b"-" b"x");
              Cons file more ↦
                match more {
                  Nil ↦ Ok Ending Job (job file b"x");
                  Cons prefix others ↦
                    match others {
                      Nil ↦ Ok Ending Job (job file prefix);
                      Cons other _ ↦
                        Err
                          Ending
                          Job
                          (misuse
                            b"split"
                            (bytes_concat b"extra operand " (quote_operand_bytes other)))
                    }
                }
            }
      }
  }

-- A 0 in the old form is found here, after all arguments, as in GNU.
fn measure_of_way (way : Way) : Result Ending Measure =
  match way {
    NoWay ↦ Ok Ending Measure (LinesLeft 1000);
    ByOption measure ↦ Ok Ending Measure measure;
    ByNumber number ↦
      match eq_int number 0 {
        True ↦ Err Ending Measure (misuse b"split" b"invalid number of lines: '0'");
        False ↦ Ok Ending Measure (LinesLeft number)
      }
  }
```

## Numbers and sizes

A number is decimal digits. As in GNU, blanks and one `+` may come before them.
A SIZE may end in a unit, and a unit with nothing before it means one of it: `b`
is 512, a letter is a power of 1024, also written with `iB`, and a letter with
`B` or `D` is a power of 1000. `K` and `M` may be small.

[`Data.Text.CountText`](../../catalog/packages/Data/Text/CountText.ken.md)
reads both. Numbers are `Int`, which has no largest value, so a large count or
size needs no limit. Only the suffix length becomes a list. It is compared with
`length_limit` before that. The limit is the length of the longest file name
that Linux takes.

```ken
const length_limit : Int = 255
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

-- Reads the next chunk.
const Source : Type = HostIO FullAccess InputChunk

-- Octets that were read and are not used yet.
data Supply = MkSupply Bytes

data Pull = Drained | Pulled Bytes | PullFailed Bytes

proc pull (source : Source) (supply : Supply) : HostIO FullAccess Pull visits [FS, Console] =
  match supply {
    MkSupply held ↦
      match held {
        b"" ↦
          host_bind
            FullAccess
            InputChunk
            Pull
            source
            (λobserved.
              host_pure
                FullAccess
                Pull
                (match observed {
                  InputEnd ↦ Drained;
                  InputFailed e ↦ PullFailed (resource_error_text e);
                  InputOctets octets ↦ Pulled octets
                }));
        _ ↦ host_pure FullAccess Pull (Pulled held)
      }
  }
```

One buffer serves every read and every write, because a chunk leaves it as
`Bytes` before it is used again. A `withResource` or `withBuffer` whose release
fails keeps the body's error but not its value, so every body here returns its
result with `resource_as_error`.

GNU opens a directory and fails when it reads it, so that message has no
`cannot open`. The host refuses an empty name differently from GNU, so the tool
answers for one itself.

```ken
proc with_buffer
      (body : BufferHandle → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Console] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      FullAccess
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer. resource_as_error FullAccess ExitCode (body buffer)))
    (λdone.
      match done {
        Err e ↦ stop FullAccess b"split" (resource_error_text e);
        Ok bracket ↦
          host_pure
            FullAccess
            ExitCode
            (match resource_bracket_end ExitCode bracket {
              ResourceReleased code ↦ code;
              ResourceUnreleased code _ ↦ code;
              ResourceNoValue _ ↦ ExitCode.Failure 1
            })
      })

proc split_input
      (cap : Cap FullAccess) (env : Env) (job : Job) (buffer : BufferHandle)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Console] =
  match job {
    MkJob _ _ _ _ _ file ↦
      match file {
        b"-" ↦ split_source cap env job buffer (readStdinChunk FullAccess) (None FileKey);
        b"" ↦ stop FullAccess b"split" (cannot_open file IOError.NotFound);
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
              file
              ResourceOpenMode.ResourceRead
              (λopened.
                resource_as_error
                  FullAccess
                  ExitCode
                  (split_file cap env job file buffer opened)))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦ stop FullAccess b"split" (cannot_open file cause);
                Ok bracket ↦ input_closed file (resource_bracket_end ExitCode bracket)
              })
      }
  }

proc input_closed
      (file : Bytes) (ended : ResourceEnd ExitCode)
    : HostIO FullAccess ExitCode
    visits [Console] =
  match ended {
    ResourceReleased code ↦ host_pure FullAccess ExitCode code;
    ResourceUnreleased _ e ↦ stop FullAccess b"split" (about file (resource_error_text e));
    ResourceNoValue e ↦ stop FullAccess b"split" (about file (resource_error_text e))
  }

proc split_file
      (cap : Cap FullAccess)
      (env : Env)
      (job : Job)
      (name : Bytes)
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Console] =
  host_bind
    FullAccess
    (Result ResourceError FileMetadata)
    ExitCode
    (resourceMetadata FullAccess file)
    (λobserved.
      match observed {
        Err failure ↦ stop FullAccess b"split" (about name (resource_error_text failure));
        Ok metadata ↦
          match file_key metadata {
            Err cause ↦ stop FullAccess b"split" (about name (io_error_text cause));
            Ok key ↦
              split_source
                cap
                env
                job
                buffer
                (readNextChunk FullAccess file buffer)
                (Some FileKey key)
          }
      })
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

`feed` gives one piece its octets, through a writer. A writer that answers
`ReaderGone` is not called again, and the rest of the piece is read and dropped.

```ken
data Written = Kept | ReaderGone | Lost Bytes

const Writer : Type = Bytes → HostIO FullAccess Written

-- Where the next piece starts, or the message that ends the run.
data Feed = Fed Supply | FeedFailed Bytes

-- What is left of the piece, whether the writer still takes octets, and the supply.
data Feeding = MkFeeding Measure Bool Supply

proc feed
      (input : Bytes)
      (name : Bytes)
      (source : Source)
      (writer : Writer)
      (left : Measure)
      (supply : Supply)
    : HostIO FullAccess Feed
    visits [FS, Process, Console] =
  repeat
    Feeding
    Feed
    (feed_chunk input name source writer)
    loop_doublings
    (MkFeeding left True supply)
    (λ_. host_pure FullAccess Feed (FeedFailed (about input (errno_text 27))))

proc feed_chunk
      (input : Bytes) (name : Bytes) (source : Source) (writer : Writer) (feeding : Feeding)
    : HostIO FullAccess (Turn Feeding Feed)
    visits [FS, Process, Console] =
  match feeding {
    MkFeeding left listening supply ↦
      host_bind
        FullAccess
        Pull
        (Turn Feeding Feed)
        (pull source supply)
        (λpulled.
          match pulled {
            Drained ↦ done Feeding Feed (Fed supply);
            PullFailed why ↦ done Feeding Feed (FeedFailed (about input why));
            Pulled chunk ↦
              match cut left chunk {
                CutAfter length ↦
                  feed_part
                    name
                    writer
                    listening
                    (part chunk 0 length)
                    (λ_.
                      Done
                        Feeding
                        Feed
                        (Fed
                          (MkSupply
                            (part chunk length (sub_int (bytes_length chunk) length)))));
                Uncut still ↦
                  feed_part
                    name
                    writer
                    listening
                    chunk
                    (λlistens. Again Feeding Feed (MkFeeding still listens (MkSupply b"")))
              }
          })
  }

proc feed_part
      (name : Bytes)
      (writer : Writer)
      (listening : Bool)
      (octets : Bytes)
      (after : Bool → Turn Feeding Feed)
    : HostIO FullAccess (Turn Feeding Feed)
    visits [FS, Process, Console] =
  match listening {
    False ↦ host_pure FullAccess (Turn Feeding Feed) (after False);
    True ↦
      host_bind
        FullAccess
        Written
        (Turn Feeding Feed)
        (writer octets)
        (λwritten.
          host_pure
            FullAccess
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

data Piece = PieceDone Supply | PieceFailed Bytes UInt8

proc split_source
      (cap : Cap FullAccess)
      (env : Env)
      (job : Job)
      (buffer : BufferHandle)
      (source : Source)
      (origin : Option FileKey)
    : HostIO FullAccess ExitCode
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
        loop_doublings
        (MkSplitting (Some Names names) (MkSupply b""))
        (λ_. stop FullAccess b"split" (about file (errno_text 27)))
  }

proc split_piece
      (prefix : Bytes)
      (extra : Bytes)
      (file : Bytes)
      (source : Source)
      (make : Bytes → Supply → HostIO FullAccess Piece)
      (splitting : Splitting)
    : HostIO FullAccess (Turn Splitting ExitCode)
    visits [FS, Process, Console] =
  match splitting {
    MkSplitting names supply ↦
      host_bind
        FullAccess
        Pull
        (Turn Splitting ExitCode)
        (pull source supply)
        (λpulled.
          match pulled {
            Drained ↦ done Splitting ExitCode ExitCode.Success;
            PullFailed why ↦ stopped (about file why) 1;
            Pulled chunk ↦
              match names {
                None ↦ stopped b"output file suffixes exhausted" 1;
                Some current ↦
                  host_bind
                    FullAccess
                    Piece
                    (Turn Splitting ExitCode)
                    (make (around prefix (suffix_text current) extra) (MkSupply chunk))
                    (λpiece.
                      match piece {
                        PieceFailed refusal code ↦ stopped refusal code;
                        PieceDone rest ↦
                          host_pure
                            FullAccess
                            (Turn Splitting ExitCode)
                            (Again Splitting ExitCode (MkSplitting (next_names current) rest))
                      })
              }
          })
  }

proc stopped
      (refusal : Bytes) (code : UInt8)
    : HostIO FullAccess (Turn Splitting ExitCode)
    visits [Console] =
  host_bind
    FullAccess
    ExitCode
    (Turn Splitting ExitCode)
    (stop_with FullAccess b"split" code refusal)
    (λgiven. done Splitting ExitCode given)
```

## A piece in a file

A piece must not go over the input. So the tool opens a piece's file and keeps what
is in it, asks the open file for its inode and device, and compares them with those
of the input. If they are equal it stops, and the input is as it was. Else it
empties the file and writes the piece. It also stops if it cannot tell.

Both files are asked themselves, after they are opened. So it does not matter
which names they have, or whether another process changes a name meanwhile: hard
links and symbolic links to the input are found as well. A program cannot ask for
the inode of its standard input, so there the check is left out.

Only a regular file is emptied, as by GNU. A pipe has no length.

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

-- Why a piece may not go into that file, or None.
fn objection (origin : Option FileKey) (name : Bytes) (piece : FileMetadata) : Option Bytes =
  match origin {
    None ↦ None Bytes;
    Some input ↦
      match file_key piece {
        Err cause ↦ Some Bytes (about name (io_error_text cause));
        Ok key ↦
          match same_file input key {
            False ↦ None Bytes;
            True ↦
              Some
                Bytes
                ((bytes_concat
                  (shell_escape_always_bytes name)
                  b" would overwrite input; aborting"))
          }
      }
  }

proc piece_to_file
      (cap : Cap FullAccess)
      (buffer : BufferHandle)
      (origin : Option FileKey)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
    : HostIO FullAccess Piece
    visits [FS, Process, Console] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Feed Feed))
    Piece
    (withResource
      FullAccess
      Feed
      Feed
      cap
      name
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrKeep)
      (λfile.
        resource_as_error
          FullAccess
          Feed
          (fill_piece buffer origin input source measure name supply file)))
    (λdone_with.
      host_pure
        FullAccess
        Piece
        (match done_with {
          Err (MkFileError _ _ cause) ↦ failed (about name (io_error_text cause));
          Ok bracket ↦ file_piece name (resource_bracket_end Feed bracket)
        }))

proc fill_piece
      (buffer : BufferHandle)
      (origin : Option FileKey)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
      (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Feed
    visits [FS, Process, Console] =
  host_bind
    FullAccess
    (Result ResourceError FileMetadata)
    Feed
    (resourceMetadata FullAccess file)
    (λobserved.
      match observed {
        Err e ↦ host_pure FullAccess Feed (FeedFailed (about name (resource_error_text e)));
        Ok metadata ↦
          match objection origin name metadata {
            Some refusal ↦ host_pure FullAccess Feed (FeedFailed refusal);
            None ↦
              host_bind
                FullAccess
                (Result ResourceError Unit)
                Feed
                (emptied file (metadata_kind metadata))
                (λdone.
                  match done {
                    Err e ↦
                      host_pure
                        FullAccess
                        Feed
                        (FeedFailed (about name (resource_error_text e)));
                    Ok _ ↦ feed input name source (write_file_part buffer file) measure supply
                  })
          }
      })

proc emptied
      (file : Resource ResourceKind.FsHandle) (kind : FileKind)
    : HostIO FullAccess (Result ResourceError Unit)
    visits [FS] =
  match is_regular kind {
    True ↦ setLength FullAccess file 0;
    False ↦ host_pure FullAccess (Result ResourceError Unit) (Ok ResourceError Unit MkUnit)
  }

fn is_regular (kind : FileKind) : Bool =
  match kind {
    FileKind.KFile ↦ True;
    FileKind.KDirectory ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

fn file_piece (name : Bytes) (ended : ResourceEnd Feed) : Piece =
  match ended {
    ResourceUnreleased _ e ↦ failed (about name (resource_error_text e));
    ResourceNoValue e ↦ failed (about name (resource_error_text e));
    ResourceReleased fed ↦
      match fed {
        Fed supply ↦ PieceDone supply;
        FeedFailed refusal ↦ failed refusal
      }
  }

fn failed (refusal : Bytes) : Piece = PieceFailed refusal 1

proc write_file_part
      (buffer : BufferHandle) (file : Resource ResourceKind.FsHandle) (octets : Bytes)
    : HostIO FullAccess Written
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    Written
    (writeNextBytes FullAccess file buffer octets)
    (λwritten.
      host_pure
        FullAccess
        Written
        (match written {
          Err e ↦ Lost (resource_error_text e);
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
      (cap : Cap FullAccess)
      (env : Env)
      (buffer : BufferHandle)
      (command : Bytes)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
    : HostIO FullAccess Piece
    visits [FS, Process, Console] =
  let shell : Bytes =
    match environment_value b"SHELL" env {
      None ↦ b"/bin/sh";
      Some path ↦ path
    }
  in
    host_bind
      FullAccess
      (Result ResourceError (ResourceBracketResult Piece Piece))
      Piece
      (withChild
        FullAccess
        Piece
        Piece
        cap
        (shell_plan shell command (with_file name env))
        (λchild.
          resource_as_error
            FullAccess
            Piece
            (feed_command buffer command input source measure name supply child)))
      (λspawned.
        host_pure
          FullAccess
          Piece
          (match spawned {
            Err e ↦
              failed
                ((bytes_concat
                  (around b"failed to run command: \"" shell b" -c ")
                  (around command b"\": " (resource_error_text e))));
            Ok bracket ↦
              match resource_bracket_end Piece bracket {
                ResourceReleased piece ↦ piece;
                ResourceUnreleased _ e ↦ failed (about name (resource_error_text e));
                ResourceNoValue e ↦ failed (about name (resource_error_text e))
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

proc feed_command
      (buffer : BufferHandle)
      (command : Bytes)
      (input : Bytes)
      (source : Source)
      (measure : Measure)
      (name : Bytes)
      (supply : Supply)
      (child : Resource ResourceKind.ChildProcess)
    : HostIO FullAccess Piece
    visits [FS, Process, Console] =
  host_bind
    FullAccess
    (Result ResourceError (Resource ResourceKind.PipeWrite))
    Piece
    (take_stdin FullAccess child)
    (λtaken.
      match taken {
        Err e ↦ host_pure FullAccess Piece (failed (about name (resource_error_text e)));
        Ok pipe ↦
          host_bind
            FullAccess
            Feed
            Piece
            (feed input name source (write_pipe_part buffer pipe) measure supply)
            (λfed.
              match fed {
                FeedFailed refusal ↦ host_pure FullAccess Piece (failed refusal);
                Fed rest ↦
                  host_bind
                    FullAccess
                    (Result ResourceError Unit)
                    Piece
                    (close_pipe_write FullAccess pipe)
                    (λ_.
                      host_bind
                        FullAccess
                        (Result ResourceError ChildExit)
                        Piece
                        (wait_child FullAccess child)
                        (λwaited.
                          host_pure
                            FullAccess
                            Piece
                            (match waited {
                              Err e ↦ failed (about name (resource_error_text e));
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
      (buffer : BufferHandle) (pipe : Resource ResourceKind.PipeWrite) (octets : Bytes)
    : HostIO FullAccess Written
    visits [FS, Process, Console] =
  repeat
    Bytes
    Written
    (write_pipe_once buffer pipe)
    twelve
    octets
    (λ_. host_pure FullAccess Written Kept)

proc write_pipe_once
      (buffer : BufferHandle) (pipe : Resource ResourceKind.PipeWrite) (octets : Bytes)
    : HostIO FullAccess (Turn Bytes Written)
    visits [FS, Process] =
  host_bind
    FullAccess
    (Result ResourceError BufferSpan)
    (Turn Bytes Written)
    (thaw FullAccess buffer 0 octets)
    (λstaged.
      match staged {
        Err e ↦ done Bytes Written (Lost (resource_error_text e));
        Ok span ↦
          host_bind
            FullAccess
            (Result ResourceError WriteProgress)
            (Turn Bytes Written)
            (write_pipe FullAccess pipe buffer span)
            (λwritten.
              host_pure
                FullAccess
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
        Missing ↦ Lost (resource_error_text failure);
        Directory ↦ Lost (resource_error_text failure);
        OtherCause ↦ Lost (resource_error_text failure)
      };
    ResourceError.Closed ↦ Lost (resource_error_text failure);
    ResourceError.MalformedResource ↦ Lost (resource_error_text failure);
    ResourceError.RightNotHeld _ _ ↦ Lost (resource_error_text failure);
    ResourceError.ReleaseFailed _ _ _ ↦ Lost (resource_error_text failure);
    ResourceError.ResourceKindMismatch _ _ ↦ Lost (resource_error_text failure);
    ResourceError.BufferLimit ↦ Lost (resource_error_text failure);
    ResourceError.AllocationFailed ↦ Lost (resource_error_text failure);
    ResourceError.InvalidOffset ↦ Lost (resource_error_text failure);
    ResourceError.InvalidBounds ↦ Lost (resource_error_text failure);
    ResourceError.NoProgress ↦ Lost (resource_error_text failure);
    ResourceError.MappingLimit ↦ Lost (resource_error_text failure)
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
            (command_failed
              command
              name
              (bytes_concat b"exit " (decimal_text (uint8_to_int code))))
            code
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
                None ↦ 255;
                Some code ↦ code
              })
      }
  }

fn command_failed (command : Bytes) (name : Bytes) (how : Bytes) : Bytes =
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
            True ↦ decimal_text number;
            False ↦
              match leq_int number 49 {
                True ↦ bytes_concat b"RTMIN+" (decimal_text (sub_int number 34));
                False ↦ bytes_concat b"RTMAX-" (decimal_text (sub_int 64 number))
              }
          }
      }
  }

fn is_numbered (number : Int) (entry : Prod (List UInt8) Nat) : Bool =
  match entry {
    MkProd _ known ↦ eq_int number (nat_to_int known)
  }
```

## Loops

The pieces, the chunks of a piece and the writes of a chunk have no known
number. `repeat` runs a step until it says `Done`, with `repeat_turns` from
`Capability.System.IO`, and says what to do when the bound runs out. The bound is
2^54 steps. Every step but the last uses at least one octet, so an input shorter
than 2^54 octets never gets there.

```ken
proc repeat
      (s : Type)
      (r : Type)
      (step : s → HostIO FullAccess (Turn s r))
      (doublings : Nat)
      (state : s)
      (otherwise : s → HostIO FullAccess r)
    : HostIO FullAccess r
    visits [FS, Process, Console] =
  host_bind
    FullAccess
    (Turn s r)
    r
    (repeat_turns FullAccess s r step doublings state)
    (λturn.
      match turn {
        Done value ↦ host_pure FullAccess r value;
        Again reached ↦ otherwise reached
      })

fn done (s : Type) (r : Type) (value : r) : HostIO FullAccess (Turn s r) =
  host_pure FullAccess (Turn s r) (Done s r value)

const twelve : Nat = mul six two

const two : Nat = Suc (Suc Zero)

const six : Nat = Suc (Suc four)
```

## Messages

Every message is one line that starts with `split: `, which
`Capability.Process.Report` writes. The output file's name, or
FILE after a failed read, is quoted only when a shell would need it, by
`shell_escape_bytes`. The names in `cannot open` and `would overwrite input` are
always quoted, by `shell_escape_always_bytes`. An option's value and an extra
operand are quoted by `Data.Text.OperandQuote`. A message that cannot be written
does not change the exit code.

```ken
fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

fn cannot_open (file : Bytes) (cause : IOError) : Bytes =
  let refusal : Bytes =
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

Measured against coreutils 9.7 with `LC_ALL=C`. The first six and the piece that is
a pipe have test rows:

- **Other options are refused**, before any output, with one line such as
  `split: unsupported option '-n'` and exit 1. They are `-n`, `-C`, `-e`, `-t`,
  `-u`, `-x`, their long names, `--verbose`, and a start value in
  `--numeric-suffixes=FROM`. So is a number with letters behind it, such as `-5d`.
  GNU has a use for each.
- **A number as an option after an operand.** `split FILE -12` cuts after 12 lines,
  as `split -12 FILE` does. GNU loses the first digit if an operand stands right
  before the number, and cuts after 2.
- **`--help` and `--version`** print this tool's own text.
- **A shell that cannot be started** is one line, `split: failed to run command:
  "/none -c cat": No such file or directory`, and exit 1. GNU prints that line
  from its child and then `split: with FILE=xaa, exit 1 from command: cat`.
- **A suffix length above 255** is refused with the limit in the message. GNU
  fails later, when it makes the first name.
- **Standard input that is also a piece.** `split < xaa` empties `xaa` before it
  has read it, because a program cannot ask which file its standard input is.
  GNU prints `'xaa' would overwrite input; aborting`.
- **An entry with an empty name in the environment,** such as `=x`, stops
  `--filter`: the spawn plan refuses an empty name. The line is `split: failed to
  run command: "/bin/sh -c cat": Invalid argument`, and the exit is 1. GNU runs
  the command.
- **A closed standard input** reads as empty and the exit is 0. GNU prints
  `split: -: Bad file descriptor` and exits 1.

## Authoring findings

- **A nested pattern can make a look-up exponential.** The look-up of a name in
  the environment was first written with the arm `Cons (MkProd key value) rest`.
  In `ken run` each further entry before the one it looks for doubled its time: 13
  entries took about 9 s, and a normal environment did not finish. The same
  function with one pattern in each `match` takes no time that could be measured.
  The two mean the same.
- **The tool builds natively.** The program equals `ken run` in exit status, output
  and pieces for 18 command lines: `-l`, `-b` and `-a` with good and bad numbers,
  standard input, a missing FILE, and `--filter` with a command that works and one
  that fails. The rows of this tool's test run it under `ken run` only.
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
