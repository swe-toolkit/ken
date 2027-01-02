# `numfmt`: scale numbers to human-readable sizes

`numfmt --to=SCALE [NUMBER]...` prints each NUMBER scaled, one per line, as
GNU `numfmt` 9.7 does with `LC_ALL=C`. SCALE is `si`, `iec` or `iec-i`. With
no NUMBER it reads one number per line from standard input:

```sh
ken run examples/numfmt/numfmt.ken.md -- --to=SCALE [NUMBER]...
```

The scaling is the catalog's `human_size` from `Data.Text.HumanSize`. This
file reads the arguments and standard input, accepts or refuses each number,
and writes the results and messages. The [README](README.md) shows its use
and lists where it differs from GNU.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Numbers](#numbers)
4. [Standard input](#standard-input)
5. [Output and messages](#output-and-messages)
6. [Exit codes](#exit-codes)
7. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution
Allow` lets root run it. The rows of its test run it in the interpreter; the
[findings](#authoring-findings) say what was seen of the native program.

`main` reads all the options first, so a refused option ends the run before
any number is scaled. Then it scales the operands, or standard input when
there are none.

```ken
program capabilities FS ReadOnly, RootExecution Allow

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
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    finish_with,
    losses_never_end,
    no_report,
    put_piece,
    put_text,
    stop,
    warn)

import Capability.Process.Word (MkWord, Word, by_word)

import Capability.System.ErrorText (errno_text, io_error_text, resource_io_error)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readStdinChunk,
    repeat_turns)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (reverse)

import Data.Numeric.Binary (BinNat, bin_of_digits, bin_width)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.Digits (is_digit)

import Data.Text.HumanSize (HumanIec, HumanIecI, HumanScale, HumanSi, human_size)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv environment _ ↦
      match read_options (first_operand_ends environment) argv {
        Err ending ↦ finish_early ReadOnly b"numfmt" ending;
        Ok settings ↦
          match settings {
            MkSettings chosen newest_first ↦
              match chosen {
                Unscaled ↦
                  stop
                    ReadOnly
                    b"numfmt"
                    b"only scaling is supported, with --to=si, --to=iec or --to=iec-i";
                Scaled scale ↦ scale_all scale (reverse Bytes newest_first)
              }
          }
      }
  }

proc scale_all
      (scale : HumanScale) (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match operands {
    Nil ↦ read_lines scale;
    Cons _ _ ↦
      host_bind
        ReadOnly
        (Turn Unfinished ExitCode)
        ExitCode
        (write_progress no_report (scale_operands scale b"" operands))
        (λturn.
          match turn {
            Again (MkUnfinished _ report) ↦ finish ReadOnly b"numfmt" report;
            Done code ↦ host_pure ReadOnly ExitCode code
          })
  }
```

## Options and operands

The one option that does something is `--to=SCALE`. As in GNU, options may come
before or after the operands, the last `--to` wins, and every argument after `--` is
an operand, as a lone `-` is anywhere. If `POSIXLY_CORRECT` is set, even to nothing,
the first operand ends the options. SCALE may be shortened, so `--to=s` is
`--to=si`, and `--to=ie` is ambiguous. The first refused option in argument order is
the one reported.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. GNU's other options are in the list too, without a line in the help, so a
start such as `--t` is ambiguous here as it is there.

A run without `--to`, or with `--to=none` as the last one, is refused once all
options are read. GNU prints the numbers unscaled then.

```ken
data ScaleChoice = Unscaled | Scaled HumanScale

-- The scale so far, and the operands, the last one first.
data Settings = MkSettings ScaleChoice (List Bytes)

-- The tool's own name for each option.
data Meaning = TakesScale | Unsupported Bytes | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (refused (Nil UInt8) (Cons Bytes b"--from" (Nil Bytes)) (ValueMustFollow b"") b"--from")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--from-unit" (Nil Bytes))
        (ValueMustFollow b"")
        b"--from-unit")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Nil UInt8)
        (Cons Bytes b"--to" (Nil Bytes))
        (ValueMustFollow b"SCALE")
        (Cons Bytes b"scale to si (1000 is 1.0k), iec (1024 is 1.0K)"
        (Cons Bytes b"or iec-i (1024 is 1.0Ki)"
        (Nil Bytes)))
        TakesScale)
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--to-unit" (Nil Bytes))
        (ValueMustFollow b"")
        b"--to-unit")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--round" (Nil Bytes)) (ValueMustFollow b"") b"--round")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--padding" (Nil Bytes))
        (ValueMustFollow b"")
        b"--padding")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--suffix" (Nil Bytes))
        (ValueMustFollow b"")
        b"--suffix")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--grouping" (Nil Bytes)) Valueless b"--grouping")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'd' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-d")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--delimiter" (Nil Bytes))
        (ValueMustFollow b"")
        b"--delimiter")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--field" (Nil Bytes)) (ValueMustFollow b"") b"--field")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--debug" (Nil Bytes)) Valueless b"--debug")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"---debug" (Nil Bytes)) Valueless b"---debug")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--header" (Nil Bytes))
        (ValueMayFollow b"")
        b"--header")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--format" (Nil Bytes))
        (ValueMustFollow b"")
        b"--format")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--invalid" (Nil Bytes))
        (ValueMustFollow b"")
        b"--invalid")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'z' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-z")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--zero-terminated" (Nil Bytes))
        Valueless
        b"--zero-terminated")
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning)))))))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: numfmt --to=SCALE [NUMBER]...\n"
    (Cons Bytes b"Print each NUMBER scaled, or each line of standard input if there is none.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))

fn read_options (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described
    Meaning
    Settings
    b"numfmt"
    options
    posix
    after_argument
    (MkSettings Unscaled (Nil Bytes))
    argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings scale operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Settings (MkSettings scale (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            TakesScale ↦
              match scale_named value {
                Err problem ↦ Err Ending Settings (Refusal problem);
                Ok named ↦ Ok Ending Settings (MkSettings named operands)
              };
            Unsupported shown ↦
              Err Ending Settings (Refusal (around b"unsupported option '" shown b"'"));
            PrintsHelp ↦ Err Ending Settings (OwnText help_text);
            PrintsVersion ↦ Err Ending Settings (OwnText b"numfmt (Ken examples)\n")
          }
      }
  }

-- The option comes with a value, by its rule.
fn scale_named (value : Option Bytes) : Result Bytes ScaleChoice =
  match value {
    None ↦ Ok Bytes ScaleChoice Unscaled;
    Some name ↦ by_word ScaleChoice b"numfmt" scale_words b"--to" name
  }

const scale_words : List (Word ScaleChoice) =
  Cons (Word ScaleChoice) (MkWord ScaleChoice b"none" (None Bytes) Unscaled)
  (Cons (Word ScaleChoice) (MkWord ScaleChoice b"si" (None Bytes) (Scaled HumanSi))
  (Cons (Word ScaleChoice) (MkWord ScaleChoice b"iec" (None Bytes) (Scaled HumanIec))
  (Cons (Word ScaleChoice) (MkWord ScaleChoice b"iec-i" (None Bytes) (Scaled HumanIecI))
  (Nil (Word ScaleChoice)))))
```

## Numbers

A number is one or more ASCII digits with a value below `2^64`; leading zeros
are allowed. Any other text is refused whole. `bin_of_digits` reads the
digits as a `BinNat`, and by its value law the result is their decimal value.
It gives a non-digit octet the value zero, so the digits are checked first,
and so is their count: past the leading zeros, a number of more than twenty
digits is over the bound and is refused without being read.

A value is below `2^64` exactly when its `bin_width` is at most 64, the
domain where `human_size` is specified. There, the laws of
`Data.Text.HumanSize` say what is printed:

- `human_below_base`: a number below the base is printed as it is.
- `human_round_up` and `human_within_step`: a scaled number is rounded up to
  the next step of its last printed digit, and never further.
- `human_carry_unit` and `human_precision`: a number that would round up to
  the base moves to the next unit, and one decimal is printed exactly when
  the result fits in `9.9`.
- `human_domain_unit`: no coefficient reaches the base, even in E.

```ken
fn number (text : List UInt8) : Option BinNat =
  match text {
    Nil ↦ None BinNat;
    Cons _ _ ↦ significant_number (without_zeros text)
  }

fn significant_number (digits : List UInt8) : Option BinNat =
  match digits_within twenty digits {
    False ↦ None BinNat;
    True ↦ in_domain (bin_of_digits digits)
  }

-- `2^64` itself has twenty digits, so this is the check that refuses it.
fn in_domain (value : BinNat) : Option BinNat =
  match leq_nat (bin_width value) sixty_four {
    False ↦ None BinNat;
    True ↦ Some BinNat value
  }

fn without_zeros (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match eq_int (uint8_to_int c) (48 : Int) {
        True ↦ without_zeros rest;
        False ↦ Cons UInt8 c rest
      }
  }

-- Whether `text` is all digits and at most `room` of them.
fn digits_within (room : Nat) (text : List UInt8) : Bool =
  match text {
    Nil ↦ True;
    Cons c rest ↦
      match room {
        Zero ↦ False;
        Suc less ↦
          match is_digit c {
            False ↦ False;
            True ↦ digits_within less rest
          }
      }
  }

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const twenty : Nat = mul four (Suc four)

const sixty_four : Nat = mul four (mul four four)
```

Numbers are scaled in order up to the first refused one. `Progress` holds the
output of the numbers before it, so that it is still written. `Going` also
carries the octets of a line of standard input that has not ended yet, newest
first; for operands there are none.

```ken
data Progress = Stopped Bytes (List UInt8) | Going Bytes (List UInt8)

fn scale_operands (scale : HumanScale) (output : Bytes) (operands : List Bytes) : Progress =
  match operands {
    Nil ↦ Going output (Nil UInt8);
    Cons operand rest ↦
      match number (bytes_to_list operand) {
        None ↦ Stopped output (bytes_to_list operand);
        Some value ↦ scale_operands scale (with_line output (human_size scale value)) rest
      }
  }

fn scale_chunk
      (scale : HumanScale) (output : Bytes) (line : List UInt8) (chunk : List UInt8)
    : Progress =
  match chunk {
    Nil ↦ Going output line;
    Cons c rest ↦
      match eq_int (uint8_to_int c) (10 : Int) {
        False ↦ scale_chunk scale output (Cons UInt8 c line) rest;
        True ↦
          match number (reverse UInt8 line) {
            None ↦ Stopped output (reverse UInt8 line);
            Some value ↦
              scale_chunk scale (with_line output (human_size scale value)) (Nil UInt8) rest
          }
      }
  }

fn with_line (output : Bytes) (scaled : Bytes) : Bytes =
  bytes_concat output (bytes_concat scaled b"\n")
```

## Standard input

Standard input is read up to 4096 octets at a time. The lines that end in a
chunk are scaled and written before the next read, so memory grows with the
longest line and not with the input. A last line without LF is a number too,
and its result has no LF either, as GNU prints it. An empty line is an
invalid number; empty input prints nothing.

`read_chunk` is one turn of the loop `repeat_turns` from `Capability.System.IO`. It
goes on with the unfinished line and the `Report` on what was lost so far, or is
done with the exit code.

The loop makes at most 2^54 reads. Past that the run would end with
`numfmt: error reading input: File too large` and exit 1. No real run gets there.
Under `ken run` a read of a single octet took 0.17 seconds of processor time, so
the bound is over 90 million years away.

```ken
-- A line without its LF, newest octet first, and what has failed so far.
data Unfinished = MkUnfinished (List UInt8) Report

proc read_lines (scale : HumanScale) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Turn Unfinished ExitCode)
    ExitCode
    (repeat_turns
      ReadOnly
      Unfinished
      ExitCode
      (read_chunk scale)
      loop_doublings
      (MkUnfinished (Nil UInt8) no_report))
    (λturn.
      match turn {
        Done code ↦ host_pure ReadOnly ExitCode code;
        Again (MkUnfinished _ report) ↦ read_failed file_too_large report
      })

proc read_chunk
      (scale : HumanScale) (unfinished : Unfinished)
    : HostIO ReadOnly (Turn Unfinished ExitCode)
    visits [Console] =
  match unfinished {
    MkUnfinished line report ↦
      host_bind
        ReadOnly
        InputChunk
        (Turn Unfinished ExitCode)
        (readStdinChunk ReadOnly)
        (λchunk.
          match chunk {
            InputFailed e ↦ done (read_failed (resource_reason e) report);
            InputEnd ↦ done (last_line scale (reverse UInt8 line) report);
            InputOctets octets ↦
              write_progress report (scale_chunk scale b"" line (bytes_to_list octets))
          })
  }

proc done
      (ending : HostIO ReadOnly ExitCode)
    : HostIO ReadOnly (Turn Unfinished ExitCode)
    visits [Console] =
  host_bind
    ReadOnly
    ExitCode
    (Turn Unfinished ExitCode)
    ending
    (λcode. host_pure ReadOnly (Turn Unfinished ExitCode) (Done Unfinished ExitCode code))

proc last_line
      (scale : HumanScale) (line : List UInt8) (report : Report)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match line {
    Nil ↦ finish ReadOnly b"numfmt" report;
    Cons _ _ ↦
      match number line {
        None ↦ refuse line report;
        Some value ↦
          host_bind
            ReadOnly
            Report
            ExitCode
            (put_text ReadOnly (human_size scale value) report)
            (finish ReadOnly b"numfmt")
      }
  }
```

## Output and messages

The results of the operands are written in one write, and those of standard
input in one write per chunk. A refused number is named after the results
before it are written, and nothing after it is read as a number. It is quoted
by `quote_operand_bytes` from `Data.Text.OperandQuote`, as GNU quotes it in
the C locale: always in single quotes, with `\'` and `\\` for an apostrophe
and a backslash and the C escapes or three octal digits for the other bytes.
An unknown SCALE is quoted the same way:

    numfmt: invalid number: 'a\'b'

`Capability.Process.Report` writes all this and keeps account of what was lost.

A result that cannot be written is reported once, at the end of the run, as
`numfmt: write error: REASON`, or without the reason if a refused number was
named after it. As in GNU, the run goes on until then. It ends at once if the
reader of a pipe has gone.

```ken
-- Writes the results, and then names the refused number or goes on with the
-- unfinished line.
proc write_progress
      (report : Report) (progress : Progress)
    : HostIO ReadOnly (Turn Unfinished ExitCode)
    visits [Console] =
  match progress {
    Stopped output refused_text ↦
      write_then report output (λlater. done (refuse refused_text later));
    Going output line ↦
      write_then
        report
        output
        (λlater.
          host_pure
            ReadOnly
            (Turn Unfinished ExitCode)
            (Again Unfinished ExitCode (MkUnfinished line later)))
  }

proc write_then
      (report : Report)
      (output : Bytes)
      (next : Report → HostIO ReadOnly (Turn Unfinished ExitCode))
    : HostIO ReadOnly (Turn Unfinished ExitCode)
    visits [Console] =
  host_bind
    ReadOnly
    Sent
    (Turn Unfinished ExitCode)
    (put_piece ReadOnly b"numfmt" losses_never_end output report)
    (λsent.
      match sent {
        StillOpen later ↦ next later;
        RunEnds later ↦ done (finish ReadOnly b"numfmt" later)
      })

-- A refused number exits 2, or 1 if a result before it was lost.
proc refuse (text : List UInt8) (report : Report) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    Report
    ExitCode
    (warn
      ReadOnly
      b"numfmt"
      (bytes_concat b"invalid number: " (quote_operand_bytes (list_to_bytes text)))
      report)
    (finish_with ReadOnly b"numfmt" 1 (ExitCode.Failure 2))

proc read_failed (why : Bytes) (report : Report) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    Report
    ExitCode
    (complain ReadOnly b"numfmt" (bytes_concat b"error reading input: " why) report)
    (finish ReadOnly b"numfmt")

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

const file_too_large : Bytes = errno_text 27
```

## Exit codes

- **0:** Every number was scaled and written, or the text of `--help` or
  `--version`.
- **1:** An option was refused or there was no scale, or standard input
  could not be read; stderr says so. A refused option prints nothing on
  stdout.
- **2:** A number was refused, and stderr names it. The results before it
  are on stdout.

If a result could not be written, the code is 1, also after a refused number, and
stderr ends with the write error.

## Authoring findings

- **An unfinished line is kept newest first,** so that adding an octet does not
  copy it. `reverse` turns it round once, at its end.
- **The tool builds natively.** `ken native-build` took 15 s of processor time. The
  program answered as GNU does for 2,100 made-up command lines, but for what the
  [README](README.md) lists. Most of them are refused.
