# `mktemp`: make a temporary file or directory

`mktemp` makes a new, empty file or directory under a random name and prints the
name, as GNU `mktemp` 9.7 does with `LC_ALL=C`. Only its owner may use the new
entry. Run it with filesystem write access:

```sh
ken run examples/mktemp/mktemp.ken.md -- [OPTION]... [TEMPLATE]
```

TEMPLATE is a path whose last name has at least three `X` in a row. The last run
of them becomes random characters, so `mktemp aXXXb` may make `aMkyb`. Without
TEMPLATE the tool makes `tmp.XXXXXXXXXX` in the directory that `TMPDIR` names.

| Option | Effect |
|---|---|
| `-d`, `--directory` | make a directory, not a file |
| `-u`, `--dry-run` | print a free name and make nothing |
| `-q`, `--quiet` | say nothing if the entry cannot be made |
| `--suffix=TEXT` | put TEXT after TEMPLATE, which must then end in `X` |
| `-p DIR`, `--tmpdir[=DIR]` | make the entry in DIR, or in `TMPDIR` without DIR |
| `-t` | make the entry in `TMPDIR`; TEMPLATE may not name another directory |
| `--help`, `-V`, `--version` | print this tool's text and exit |

**The entry must be under the working directory, and its path relative.** The
host refuses every absolute path, also one that leads back inside. On most
systems `TMPDIR` holds an absolute path or is not set, which stands for `/tmp`.
**So a plain `mktemp` makes nothing there** and fails with `Capability denied`.
`-p DIR` and a TEMPLATE with a relative path work. With `-u` the name is printed
in every case.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [The template](#the-template)
4. [Random characters](#random-characters)
5. [Finding a free name](#finding-a-free-name)
6. [Making the entry](#making-the-entry)
7. [Printing the name](#printing-the-name)
8. [Exit codes](#exit-codes)
9. [Divergences from GNU](#divergences-from-gnu)
10. [Authoring findings](#authoring-findings)

## The program

The options and TEMPLATE give a plan, which needs no host. The tool then looks
for a free name and prints it.

`FollowWithinScope` lets the host go through a link on the way to a name, if it
stays in the working directory. `Entropy` gives the random octets.

```ken
program capabilities FS AFull FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (FS, create_private_directory, file_metadata, remove_directory, remove_file, writeFile)

import Capability.Filesystem.Path.Name (dir_name)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_entropy, host_fs, host_pure)

import Capability.System.Entropy (random_bytes)

import Capability.System.ErrorText (io_error_errno, io_error_text)

import Core.Classes.LawfulClasses (bool_and, bool_not, bytes_deceq_eq)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_append, reverse)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_options
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            no_settings argv {
            Err ending ↦ finish_early ending;
            Ok settings ↦
              match plan_of (environment_value b"TMPDIR" env) settings {
                Err ending ↦ finish_early ending;
                Ok plan ↦
                  host_bind
                    AFull
                    Outcome
                    ExitCode
                    (find_name cap plan)
                    (λfound. finish cap plan found)
              }
          }
      }
  }
```

## Options

Options may come before or after TEMPLATE, until `--`. If `POSIXLY_CORRECT` is
set, even to nothing, TEMPLATE ends them. Letters may share a cluster, and `-p`
takes the rest of its cluster or the next argument.

The last `--suffix` counts, and so does the last of `-p` and `--tmpdir`.
`--tmpdir` takes a DIR only after `=`.

```ken
-- Make a directory, make nothing, be quiet, `-t`.
data Manner = MkManner Bool Bool Bool Bool

-- DIR, the suffix and the operands, newest first. An empty DIR stands for `--tmpdir`
-- without one, as it does for GNU.
data Settings = MkSettings Manner (Option Bytes) (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings (MkManner False False False False) (None Bytes) (None Bytes) (Nil Bytes)

-- Why the arguments ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

data Switch = DirectorySwitch | DrySwitch | QuietSwitch | TemporarySwitch

data Valued = FolderOption | SuffixOption

-- What one argument leaves: settings to go on with, an option that waits for its value
-- with the refusal for a missing one, or the end of the run.
data Step = Continue Settings | WantsValue Valued Settings Ending | Stop Ending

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
        ShortOptions letters ↦ read_step posix (read_letters seen letters) rest;
        LongOption name ↦ read_step posix (read_long seen first (split_value name)) rest
      }
  }

fn read_step (posix : Bool) (step : Step) (rest : List Bytes) : Result Ending Settings =
  match step {
    Stop ending ↦ Err Ending Settings ending;
    Continue settings ↦ read_options posix settings rest;
    WantsValue option settings missing ↦
      match rest {
        Nil ↦ Err Ending Settings missing;
        Cons value more ↦ read_options posix (with_value option value settings) more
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
        100 ↦ read_letters (with_switch DirectorySwitch seen) more;
        117 ↦ read_letters (with_switch DrySwitch seen) more;
        113 ↦ read_letters (with_switch QuietSwitch seen) more;
        116 ↦ read_letters (with_switch TemporarySwitch seen) more;
        86 ↦ Stop (OwnText version_text);
        112 ↦
          match more {
            Nil ↦ WantsValue FolderOption seen (misuse b"option requires an argument -- 'p'");
            Cons _ _ ↦ Continue (with_value FolderOption (list_to_bytes more) seen)
          };
        _ ↦
          Stop
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings manner folder suffix operands ↦
      MkSettings (switched switch manner) folder suffix operands
  }

fn switched (switch : Switch) (manner : Manner) : Manner =
  match manner {
    MkManner directory dry quiet temporary ↦
      match switch {
        DirectorySwitch ↦ MkManner True dry quiet temporary;
        DrySwitch ↦ MkManner directory True quiet temporary;
        QuietSwitch ↦ MkManner directory dry True temporary;
        TemporarySwitch ↦ MkManner directory dry quiet True
      }
  }

fn with_value (option : Valued) (value : Bytes) (seen : Settings) : Settings =
  match seen {
    MkSettings manner folder suffix operands ↦
      match option {
        FolderOption ↦ MkSettings manner (Some Bytes value) suffix operands;
        SuffixOption ↦ MkSettings manner folder (Some Bytes value) operands
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings manner folder suffix operands ↦
      MkSettings manner folder suffix (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'mktemp --help' for more information.")

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

### Long options

A long option may be shortened to any prefix that fits one name only, so `--dir`
is `--directory`. The table has the order in which GNU lists the names when a
prefix is ambiguous.

```ken
data LongKind = LongSwitch Switch | LongSuffix | LongFolder | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--directory" (LongSwitch DirectorySwitch))
    (Cons LongName (MkLongName b"--quiet" (LongSwitch QuietSwitch))
    (Cons LongName (MkLongName b"--dry-run" (LongSwitch DrySwitch))
    (Cons LongName (MkLongName b"--suffix" LongSuffix)
    (Cons LongName (MkLongName b"--tmpdir" LongFolder)
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText version_text))
    (Nil LongName)))))))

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
    MkLongName name _ ↦
      match bytes_slice name 0 (bytes_length start) {
        None ↦ False;
        Some found ↦ bytes_deceq_eq found start
      }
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
        LongSwitch switch ↦ without_value name value (Continue (with_switch switch seen));
        LongText text ↦ without_value name value (Stop (OwnText text));
        LongFolder ↦ Continue (with_value FolderOption (or_empty value) seen);
        LongSuffix ↦
          match value {
            None ↦
              WantsValue
                SuffixOption
                seen
                (misuse (around b"option '" name b"' requires an argument"));
            Some suffix ↦ Continue (with_value SuffixOption suffix seen)
          }
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some given ↦ given
  }

const version_text : Bytes = b"mktemp (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: mktemp [OPTION]... [TEMPLATE]\n"
    (Cons Bytes b"Make a new private file under a random name, and print the name.\n"
    (Cons Bytes b"The last run of X in TEMPLATE, three or more, becomes random. Without\n"
    (Cons Bytes b"TEMPLATE it is tmp.XXXXXXXXXX in the directory TMPDIR, or in /tmp.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -d, --directory      make a directory\n"
    (Cons Bytes b"  -u, --dry-run        print a free name and make nothing\n"
    (Cons Bytes b"  -q, --quiet          say nothing if the entry cannot be made\n"
    (Cons Bytes b"      --suffix=TEXT    put TEXT after TEMPLATE, which must end in X\n"
    (Cons Bytes b"  -p DIR, --tmpdir[=DIR]  make the entry in DIR, or in TMPDIR\n"
    (Cons Bytes b"  -t                   make the entry in TMPDIR; TEMPLATE names no other\n"
    (Cons Bytes b"      --help           print this text\n"
    (Cons Bytes b"  -V, --version        print the tool's name\n"
    (Nil Bytes))))))))))))))
```

## The template

The path of the new entry is a start, a number of random characters and an end.
The end is the suffix, or what follows the last `X` of TEMPLATE. A slash may
stand only at its close, so only the last name is ever random: `mktemp aXXXb/c`
is refused, and `mktemp -d aXXXb/` makes a directory.

```ken
-- How to make the entry, the start, how many characters, the end, and the template with
-- its directory and its end, for a message.
data Plan = MkPlan Manner Bytes Int Bytes Bytes

fn plan_of (temporary : Option Bytes) (settings : Settings) : Result Ending Plan =
  match settings {
    MkSettings manner folder suffix operands ↦
      match operands {
        Nil ↦
          plan_at
            manner
            suffix
            (place_of (is_temporary manner) True folder temporary)
            b"tmp.XXXXXXXXXX";
        Cons template more ↦
          match more {
            Nil ↦
              plan_at
                manner
                suffix
                (place_of (is_temporary manner) False folder temporary)
                template;
            Cons _ _ ↦ Err Ending Plan (misuse b"too many templates")
          }
      }
  }

fn is_temporary (manner : Manner) : Bool =
  match manner {
    MkManner _ _ _ temporary ↦ temporary
  }

fn plan_at
      (manner : Manner) (suffix : Option Bytes) (place : Place) (template : Bytes)
    : Result Ending Plan =
  match parts_of template suffix {
    Err ending ↦ Err Ending Plan ending;
    Ok parts ↦
      match start_of place (bytes_concat template (or_empty suffix)) {
        Err ending ↦ Err Ending Plan ending;
        Ok folder ↦
          match parts {
            MkParts before run after ↦
              let start : Bytes =
                bytes_concat folder before
              in
                Ok
                  Ending
                  Plan
                  (MkPlan
                    manner
                    start
                    (bytes_length run)
                    after
                    (bytes_concat start (bytes_concat run after)))
          }
      }
  }
```

### The three parts

The checks come in GNU's order: the end first, then the number of `X`, then the
directory.

```ken
-- What stands before the last run of `X`, the run, and the end.
data Parts = MkParts Bytes Bytes Bytes

fn parts_of (template : Bytes) (suffix : Option Bytes) : Result Ending Parts =
  match suffix {
    None ↦
      checked_parts template (split_end (reverse UInt8 (bytes_to_list template)) (Nil UInt8));
    Some text ↦
      match reverse UInt8 (bytes_to_list template) {
        Nil ↦ Err Ending Parts (no_final_x template);
        Cons last earlier ↦
          match last {
            88 ↦ checked_parts template (split_run (Cons UInt8 last earlier) (Nil UInt8) text);
            _ ↦ Err Ending Parts (no_final_x template)
          }
      }
  }

-- These two read a template from its end. Without any `X`, all of it is the start.
fn split_end (backwards : List UInt8) (end : List UInt8) : Parts =
  match backwards {
    Nil ↦ MkParts (list_to_bytes end) b"" b"";
    Cons last earlier ↦
      match last {
        88 ↦ split_run backwards (Nil UInt8) (list_to_bytes end);
        _ ↦ split_end earlier (Cons UInt8 last end)
      }
  }

fn split_run (backwards : List UInt8) (run : List UInt8) (end : Bytes) : Parts =
  match backwards {
    Nil ↦ MkParts b"" (list_to_bytes run) end;
    Cons last earlier ↦
      match last {
        88 ↦ split_run earlier (Cons UInt8 last run) end;
        _ ↦ MkParts (list_to_bytes (reverse UInt8 backwards)) (list_to_bytes run) end
      }
  }

fn checked_parts (template : Bytes) (parts : Parts) : Result Ending Parts =
  match parts {
    MkParts _ run end ↦
      match has_separator (bytes_to_list end) {
        True ↦
          Err
            Ending
            Parts
            (Refusal
              (around
                b"invalid suffix "
                (quote_operand_bytes end)
                b", contains directory separator"));
        False ↦
          match leq_int 3 (bytes_length run) {
            True ↦ Ok Ending Parts parts;
            False ↦
              Err
                Ending
                Parts
                (Refusal
                  (bytes_concat b"too few X's in template " (quote_operand_bytes template)))
          }
      }
  }

fn no_final_x (template : Bytes) : Ending =
  Refusal (around b"with --suffix, template " (quote_operand_bytes template) b" must end in X")

-- Whether a slash begins the text or stands before another name in it. Slashes at the
-- close do not count.
fn has_separator (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        47 ↦ True;
        _ ↦ goes_on_after_slash rest
      }
  }

fn goes_on_after_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        47 ↦
          match skip_slashes rest {
            Nil ↦ False;
            Cons _ _ ↦ True
          };
        _ ↦ goes_on_after_slash rest
      }
  }
```

### The directory

Three directories come into question: the DIR of `-p` or `--tmpdir`, the one in
`TMPDIR`, and `/tmp`. The first that is there and not empty counts. With `-t`,
`TMPDIR` comes before DIR. If neither option is given, TEMPLATE is used as it
is.

```ken
data Place = AsGiven | InFolder Bytes | InTemporary Bytes

fn place_of
      (temporary_first : Bool)
      (no_template : Bool)
      (folder : Option Bytes)
      (temporary : Option Bytes)
    : Place =
  match temporary_first {
    True ↦ InTemporary (first_named temporary folder);
    False ↦
      match folder {
        Some _ ↦ InFolder (first_named folder temporary);
        None ↦
          match no_template {
            True ↦ InFolder (first_named folder temporary);
            False ↦ AsGiven
          }
      }
  }

fn first_named (first : Option Bytes) (second : Option Bytes) : Bytes =
  match or_empty first {
    b"" ↦
      match or_empty second {
        b"" ↦ b"/tmp";
        _ ↦ or_empty second
      };
    _ ↦ or_empty first
  }

-- What stands before the template, or why the template does not fit the directory. The
-- template has its suffix here, as in GNU's messages.
fn start_of (place : Place) (template : Bytes) : Result Ending Bytes =
  match place {
    AsGiven ↦ Ok Ending Bytes b"";
    InTemporary folder ↦
      match has_separator (bytes_to_list template) {
        True ↦
          Err
            Ending
            Bytes
            (Refusal
              (around
                b"invalid template, "
                (quote_operand_bytes template)
                b", contains directory separator"));
        False ↦ Ok Ending Bytes (with_slash folder)
      };
    InFolder folder ↦
      match is_absolute template {
        True ↦
          Err
            Ending
            Bytes
            (Refusal
              (around
                b"invalid template, "
                (quote_operand_bytes template)
                b"; with --tmpdir, it may not be absolute"));
        False ↦ Ok Ending Bytes (with_slash folder)
      }
  }

fn is_absolute (path : Bytes) : Bool =
  match bytes_to_list path {
    Nil ↦ False;
    Cons first _ ↦
      match first {
        47 ↦ True;
        _ ↦ False
      }
  }

-- The directory with one slash at its end. One of slashes only stays as it is.
fn with_slash (folder : Bytes) : Bytes =
  match skip_slashes (reverse UInt8 (bytes_to_list folder)) {
    Nil ↦ folder;
    Cons last earlier ↦
      bytes_concat (list_to_bytes (reverse UInt8 (Cons UInt8 last earlier))) b"/"
  }

fn skip_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        47 ↦ skip_slashes rest;
        _ ↦ octets
      }
  }
```

## Random characters

A random character is one of the 62 digits and letters of ASCII. It comes from
one random octet, and **each of the 62 is equally likely**:

- An octet below 248 gives the character at the place that is its remainder by
  62. Since 248 is 4 times 62, each place has exactly four octets.
- An octet from 248 on gives nothing, and the next one is taken. A remainder of
  those eight would make the first eight characters likelier than the others.

So if every octet is as likely as any other, every character is too, and it says
nothing about the next one.

```ken
fn character_of (octet : UInt8) : Option UInt8 =
  match leq_int 248 (uint8_to_int octet) {
    True ↦ None UInt8;
    False ↦ Some UInt8 (int_to_uint8_raw (code_at (mod_int (uint8_to_int octet) 62)))
  }

-- 0 to 9, then A to Z, then a to z.
fn code_at (place : Int) : Int =
  match leq_int place 9 {
    True ↦ add_int 48 place;
    False ↦
      match leq_int place 35 {
        True ↦ add_int 55 place;
        False ↦ add_int 61 place
      }
  }

fn characters_of (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match character_of octet {
        None ↦ characters_of rest;
        Some character ↦ Cons UInt8 character (characters_of rest)
      }
  }
```

### The law

The laws below go through all 256 octets in order, and the kernel computes them.
The first 62 octets give the 62 characters, each once. The next 62 give the
same, and so do the two blocks after them. The last eight give none. The
characters are all different, because their codes only rise.

```ken
theorem first_block : Equal (List UInt8) (characters_from from_0 sixty_two) characters = Refl

theorem second_block : Equal (List UInt8) (characters_from from_62 sixty_two) characters = Refl

theorem third_block : Equal (List UInt8) (characters_from from_124 sixty_two) characters = Refl

theorem fourth_block : Equal (List UInt8) (characters_from from_186 sixty_two) characters = Refl

theorem last_eight : Equal (List UInt8) (characters_from from_248 eight) (Nil UInt8) = Proved

theorem characters_differ : Equal Bool (is_rising characters) True = Proved

-- What `how_many` octets give, from the octet `first` on.
fn characters_from (first : Int) (how_many : Nat) : List UInt8 =
  characters_of (octets_from first how_many)

fn octets_from (first : Int) (how_many : Nat) : List UInt8 =
  match how_many {
    Zero ↦ Nil UInt8;
    Suc fewer ↦ Cons UInt8 (int_to_uint8_raw first) (octets_from (add_int first 1) fewer)
  }

-- The codes of `0`, `A` and `a` are 48, 65 and 97.
const characters : List UInt8 =
  list_append
    UInt8
    (octets_from 48 ten)
    (list_append UInt8 (octets_from 65 twenty_six) (octets_from 97 twenty_six))

fn is_rising (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first rest ↦ rises_after (uint8_to_int first) rest
  }

fn rises_after (last : Int) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first rest ↦
      match leq_int (uint8_to_int first) last {
        True ↦ False;
        False ↦ rises_after (uint8_to_int first) rest
      }
  }

const from_0 : Int = 0

const from_62 : Int = 62

const from_124 : Int = 124

const from_186 : Int = 186

const from_248 : Int = 248

const eight : Nat = add four four

const ten : Nat = Suc (Suc eight)

const twenty_six : Nat = add ten (mul four four)

const sixty_two : Nat = add ten (add twenty_six twenty_six)

const four : Nat = Suc (Suc (Suc (Suc Zero)))
```

The laws say nothing about the octets themselves. They come from the kernel's
own source, through `Capability.System.Entropy`.

## Finding a free name

The tool does not ask whether a name is free. It makes the entry, and the host
does that only if nothing has the name, in one step. So no other process can
slip an entry in between. If the name is taken, the tool draws another one.

**After 238,328 names that were all taken, the tool gives up** with `File
exists`, as GNU does. That is 62 times 62 times 62, the number of names that
three `X` stand for. If one of these is free and the others are taken, a run
finds it with a chance of about 63 in 100. With at least half of the names free,
a failure is out of the question. A run that gives up took about ten minutes on
a busy machine, where GNU took less than a second.

One request to the host gives 1,024 octets, and what is left of them serves the
next names. The loop is structural recursion on a closed depth, and it has room
for 2^20 turns, each for a request or for a name. The names take at most 238,328
turns. The requests for them take fewer than 70,000, since a name has at most
255 octets and a request gives about 992 characters. So the depth is reached
only if the host's octets are nearly all above 247, and the run then ends with a
message.

```ken
data Outcome = Named Bytes | NotMade IOError | NoCharacters Bytes

-- How many names may still be tried, how many characters the name still needs, those
-- that it has, and the characters that no name has used.
data Search = MkSearch Int Int (List UInt8) (List UInt8)

proc find_name (cap : Cap AFull) (plan : Plan) : HostIO AFull Outcome visits [FS, Entropy] =
  search
    cap
    plan
    twenty_doublings
    (MkSearch 238328 (random_length plan) (Nil UInt8) (Nil UInt8))
    (λ_. host_pure AFull Outcome (NoCharacters b"no usable random octets"))

const twenty_doublings : Nat = mul ten (Suc (Suc Zero))

fn random_length (plan : Plan) : Int =
  match plan {
    MkPlan _ _ how_many _ _ ↦ how_many
  }

proc search
      (cap : Cap AFull)
      (plan : Plan)
      (depth : Nat)
      (state : Search)
      (next : Search → HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS, Entropy] =
  match depth {
    Suc half ↦ search cap plan half state (λlater. search cap plan half later next);
    Zero ↦
      match state {
        MkSearch tries missing found spare ↦
          match take_characters missing found spare {
            TooFew still so_far ↦ request (λmore. next (MkSearch tries still so_far more));
            Enough name left ↦
              host_bind
                AFull
                Attempt
                Outcome
                (try_name cap plan (full_name plan name))
                (λmade.
                  match made {
                    Made ↦ host_pure AFull Outcome (Named (full_name plan name));
                    Refused cause ↦ host_pure AFull Outcome (NotMade cause);
                    Taken ↦
                      match leq_int tries 1 {
                        True ↦ host_pure AFull Outcome (NotMade IOError.AlreadyExists);
                        False ↦
                          next
                            (MkSearch (sub_int tries 1) (random_length plan) (Nil UInt8) left)
                      }
                  })
          }
      }
  }

proc request
      (next : List UInt8 → HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [Entropy] =
  host_bind
    AFull
    (Result IOError Bytes)
    Outcome
    (host_entropy AFull (Result IOError Bytes) (random_bytes 1024))
    (λgiven.
      match given {
        Err cause ↦ host_pure AFull Outcome (NoCharacters (io_error_text cause));
        Ok octets ↦ next (characters_of (bytes_to_list octets))
      })

data TakenCharacters = Enough (List UInt8) (List UInt8) | TooFew Int (List UInt8)

fn take_characters (missing : Int) (found : List UInt8) (spare : List UInt8) : TakenCharacters =
  match leq_int missing 0 {
    True ↦ Enough found spare;
    False ↦
      match spare {
        Nil ↦ TooFew missing found;
        Cons first rest ↦ take_characters (sub_int missing 1) (Cons UInt8 first found) rest
      }
  }

fn full_name (plan : Plan) (name : List UInt8) : Bytes =
  match plan {
    MkPlan _ start _ end _ ↦ around start (list_to_bytes name) end
  }
```

## Making the entry

A file gets the mode 0600 and a directory 0700, less the bits of the umask, from
the first moment on. There is no time at which another user could open it.

With `-u` the tool only looks whether something has the name. Nothing keeps the
name free after that, so another program may take it. Outside the working
directory the host does not look, and the name is printed all the same.

```ken
data Attempt = Made | Taken | Refused IOError

proc try_name
      (cap : Cap AFull) (plan : Plan) (path : Bytes)
    : HostIO AFull Attempt
    visits [FS] =
  match plan {
    MkPlan manner _ _ _ _ ↦
      match manner {
        MkManner directory dry _ _ ↦
          match dry {
            True ↦
              host_bind
                AFull
                (Result FileError FileMetadata)
                Attempt
                (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap path))
                (λfound. host_pure AFull Attempt (when_free found));
            False ↦
              match bool_and (bool_not directory) (ends_in_slash path) {
                True ↦ refuse_file cap path;
                False ↦
                  host_bind
                    AFull
                    (Result FileError Unit)
                    Attempt
                    (host_fs AFull (Result FileError Unit) (make_entry cap directory path))
                    (λmade. host_pure AFull Attempt (when_made made))
              }
          }
      }
  }

proc make_entry
      (cap : Cap AFull) (directory : Bool) (path : Bytes)
    : FS AFull (Result FileError Unit)
    visits [FS] =
  match directory {
    True ↦ create_private_directory AFull cap path;
    False ↦ writeFile cap path CreatePolicy.CreateNewPrivate b""
  }

-- The kernel makes no file under a path that ends in a slash. If the directory before the
-- name can be reached, its reason is `Is a directory`. The host has another one, so the
-- tool looks at that directory and does not try the name.
proc refuse_file (cap : Cap AFull) (path : Bytes) : HostIO AFull Attempt visits [FS] =
  host_bind
    AFull
    (Result FileError FileMetadata)
    Attempt
    (host_fs
      AFull
      (Result FileError FileMetadata)
      (file_metadata AFull cap (bytes_concat (dir_name path) b"/.")))
    (λfound.
      host_pure
        AFull
        Attempt
        (match found {
          Ok _ ↦ Refused IOError.IsDirectory;
          Err problem ↦
            match problem {
              MkFileError _ _ cause ↦ Refused cause
            }
        }))

fn ends_in_slash (path : Bytes) : Bool =
  match reverse UInt8 (bytes_to_list path) {
    Nil ↦ False;
    Cons last _ ↦
      match last {
        47 ↦ True;
        _ ↦ False
      }
  }

fn when_made (made : Result FileError Unit) : Attempt =
  match made {
    Ok _ ↦ Made;
    Err problem ↦
      match problem {
        MkFileError _ _ cause ↦
          match is_errno 17 cause {
            True ↦ Taken;
            False ↦ Refused cause
          }
      }
  }

-- Ken's own refusals have no number: the path leaves the working directory.
fn when_free (found : Result FileError FileMetadata) : Attempt =
  match found {
    Ok _ ↦ Taken;
    Err problem ↦
      match problem {
        MkFileError _ _ cause ↦
          match io_error_errno cause {
            None ↦ Made;
            Some errno ↦
              match errno {
                2 ↦ Made;
                _ ↦ Refused cause
              }
          }
      }
  }

fn is_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }
```

## Printing the name

The caller learns the name from standard output only. **If the name cannot be
written, the new entry is removed again**, since nobody would know of it. An
entry that cannot be removed stays there without a further word, as with GNU.

`-q` silences the message about an entry that was not made, and also the one
about a failed write of its name. With `-u` a failed write is still reported,
and so are wrong arguments. That is what GNU does.

```ken
proc finish
      (cap : Cap AFull) (plan : Plan) (found : Outcome)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match plan {
    MkPlan manner _ _ _ template ↦
      match manner {
        MkManner directory dry quiet _ ↦
          match found {
            Named path ↦
              host_bind
                AFull
                (Result IOError Unit)
                ExitCode
                (put (bytes_concat path b"\n"))
                (λwritten.
                  match written {
                    Ok _ ↦ host_pure AFull ExitCode ExitCode.Success;
                    Err cause ↦
                      match dry {
                        True ↦ complain (write_problem cause);
                        False ↦
                          host_bind
                            AFull
                            (Result FileError Unit)
                            ExitCode
                            (host_fs
                              AFull
                              (Result FileError Unit)
                              (remove_entry cap directory path))
                            (λ_. complain_unless quiet (write_problem cause))
                      }
                  });
            NotMade cause ↦
              complain_unless
                quiet
                (bytes_concat
                  (around
                    b"failed to create "
                    (match directory {
                      True ↦ b"directory";
                      False ↦ b"file"
                    })
                    b" via template ")
                  (around (quote_operand_bytes template) b": " (io_error_text cause)));
            NoCharacters reason ↦
              complain_unless quiet (bytes_concat b"cannot get random numbers: " reason)
          }
      }
  }

proc remove_entry
      (cap : Cap AFull) (directory : Bool) (path : Bytes)
    : FS AFull (Result FileError Unit)
    visits [FS] =
  match directory {
    True ↦ remove_directory AFull cap False path;
    False ↦ remove_file AFull cap path
  }

fn write_problem (cause : IOError) : Bytes = bytes_concat b"write error: " (io_error_text cause)

proc put (text : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text)
```

## Exit codes

- **0:** The entry was made and its name printed. With `-u`, a name was printed.
  Or `--help` or `--version` was printed.
- **1:** An argument was refused, no entry was made, or standard output refused
  the name.

These are GNU's codes.

```ken
proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (put text)
        (λwritten.
          match written {
            Ok _ ↦ host_pure AFull ExitCode ExitCode.Success;
            Err cause ↦ complain (write_problem cause)
          })
  }

proc complain_unless (quiet : Bool) (message : Bytes) : HostIO AFull ExitCode visits [Console] =
  match quiet {
    True ↦ host_pure AFull ExitCode (ExitCode.Failure 1);
    False ↦ complain message
  }

-- Writes `mktemp: ` and the message to stderr, and exits with 1 whether or not it could
-- be written.
proc complain (message : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"mktemp: " message b"\n")))
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **Only paths under the working directory.** An absolute path and a path
  through `..` fail with `Capability denied`, also if they lead back inside, and
  so does a path that a link leads outside. GNU makes the entry there. So the
  tool makes nothing in `/tmp`, nor where `TMPDIR` holds an absolute path.
- **`-u` does not look at such a path.** It prints a name there without knowing
  whether the name is free.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE without a word, and
  the new entry stays. `ken` ignores that signal, so the tool removes the entry,
  reports `write error: Broken pipe` and exits 1, as GNU does where SIGPIPE is
  ignored.
- **A closed standard output** takes the name, with exit 0, and the entry stays.
  GNU removes it, prints `write error: Bad file descriptor` and exits 1.
- **No random octets.** If the kernel gives none, the tool makes nothing, says
  `cannot get random numbers` with the reason, and exits 1. GNU then takes its
  characters from another source.
- **`--help` and `--version`** print this tool's own text.

## Authoring findings

- **The kernel does not compute on `Bytes`.** `bytes_at` and `bytes_to_list`
  stay as they are in a proof, also for a literal. So the characters come from
  arithmetic on `Int`, which the kernel does compute, and not from a text of 62
  letters.
- **The law is split into blocks.** One equation over all 256 octets takes the
  kernel about four times as long as the four equations over 62 octets each.
- **No native build.** `ken native-build` refuses this page after seconds, first
  with `one response Vis selects a constructor with more than one host response
  occurrence`. The place is a host call that picks between a file and a
  directory. With two calls instead, it goes further and refuses a closure
  argument. The tool runs under `ken run` and makes no native claim.
- **Copied code.** The option loop follows `examples/ln`. No catalog package
  holds it.
