# `numfmt`: scale numbers to human-readable sizes

`numfmt --to=SCALE [NUMBER...]` prints each NUMBER scaled, one per line, as
GNU `numfmt` 9.7 does with `LC_ALL=C`. SCALE is `si`, `iec` or `iec-i`. With
no NUMBER it reads one number per line from standard input:

```sh
ken run examples/numfmt/numfmt.ken.md -- --to=SCALE [NUMBER...]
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

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution
Allow` lets root run it. It uses the interpreter and makes no native
parity claim.

`main` reads all the options first, so a refused option ends the run before
any number is scaled. Then it scales the operands, or standard input when
there are none.

```ken
program capabilities FS APartial, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Report
  (Report, complain, failure, finish, no_report, report_write, stop, warn)

import Capability.System.ErrorText
  (errno_text, io_error_errno, io_error_text, resource_io_error)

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

import Data.Collections.Derived (reverse)

import Data.Numeric.Binary (BinNat, bin_of_digits, bin_width)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.HumanSize (HumanIec, HumanIecI, HumanScale, HumanSi, human_size)

import Data.Text.OperandQuote (quote_operand_list)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match invocation (None HumanScale) argv {
        Usage ↦ usage;
        BadScale name ↦ stop APartial b"numfmt" (bad_scale name);
        Run scale operands ↦
          match operands {
            Nil ↦ read_lines scale;
            Cons _ _ ↦
              host_bind
                APartial
                (Turn Unfinished ExitCode)
                ExitCode
                (write_progress no_report (scale_operands scale (t "") operands))
                (λturn.
                  match turn {
                    Again (MkUnfinished _ report) ↦ finish APartial b"numfmt" report;
                    Done code ↦ host_pure APartial ExitCode code
                  })
          }
      }
  }
```

## Options and operands

The one option is `--to=SCALE`. As in GNU, options may come before or after
the operands, the last `--to` wins, and every argument after `--` is an
operand, as a lone `-` is anywhere. The first refused option in argument
order is the one reported: an unknown SCALE gets GNU's message, and
`--to=none` or any other option gets the usage line. So does a run with no
`--to` at all.

```ken
data Invocation = Usage | BadScale (List UInt8) | Run HumanScale (List Bytes)

data Argument = Operand | EndOfOptions | To (List UInt8) | Unsupported

data ScaleName = Scale HumanScale | Unscaled | Unknown

fn invocation (chosen : Option HumanScale) (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦ ready chosen (Nil Bytes);
    Cons first rest ↦
      match argument (bytes_to_list first) {
        Operand ↦ with_operand first (invocation chosen rest);
        EndOfOptions ↦ ready chosen rest;
        Unsupported ↦ Usage;
        To name ↦
          match scale_named name {
            Scale scale ↦ invocation (Some HumanScale scale) rest;
            Unscaled ↦ Usage;
            Unknown ↦ BadScale name
          }
      }
  }

fn ready (chosen : Option HumanScale) (operands : List Bytes) : Invocation =
  match chosen {
    None ↦ Usage;
    Some scale ↦ Run scale operands
  }

fn with_operand (operand : Bytes) (later : Invocation) : Invocation =
  match later {
    Usage ↦ Usage;
    BadScale name ↦ BadScale name;
    Run scale operands ↦ Run scale (Cons Bytes operand operands)
  }

fn argument (raw : List UInt8) : Argument =
  match after (bytes_to_list (t "--to=")) raw {
    Some name ↦ To name;
    None ↦
      match after (bytes_to_list (t "-")) raw {
        None ↦ Operand;
        Some rest ↦
          match rest {
            Nil ↦ Operand;
            Cons _ _ ↦
              match equals (t "--") raw {
                True ↦ EndOfOptions;
                False ↦ Unsupported
              }
          }
      }
  }

fn scale_named (name : List UInt8) : ScaleName =
  match equals (t "si") name {
    True ↦ Scale HumanSi;
    False ↦
      match equals (t "iec") name {
        True ↦ Scale HumanIec;
        False ↦
          match equals (t "iec-i") name {
            True ↦ Scale HumanIecI;
            False ↦
              match equals (t "none") name {
                True ↦ Unscaled;
                False ↦ Unknown
              }
          }
      }
  }

-- What follows `prefix` in `text`, or None if `text` does not start with it.
fn after (prefix : List UInt8) (text : List UInt8) : Option (List UInt8) =
  match prefix {
    Nil ↦ Some (List UInt8) text;
    Cons p more ↦
      match text {
        Nil ↦ None (List UInt8);
        Cons c rest ↦
          match eq_int (uint8_to_int p) (uint8_to_int c) {
            False ↦ None (List UInt8);
            True ↦ after more rest
          }
      }
  }

fn equals (word : Bytes) (text : List UInt8) : Bool =
  match after (bytes_to_list word) text {
    None ↦ False;
    Some rest ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦ False
      }
  }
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
          match leq_int (48 : Int) (uint8_to_int c) {
            False ↦ False;
            True ↦
              match leq_int (uint8_to_int c) (57 : Int) {
                False ↦ False;
                True ↦ digits_within less rest
              }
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
  bytes_concat output (bytes_concat scaled (t "\n"))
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

proc read_lines (scale : HumanScale) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Turn Unfinished ExitCode)
    ExitCode
    (repeat_turns
      APartial
      Unfinished
      ExitCode
      (read_chunk scale)
      loop_doublings
      (MkUnfinished (Nil UInt8) no_report))
    (λturn.
      match turn {
        Done code ↦ host_pure APartial ExitCode code;
        Again (MkUnfinished _ report) ↦ read_failed file_too_large report
      })

proc read_chunk
      (scale : HumanScale) (unfinished : Unfinished)
    : HostIO APartial (Turn Unfinished ExitCode)
    visits [Console] =
  match unfinished {
    MkUnfinished line report ↦
      host_bind
        APartial
        InputChunk
        (Turn Unfinished ExitCode)
        (readStdinChunk APartial)
        (λchunk.
          match chunk {
            InputFailed e ↦ done (read_failed (resource_reason e) report);
            InputEnd ↦ done (last_line scale (reverse UInt8 line) report);
            InputOctets octets ↦
              write_progress report (scale_chunk scale (t "") line (bytes_to_list octets))
          })
  }

proc done
      (ending : HostIO APartial ExitCode)
    : HostIO APartial (Turn Unfinished ExitCode)
    visits [Console] =
  host_bind
    APartial
    ExitCode
    (Turn Unfinished ExitCode)
    ending
    (λcode. host_pure APartial (Turn Unfinished ExitCode) (Done Unfinished ExitCode code))

proc last_line
      (scale : HumanScale) (line : List UInt8) (report : Report)
    : HostIO APartial ExitCode
    visits [Console] =
  match line {
    Nil ↦ finish APartial b"numfmt" report;
    Cons _ _ ↦
      match number line {
        None ↦ refuse line report;
        Some value ↦
          host_bind
            APartial
            (Result IOError Unit)
            ExitCode
            (put (human_size scale value))
            (λwritten. finish APartial b"numfmt" (report_write written report))
      }
  }
```

## Output and messages

The results of the operands are written in one write, and those of standard
input in one write per chunk. A refused number is named after the results
before it are written, and nothing after it is read as a number. It is quoted
by `quote_operand_list` from `Data.Text.OperandQuote`, as GNU quotes it in
the C locale: always in single quotes, with `\'` and `\\` for an apostrophe
and a backslash and the C escapes or three octal digits for the other bytes.
An unknown SCALE is quoted the same way:

    numfmt: invalid number: 'a\'b'

A result that cannot be written is reported once, at the end of the run, as
`numfmt: write error: REASON`, or without the reason if a refused number was
named after it. As in GNU, the run goes on until then. It ends at once if the
reader of a pipe has gone.

```ken
-- Writes the results, and then names the refused number or goes on with the
-- unfinished line.
proc write_progress
      (report : Report) (progress : Progress)
    : HostIO APartial (Turn Unfinished ExitCode)
    visits [Console] =
  match progress {
    Stopped output refused ↦
      done
        (host_bind
          APartial
          (Result IOError Unit)
          ExitCode
          (put output)
          (λwritten. refuse refused (report_write written report)));
    Going output line ↦
      host_bind
        APartial
        (Result IOError Unit)
        (Turn Unfinished ExitCode)
        (put output)
        (λwritten.
          match reader_gone written {
            True ↦ done (finish APartial b"numfmt" (report_write written report));
            False ↦
              host_pure
                APartial
                (Turn Unfinished ExitCode)
                (Again Unfinished ExitCode (MkUnfinished line (report_write written report)))
          })
  }

-- Writes to stdout. Empty output is not written, so it cannot fail.
proc put (output : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  match output {
    b"" ↦ host_pure APartial (Result IOError Unit) (Ok IOError Unit MkUnit);
    _ ↦ host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output)
  }

fn reader_gone (written : Result IOError Unit) : Bool =
  match written {
    Ok _ ↦ False;
    Err cause ↦
      match io_error_errno cause {
        None ↦ False;
        Some errno ↦ eq_int errno 32
      }
  }

-- A refused number exits 2, or 1 if a result before it was lost.
proc refuse (text : List UInt8) (report : Report) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Report
    ExitCode
    (warn APartial b"numfmt" (bytes_concat b"invalid number: " (quoted text)) report)
    (λwarned.
      host_bind
        APartial
        ExitCode
        ExitCode
        (finish APartial b"numfmt" warned)
        (λcode. host_pure APartial ExitCode (refused_code code)))

fn refused_code (code : ExitCode) : ExitCode =
  match code {
    ExitCode.Success ↦ ExitCode.Failure 2;
    ExitCode.Failure n ↦ ExitCode.Failure n
  }

proc read_failed (why : Bytes) (report : Report) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Report
    ExitCode
    (complain APartial b"numfmt" (bytes_concat b"error reading input: " why) report)
    (finish APartial b"numfmt")

-- GNU's text, whole. It lists `none`, which this tool refuses.
fn bad_scale (name : List UInt8) : Bytes =
  bytes_concat
    (t "invalid argument ")
    (bytes_concat
      (quoted name)
      (t
        " for '--to'\nValid arguments are:\n  - 'none'\n  - 'si'\n  - 'iec'\n  - 'iec-i'\nTry 'numfmt --help' for more information."))

fn quoted (text : List UInt8) : Bytes = list_to_bytes (quote_operand_list text)

-- Writes the usage line to stderr and exits with 1.
proc usage : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr b"usage: numfmt --to=SCALE [NUMBER...]\n"))
    (λ_. host_pure APartial ExitCode failure)

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ t "Unrecognized error"
  }

const file_too_large : Bytes = errno_text 27

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every number was scaled and written.
- **1:** An option was refused or `--to` was missing, or standard input
  could not be read; stderr says so. A refused option prints nothing on
  stdout.
- **2:** A number was refused, and stderr names it. The results before it
  are on stdout.

If a result could not be written, the code is 1, also after a refused number, and
stderr ends with the write error.

## Authoring findings

- **An unfinished line is kept newest first,** so that adding an octet does not
  copy it. `reverse` turns it round once, at its end.
- **Argument spelling is compared here.** `after` and `equals` compare an
  argument with a literal one octet at a time, as the other tools' option
  readers do for theirs.
