# `stat`: print a file's metadata under a FORMAT

`stat` prints what GNU `stat` 9.7 prints for each FILE with `LC_ALL=C` and
the zone UTC, when a FORMAT is given or the terse form is asked for. Run it
from the directory whose files it may see:

```sh
ken run examples/stat/stat.ken.md -- -c FORMAT FILE...
ken run examples/stat/stat.ken.md -- -t FILE...
```

- `-c FORMAT`, `--format=FORMAT`: the text of FORMAT and a newline, with each
  directive such as `%s` or `%a` replaced.
- `-t`, `--terse`: every field on one line, which is a fixed FORMAT.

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
9. [Output](#output)
10. [Messages](#messages)
11. [Exit codes](#exit-codes)
12. [Divergences from GNU](#divergences-from-gnu)
13. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, and the capability
is scoped to the working directory. `file_metadata` needs no permission to
read the file itself, reports a final symbolic link as the link, and does not
wait for a FIFO's writer.

```ken
program capabilities FS APartial

import Capability.Console.Text (flush, write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText (io_error_text)

import Core.Classes.LawfulClasses (bool_and, bool_not)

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

import Data.Numeric.Binary
  (BinNat, BinOf, BinZero, PosBit, PosOne, bin_leq, bin_of_digits, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (mul)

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

import Data.Text.ShellEscape (shell_escape_body, shell_escape_double)

import Data.Text.Translate (byte_member)

import Data.Time.CivilDate (utc_clock, utc_clock_text, utc_date, utc_date_text, utc_from_unix)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation argv {
            Refused message ↦ refuse message;
            Run template operands ↦ stat_files cap template operands False (None IOError)
          }
      }
  }
```

## Options and operands

As in GNU, options may come before or after the operands, `--` ends them, and
a lone `-` is an operand. `-c` takes the rest of its cluster or the next
argument, the last `-c` wins, and `-c` beats `-t`. The arguments are read in
order, so the first one that is refused is the one reported.

```ken
-- The FORMAT, whether -t was given, and the operands, newest first.
data Options = MkOptions (Option Bytes) Bool (List Bytes)

-- What one argument leaves: options to go on with, options that still need a
-- FORMAT with the message for a missing one, or a message.
data Step = Continue Options | WantsFormat Options Bytes | Stop Bytes

data Invocation = Refused Bytes | Run (List PercentSegment) (List Bytes)

fn invocation (argv : List Bytes) : Invocation =
  match read_options (MkOptions (None Bytes) False (Nil Bytes)) argv {
    Err message ↦ Refused message;
    Ok options ↦ settled options
  }

fn read_options (seen : Options) (argv : List Bytes) : Result Bytes Options =
  match argv {
    Nil ↦ Ok Bytes Options seen;
    Cons first rest ↦
      match first {
        b"--" ↦ Ok Bytes Options (with_operands seen rest);
        _ ↦
          match read_argument seen first {
            Stop message ↦ Err Bytes Options message;
            Continue options ↦ read_options options rest;
            WantsFormat options missing ↦
              match rest {
                Nil ↦ Err Bytes Options missing;
                Cons format more ↦ read_options (with_format options format) more
              }
          }
      }
  }

fn read_argument (seen : Options) (argument : Bytes) : Step =
  match bytes_to_list argument {
    Nil ↦ Continue (with_operand seen argument);
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Continue (with_operand seen argument);
            Cons second _ ↦
              match second {
                45 ↦ read_long seen argument (split_value (bytes_to_list argument));
                _ ↦ read_letters seen rest
              }
          };
        _ ↦ Continue (with_operand seen argument)
      }
  }

fn read_letters (seen : Options) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        116 ↦ read_letters (with_terse seen) more;
        99 ↦
          match more {
            Nil ↦ WantsFormat seen (with_help b"option requires an argument -- 'c'");
            Cons _ _ ↦ Continue (with_format seen (list_to_bytes more))
          };
        76 ↦ Stop (unsupported_option b"-L");
        102 ↦ Stop (unsupported_option b"-f");
        _ ↦
          Stop
            (with_help
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

-- A long option's name with its two dashes, and what follows the first `=`.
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

fn read_long (seen : Options) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      let name : Bytes =
        list_to_bytes octets
      in
        match name {
          b"--format" ↦
            match value {
              Some format ↦ Continue (with_format seen format);
              None ↦
                WantsFormat seen (with_help (around b"option '" name b"' requires an argument"))
            };
          b"--terse" ↦
            match value {
              None ↦ Continue (with_terse seen);
              Some _ ↦ Stop (with_help (around b"option '" name b"' doesn't allow an argument"))
            };
          b"--printf" ↦ Stop (unsupported_option name);
          b"--cached" ↦ Stop (unsupported_option name);
          b"--dereference" ↦ Stop (unsupported_option name);
          b"--file-system" ↦ Stop (unsupported_option name);
          b"--help" ↦ Stop (unsupported_option name);
          b"--version" ↦ Stop (unsupported_option name);
          _ ↦ Stop (with_help (around b"unrecognized option '" argument b"'"))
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

fn with_operands (seen : Options) (more : List Bytes) : Options =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }
```

The last three checks are on the whole command line. GNU's default output
shows user and group names, which the tool has no way to find, so a run needs
`-c` or `-t`.

```ken
fn settled (options : Options) : Invocation =
  match options {
    MkOptions format terse operands ↦
      match operands {
        Nil ↦ Refused (with_help b"missing operand");
        Cons _ _ ↦
          match format {
            Some template ↦ templated template (reverse Bytes operands);
            None ↦
              match terse {
                True ↦ templated terse_format (reverse Bytes operands);
                False ↦
                  Refused (message b"the default output is not supported; use -c FORMAT or -t")
              }
          }
      }
  }

const terse_format : Bytes = b"%n %s %b %f %u %g %D %i %h %t %T %X %Y %Z %W %o"

fn templated (template : Bytes) (operands : List Bytes) : Invocation =
  let
    segments : List PercentSegment = scan_percent_template stat_percent_dialect template;
    messages : Bytes = refusals segments
  in
    match messages {
      b"" ↦ Run segments operands;
      _ ↦ Refused messages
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

fn refusals (segments : List PercentSegment) : Bytes =
  match segments {
    Nil ↦ b"";
    Cons first rest ↦ bytes_concat (refusal first) (refusals rest)
  }

fn refusal (segment : PercentSegment) : Bytes =
  match segment {
    PercentLiteral _ ↦ b"";
    PercentUnfinished _ ↦ b"";
    PercentDirective prefix letter ↦
      match byte_member (bytes_to_list b"UGNmC") letter {
        True ↦
          message
            (bytes_concat b"unsupported directive " (quote_operand_bytes (spelling segment)));
        False ↦
          match within_limit prefix {
            True ↦ b"";
            False ↦
              message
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
kept until the end: the remaining files are still examined for their own
messages, and only the first write error is reported.

The capability takes an empty path as the working directory itself. GNU says
that no such file exists, so the tool answers for an empty operand without
asking the host.

```ken
-- `failed` says whether a file was reported, and `unwritten` is the first
-- write error.
proc stat_files
      (cap : Cap APartial)
      (template : List PercentSegment)
      (operands : List Bytes)
      (failed : Bool)
      (unwritten : Option IOError)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ finish failed unwritten;
    Cons operand rest ↦
      host_bind
        APartial
        (Result IOError FileMetadata)
        ExitCode
        (examine cap operand)
        (λobserved.
          match observed {
            Err cause ↦
              host_bind
                APartial
                Unit
                ExitCode
                (say (cannot_statx operand cause))
                (λ_. stat_files cap template rest True unwritten);
            Ok metadata ↦
              match expanded template operand metadata {
                Whole text ↦
                  host_bind
                    APartial
                    (Option IOError)
                    ExitCode
                    (put unwritten text)
                    (λnow. stat_files cap template rest failed now);
                Broken text directive ↦
                  host_bind
                    APartial
                    (Option IOError)
                    ExitCode
                    (put unwritten text)
                    (λnow.
                      host_bind
                        APartial
                        Unit
                        ExitCode
                        (say
                          (message
                            (bytes_concat
                              (quote_operand_bytes directive)
                              b": invalid directive")))
                        (λ_. finish True now))
              }
          })
  }

proc examine
      (cap : Cap APartial) (operand : Bytes)
    : HostIO APartial (Result IOError FileMetadata)
    visits [FS] =
  match operand {
    b"" ↦
      host_pure
        APartial
        (Result IOError FileMetadata)
        (Err IOError FileMetadata IOError.NotFound);
    _ ↦
      host_bind
        APartial
        (Result FileError FileMetadata)
        (Result IOError FileMetadata)
        (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap operand))
        (λobserved.
          host_pure
            APartial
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
  render_printf_field (field_spec prefix) (PrintfUnsignedField style (binary value))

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
fn binary (value : Int) : BinNat = low_bits (count_of (bytes_to_list b"64")) value

fn low_bits (count : Nat) (value : Int) : BinNat =
  match count {
    Zero ↦ BinZero;
    Suc fewer ↦
      match value {
        0 ↦ BinZero;
        _ ↦
          match low_bits fewer (div_int value 2) {
            BinZero ↦ BinOf PosOne;
            BinOf high ↦ BinOf (PosBit (eq_int (mod_int value 2) 1) high)
          }
      }
  }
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
  render_printf_field plain_number (PrintfUnsignedField PrintfDecimal (binary value))

const plain_number : PrintfFieldSpec =
  MkPrintfFieldSpec Zero (None Nat) False False False PrintfMinusOnly

const nine : Nat = count_of (bytes_to_list b"9")

fn nine_digits (value : Int) : List UInt8 =
  render_printf_field
    (MkPrintfFieldSpec Zero (Some Nat nine) False False False PrintfMinusOnly)
    (PrintfUnsignedField PrintfDecimal (binary value))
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

## Output

Each file's text is written and flushed before the next file, so a message
stands after the text before it when both streams go to the same place. The
flush finds an error that the host's buffer would otherwise keep to itself.
After a write error nothing more is written to standard output.

```ken
proc put
      (unwritten : Option IOError) (text : Bytes)
    : HostIO APartial (Option IOError)
    visits [Console] =
  match unwritten {
    Some cause ↦ host_pure APartial (Option IOError) (Some IOError cause);
    None ↦
      host_bind
        APartial
        (Result IOError Unit)
        (Option IOError)
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λwritten.
          match written {
            Err cause ↦ host_pure APartial (Option IOError) (Some IOError cause);
            Ok _ ↦
              host_bind
                APartial
                (Result IOError Unit)
                (Option IOError)
                (host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout))
                (λflushed.
                  host_pure
                    APartial
                    (Option IOError)
                    (match flushed {
                      Err cause ↦ Some IOError cause;
                      Ok _ ↦ None IOError
                    }))
          })
  }

-- Writes to stderr. A failure to write there is not reported.
proc say (text : Bytes) : HostIO APartial Unit visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Unit
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stderr text))
    (λ_. host_pure APartial Unit MkUnit)

proc refuse (text : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Unit
    ExitCode
    (say text)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))

proc finish
      (failed : Bool) (unwritten : Option IOError)
    : HostIO APartial ExitCode
    visits [Console] =
  match unwritten {
    Some cause ↦ refuse (message (bytes_concat b"write error: " (io_error_text cause)));
    None ↦
      host_pure
        APartial
        ExitCode
        (match failed {
          True ↦ ExitCode.Failure 1;
          False ↦ ExitCode.Success
        })
  }
```

## Messages

The messages are GNU's, except where the tool refuses what GNU accepts. A
file's name is always quoted, from the public parts of
`Data.Text.ShellEscape`: in double quotes when `shell_escape_double` holds,
and otherwise in single quotes with the body `shell_escape_body` writes. A
directive is quoted by `Data.Text.OperandQuote`.

```ken
fn message (text : Bytes) : Bytes = around b"stat: " text b"\n"

fn with_help (text : Bytes) : Bytes =
  bytes_concat (message text) b"Try 'stat --help' for more information.\n"

fn unsupported_option (name : Bytes) : Bytes =
  message (around b"unsupported option '" name b"'")

fn cannot_statx (operand : Bytes) (cause : IOError) : Bytes =
  message (bytes_concat (around b"cannot statx " (quoted operand) b": ") (io_error_text cause))

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

fn quoted (name : Bytes) : Bytes =
  let octets : List UInt8 =
    bytes_to_list name
  in
    match shell_escape_double octets {
      True ↦ around b"\"" name b"\"";
      False ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (shell_escape_body False octets))
    }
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
- **Other options.** `-L` (`--dereference`), `-f` (`--file-system`),
  `--printf`, `--cached`, `--help` and `--version` are refused by name. GNU
  also accepts the start of a long option's name, such as `--form`, which the
  tool reports as unrecognized.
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
- **Only paths under the working directory.** An absolute path, a path through
  `..`, and a path through a symbolic link, `link/` included, fail with
  `Capability denied`. GNU follows them.
- **A write error after a message.** GNU writes `stat: write error` without a
  reason if there was output before the message. The tool always gives the
  reason.
- **A field the host did not supply** prints `?`, except the birth time. No
  file tried here lacked another field, so GNU's text for one was not
  measured, and no row pins this.

## Authoring findings

- **There is no native program.** `ken native-build` checks the tool and then
  refuses `pos_divmod` of `Data.Numeric.Binary`, the division that
  `Data.Time.CivilDate` uses. The tool itself does not call it:

  ```text
  error[E0075]: ken native-build: checked-core body view for checked
  computational IH authoritative runtime body at
  decl:native-program::Data::Numeric::Binary::pos_divmod failed in lane
  stale_field_identity_order: declaration
  decl:native-program::Data::Numeric::Binary::pos_divmod has stale field
  identity/order for decl:native-program::Data::Numeric::Binary::pos_divmod:
  pair body has no package-owned expected record/Sigma type
  ```

- **The scanner's `stat` dialect fits.** It reads `H` and `L` as modifiers
  only before `d` and `r`, takes a precision, and gives an unfinished
  directive its own case. Every row that GNU treats as unknown or invalid
  follows from the segments, without a second look at FORMAT.
- **`render_printf_field` pads everything but a time.** A time with a fraction
  is no `printf` conversion, so the tool builds its digits and sign and calls
  `pad_printf_octets`. `%a` uses the renderer too, because `mode_octal` has no
  precision, width or `#`.
- **`Int` has no conversion to `BinNat`.** The renderer takes a `BinNat` and
  the metadata an `Int`, so `binary` halves the number bit by bit. `du` goes
  through decimal digits for the same reason.
- **The checking dominates.** A check took about 65 s of processor time, of
  which the proofs of `Data.Time.CivilDate` were about 40 s.
