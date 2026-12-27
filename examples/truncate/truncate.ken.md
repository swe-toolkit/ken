# `truncate`: set the length of files

`truncate [-c] [-s SIZE] [-r RFILE] [--] FILE...` sets the length of each FILE as
GNU `truncate` 9.7 does with `LC_ALL=C`. It writes the same messages, exits with
the same status, and leaves the same files. Octets past a shorter length are lost,
and a longer file ends in zeros. Run it with filesystem write access, from the
directory the operands are relative to:

```sh
ken run examples/truncate/truncate.ken.md -- [-c] [-s SIZE] [-r RFILE] [--] FILE...
```

- **`-s SIZE`** is the new length, or how to get it from the present one.
- **`-r RFILE`** takes the length of RFILE instead of the present length of FILE.
- **`-c`** creates no file. Without it, a FILE that is missing is created.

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

`FollowWithinScope` lets the host follow a link that stays in the working
directory, since GNU changes what a link leads to.

```ken
program capabilities FS AFull FollowWithinScope

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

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

import Core.Classes.LawfulClasses
  (IsTrue, Ord, Ord_instance_Int, and_true, bool_and, bytes_deceq_eq)

import Data.Filesystem.Metadata (metadata_kind, metadata_size)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match settled (read_options (has_name b"POSIXLY_CORRECT" env) no_settings argv) {
            Err problem ↦
              host_bind
                AFull
                Unit
                ExitCode
                (complain problem)
                (λ_. host_pure AFull ExitCode (ExitCode.Failure 1));
            Ok job ↦ run_job cap job
          }
      }
  }

fn has_name (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦
          match bytes_deceq_eq key name {
            True ↦ True;
            False ↦ has_name name rest
          }
      }
  }

proc run_job (cap : Cap AFull) (job : Job) : HostIO AFull ExitCode visits [FS, Console] =
  match job {
    MkJob existing_only size reference files ↦
      match reference {
        None ↦ change_files (MkChange cap existing_only size (None Int)) files ExitCode.Success;
        Some name ↦
          host_bind
            AFull
            (Result Bytes Int)
            ExitCode
            (reference_length cap name)
            (λfound.
              match found {
                Err problem ↦
                  host_bind
                    AFull
                    Unit
                    ExitCode
                    (complain problem)
                    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1));
                Ok length ↦
                  change_files
                    (MkChange cap existing_only size (Some Int length))
                    files
                    ExitCode.Success
              })
      }
  }

-- What stays the same for all files: `-c`, SIZE, and the length of RFILE.
data Change = MkChange (Cap AFull) Bool Size (Option Int)

proc change_files
      (change : Change) (files : List Bytes) (code : ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match files {
    Nil ↦ host_pure AFull ExitCode code;
    Cons name rest ↦
      host_bind
        AFull
        (Option Bytes)
        ExitCode
        (change_file change name)
        (λproblem.
          match problem {
            None ↦ change_files change rest code;
            Some message ↦
              host_bind
                AFull
                Unit
                ExitCode
                (complain message)
                (λ_. change_files change rest (ExitCode.Failure 1))
          })
  }
```

## Options

GNU reads options anywhere among the operands, until `--`. If the environment has
`POSIXLY_CORRECT`, even empty, the first operand ends the options too. Letters may
share an argument, as in `-cs4`, and the value of `-s` or `-r` may follow its
letter. The arguments are read in order, and the first one that is refused ends
the run.

The last `-r` counts. A second `-s` is read with [the kind of the
first](#reading-a-size).

```ken
-- `-c`, SIZE, RFILE, and the operands, newest first.
data Settings = MkSettings Bool (Option Size) (Option Bytes) (List Bytes)

const no_settings : Settings = MkSettings False (None Size) (None Bytes) (Nil Bytes)

data Valued = SizeOption | ReferenceOption

-- What one argument leaves: settings to go on with, an option that still needs
-- its value with the message for a missing one, or the message that ends the
-- run.
data Step = Continue Settings | WantsValue Valued Settings Bytes | Stop Bytes

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Bytes Settings =
  match argv {
    Nil ↦ Ok Bytes Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Bytes Settings (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Bytes Settings (with_operands seen rest);
        LongOption ↦ Err Bytes Settings (misuse (around b"unrecognized option '" first b"'"));
        Letters letters ↦
          match read_letters seen letters {
            Stop problem ↦ Err Bytes Settings problem;
            Continue settings ↦ read_options posix settings rest;
            WantsValue option settings missing ↦
              match rest {
                Nil ↦ Err Bytes Settings missing;
                Cons value more ↦
                  match with_value option settings value {
                    Err problem ↦ Err Bytes Settings problem;
                    Ok changed ↦ read_options posix changed more
                  }
              }
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption | Letters (List UInt8)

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
                    Cons _ _ ↦ LongOption
                  };
                _ ↦ Letters rest
              }
          };
        _ ↦ Operand
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings existing_only size reference operands ↦
      MkSettings existing_only size reference (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        99 ↦
          match seen {
            MkSettings _ size reference operands ↦
              read_letters (MkSettings True size reference operands) more
          };
        114 ↦ letter_value ReferenceOption letter seen more;
        115 ↦ letter_value SizeOption letter seen more;
        _ ↦ Stop (misuse (around b"invalid option -- '" (one_octet letter) b"'"))
      }
  }

fn letter_value
      (option : Valued) (letter : UInt8) (seen : Settings) (more : List UInt8)
    : Step =
  match more {
    Nil ↦
      WantsValue
        option
        seen
        (misuse (around b"option requires an argument -- '" (one_octet letter) b"'"));
    Cons _ _ ↦
      match with_value option seen (list_to_bytes more) {
        Err problem ↦ Stop problem;
        Ok settings ↦ Continue settings
      }
  }

fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Bytes Settings =
  match seen {
    MkSettings existing_only size reference operands ↦
      match option {
        ReferenceOption ↦
          Ok Bytes Settings (MkSettings existing_only size (Some Bytes value) operands);
        SizeOption ↦
          match read_size (kind_so_far size) value {
            Err problem ↦ Err Bytes Settings problem;
            Ok given ↦
              Ok Bytes Settings (MkSettings existing_only (Some Size given) reference operands)
          }
      }
  }
```

`-r` alone gives every file the length of RFILE. That is a change by 0 octets from
it. With both options, SIZE has to be of a kind that starts from a length.

```ken
-- `-c`, SIZE, RFILE and the files.
data Job = MkJob Bool Size (Option Bytes) (List Bytes)

fn settled (chosen : Result Bytes Settings) : Result Bytes Job =
  match chosen {
    Err problem ↦ Err Bytes Job problem;
    Ok settings ↦
      match settings {
        MkSettings existing_only size reference newest_first ↦
          match full_size size reference {
            Err problem ↦ Err Bytes Job problem;
            Ok full ↦
              match newest_first {
                Nil ↦ Err Bytes Job (misuse b"missing file operand");
                Cons _ _ ↦
                  Ok
                    Bytes
                    Job
                    (MkJob
                      existing_only
                      full
                      reference
                      (reversed Bytes newest_first (Nil Bytes)))
              }
          }
      }
  }

fn full_size (size : Option Size) (reference : Option Bytes) : Result Bytes Size =
  match size {
    None ↦
      match reference {
        None ↦ Err Bytes Size (misuse b"you must specify either '--size' or '--reference'");
        Some _ ↦ Ok Bytes Size (MkSize By 0)
      };
    Some given ↦
      match reference {
        None ↦ Ok Bytes Size given;
        Some _ ↦
          match given {
            MkSize kind _ ↦
              match is_relative kind {
                True ↦ Ok Bytes Size given;
                False ↦
                  Err
                    Bytes
                    Size
                    (misuse b"you must specify a relative '--size' with '--reference'")
              }
          }
      }
  }

fn reversed (a : Type) (items : List a) (later : List a) : List a =
  match items {
    Nil ↦ later;
    Cons item rest ↦ reversed a rest (Cons a item later)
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

The number is at most 2^63 - 1, or 2^63 after a minus sign.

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

fn read_size (earlier : Kind) (text : Bytes) : Result Bytes Size =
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

fn perhaps_signed (kind : Kind) (octets : List UInt8) : Result Bytes Size =
  match octets {
    Nil ↦ numbered kind octets;
    Cons first _ ↦
      match is_sign first {
        False ↦ numbered kind octets;
        True ↦
          match is_relative kind {
            True ↦ Err Bytes Size (misuse b"multiple relative modifiers specified");
            False ↦ numbered By octets
          }
      }
  }

fn numbered (kind : Kind) (octets : List UInt8) : Result Bytes Size =
  match number_of octets {
    NoNumber ↦ Err Bytes Size (invalid_number octets);
    TooLarge ↦
      Err
        Bytes
        Size
        (around (invalid_number octets) b": " b"Value too large for defined data type");
    Number value ↦
      match bool_and (is_rounded kind) (eq_int value 0) {
        True ↦ Err Bytes Size b"division by zero";
        False ↦ Ok Bytes Size (MkSize kind value)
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
        43 ↦ after_sign 1 rest;
        45 ↦ after_sign (sub_int 0 1) rest;
        _ ↦
          match digit_of first {
            Some digit ↦ digits 1 digit rest;
            None ↦ with_unit 1 1 octets
          }
      }
  }

fn after_sign (sign : Int) (octets : List UInt8) : Numeral =
  match octets {
    Nil ↦ NoNumber;
    Cons first rest ↦
      match digit_of first {
        None ↦ NoNumber;
        Some digit ↦ digits sign digit rest
      }
  }

-- `value` is that of the digits so far.
fn digits (sign : Int) (value : Int) (octets : List UInt8) : Numeral =
  match octets {
    Nil ↦ with_unit sign value octets;
    Cons first rest ↦
      match digit_of first {
        None ↦ with_unit sign value octets;
        Some digit ↦ digits sign (add_int (mul_int value 10) digit) rest
      }
  }

fn with_unit (sign : Int) (value : Int) (unit : List UInt8) : Numeral =
  match unit_size unit {
    None ↦ NoNumber;
    Some size ↦
      let number : Int =
        mul_int sign (mul_int value size)
      in
        match bool_and
          (leq_int (sub_int 0 9223372036854775808) number)
          (leq_int number longest) {
          True ↦ Number number;
          False ↦ TooLarge
        }
  }

fn unit_size (unit : List UInt8) : Option Int =
  match unit {
    Nil ↦ Some Int 1;
    Cons letter rest ↦
      match list_to_bytes rest {
        b"" ↦ power_for letter 1024;
        b"iB" ↦ power_for letter 1024;
        b"B" ↦ power_for letter 1000;
        b"D" ↦ power_for letter 1000;
        _ ↦ None Int
      }
  }

fn power_for (letter : UInt8) (base : Int) : Option Int =
  power_among (as_capital letter) base base (bytes_to_list b"KMGTPEZYRQ")

-- `power` belongs to the first of `letters`.
fn power_among (letter : UInt8) (base : Int) (power : Int) (letters : List UInt8) : Option Int =
  match letters {
    Nil ↦ None Int;
    Cons first rest ↦
      match eq_int (uint8_to_int first) (uint8_to_int letter) {
        True ↦ Some Int power;
        False ↦ power_among letter base (mul_int power base) rest
      }
  }

-- The four units that may be small.
fn as_capital (letter : UInt8) : UInt8 =
  match letter {
    107 ↦ 75;
    109 ↦ 77;
    103 ↦ 71;
    116 ↦ 84;
    _ ↦ letter
  }

fn is_sign (octet : UInt8) : Bool =
  match octet {
    43 ↦ True;
    45 ↦ True;
    _ ↦ False
  }

fn digit_of (octet : UInt8) : Option Int =
  let digit : Int =
    sub_int (uint8_to_int octet) 48
  in
    match bool_and (leq_int 0 digit) (leq_int digit 9) {
      False ↦ None Int;
      True ↦ Some Int digit
    }

fn without_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match is_blank first {
        True ↦ without_blanks rest;
        False ↦ octets
      }
  }

-- A space, or one of the octets from HT to CR.
fn is_blank (octet : UInt8) : Bool =
  match octet {
    32 ↦ True;
    9 ↦ True;
    10 ↦ True;
    11 ↦ True;
    12 ↦ True;
    13 ↦ True;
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
proc change_file (change : Change) (name : Bytes) : HostIO AFull (Option Bytes) visits [FS] =
  match change {
    MkChange cap existing_only _ _ ↦
      host_bind
        AFull
        Decision
        (Option Bytes)
        (decide cap existing_only name)
        (λdecision.
          match decision {
            Leave cause ↦ host_pure AFull (Option Bytes) (not_opened existing_only name cause);
            Open ↦ open_file change name
          })
  }

proc decide
      (cap : Cap AFull) (existing_only : Bool) (name : Bytes)
    : HostIO AFull Decision
    visits [FS] =
  match name {
    b"" ↦ host_pure AFull Decision (Leave IOError.NotFound);
    _ ↦
      match existing_only {
        True ↦ host_pure AFull Decision Open;
        False ↦
          match ends_in_slash (bytes_to_list name) {
            True ↦ decide_directory cap name;
            False ↦
              host_bind
                AFull
                (Result IOError FileMetadata)
                Decision
                (look cap name)
                (λfound.
                  host_pure
                    AFull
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
proc decide_directory (cap : Cap AFull) (name : Bytes) : HostIO AFull Decision visits [FS] =
  let folder : Bytes =
    folder_of name
  in
    match folder {
      b"" ↦ host_pure AFull Decision (Leave IOError.IsDirectory);
      _ ↦
        host_bind
          AFull
          (Result IOError FileMetadata)
          Decision
          (look cap (bytes_concat folder b"."))
          (λfound.
            match found {
              Err cause ↦ host_pure AFull Decision (Leave cause);
              Ok _ ↦ decide_searchable cap (without_last_slashes name)
            })
    }

-- The host answers for a folder even if nothing in it may be looked up, and only
-- the name inside shows that.
proc decide_searchable (cap : Cap AFull) (name : Bytes) : HostIO AFull Decision visits [FS] =
  host_bind
    AFull
    (Result IOError FileMetadata)
    Decision
    (look cap name)
    (λfound.
      host_pure
        AFull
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
  list_to_bytes
    (reversed
      UInt8
      (after_slashes (reversed UInt8 (bytes_to_list name) (Nil UInt8)))
      (Nil UInt8))

-- The part before the last name, with its slash. The slashes at the end do not
-- count: that of `d/x/` is `d/`.
fn folder_of (name : Bytes) : Bytes =
  list_to_bytes
    (reversed
      UInt8
      (from_slash (after_slashes (reversed UInt8 (bytes_to_list name) (Nil UInt8))))
      (Nil UInt8))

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
proc open_file (change : Change) (name : Bytes) : HostIO AFull (Option Bytes) visits [FS] =
  match change {
    MkChange cap existing_only size reference ↦
      host_bind
        AFull
        (Result FileError (ResourceBracketResult (Option Bytes) (Option Bytes)))
        (Option Bytes)
        (withResource
          AFull
          (Option Bytes)
          (Option Bytes)
          cap
          name
          (open_mode existing_only)
          (λfile. as_error (Option Bytes) (resize size reference name file)))
        (λdone.
          host_pure
            AFull
            (Option Bytes)
            (match done {
              Err failure ↦
                not_opened existing_only name (opening_error existing_only (cause_of failure));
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

-- The host has no name to open for the working directory itself and answers
-- `InvalidInput`. Without `-c` the look has refused it before, and that error has
-- another cause.
fn opening_error (existing_only : Bool) (cause : IOError) : IOError =
  match bool_and existing_only (has_errno 22 cause) {
    True ↦ IOError.IsDirectory;
    False ↦ cause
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
    : HostIO AFull (Option Bytes)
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
                AFull
                (Result IOError FileMetadata)
                (Option Bytes)
                (describe file)
                (λfound.
                  match found {
                    Err cause ↦
                      host_pure
                        AFull
                        (Option Bytes)
                        (Some Bytes (about b"cannot fstat " name (io_error_text cause)));
                    Ok metadata ↦
                      match present_length name metadata {
                        Err problem ↦ host_pure AFull (Option Bytes) (Some Bytes problem);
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
        Some failure ↦ Some Bytes (about b"failed to close " name (resource_reason failure))
      }
  }

proc set_length
      (name : Bytes) (file : Resource ResourceKind.FsHandle) (wanted_length : Option Int)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match wanted_length {
    None ↦
      host_pure
        AFull
        (Option Bytes)
        (Some
          Bytes
          (bytes_concat b"overflow extending size of file " (shell_escape_always_bytes name)));
    Some length ↦
      host_bind
        AFull
        (Result ResourceError Unit)
        (Option Bytes)
        (setLength AFull file length)
        (λdone.
          host_pure
            AFull
            (Option Bytes)
            (match done {
              Ok _ ↦ None Bytes;
              Err failure ↦
                Some
                  Bytes
                  (bytes_concat
                    (around b"failed to truncate " (shell_escape_always_bytes name) b" at ")
                    (around (decimal length) b" bytes: " (resource_reason failure)))
            }))
  }
```

A `withResource` whose release fails keeps the body's error but not its value, so
every body returns its result as an error.

```ken
fn as_error_body (r : Type) (value : r) : ResourceBodyResult r r = ResourceBodyErr r r value

proc as_error
      (r : Type) (body : HostIO AFull r)
    : HostIO AFull (ResourceBodyResult r r)
    visits [FS] =
  host_bind
    AFull
    r
    (ResourceBodyResult r r)
    body
    (λvalue. host_pure AFull (ResourceBodyResult r r) (as_error_body r value))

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
      (cap : Cap AFull) (name : Bytes)
    : HostIO AFull (Result Bytes Int)
    visits [FS] =
  match name {
    b"" ↦ host_pure AFull (Result Bytes Int) (no_status name IOError.NotFound);
    _ ↦
      host_bind
        AFull
        (Result IOError FileMetadata)
        (Result Bytes Int)
        (look cap name)
        (λfound.
          host_pure
            AFull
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
      (cap : Cap AFull) (name : Bytes)
    : HostIO AFull (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    AFull
    (Result
      FileError
      (ResourceBracketResult (Result IOError FileMetadata) (Result IOError FileMetadata)))
    (Result IOError FileMetadata)
    (withResource
      AFull
      (Result IOError FileMetadata)
      (Result IOError FileMetadata)
      cap
      name
      ResourceOpenMode.ResourceMetadata
      (λfile. as_error (Result IOError FileMetadata) (describe file)))
    (λdone.
      host_pure
        AFull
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
    : HostIO AFull (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError FileMetadata)
    (Result IOError FileMetadata)
    (resourceMetadata AFull file)
    (λfound.
      host_pure
        AFull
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

```ken
-- The exit code does not depend on whether the message could be written.
proc complain (problem : Bytes) : HostIO AFull Unit visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Unit
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"truncate: " problem b"\n")))
    (λ_. host_pure AFull Unit MkUnit)

fn misuse (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'truncate --help' for more information."

fn about (what : Bytes) (name : Bytes) (reason : Bytes) : Bytes =
  around what (shell_escape_always_bytes name) (bytes_concat b": " reason)

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn decimal (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))
```

## Exit codes

| Code | When |
|---|---|
| 0 | every FILE has its new length, or is missing under `-c` |
| 1 | the arguments were refused, or RFILE or at least one FILE failed |

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`-o` and long options** are refused as unknown ones are, `--help` and
  `--version` included.
- **Only paths under the working directory.** An absolute path, a path through `..`
  and a link that leads out of that directory fail with `Capability denied`.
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
- **The tool builds natively.** `ken native-build` took 42 s of processor time. The
  program equals `ken run` in exit status and output, and in the files it leaves,
  for 8 command lines: a size, a change of size, a new FILE, `-c`, `-r`, a size that
  is no number, a directory and no operand. The rows of this tool's test run it
  under `ken run` only.
- **A `match` in a proof does not refine a hypothesis bound before it.** So
  `checked_length_in_range` takes its hypotheses after the `match`, in its result.
- **Copied code.** The option loop follows `examples/shuf`. No catalog package holds
  an option parser or a reader of sizes with units.
