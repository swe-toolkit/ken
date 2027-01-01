# `truncate`: set the length of files

`truncate [OPTION]... FILE...` sets the length of each FILE as GNU `truncate` 9.7
does with `LC_ALL=C`. It writes the same messages, exits with the same status, and
leaves the same files. Octets past a shorter length are lost, and a longer file ends
in zeros. Run it with filesystem write access, from the directory the operands are
relative to:

```sh
ken run examples/truncate/truncate.ken.md -- [OPTION]... FILE...
```

- **`-s SIZE`**, `--size=SIZE`, is the new length, or how to get it from the present
  one.
- **`-r RFILE`**, `--reference=RFILE`, takes the length of RFILE instead of the
  present length of FILE.
- **`-c`**, `--no-create`, creates no file. Without it, a FILE that is missing is
  created.
- **`--help`** and **`--version`** print this tool's text and exit.

| SIZE | New length |
|---|---|
| `100`, `4K`, `2MB` | that many octets |
| `+100`, `-100` | that many more or fewer, and never less than 0 |
| `<100`, `>100` | at most, or at least, that many |
| `/100`, `%100` | the next multiple below, or above, unless it is one already |

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [Reading a SIZE](#reading-a-size)
4. [The new length](#the-new-length)
5. [Changing a file](#changing-a-file)
6. [The length of RFILE](#the-length-of-rfile)
7. [Messages](#messages)
8. [Exit codes](#exit-codes)
9. [Divergences from GNU](#divergences-from-gnu)
10. [Authoring findings](#authoring-findings)

## The program

**All arguments are read before any file is opened.** So a SIZE that is refused, an
unknown option or a missing operand leaves every file as it was and creates none.
The files are then changed in order, and one that fails does not stop the later
ones.

The tool may change what its user may, wherever that is. `FollowWithinScope`
lets the host follow links, since GNU changes what a link leads to.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Parsing.Numeric (decimal_text)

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
    ValueMustFollow,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, complain, finish, finish_early, no_report, stop)

import Capability.System.ErrorText
  (io_error_errno, io_error_text, resource_error_text, resource_io_error)

import Capability.System.IO (setLength)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withResource)

import Core.Classes.LawfulClasses (IsTrue, Ord_instance_Int, and_true, bool_and)

import Data.Collections.Derived (reverse)

import Data.Filesystem.Metadata (metadata_kind, metadata_size)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Text.CountText (PowerUnit, SizeUnit, whole_size, without_blanks)

import Data.Text.Digits (starts_with_digit)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early FullAccess b"truncate" ending;
            Ok job ↦ run_job cap job
          }
      }
  }

proc run_job
      (cap : Cap FullAccess) (job : Job)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match job {
    MkJob existing_only size reference files ↦
      match reference {
        None ↦ change_files (MkChange cap existing_only size (None Int)) files no_report;
        Some name ↦
          host_bind
            FullAccess
            (Result Bytes Int)
            ExitCode
            (reference_length cap name)
            (λfound.
              match found {
                Err problem ↦ stop FullAccess b"truncate" problem;
                Ok length ↦
                  change_files
                    (MkChange cap existing_only size (Some Int length))
                    files
                    no_report
              })
      }
  }

-- What stays the same for all files: `-c`, SIZE, and the length of RFILE.
data Change = MkChange (Cap FullAccess) Bool Size (Option Int)

proc change_files
      (change : Change) (files : List Bytes) (report : Report)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match files {
    Nil ↦ finish FullAccess b"truncate" report;
    Cons name rest ↦
      host_bind
        FullAccess
        (Option Bytes)
        ExitCode
        (change_file change name)
        (λproblem.
          match problem {
            None ↦ change_files change rest report;
            Some message ↦
              host_bind
                FullAccess
                Report
                ExitCode
                (complain FullAccess b"truncate" message report)
                (change_files change rest)
          })
  }
```

## Options

Options may come before or after the operands, and letters may share an argument, as
in `-cs4`. After `--` every argument is an operand, and a lone `-` is one anywhere.
If `POSIXLY_CORRECT` is set, the first operand ends the options too. The arguments
are read in order, and the first `--help`, `--version` or refused option ends the
run.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several.

The last `-r` counts. A second `-s` is read with [the kind of the
first](#reading-a-size).

```ken
-- `-c`, SIZE, RFILE, and the operands, newest first.
data Settings = MkSettings Bool (Option Size) (Option Bytes) (List Bytes)

const no_settings : Settings = MkSettings False (None Size) (None Bytes) (Nil Bytes)

-- The tool's own name for each option.
-- `Blocks` is only known to be refused.
data Meaning = ExistingOnly | Blocks | Reference | NewSize | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name Meaning 'c' Proved b"--no-create" Valueless b"create no file" ExistingOnly)
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'o' Proved) (Nil UInt8))
      (Cons Bytes b"--io-blocks" (Nil Bytes))
      Valueless
      (Nil Bytes)
      Blocks)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'r'
      Proved
      b"--reference"
      (ValueMustFollow b"RFILE")
      b"start from the length of RFILE"
      Reference)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      's'
      Proved
      b"--size"
      (ValueMustFollow b"SIZE")
      b"the new length, or the change of it"
      NewSize)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: truncate [OPTION]... FILE...\n"
    (Cons Bytes b"Set the length of each FILE. A longer file ends in zeros.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"SIZE is a number, with K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n"
    (Cons
      Bytes
      b"A + or - before it changes the length, < and > give a limit, and / and % round.\n"
    (Nil Bytes))))))))

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings existing_only size reference operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok
            Ending
            Settings
            (MkSettings existing_only size reference (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            ExistingOnly ↦ Ok Ending Settings (MkSettings True size reference operands);
            Reference ↦ Ok Ending Settings (MkSettings existing_only size value operands);
            NewSize ↦
              match value {
                -- Not reached: `-s` comes with a value, by its rule.
                None ↦ Ok Ending Settings seen;
                Some text ↦
                  match read_size (kind_so_far size) text {
                    Err ending ↦ Err Ending Settings ending;
                    Ok given ↦
                      Ok
                        Ending
                        Settings
                        (MkSettings existing_only (Some Size given) reference operands)
                  }
              };
            Blocks ↦ Err Ending Settings (Refusal b"unsupported option '--io-blocks'");
            PrintsHelp ↦ Err Ending Settings (OwnText help_text);
            PrintsVersion ↦ Err Ending Settings (OwnText b"truncate (Ken examples)\n")
          }
      }
  }
```

`-r` alone gives every file the length of RFILE. That is a change by 0 octets from
it. With both options, SIZE has to be of a kind that starts from a length.

```ken
-- `-c`, SIZE, RFILE and the files.
data Job = MkJob Bool Size (Option Bytes) (List Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described
  Meaning
  Settings b"truncate" options
  posix
  after_argument
  no_settings
  argv {
    Err ending ↦ Err Ending Job ending;
    Ok settings ↦
      match settings {
        MkSettings existing_only size reference newest_first ↦
          match full_size size reference {
            Err ending ↦ Err Ending Job ending;
            Ok full ↦
              match newest_first {
                Nil ↦ Err Ending Job (misuse b"truncate" b"missing file operand");
                Cons _ _ ↦
                  Ok
                    Ending
                    Job
                    (MkJob existing_only full reference (reverse Bytes newest_first))
              }
          }
      }
  }

fn full_size (size : Option Size) (reference : Option Bytes) : Result Ending Size =
  match size {
    None ↦
      match reference {
        None ↦
          Err
            Ending
            Size
            (misuse b"truncate" b"you must specify either '--size' or '--reference'");
        Some _ ↦ Ok Ending Size (MkSize By 0)
      };
    Some given ↦
      match reference {
        None ↦ Ok Ending Size given;
        Some _ ↦
          match given {
            MkSize kind _ ↦
              match is_relative kind {
                True ↦ Ok Ending Size given;
                False ↦
                  Err
                    Ending
                    Size
                    (misuse
                      b"truncate"
                      b"you must specify a relative '--size' with '--reference'")
              }
          }
      }
  }
```

## Reading a SIZE

A SIZE has up to four parts:

1. blanks;
2. one of `<`, `>`, `/` and `%`, and more blanks, or else a sign, `+` or `-`;
3. decimal digits;
4. a unit.

The unit is one of the letters `KMGTPEZYRQ` for a power of 1024, with or without
`iB` after it, or a letter and `B` or `D` for a power of 1000. `K`, `M`, `G` and `T`
may be small. A unit without digits, as in `-s K`, counts as one, but not after a
sign.

The number is at most 2^63 - 1, or 2^63 after a minus sign. `whole_size` of
`Data.Text.CountText` reads the digits and the unit, and the signs and the marks are
read here.

**The kind stays from one `-s` to the next.** `-s +4 -s 5` makes a file 5 octets
longer, and `-s -3 -s 2` makes it 2 octets longer: the sign of the first says that
the length changes, and the number is that of the last. A later mark replaces the
kind, so `-s +4 -s '<3'` means at most 3 octets. A later sign does not: `-s +4 -s +5`
is an error.

A message quotes what is left after the blanks and the mark:

    truncate: Invalid number: '<4'

is the answer to `-s '<<4'`.

```ken
data Kind = Exactly | By | AtMost | AtLeast | RoundedDown | RoundedUp

data Size = MkSize Kind Int

fn kind_so_far (size : Option Size) : Kind =
  match size {
    None ↦ Exactly;
    Some given ↦
      match given {
        MkSize kind _ ↦ kind
      }
  }

fn is_relative (kind : Kind) : Bool =
  match kind {
    Exactly ↦ False;
    By ↦ True;
    AtMost ↦ True;
    AtLeast ↦ True;
    RoundedDown ↦ True;
    RoundedUp ↦ True
  }

fn read_size (earlier : Kind) (text : Bytes) : Result Ending Size =
  match without_blanks (bytes_to_list text) {
    Nil ↦ numbered earlier (Nil UInt8);
    Cons first rest ↦
      match mark_of first {
        Some kind ↦ perhaps_signed kind (without_blanks rest);
        None ↦ perhaps_signed earlier (Cons UInt8 first rest)
      }
  }

fn mark_of (octet : UInt8) : Option Kind =
  match octet {
    60 ↦ Some Kind AtMost;
    62 ↦ Some Kind AtLeast;
    47 ↦ Some Kind RoundedDown;
    37 ↦ Some Kind RoundedUp;
    _ ↦ None Kind
  }

fn perhaps_signed (kind : Kind) (octets : List UInt8) : Result Ending Size =
  match octets {
    Nil ↦ numbered kind octets;
    Cons first _ ↦
      match is_sign first {
        False ↦ numbered kind octets;
        True ↦
          match is_relative kind {
            True ↦
              Err Ending Size (misuse b"truncate" b"multiple relative modifiers specified");
            False ↦ numbered By octets
          }
      }
  }

fn numbered (kind : Kind) (octets : List UInt8) : Result Ending Size =
  match number_of octets {
    NoNumber ↦ Err Ending Size (Refusal (invalid_number octets));
    TooLarge ↦
      Err
        Ending
        Size
        (Refusal
          (bytes_concat (invalid_number octets) b": Value too large for defined data type"));
    Number value ↦
      match bool_and (is_rounded kind) (eq_int value 0) {
        True ↦ Err Ending Size (Refusal b"division by zero");
        False ↦ Ok Ending Size (MkSize kind value)
      }
  }

fn invalid_number (octets : List UInt8) : Bytes =
  bytes_concat b"Invalid number: " (quote_operand_bytes (list_to_bytes octets))

fn is_rounded (kind : Kind) : Bool =
  match kind {
    Exactly ↦ False;
    By ↦ False;
    AtMost ↦ False;
    AtLeast ↦ False;
    RoundedDown ↦ True;
    RoundedUp ↦ True
  }

data Numeral = NoNumber | TooLarge | Number Int

fn number_of (octets : List UInt8) : Numeral =
  match octets {
    Nil ↦ NoNumber;
    Cons first rest ↦
      match first {
        45 ↦
          match starts_with_digit rest {
            False ↦ NoNumber;
            True ↦ in_range (sub_int 0 1) (whole_size units (list_to_bytes rest))
          };
        _ ↦ in_range 1 (whole_size units (list_to_bytes octets))
      }
  }

const units : List SizeUnit =
  Cons SizeUnit (PowerUnit b"Kk")
  (Cons SizeUnit (PowerUnit b"Mm")
  (Cons SizeUnit (PowerUnit b"Gg")
  (Cons SizeUnit (PowerUnit b"Tt")
  (Cons SizeUnit (PowerUnit b"P")
  (Cons SizeUnit (PowerUnit b"E")
  (Cons SizeUnit (PowerUnit b"Z")
  (Cons SizeUnit (PowerUnit b"Y")
  (Cons SizeUnit (PowerUnit b"R")
  (Cons SizeUnit (PowerUnit b"Q")
  (Nil SizeUnit))))))))))

fn in_range (sign : Int) (size : Option Int) : Numeral =
  match size {
    None ↦ NoNumber;
    Some value ↦
      let number : Int =
        mul_int sign value
      in
        match bool_and
          (leq_int (sub_int 0 9223372036854775808) number)
          (leq_int number longest) {
          True ↦ Number number;
          False ↦ TooLarge
        }
  }

fn is_sign (octet : UInt8) : Bool =
  match octet {
    43 ↦ True;
    45 ↦ True;
    _ ↦ False
  }
```

## The new length

`new_length` has no effects. It is `None` where the length would be more than
2^63 - 1, the longest that a file can have. The reader above refuses `/0` and `%0`,
so there is no division by zero.

```ken
const shortest : Int = 0

const longest : Int = 9223372036854775807

fn new_length (size : Size) (present : Int) : Option Int =
  match size {
    MkSize kind number ↦ as_length (wanted kind number present)
  }

fn wanted (kind : Kind) (number : Int) (present : Int) : Int =
  match kind {
    Exactly ↦ number;
    By ↦ add_int present number;
    AtMost ↦
      match int_leq present number {
        True ↦ present;
        False ↦ number
      };
    AtLeast ↦ larger (int_leq present number) present number;
    RoundedDown ↦ sub_int present (mod_int present number);
    RoundedUp ↦
      let over : Int =
        mod_int present number
      in
        match eq_int over 0 {
          True ↦ present;
          False ↦ add_int present (sub_int number over)
        }
  }

fn int_leq (x : Int) (y : Int) : Bool = leq_int x y

fn larger (is_second : Bool) (first : Int) (second : Int) : Int =
  match is_second {
    True ↦ second;
    False ↦ first
  }

fn as_length (number : Int) : Option Int =
  checked_length (int_leq shortest number) (int_leq number longest) number

fn checked_length (from_zero : Bool) (to_longest : Bool) (number : Int) : Option Int =
  match from_zero {
    False ↦ Some Int shortest;
    True ↦
      match to_longest {
        True ↦ Some Int number;
        False ↦ None Int
      }
  }
```

**Two properties are proved here.** `length_in_range` says that the host is never
asked for a length below 0 or above the longest. `at_least_never_cuts` says that
`>` never makes a file shorter.

```ken
theorem length_in_range
      (size : Size) (present : Int)
    : IsTrue (is_length_if_any (new_length size present)) =
  match size {
    MkSize kind number ↦ as_length_in_range (wanted kind number present)
  }

fn is_length_if_any (length : Option Int) : Bool =
  match length {
    None ↦ True;
    Some number ↦ bool_and (int_leq shortest number) (int_leq number longest)
  }

theorem as_length_in_range (number : Int) : IsTrue (is_length_if_any (as_length number)) =
  checked_length_in_range
    (int_leq shortest number)
    (int_leq number longest)
    number
    (λyes. yes)
    (λyes. yes)

theorem checked_length_in_range
      (from_zero : Bool) (to_longest : Bool) (number : Int)
    : (IsTrue from_zero → IsTrue (int_leq shortest number))
      → (IsTrue to_longest → IsTrue (int_leq number longest))
      → IsTrue (is_length_if_any (checked_length from_zero to_longest number)) =
  match from_zero {
    False ↦ λ_. λ_. Proved;
    True ↦
      match to_longest {
        False ↦ λ_. λ_. Proved;
        True ↦
          λat_zero.
            λat_longest.
              and_true
                (int_leq shortest number)
                (int_leq number longest)
                (at_zero Proved)
                (at_longest Proved)
      }
  }

theorem at_least_never_cuts
      (number : Int) (present : Int)
    : IsTrue (int_leq present (wanted AtLeast number present)) =
  larger_is_no_less (int_leq present number) present number (λyes. yes)

theorem larger_is_no_less
      (is_second : Bool) (first : Int) (second : Int)
    : (IsTrue is_second → IsTrue (int_leq first second))
      → IsTrue (int_leq first (larger is_second first second)) =
  match is_second {
    True ↦ λin_order. in_order Proved;
    False ↦ λ_. (Ord_instance_Int).refl first
  }
```

## Changing a file

Opening a file leaves its octets as they are, with `-c` and without. **Emptying it
first will not do:** `-s 4` would then leave four zeros.

- **With `-c`** the file is opened with `ResourceWriteExisting`, which never creates
  one. If there is none, nothing is to be done.
- **Without `-c`** it is opened with `CreateOrKeep`, which creates one that is
  missing. Such an open waits if the name leads to a pipe that nobody reads, and
  GNU refuses that at once. So the tool looks at the name first.

Between that look and the opening, another process can put a pipe there. The tool
then waits for a reader.

```ken
-- What a look at the name leads to.
data Decision = Open | Leave IOError

-- The message, if something went wrong.
proc change_file
      (change : Change) (name : Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match change {
    MkChange cap existing_only _ _ ↦
      host_bind
        FullAccess
        Decision
        (Option Bytes)
        (decide cap existing_only name)
        (λdecision.
          match decision {
            Leave cause ↦
              host_pure FullAccess (Option Bytes) (not_opened existing_only name cause);
            Open ↦ open_file change name
          })
  }

proc decide
      (cap : Cap FullAccess) (existing_only : Bool) (name : Bytes)
    : HostIO FullAccess Decision
    visits [FS] =
  match name {
    b"" ↦ host_pure FullAccess Decision (Leave IOError.NotFound);
    _ ↦
      match existing_only {
        True ↦ host_pure FullAccess Decision Open;
        False ↦
          match ends_in_slash (bytes_to_list name) {
            True ↦ decide_directory cap name;
            False ↦
              host_bind
                FullAccess
                (Result IOError FileMetadata)
                Decision
                (look cap name)
                (λfound.
                  host_pure
                    FullAccess
                    Decision
                    (match found {
                      Ok metadata ↦ decide_kind (metadata_kind metadata);
                      Err cause ↦
                        match is_missing cause {
                          True ↦ Open;
                          False ↦ Leave cause
                        }
                    }))
          }
      }
  }

fn decide_kind (kind : FileKind) : Decision =
  match kind {
    FileKind.KFile ↦ Open;
    FileKind.KDirectory ↦ Leave IOError.IsDirectory;
    FileKind.KFifo ↦ Leave no_such_device;
    FileKind.KSocket ↦ Leave no_such_device;
    FileKind.KBlockDevice ↦ Open;
    FileKind.KCharDevice ↦ Open;
    FileKind.KSymlink ↦ Leave input_output;
    FileKind.KOther ↦ Leave input_output
  }

fn not_opened (existing_only : Bool) (name : Bytes) (cause : IOError) : Option Bytes =
  match bool_and existing_only (is_missing cause) {
    True ↦ None Bytes;
    False ↦
      Some
        Bytes
        (bytes_concat
          (around b"cannot open " (shell_escape_always_bytes name) b" for writing: ")
          (io_error_text cause))
  }

fn is_missing (cause : IOError) : Bool = has_errno 2 cause

fn has_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }
```

An empty name never reaches the host, which would take it for the working
directory. GNU finds no such file.

**A name with a slash at its end** can only be a directory. Without `-c` GNU says so
whatever stands there, even for `f/` where `f` is a file. It gives another reason
only if the directory that holds the name is missing or cannot be searched.

```ken
proc decide_directory
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess Decision
    visits [FS] =
  let folder : Bytes =
    folder_of name
  in
    match folder {
      b"" ↦ host_pure FullAccess Decision (Leave IOError.IsDirectory);
      _ ↦
        host_bind
          FullAccess
          (Result IOError FileMetadata)
          Decision
          (look cap (bytes_concat folder b"."))
          (λfound.
            match found {
              Err cause ↦ host_pure FullAccess Decision (Leave cause);
              Ok _ ↦ decide_searchable cap (without_last_slashes name)
            })
    }

-- The host answers for a folder even if nothing in it may be looked up, and only
-- the name inside shows that.
proc decide_searchable
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess Decision
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileMetadata)
    Decision
    (look cap name)
    (λfound.
      host_pure
        FullAccess
        Decision
        (match found {
          Ok _ ↦ Leave IOError.IsDirectory;
          Err cause ↦
            match has_errno 13 cause {
              True ↦ Leave cause;
              False ↦ Leave IOError.IsDirectory
            }
        }))

fn without_last_slashes (name : Bytes) : Bytes =
  list_to_bytes (reverse UInt8 (after_slashes (reverse UInt8 (bytes_to_list name))))

-- The part before the last name, with its slash. The slashes at the end do not
-- count: that of `d/x/` is `d/`.
fn folder_of (name : Bytes) : Bytes =
  list_to_bytes
    (reverse UInt8 (from_slash (after_slashes (reverse UInt8 (bytes_to_list name)))))

fn after_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match is_slash octet {
        True ↦ after_slashes rest;
        False ↦ octets
      }
  }

fn from_slash (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match is_slash octet {
        True ↦ octets;
        False ↦ from_slash rest
      }
  }

fn ends_in_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match rest {
        Nil ↦ is_slash octet;
        Cons _ _ ↦ ends_in_slash rest
      }
  }

fn is_slash (octet : UInt8) : Bool = eq_int (uint8_to_int octet) 47
```

**The length that SIZE starts from is that of the open file**, so it is never the
length of another one. A SIZE that starts from nothing, as in `-s 4`, does not need
it, and with `-r` it is the length of RFILE.

If the new length would be too large, the file has been opened by then, so a missing
one has been created. GNU leaves it empty too.

```ken
proc open_file (change : Change) (name : Bytes) : HostIO FullAccess (Option Bytes) visits [FS] =
  match change {
    MkChange cap existing_only size reference ↦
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
          (open_mode existing_only)
          (λfile. as_error (Option Bytes) (resize size reference name file)))
        (λdone.
          host_pure
            FullAccess
            (Option Bytes)
            (match done {
              Err failure ↦ not_opened existing_only name (cause_of failure);
              Ok bracket ↦
                match bracket_end (Option Bytes) bracket {
                  MkEnd problem unclosed ↦
                    match problem {
                      Some message ↦ message_or_unclosed name message unclosed;
                      None ↦ message_or_unclosed name (None Bytes) unclosed
                    }
                }
            }))
  }

fn open_mode (existing_only : Bool) : ResourceOpenMode =
  match existing_only {
    True ↦ ResourceOpenMode.ResourceWriteExisting;
    False ↦ ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrKeep
  }

proc resize
      (size : Size)
      (reference : Option Int)
      (name : Bytes)
      (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match reference {
    Some length ↦ set_length name file (new_length size length);
    None ↦
      match size {
        MkSize kind _ ↦
          match is_relative kind {
            False ↦ set_length name file (new_length size 0);
            True ↦
              host_bind
                FullAccess
                (Result IOError FileMetadata)
                (Option Bytes)
                (describe file)
                (λfound.
                  match found {
                    Err cause ↦
                      host_pure
                        FullAccess
                        (Option Bytes)
                        (Some Bytes (about b"cannot fstat " name (io_error_text cause)));
                    Ok metadata ↦
                      match present_length name metadata {
                        Err problem ↦ host_pure FullAccess (Option Bytes) (Some Bytes problem);
                        Ok present ↦ set_length name file (new_length size present)
                      }
                  })
          }
      }
  }

-- The host tells no length of a device, and gives 0.
fn present_length (name : Bytes) (metadata : FileMetadata) : Result Bytes Int =
  match metadata_kind metadata {
    FileKind.KBlockDevice ↦ Ok Bytes Int (metadata_size metadata);
    FileKind.KCharDevice ↦ Ok Bytes Int (metadata_size metadata);
    FileKind.KFile ↦ length_of name metadata;
    FileKind.KDirectory ↦ length_of name metadata;
    FileKind.KFifo ↦ length_of name metadata;
    FileKind.KSocket ↦ length_of name metadata;
    FileKind.KSymlink ↦ length_of name metadata;
    FileKind.KOther ↦ length_of name metadata
  }

-- An earlier failure is the one that is reported.
fn message_or_unclosed
      (name : Bytes) (message : Option Bytes) (unclosed : Option ResourceError)
    : Option Bytes =
  match message {
    Some _ ↦ message;
    None ↦
      match unclosed {
        None ↦ None Bytes;
        Some failure ↦ Some Bytes (about b"failed to close " name (resource_error_text failure))
      }
  }

proc set_length
      (name : Bytes) (file : Resource ResourceKind.FsHandle) (wanted_length : Option Int)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match wanted_length {
    None ↦
      host_pure
        FullAccess
        (Option Bytes)
        (Some
          Bytes
          (bytes_concat b"overflow extending size of file " (shell_escape_always_bytes name)));
    Some length ↦
      host_bind
        FullAccess
        (Result ResourceError Unit)
        (Option Bytes)
        (setLength FullAccess file length)
        (λdone.
          host_pure
            FullAccess
            (Option Bytes)
            (match done {
              Ok _ ↦ None Bytes;
              Err failure ↦
                Some
                  Bytes
                  (bytes_concat
                    (around b"failed to truncate " (shell_escape_always_bytes name) b" at ")
                    (around (decimal_text length) b" bytes: " (resource_error_text failure)))
            }))
  }
```

A `withResource` whose release fails keeps the body's error but not its value, so
every body returns its result as an error.

```ken
fn as_error_body (r : Type) (value : r) : ResourceBodyResult r r = ResourceBodyErr r r value

proc as_error
      (r : Type) (body : HostIO FullAccess r)
    : HostIO FullAccess (ResourceBodyResult r r)
    visits [FS] =
  host_bind
    FullAccess
    r
    (ResourceBodyResult r r)
    body
    (λvalue. host_pure FullAccess (ResourceBodyResult r r) (as_error_body r value))

-- What the body gave, and why the file did not close.
data End r = MkEnd (Option r) (Option ResourceError)

fn bracket_end (r : Type) (bracket : ResourceBracketResult r r) : End r =
  match bracket {
    ResourceBracketOk value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketBodyError value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketReleaseError failure ↦ MkEnd r (None r) (Some ResourceError failure);
    ResourceBracketBodyAndReleaseError value failure ↦
      MkEnd r (Some r value) (Some ResourceError failure)
  }
```

## The length of RFILE

RFILE has to be a regular file. GNU also takes a directory, for which some file
systems give a length of 2^63 - 1 and others none. The tool cannot tell them apart,
so it refuses every directory, with the message GNU has for the others.

`look` opens for metadata only, which needs no permission on the file itself and
follows a link.

```ken
proc reference_length
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess (Result Bytes Int)
    visits [FS] =
  match name {
    b"" ↦ host_pure FullAccess (Result Bytes Int) (no_status name IOError.NotFound);
    _ ↦
      host_bind
        FullAccess
        (Result IOError FileMetadata)
        (Result Bytes Int)
        (look cap name)
        (λfound.
          host_pure
            FullAccess
            (Result Bytes Int)
            (match found {
              Err cause ↦ no_status name cause;
              Ok metadata ↦ length_of name metadata
            }))
  }

fn no_status (name : Bytes) (cause : IOError) : Result Bytes Int =
  Err Bytes Int (about b"cannot stat " name (io_error_text cause))

fn unknown_length (name : Bytes) (cause : IOError) : Bytes =
  about b"cannot get the size of " name (io_error_text cause)

-- Only a regular file has a length.
fn length_of (name : Bytes) (metadata : FileMetadata) : Result Bytes Int =
  match metadata_kind metadata {
    FileKind.KFile ↦ Ok Bytes Int (metadata_size metadata);
    FileKind.KDirectory ↦ Err Bytes Int (unknown_length name IOError.InvalidInput);
    FileKind.KSocket ↦ Err Bytes Int (unknown_length name no_such_device);
    FileKind.KFifo ↦ Err Bytes Int (unknown_length name illegal_seek);
    FileKind.KBlockDevice ↦ Err Bytes Int (unknown_length name illegal_seek);
    FileKind.KCharDevice ↦ Err Bytes Int (unknown_length name illegal_seek);
    FileKind.KSymlink ↦ Err Bytes Int (unknown_length name illegal_seek);
    FileKind.KOther ↦ Err Bytes Int (unknown_length name illegal_seek)
  }

const no_such_device : IOError = IOError.Other 6

const illegal_seek : IOError = IOError.Other 29

const input_output : IOError = IOError.Other 5

-- What the name leads to.
proc look
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    FullAccess
    (Result
      FileError
      (ResourceBracketResult (Result IOError FileMetadata) (Result IOError FileMetadata)))
    (Result IOError FileMetadata)
    (withResource
      FullAccess
      (Result IOError FileMetadata)
      (Result IOError FileMetadata)
      cap
      name
      ResourceOpenMode.ResourceMetadata
      (λfile. as_error (Result IOError FileMetadata) (describe file)))
    (λdone.
      host_pure
        FullAccess
        (Result IOError FileMetadata)
        (match done {
          Err failure ↦ Err IOError FileMetadata (cause_of failure);
          Ok bracket ↦
            match bracket_end (Result IOError FileMetadata) bracket {
              MkEnd described _ ↦
                match described {
                  Some answer ↦ answer;
                  None ↦ Err IOError FileMetadata input_output
                }
            }
        }))

proc describe
      (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError FileMetadata)
    (Result IOError FileMetadata)
    (resourceMetadata FullAccess file)
    (λfound.
      host_pure
        FullAccess
        (Result IOError FileMetadata)
        (match found {
          Ok metadata ↦ Ok IOError FileMetadata metadata;
          Err failure ↦
            Err
              IOError
              FileMetadata
              (match resource_io_error failure {
                Some cause ↦ cause;
                None ↦ input_output
              })
        }))

fn cause_of (failure : FileError) : IOError =
  match failure {
    MkFileError _ _ cause ↦ cause
  }
```

## Messages

Every message goes to stderr. The name of a file is quoted as a shell word, always
in quotes, and a SIZE as GNU quotes an operand. The reason is the C library's text
for the host's error.

`Capability.Process.Report` writes the messages and gives the exit code.

```ken
fn about (what : Bytes) (name : Bytes) (reason : Bytes) : Bytes =
  around what (shell_escape_always_bytes name) (bytes_concat b": " reason)
```

## Exit codes

| Code | When |
|---|---|
| 0 | every FILE has its new length, or is missing under `-c` |
| 1 | the arguments were refused, or RFILE or at least one FILE failed |

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`-o` and `--io-blocks`** are refused with `truncate: unsupported option
  '--io-blocks'` and exit 1.
- **`--help` and `--version`** print this tool's own text.
- **A directory as RFILE** fails with `cannot get the size of 'd': Invalid argument`.
  GNU says that on tmpfs. On ext4 it goes on with a length of 2^63 - 1.
- **A named pipe as RFILE** fails with `cannot get the size of 'p': Illegal seek`.
  GNU says so too once the pipe has a writer, and waits for one until then.
- **A named pipe as FILE** fails with `No such device or address`, as in GNU. If
  somebody reads the pipe, GNU opens it and then fails with `Invalid argument` or
  `Illegal seek`. With `-c` the tool does so too.

One difference has no row. If another process holds a lease on the file, GNU says
`Resource temporarily unavailable`, and so does the tool with `-c`. Without `-c` it
waits until the lease ends. Linux ends a lease itself, after 45 s unless it is set
otherwise.

## Authoring findings

- **An open that creates cannot be told not to wait.** Without `-c` the tool has to
  look at a FILE first, to refuse a pipe that nobody reads. GNU opens it without
  waiting and gets an error, as the tool does with `-c`.
- **The tool builds natively.** `ken native-build` took 25 s of processor time. The
  program equals `ken run` in exit status and output, and in the files it leaves,
  for 11 command lines: a size, a change of size, a new FILE, `-c`, `-r`, a size that
  is no number, a directory, no operand, an absolute path, one with `..` and a link.
  The rows of this tool's test run it under `ken run` only.
- **A `match` in a proof does not refine a hypothesis bound before it.** So
  `checked_length_in_range` takes its hypotheses after the `match`, in its result.
