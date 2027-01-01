# `stat`: print a file's metadata under a FORMAT

`stat` prints what GNU `stat` 9.7 prints for each FILE with `LC_ALL=C` and
the zone UTC, when a FORMAT is given or the terse form is asked for. FILE is
any path:

```sh
ken run examples/stat/stat.ken.md -- [OPTION]... FILE...
```

- `-c FORMAT`, `--format=FORMAT`: the text of FORMAT and a newline, with each
  directive such as `%s` or `%a` replaced.
- `-t`, `--terse`: every field on one line, which is a fixed FORMAT.
- `--help` and `--version` print this tool's text and exit.

The catalog does the reading: `Data.Text.PercentTemplate` splits FORMAT,
`Data.Filesystem.Metadata` reads each field by name, `Data.Time.CivilDate`
turns seconds into a date, and `Data.Text.PrintfFormat` pads a number. This
file reads the arguments, says which field a directive means, and writes the
messages.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Refused directives](#refused-directives)
4. [One file after another](#one-file-after-another)
5. [Expanding the FORMAT](#expanding-the-format)
6. [Directives](#directives)
7. [Numbers and text](#numbers-and-text)
8. [Times](#times)
9. [Output and messages](#output-and-messages)
10. [Exit codes](#exit-codes)
11. [Divergences from GNU](#divergences-from-gnu)
12. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can look at every name that its user can look at. `RootExecution Allow` lets
root run it. `file_metadata` needs no permission to read the file itself,
reports a final symbolic link as the link, and does not wait for a FIFO's
writer.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (file_metadata)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMustFollow,
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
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
    losses_never_end,
    no_report,
    put_piece)

import Capability.System.ErrorText (io_error_text)

import Core.Classes.LawfulClasses (bool_and)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (list_append, reverse, take)

import Data.Filesystem.Metadata
  (metadata_accessed,
    metadata_block_size,
    metadata_blocks,
    metadata_born,
    metadata_changed,
    metadata_device_major,
    metadata_device_minor,
    metadata_group,
    metadata_inode,
    metadata_kind,
    metadata_links,
    metadata_mode,
    metadata_modified,
    metadata_owner,
    metadata_size,
    metadata_special_major,
    metadata_special_minor)

import Data.Filesystem.ModeText (mode_bits_from_int, mode_symbolic)

import Data.Numeric.Binary (BinNat, bin_leq, bin_of_digits, int_to_bin, nat_of_bin)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.PercentTemplate
  (MkPercentPrefix,
    PercentDirective,
    PercentLiteral,
    PercentPrefix,
    PercentSegment,
    PercentUnfinished,
    percent_segment_octets,
    scan_percent_template,
    stat_percent_dialect)

import Data.Text.PrintfFormat
  (MkPrintfFieldSpec,
    PrintfAlignLeft,
    PrintfAlignRight,
    PrintfAlignment,
    PrintfDecimal,
    PrintfFieldSpec,
    PrintfLowerHex,
    PrintfMinusOnly,
    PrintfOctal,
    PrintfTextField,
    PrintfUnsignedField,
    PrintfUnsignedStyle,
    PrintfZeroFill,
    pad_printf_octets,
    render_printf_field)

import Data.Text.ShellEscape (shell_escape_always_bytes)

import Data.Text.Translate (byte_member)

import Data.Time.CivilDate (utc_clock, utc_clock_text, utc_date, utc_date_text, utc_from_unix)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match invocation (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"stat" ending;
            Ok job ↦
              match job {
                Run template operands ↦ stat_files cap template operands no_report
              }
          }
      }
  }
```

## Options and operands

As in GNU, options may come before or after the operands, `--` ends them, and
a lone `-` is an operand. `-c` takes the rest of its cluster or the next
argument, the last `-c` wins, and `-c` beats `-t`. The arguments are read in
order, so the first one that is refused is the one reported. If `POSIXLY_CORRECT`
is set, the first operand ends the options too. A long name may be shortened.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several. The options that the tool does not have are among them, without a line for
the help, so that each is refused by its name.

```ken
-- The FORMAT, whether -t was given, and the operands, newest first.
data Options = MkOptions (Option Bytes) Bool (List Bytes)

-- The tool's own name for each option. `Unsupported` holds what the message shows.
data Meaning = Formats | PrintsTerse | Unsupported Bytes | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (unsupported (Cons UInt8 (letter 'L' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-L")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--dereference" (Nil Bytes))
      Valueless
      b"--dereference")
  (Cons
    (Described Meaning)
    (unsupported (Cons UInt8 (letter 'f' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-f")
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--file-system" (Nil Bytes))
      Valueless
      b"--file-system")
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'c'
      Proved
      b"--format"
      (ValueMustFollow b"FORMAT")
      b"print FORMAT for each FILE"
      Formats)
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--printf" (Nil Bytes))
      (ValueMustFollow b"FORMAT")
      b"--printf")
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      't'
      Proved
      b"--terse"
      Valueless
      b"print every field on one line"
      PrintsTerse)
  (Cons
    (Described Meaning)
    (unsupported
      (Nil UInt8)
      (Cons Bytes b"--cached" (Nil Bytes))
      (ValueMustFollow b"MODE")
      b"--cached")
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))))))))

fn unsupported
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: stat [OPTION]... FILE...\n"
    (Cons Bytes b"Print the metadata of each FILE. One of -c and -t is needed.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))

data Job = Run (List PercentSegment) (List Bytes)

fn invocation (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Options b"stat" options posix after_argument
    (MkOptions (None Bytes) False (Nil Bytes))
    argv {
    Err ending ↦ Err Ending Job ending;
    Ok seen ↦ settled seen
  }

fn after_argument (seen : Options) (chosen : Chosen Meaning) : Result Ending Options =
  match chosen {
    ChosenOperand operand ↦ Ok Ending Options (with_operand seen operand);
    ChosenOption meaning value ↦
      match meaning {
        Formats ↦
          match value {
            Some format ↦ Ok Ending Options (with_format seen format);
            -- Not reached: `-c` comes with a value, by its rule.
            None ↦ Ok Ending Options seen
          };
        PrintsTerse ↦ Ok Ending Options (with_terse seen);
        Unsupported shown ↦
          Err Ending Options (Refusal (around b"unsupported option '" shown b"'"));
        PrintsHelp ↦ Err Ending Options (OwnText help_text);
        PrintsVersion ↦ Err Ending Options (OwnText b"stat (Ken examples)\n")
      }
  }

fn with_format (seen : Options) (format : Bytes) : Options =
  match seen {
    MkOptions _ terse operands ↦ MkOptions (Some Bytes format) terse operands
  }

fn with_terse (seen : Options) : Options =
  match seen {
    MkOptions format _ operands ↦ MkOptions format True operands
  }

fn with_operand (seen : Options) (operand : Bytes) : Options =
  match seen {
    MkOptions format terse operands ↦ MkOptions format terse (Cons Bytes operand operands)
  }
```

The last three checks are on the whole command line. GNU's default output
shows user and group names, which the tool has no way to find, so a run needs
`-c` or `-t`.

```ken
fn settled (seen : Options) : Result Ending Job =
  match seen {
    MkOptions format terse operands ↦
      match operands {
        Nil ↦ Err Ending Job (misuse b"stat" b"missing operand");
        Cons _ _ ↦
          match format {
            Some template ↦ templated template (reverse Bytes operands);
            None ↦
              match terse {
                True ↦ templated terse_format (reverse Bytes operands);
                False ↦
                  Err
                    Ending
                    Job
                    (Refusal b"the default output is not supported; use -c FORMAT or -t")
              }
          }
      }
  }

const terse_format : Bytes = b"%n %s %b %f %u %g %D %i %h %t %T %X %Y %Z %W %o"

fn templated (template : Bytes) (operands : List Bytes) : Result Ending Job =
  let segments : List PercentSegment =
    scan_percent_template stat_percent_dialect template
  in
    match refusals segments {
      Nil ↦ Ok Ending Job (Run segments operands);
      Cons first more ↦ Err Ending Job (Refusal (bytes_concat first (later_lines more)))
    }

-- Each refusal has a line of its own, which begins with the name of the tool.
fn later_lines (problems : List Bytes) : Bytes =
  match problems {
    Nil ↦ b"";
    Cons problem more ↦ around b"\nstat: " problem (later_lines more)
  }
```

## Refused directives

Five directives have a meaning in GNU that the tool cannot give them: the
user and group names (`%U`, `%G`), the name with a link's target (`%N`), the
mount point (`%m`) and the security context (`%C`). Printing `?`, as for an
unknown directive, would be wrong output, so a FORMAT with one of them is
refused before any file is looked at. Each refused directive gets a message.

The padding functions take a width as a `Nat`, which costs memory in
proportion to its value. A width or precision is therefore compared with
`field_limit` as a `BinNat` before it becomes one, and a larger one is
refused here too.

```ken
const field_limit : BinNat = bin_of_digits (bytes_to_list b"65535")

fn refusals (segments : List PercentSegment) : List Bytes =
  match segments {
    Nil ↦ Nil Bytes;
    Cons first rest ↦
      match refusal first {
        None ↦ refusals rest;
        Some problem ↦ Cons Bytes problem (refusals rest)
      }
  }

fn refusal (segment : PercentSegment) : Option Bytes =
  match segment {
    PercentLiteral _ ↦ None Bytes;
    PercentUnfinished _ ↦ None Bytes;
    PercentDirective prefix letter ↦
      match byte_member (bytes_to_list b"UGNmC") letter {
        True ↦
          Some
            Bytes
            (bytes_concat b"unsupported directive " (quote_operand_bytes (spelling segment)));
        False ↦
          match within_limit prefix {
            True ↦ None Bytes;
            False ↦
              Some
                Bytes
                (bytes_concat
                  b"width or precision above 65535 in directive "
                  (quote_operand_bytes (spelling segment)))
          }
      }
  }

fn within_limit (prefix : PercentPrefix) : Bool =
  match prefix {
    MkPercentPrefix _ width precision _ ↦
      bool_and
        (bin_leq (bin_of_digits width) field_limit)
        (match precision {
          None ↦ True;
          Some digits ↦ bin_leq (bin_of_digits digits) field_limit
        })
  }

fn spelling (segment : PercentSegment) : Bytes = list_to_bytes (percent_segment_octets segment)
```

## One file after another

A file that cannot be examined is reported, and the others still print. An
invalid directive ends the run, after the text before it. A failed write is
kept until the end, and the remaining files are still examined and written. The
write error has a reason only if no message came after the last lost text. If the
reader of a pipe has gone, the run ends at once.

The capability takes an empty path as the working directory itself. GNU says
that no such file exists, so the tool answers for an empty operand without
asking the host.

```ken
proc stat_files
      (cap : Cap ReadOnly)
      (template : List PercentSegment)
      (operands : List Bytes)
      (report : Report)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ finish ReadOnly b"stat" report;
    Cons operand rest ↦
      host_bind
        ReadOnly
        (Result IOError FileMetadata)
        ExitCode
        (examine cap operand)
        (λobserved.
          match observed {
            Err cause ↦
              host_bind
                ReadOnly
                Report
                ExitCode
                (complain ReadOnly b"stat" (cannot_statx operand cause) report)
                (stat_files cap template rest);
            Ok metadata ↦
              host_bind
                ReadOnly
                Went
                ExitCode
                (tell (expanded template operand metadata) report)
                (λwent.
                  match went {
                    Halted last ↦ finish ReadOnly b"stat" last;
                    GoneOn later ↦ stat_files cap template rest later
                  })
          })
  }

-- After a file the run goes on, or a directive or standard output has ended it.
data Went = GoneOn Report | Halted Report

proc examine
      (cap : Cap ReadOnly) (operand : Bytes)
    : HostIO ReadOnly (Result IOError FileMetadata)
    visits [FS] =
  match operand {
    b"" ↦
      host_pure
        ReadOnly
        (Result IOError FileMetadata)
        (Err IOError FileMetadata IOError.NotFound);
    _ ↦
      host_bind
        ReadOnly
        (Result FileError FileMetadata)
        (Result IOError FileMetadata)
        (host_fs ReadOnly (Result FileError FileMetadata) (file_metadata ReadOnly cap operand))
        (λobserved.
          host_pure
            ReadOnly
            (Result IOError FileMetadata)
            (match observed {
              Ok metadata ↦ Ok IOError FileMetadata metadata;
              Err failure ↦
                match failure {
                  MkFileError _ _ cause ↦ Err IOError FileMetadata cause
                }
            }))
  }
```

## Expanding the FORMAT

`scan_percent_template` splits FORMAT into text, directives and unfinished
directives, and by its lossless law the spellings of the segments join up to
FORMAT. `%%` is a percent sign, and so is a `%` that ends FORMAT. Either of
them with something in between, such as `%5%` or a final `%5`, is an invalid
directive.

```ken
-- The text for one file, or the text before an invalid directive and the
-- directive.
data Expanded = Whole Bytes | Broken Bytes Bytes

fn expanded
      (template : List PercentSegment) (operand : Bytes) (metadata : FileMetadata)
    : Expanded =
  match expanded_octets template operand metadata {
    MkPrefixed text invalid ↦
      match invalid {
        None ↦ Whole (list_to_bytes text);
        Some directive ↦ Broken (list_to_bytes text) directive
      }
  }

data Prefixed = MkPrefixed (List UInt8) (Option Bytes)

fn expanded_octets
      (template : List PercentSegment) (operand : Bytes) (metadata : FileMetadata)
    : Prefixed =
  match template {
    Nil ↦ MkPrefixed (bytes_to_list b"\n") (None Bytes);
    Cons segment rest ↦
      match is_invalid segment {
        True ↦ MkPrefixed (Nil UInt8) (Some Bytes (spelling segment));
        False ↦
          match expanded_octets rest operand metadata {
            MkPrefixed text invalid ↦
              MkPrefixed
                (list_append UInt8 (segment_text operand metadata segment) text)
                invalid
          }
      }
  }

fn is_invalid (segment : PercentSegment) : Bool =
  match segment {
    PercentLiteral _ ↦ False;
    PercentUnfinished _ ↦
      match spelling segment {
        b"%" ↦ False;
        _ ↦ True
      };
    PercentDirective _ letter ↦
      match letter {
        37 ↦
          match spelling segment {
            b"%%" ↦ False;
            _ ↦ True
          };
        _ ↦ False
      }
  }

fn segment_text
      (operand : Bytes) (metadata : FileMetadata) (segment : PercentSegment)
    : List UInt8 =
  match segment {
    PercentLiteral octets ↦ octets;
    PercentUnfinished _ ↦ bytes_to_list b"%";
    PercentDirective prefix letter ↦ directive_text operand metadata prefix letter
  }
```

## Directives

A field that the host did not supply prints `?`, the text of an unknown
directive. The birth time is the exception: GNU prints `-` for `%w` and the
second 0 for `%W`. The numbers of the device a node stands for are 0 when the
file is no device node, which is a value and not a missing field.

```ken
fn directive_text
      (operand : Bytes) (metadata : FileMetadata) (prefix : PercentPrefix) (letter : UInt8)
    : List UInt8 =
  match letter {
    -- The name, the type and the mode
    110 ↦ text_field prefix operand;
    70 ↦ text_field prefix (kind_name metadata);
    65 ↦ symbolic_mode prefix metadata;
    97 ↦ known_field prefix PrintfOctal (metadata_mode metadata);
    102 ↦ known_field prefix PrintfLowerHex (raw_mode metadata);
    -- Sizes and counts
    115 ↦ number_field prefix PrintfDecimal (metadata_size metadata);
    98 ↦ known_field prefix PrintfDecimal (metadata_blocks metadata);
    66 ↦ number_field prefix PrintfDecimal 512;
    111 ↦ number_field prefix PrintfDecimal (metadata_block_size metadata);
    104 ↦ known_field prefix PrintfDecimal (metadata_links metadata);
    105 ↦ known_field prefix PrintfDecimal (metadata_inode metadata);
    -- The owner
    117 ↦ known_field prefix PrintfDecimal (metadata_owner metadata);
    103 ↦ known_field prefix PrintfDecimal (metadata_group metadata);
    -- The device that holds the file, and the one that a node stands for
    100 ↦
      device_field
        prefix
        PrintfDecimal
        (metadata_device_major metadata)
        (metadata_device_minor metadata);
    68 ↦
      device_field
        prefix
        PrintfLowerHex
        (metadata_device_major metadata)
        (metadata_device_minor metadata);
    114 ↦ device_field prefix PrintfDecimal (special_major metadata) (special_minor metadata);
    82 ↦ device_field prefix PrintfLowerHex (special_major metadata) (special_minor metadata);
    116 ↦ number_field prefix PrintfLowerHex (special_major metadata);
    84 ↦ number_field prefix PrintfLowerHex (special_minor metadata);
    -- Times
    120 ↦ date_field prefix b"?" (metadata_accessed metadata);
    121 ↦ date_field prefix b"?" (metadata_modified metadata);
    122 ↦ date_field prefix b"?" (metadata_changed metadata);
    119 ↦ date_field prefix b"-" (metadata_born metadata);
    88 ↦ known_seconds prefix (metadata_accessed metadata);
    89 ↦ known_seconds prefix (metadata_modified metadata);
    90 ↦ known_seconds prefix (metadata_changed metadata);
    87 ↦ birth_seconds prefix (metadata_born metadata);
    37 ↦ bytes_to_list b"%";
    _ ↦ missing
  }

const missing : List UInt8 = bytes_to_list b"?"

fn special_major (metadata : FileMetadata) : Int = or_zero (metadata_special_major metadata)

fn special_minor (metadata : FileMetadata) : Int = or_zero (metadata_special_minor metadata)

fn or_zero (value : Option Int) : Int =
  match value {
    None ↦ 0;
    Some number ↦ number
  }

fn symbolic_mode (prefix : PercentPrefix) (metadata : FileMetadata) : List UInt8 =
  match metadata_mode metadata {
    None ↦ missing;
    Some mode ↦
      match mode_bits_from_int mode {
        None ↦ missing;
        Some bits ↦ text_field prefix (mode_symbolic (metadata_kind metadata) bits)
      }
  }

fn kind_name (metadata : FileMetadata) : Bytes =
  match metadata_kind metadata {
    FileKind.KFile ↦
      match metadata_size metadata {
        0 ↦ b"regular empty file";
        _ ↦ b"regular file"
      };
    FileKind.KDirectory ↦ b"directory";
    FileKind.KSymlink ↦ b"symbolic link";
    FileKind.KOther ↦ b"weird file";
    FileKind.KFifo ↦ b"fifo";
    FileKind.KSocket ↦ b"socket";
    FileKind.KBlockDevice ↦ b"block special file";
    FileKind.KCharDevice ↦ b"character special file"
  }

-- The mode as the kernel stores it, with the file type above the mode bits.
fn raw_mode (metadata : FileMetadata) : Option Int =
  match metadata_mode metadata {
    None ↦ None Int;
    Some mode ↦ Some Int (add_int (kind_bits (metadata_kind metadata)) mode)
  }

fn kind_bits (kind : FileKind) : Int =
  match kind {
    FileKind.KFile ↦ 32768;
    FileKind.KDirectory ↦ 16384;
    FileKind.KSymlink ↦ 40960;
    FileKind.KOther ↦ 0;
    FileKind.KFifo ↦ 4096;
    FileKind.KSocket ↦ 49152;
    FileKind.KBlockDevice ↦ 24576;
    FileKind.KCharDevice ↦ 8192
  }
```

`H` and `L` before `d` or `r` ask for the major or the minor number alone.
The scanner reads them as a modifier only there, so `%Hs` is an unknown
directive `%H` and the text `s`. Without a modifier the two numbers are
packed into one, as the C library's `makedev` packs them: the low 8 bits of
the minor, the low 12 bits of the major, and then the rest of each.

```ken
fn device_field
      (prefix : PercentPrefix) (style : PrintfUnsignedStyle) (major : Int) (minor : Int)
    : List UInt8 =
  match prefix {
    MkPercentPrefix _ _ _ modifiers ↦
      match list_to_bytes modifiers {
        b"H" ↦ number_field prefix style major;
        b"L" ↦ number_field prefix style minor;
        _ ↦ number_field prefix style (device_number major minor)
      }
  }

fn device_number (major : Int) (minor : Int) : Int =
  add_int
    (add_int (mod_int minor 256) (mul_int 256 (mod_int major 4096)))
    (add_int
      (mul_int 1048576 (div_int minor 256))
      (mul_int 17592186044416 (div_int major 4096)))
```

## Numbers and text

`render_printf_field` pads both. `-` puts the padding on the right, `0` fills
a number with zeros, `#` marks octal and hexadecimal, and a precision cuts a
text or sets the least digits of a number. `+` and a space count only for
times, and `'` and `I` change nothing with `LC_ALL=C`.

```ken
fn text_field (prefix : PercentPrefix) (text : Bytes) : List UInt8 =
  render_printf_field (field_spec prefix) (PrintfTextField (bytes_to_list text))

fn known_field
      (prefix : PercentPrefix) (style : PrintfUnsignedStyle) (value : Option Int)
    : List UInt8 =
  match value {
    None ↦ missing;
    Some number ↦ number_field prefix style number
  }

fn number_field
      (prefix : PercentPrefix) (style : PrintfUnsignedStyle) (value : Int)
    : List UInt8 =
  render_printf_field
    (field_spec prefix)
    (PrintfUnsignedField style (int_to_bin sixty_four value))

fn field_spec (prefix : PercentPrefix) : PrintfFieldSpec =
  match prefix {
    MkPercentPrefix flags width precision _ ↦
      MkPrintfFieldSpec
        (count_of width)
        (match precision {
          None ↦ None Nat;
          Some digits ↦ Some Nat (count_of digits)
        })
        (byte_member flags (45 : UInt8))
        (byte_member flags (48 : UInt8))
        (byte_member flags (35 : UInt8))
        PrintfMinusOnly
  }

-- `refusals` has kept every number that comes here at or below the limit.
fn count_of (digits : List UInt8) : Nat = nat_of_bin (bin_of_digits digits)

-- Every number the kernel reports has at most 64 bits.
const sixty_four : Nat = count_of (bytes_to_list b"64")
```

## Times

An `Instant` counts nanoseconds from 1970, and before 1970 the count is
negative. `%x` and its kind print the date and time of the second at or
before it and the nanoseconds after that second. `Data.Time.CivilDate` knows
the years 0000 to 9999. For any other the tool prints the second and the
nanoseconds without a date, as GNU does where its own calendar ends.

```ken
const billion : Int = 1000000000

fn second_before (nanos : Int) : Int =
  let truncated : Int =
    div_int nanos billion
  in
    match leq_int (mul_int truncated billion) nanos {
      True ↦ truncated;
      False ↦ sub_int truncated 1
    }

fn date_field (prefix : PercentPrefix) (unknown : Bytes) (time : Option Instant) : List UInt8 =
  match time {
    None ↦ text_field prefix unknown;
    Some (Instant.MkInstant nanos) ↦ text_field prefix (date_text nanos)
  }

fn date_text (nanos : Int) : Bytes =
  let
    second : Int = second_before nanos;
    fraction : Bytes =
      bytes_concat b"." (list_to_bytes (nine_digits (sub_int nanos (mul_int second billion))))
  in
    match utc_from_unix second {
      Ok utc ↦
        bytes_concat
          (utc_date_text (utc_date utc))
          (bytes_concat
            b" "
            (bytes_concat (utc_clock_text (utc_clock utc)) (bytes_concat fraction b" +0000")));
      Err _ ↦ bytes_concat (signed_decimal second) fraction
    }

fn signed_decimal (value : Int) : Bytes =
  match leq_int 0 value {
    True ↦ list_to_bytes (decimal value);
    False ↦ bytes_concat b"-" (list_to_bytes (decimal (sub_int 0 value)))
  }

fn decimal (value : Int) : List UInt8 =
  render_printf_field
    plain_number
    (PrintfUnsignedField PrintfDecimal (int_to_bin sixty_four value))

const plain_number : PrintfFieldSpec =
  MkPrintfFieldSpec Zero (None Nat) False False False PrintfMinusOnly

const nine : Nat = count_of (bytes_to_list b"9")

fn nine_digits (value : Int) : List UInt8 =
  render_printf_field
    (MkPrintfFieldSpec Zero (Some Nat nine) False False False PrintfMinusOnly)
    (PrintfUnsignedField PrintfDecimal (int_to_bin sixty_four value))
```

`%X` and its kind print the seconds. A precision asks for that many digits of
the fraction, and a lone `.` for all nine. The digits after the last one are
cut, and before 1970 they are cut from the size of the number: a quarter
second before 1970 prints `-0.25` under `%.2Y` and `-0.2` under `%.1Y`.

When no digit is asked for, or every digit kept is 0, the number is the second
at or before the time. So `%Y` prints `-1` for that time, and 0.04 seconds
before 1970 print `-1.0` under `%.1Y`, not `-0.0`.

```ken
fn known_seconds (prefix : PercentPrefix) (time : Option Instant) : List UInt8 =
  match time {
    None ↦ missing;
    Some (Instant.MkInstant nanos) ↦ seconds_field prefix nanos
  }

fn birth_seconds (prefix : PercentPrefix) (time : Option Instant) : List UInt8 =
  match time {
    None ↦ seconds_field prefix 0;
    Some (Instant.MkInstant nanos) ↦ seconds_field prefix nanos
  }

fn seconds_field (prefix : PercentPrefix) (nanos : Int) : List UInt8 =
  match prefix {
    MkPercentPrefix flags width precision _ ↦
      pad_printf_octets
        (count_of width)
        (alignment flags)
        (sign flags nanos)
        (seconds_text (fraction_length precision) nanos)
  }

fn fraction_length (precision : Option (List UInt8)) : Nat =
  match precision {
    None ↦ Zero;
    Some digits ↦
      match digits {
        Nil ↦ nine;
        Cons _ _ ↦ count_of digits
      }
  }

fn alignment (flags : List UInt8) : PrintfAlignment =
  match byte_member flags (45 : UInt8) {
    True ↦ PrintfAlignLeft;
    False ↦
      match byte_member flags (48 : UInt8) {
        True ↦ PrintfZeroFill;
        False ↦ PrintfAlignRight
      }
  }

fn sign (flags : List UInt8) (nanos : Int) : List UInt8 =
  match leq_int 0 nanos {
    False ↦ bytes_to_list b"-";
    True ↦
      match byte_member flags (43 : UInt8) {
        True ↦ bytes_to_list b"+";
        False ↦
          match byte_member flags (32 : UInt8) {
            True ↦ bytes_to_list b" ";
            False ↦ Nil UInt8
          }
      }
  }

-- The digits without the sign.
fn seconds_text (length : Nat) (nanos : Int) : List UInt8 =
  let
    size : Int = magnitude nanos;
    kept : List UInt8 =
      take UInt8 length (then_zeros length (nine_digits (mod_int size billion)))
  in
    list_append
      UInt8
      (decimal
        (match all_zeros kept {
          True ↦ magnitude (second_before nanos);
          False ↦ div_int size billion
        }))
      (match kept {
        Nil ↦ Nil UInt8;
        Cons _ _ ↦ Cons UInt8 (46 : UInt8) kept
      })

fn magnitude (value : Int) : Int =
  match leq_int 0 value {
    True ↦ value;
    False ↦ sub_int 0 value
  }

-- `digits`, with zeros after them up to `length`.
fn then_zeros (length : Nat) (digits : List UInt8) : List UInt8 =
  pad_printf_octets length PrintfZeroFill digits (Nil UInt8)

fn all_zeros (digits : List UInt8) : Bool =
  match digits {
    Nil ↦ True;
    Cons first rest ↦
      match first {
        48 ↦ all_zeros rest;
        _ ↦ False
      }
  }
```

## Output and messages

Each file's text is written before the next file is read, so a message stands
after the text before it when both streams go to the same place. After a write
error the next text is still tried, as in GNU. `Capability.Process.Report` has the
record of what has failed.

The messages are GNU's, except where the tool refuses what GNU accepts. A
file's name is always quoted, by `shell_escape_always_bytes` from
`Data.Text.ShellEscape`. A directive is quoted by `Data.Text.OperandQuote`.

```ken
proc tell (text : Expanded) (report : Report) : HostIO ReadOnly Went visits [Console] =
  match text {
    Whole whole ↦
      host_bind
        ReadOnly
        Sent
        Went
        (put_piece ReadOnly b"stat" losses_never_end whole report)
        (λsent.
          host_pure
            ReadOnly
            Went
            (match sent {
              RunEnds last ↦ Halted last;
              StillOpen later ↦ GoneOn later
            }));
    Broken before directive ↦
      host_bind
        ReadOnly
        Sent
        Went
        (put_piece ReadOnly b"stat" losses_never_end before report)
        (λsent.
          match sent {
            RunEnds last ↦ host_pure ReadOnly Went (Halted last);
            StillOpen later ↦
              host_bind
                ReadOnly
                Report
                Went
                (complain
                  ReadOnly
                  b"stat"
                  (bytes_concat (quote_operand_bytes directive) b": invalid directive")
                  later)
                (λlast. host_pure ReadOnly Went (Halted last))
          })
  }

fn cannot_statx (operand : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around b"cannot statx " (shell_escape_always_bytes operand) b": ")
    (io_error_text cause)
```

## Exit codes

- **0:** Every file was printed.
- **1:** A file could not be examined, a directive was invalid, standard
  output could not be written, or the command line or FORMAT was refused. A
  message on stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C` and `TZ=UTC`:

- **The default output**, without `-c` or `-t`, is refused by name, because it
  shows user and group names. So are the directives `%U`, `%G`, `%N`, `%m` and
  `%C`, before any output.
- **Other options.** `-L` (`--dereference`), `-f` (`--file-system`), `--printf`
  and `--cached` are refused by name.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **The operand `-`** is a file named `-`. GNU reads standard input.
- **A width or precision above 65535** is refused before any output. GNU
  writes the columns.
- **A width on a time with a fraction** pads the whole text to that width, as
  it does for every other directive. GNU does the same when the text is
  shorter than the width. When the text is longer and the width is 12 or more,
  GNU adds as many spaces after it as the width falls short: `%12.3Y` prints
  `1709210096.000` and two spaces.
- **Times are always UTC**, whatever `TZ` says.
- **Years outside 0000 to 9999** print as seconds, such as
  `253402300800.000000000`. GNU prints the date.
- **A field the host did not supply** prints `?`, except the birth time. No
  file tried here lacked another field, so GNU's text for one was not
  measured, and no row pins this.

## Authoring findings

- **The tool builds natively.** `ken native-build` took two minutes with a debug
  build of `ken` on a busy machine. The program answered as GNU did for `-t`, for
  sizes, modes and times under `-c`, and for a file that does not exist, through
  relative and absolute paths. No row runs it. An earlier `ken` refused
  `pos_divmod` of `Data.Numeric.Binary`, which `Data.Time.CivilDate` uses.

- **The scanner's `stat` dialect fits.** It reads `H` and `L` as modifiers
  only before `d` and `r`, takes a precision, and gives an unfinished
  directive its own case. Every row that GNU treats as unknown or invalid
  follows from the segments, without a second look at FORMAT.
- **`render_printf_field` pads everything but a time.** A time with a fraction
  is no `printf` conversion, so the tool builds its digits and sign and calls
  `pad_printf_octets`. `%a` uses the renderer too, because `mode_octal` has no
  precision, width or `#`.
- **The checking dominates.** A check took about 65 s of processor time, of
  which the proofs of `Data.Time.CivilDate` were about 40 s.
