# `chmod`: set the mode of files and trees

`chmod [OPTION]... MODE FILE...` changes the permissions of each
FILE as GNU `chmod` 9.7 does with `LC_ALL=C`. It writes the same stdout and
stderr, exits with the same status, and leaves the same modes. Run it with
filesystem write access, from the directory the operands are relative to:

```sh
ken run examples/chmod/chmod.ken.md -- [-R] [-v] [-c] [-f] [--] MODE FILE...
```

- **MODE** is a number, such as `644`, or clauses, such as `u+x,go-w`.
- **`-R`**, `--recursive`, changes a directory and everything in it.
- **`-v`**, `--verbose`, says for each file what became of its mode.
- **`-c`**, `--changes`, says it only where the mode changed.
- **`-f`**, `--quiet` or `--silent`, leaves out the messages about files that
  could not be changed.
- **`--preserve-root`** keeps `-R` from changing all of `/`, under any name.
  `--no-preserve-root` takes that back, and is the default.
- **`--help`** and **`--version`** print a text about the tool.

**A link is followed only if it is itself a FILE.** `chmod -R` changes nothing
that a link inside the tree leads to.

**`+x` is refused, and `a+x` is not.** Without `u`, `g`, `o` or `a`, permission to
read, write or execute depends on the umask, which a Ken program cannot read.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [Modes](#modes)
4. [Operands](#operands)
5. [Changing an entry](#changing-an-entry)
6. [Walking a tree](#walking-a-tree)
7. [Reading a directory](#reading-a-directory)
8. [Messages](#messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU](#divergences-from-gnu)
11. [Authoring findings](#authoring-findings)

## The program

The mode is read before any file is looked at, so a mode that is refused changes
nothing. The operands are then changed in order, and one that fails does not
stop the later ones.

The tool may change what its user may, wherever that is. `FollowWithinScope`
lets the host follow a link, as an operand such as `l` in `chmod 600 l` needs.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority
  (change_entry_mode, change_mode, file_metadata, withDirectory)

import Capability.Filesystem.TreeWalk
  (MkPlace,
    Place,
    asked_inside,
    at_folder,
    entry_metadata,
    is_same_file,
    name_inside,
    names_what_is_there,
    one_last_slash)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    Letters,
    LongText,
    MkDescribed,
    OwnText,
    Plain,
    Refusal,
    TwoDashes,
    ValueMustFollow,
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described_with_own,
    shape_of)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, report_failure, stop, warn)

import Capability.System.ErrorText
  (errno_text, io_error_errno, io_error_text, resource_io_error)

import Capability.System.IO (readDirectoryBatch)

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

import Core.Classes.LawfulClasses (DecEq_instance_UInt8, bool_and, bool_or)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (contains, reverse)

import Data.Filesystem.Metadata (metadata_kind, metadata_mode)

import Data.Filesystem.ModeChange
  (Action, ModeActions, NoMode, changed_mode, mode_number, read_mode)

import Data.Filesystem.ModeText
  (MkModeBits, MkModeTriple, ModeBits, mode_bits_from_int, mode_octal, mode_symbolic)

import Data.Numeric.Nat.Arithmetic (mul)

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
          match read_options (first_operand_ends env) argv {
            Err ending ↦ finish_early FullAccess b"chmod" ending;
            Ok settings ↦
              match settings {
                MkSettings options given newest_first ↦
                  match mode_and_files given (reverse Bytes newest_first) {
                    Err ending ↦ finish_early FullAccess b"chmod" ending;
                    Ok found ↦
                      match found {
                        MkProd mode files ↦ with_mode cap options mode files
                      }
                  }
              }
          }
      }
  }

-- The first operand is MODE, if no option was one.
fn mode_and_files
      (given : Option Bytes) (operands : List Bytes)
    : Result Ending (Prod Bytes (List Bytes)) =
  match operands {
    Nil ↦ Err Ending (Prod Bytes (List Bytes)) (misuse b"chmod" b"missing operand");
    Cons first rest ↦
      match given {
        Some mode ↦
          Ok Ending (Prod Bytes (List Bytes)) (MkProd Bytes (List Bytes) mode operands);
        None ↦
          match rest {
            Nil ↦
              Err
                Ending
                (Prod Bytes (List Bytes))
                (misuse
                  b"chmod"
                  (bytes_concat b"missing operand after " (quote_operand_bytes first)));
            Cons _ _ ↦
              Ok Ending (Prod Bytes (List Bytes)) (MkProd Bytes (List Bytes) first rest)
          }
      }
  }

proc with_mode
      (cap : Cap FullAccess) (options : Options) (mode : Bytes) (files : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match read_mode mode {
    NoMode ↦
      finish_early
        FullAccess
        b"chmod"
        (misuse b"chmod" (bytes_concat b"invalid mode: " (quote_operand_bytes mode)));
    ModeActions limited actions ↦
      match limited {
        Some action ↦ stop FullAccess b"chmod" (needs_umask action);
        None ↦
          with_root
            cap
            options
            (λkept.
              host_bind
                FullAccess
                Report
                ExitCode
                (change_operands (MkJob cap options actions bound kept) files no_report)
                (finish FullAccess b"chmod"))
      }
  }

fn needs_umask (action : Bytes) : Bytes =
  bytes_concat
    (around b"'" action b"' depends on the umask, which is unknown here; ")
    (around b"write 'a" action b"' to ignore it")

-- What stays the same for all files. The number is the bound of a walk, and the last part
-- is the root if it is to be kept.
data Job = MkJob (Cap FullAccess) Options (List Action) Nat (Option FileMetadata)

proc with_root
      (cap : Cap FullAccess)
      (options : Options)
      (go_on : Option FileMetadata → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match keeps_root options {
    False ↦ go_on (None FileMetadata);
    True ↦
      host_bind
        FullAccess
        (Result IOError FileMetadata)
        ExitCode
        (entry_metadata FullAccess cap b"/")
        (λfound.
          match found {
            Ok root ↦ go_on (Some FileMetadata root);
            Err reason ↦
              stop
                FullAccess
                b"chmod"
                (because b"failed to get attributes of " b"/" (io_error_text reason))
          })
  }

fn is_kept (job : Job) (directory : Bool) (metadata : FileMetadata) : Bool =
  match job {
    MkJob _ _ _ _ kept ↦
      match kept {
        None ↦ False;
        Some root ↦ bool_and directory (is_same_file root metadata)
      }
  }

proc change_operands
      (job : Job) (operands : List Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure FullAccess Report report;
    Cons operand rest ↦
      host_bind
        FullAccess
        Report
        Report
        (change_operand job (one_last_slash operand) report)
        (λnext. change_operands job rest next)
  }
```

## Options

GNU reads options anywhere among the operands, until `--`. If the environment has
`POSIXLY_CORRECT`, the first operand ends the options too. Of `-v` and `-c` the
later one counts.

**A mode can look like an option.** `-w` takes a permission away and is no option
letter. So GNU takes a whole argument for a mode as soon as one of its letters
could belong to a mode: `-rwx`, `-7`, `-u+x`. Several such arguments make one
mode, with commas between them. All operands are then files. A letter that is
neither comes first if it stands first: `-qw` is a wrong option.

An argument such as `-vr` is therefore a mode too, and an invalid one:

    chmod: invalid mode: '-vr'

`Capability.Process.Options` reads the arguments, and asks `mode_among` about each
one that could be such a mode. It makes the text of `--help` from `options`, which
stand in the order in which GNU lists the names if a start fits several. GNU's other
options are in the list too, without a line in the help, so a start such as `--r` is
ambiguous here as it is there.

```ken
data Telling = Silent | Changes | Everything

-- -R, -v or -c, -f, and --preserve-root.
data Options = MkOptions Bool Telling Bool Bool

const no_options : Options = MkOptions False Silent False False

-- Whether a walk may come to the root and is to keep out of it.
fn keeps_root (options : Options) : Bool =
  match options {
    MkOptions walk _ _ keep ↦ bool_and walk keep
  }

fn recursive (options : Options) : Bool =
  match options {
    MkOptions yes _ _ _ ↦ yes
  }

fn verbose (options : Options) : Bool =
  match options {
    MkOptions _ telling _ _ ↦
      match telling {
        Silent ↦ False;
        Changes ↦ False;
        Everything ↦ True
      }
  }

-- Whether a change is told, under -v or -c.
fn reports (options : Options) : Bool =
  match options {
    MkOptions _ telling _ _ ↦
      match telling {
        Silent ↦ False;
        Changes ↦ True;
        Everything ↦ True
      }
  }

fn quiet (options : Options) : Bool =
  match options {
    MkOptions _ _ yes _ ↦ yes
  }

-- The options, the mode that was given among them, and the operands, the last one first.
data Settings = MkSettings Options (Option Bytes) (List Bytes)

-- The tool's own name for each option.
data Meaning =
  Walks
  | TellsChanges
  | TellsAll
  | Hushes
  | KeepsRoot
  | ChangesRoot
  | Unsupported Bytes
  | PrintsHelp
  | PrintsVersion

const described : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'c'
      Proved
      b"--changes"
      Valueless
      b"say what became of each mode that changed"
      TellsChanges)
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--dereference" (Nil Bytes)) Valueless b"--dereference")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'R'
        Proved
        b"--recursive"
        Valueless
        b"change directories with all that is in them"
        Walks)
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'h' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-h")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--no-dereference" (Nil Bytes))
        Valueless
        b"--no-dereference")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'H' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-H")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'L' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-L")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'P' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-P")
    (Cons
      (Described Meaning)
      (only_name
        Meaning
        b"--no-preserve-root"
        Valueless
        b"let -R change all of / (the default)"
        ChangesRoot)
    (Cons
      (Described Meaning)
      (only_name
        Meaning
        b"--preserve-root"
        Valueless
        b"keep -R from changing all of /"
        KeepsRoot)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'f'
        Proved
        b"--quiet"
        Valueless
        b"no message about a file that stays as it was"
        Hushes)
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--reference" (Nil Bytes))
        (ValueMustFollow b"")
        b"--reference")
    (Cons
      (Described Meaning)
      (only_name Meaning b"--silent" Valueless b"the same as --quiet" Hushes)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'v'
        Proved
        b"--verbose"
        Valueless
        b"say what became of each mode"
        TellsAll)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning)))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: chmod [OPTION]... MODE[,MODE]... FILE...\n"
    (Cons Bytes b"       chmod [OPTION]... OCTAL-MODE FILE...\n"
    (Cons Bytes b"Set the permissions of each FILE to MODE.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning described)
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"A MODE is a number such as 644, or [ugoa]...[-+=][rwxXst]... such as u+x,go-w,\n"
    (Cons Bytes b"or an = with one of ugo behind it.\n"
    (Nil Bytes)))))))))

fn read_options (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described_with_own
    Meaning
    Settings
    b"chmod"
    described
    posix
    mode_among
    after_argument
    (MkSettings no_options (None Bytes) (Nil Bytes))
    argv

-- Takes an argument such as `-w` for a mode.
fn mode_among (seen : Settings) (argument : Bytes) : Option (Result Ending Settings) =
  match shape_of argument {
    Letters letters ↦
      match has_mode_letter letters {
        False ↦ None (Result Ending Settings);
        True ↦
          Some (Result Ending Settings) (Ok Ending Settings (with_mode_among seen argument))
      };
    Plain ↦ None (Result Ending Settings);
    TwoDashes ↦ None (Result Ending Settings);
    LongText _ ↦ None (Result Ending Settings)
  }

-- Whether a letter of a mode comes before any that is neither that nor an option.
fn has_mode_letter (letters : List UInt8) : Bool =
  match letters {
    Nil ↦ False;
    Cons first rest ↦
      match contains UInt8 DecEq_instance_UInt8 first (bytes_to_list b"ugoa+=,rwxXst01234567") {
        True ↦ True;
        False ↦
          match contains UInt8 DecEq_instance_UInt8 first (bytes_to_list b"HLPRcfhv") {
            True ↦ has_mode_letter rest;
            False ↦ False
          }
      }
  }

fn with_mode_among (seen : Settings) (argument : Bytes) : Settings =
  match seen {
    MkSettings options mode operands ↦
      MkSettings
        options
        (Some
          Bytes
          (match mode {
            None ↦ argument;
            Some earlier ↦ around earlier b"," argument
          }))
        operands
  }

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings options mode operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Settings (MkSettings options mode (Cons Bytes operand operands));
        ChosenOption meaning _ ↦
          match with_option options meaning {
            Err ending ↦ Err Ending Settings ending;
            Ok next ↦ Ok Ending Settings (MkSettings next mode operands)
          }
      }
  }

fn with_option (options : Options) (meaning : Meaning) : Result Ending Options =
  match options {
    MkOptions walk telling hush keep ↦
      match meaning {
        Walks ↦ Ok Ending Options (MkOptions True telling hush keep);
        TellsChanges ↦ Ok Ending Options (MkOptions walk Changes hush keep);
        TellsAll ↦ Ok Ending Options (MkOptions walk Everything hush keep);
        Hushes ↦ Ok Ending Options (MkOptions walk telling True keep);
        KeepsRoot ↦ Ok Ending Options (MkOptions walk telling hush True);
        ChangesRoot ↦ Ok Ending Options (MkOptions walk telling hush False);
        Unsupported shown ↦
          Err Ending Options (Refusal (around b"unsupported option '" shown b"'"));
        PrintsHelp ↦ Err Ending Options (OwnText help_text);
        PrintsVersion ↦ Err Ending Options (OwnText b"chmod (Ken examples)\n")
      }
  }
```

## Modes

`Data.Filesystem.ModeChange` reads MODE and applies it. Its law `act::only_touched`
says that an action changes no bit but those it may touch, so `u=rwx` can never
open a file to others.

**For `+x` the tool needs the umask, and has none.** The reader names the first
action that the umask would limit, and the tool refuses the whole mode with that
name. It reads all of the mode before that, since GNU's answer to a mistake further
on is that the mode is invalid.

## Operands

An operand goes to the host as it was written, but that slashes at its end
become one, as in GNU's messages. Only `//` stays as it is. The host follows a
link, and takes `f/` for an error if `f` is no directory.

**An empty operand never reaches the host**, which would take it for the working
directory. GNU finds no such file.

A link that leads nowhere has a message of its own, unless there is a slash after
it:

    chmod: cannot operate on dangling symlink 'dl'

```ken
proc change_operand
      (job : Job) (name : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match name {
    b"" ↦ inaccessible job name IOError.NotFound report;
    _ ↦
      match job {
        MkJob cap _ _ _ _ ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Report
            (look (MkPlace FullAccess cap name))
            (λfound.
              match found {
                Err reason ↦ inaccessible job name reason report;
                Ok entry ↦
                  match entry {
                    File directory mode _ ↦
                      change_operand_or_tree
                        job
                        (names_what_is_there name)
                        name
                        Asked
                        directory
                        mode
                        report;
                    Link ↦
                      host_bind
                        FullAccess
                        (Result IOError Entry)
                        Report
                        (follow (MkPlace FullAccess cap name))
                        (λled. change_target job name led report)
                  }
              })
      }
  }

proc change_target
      (job : Job) (name : Bytes) (led : Result IOError Entry) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match led {
    Err reason ↦
      match has_errno 2 reason {
        True ↦
          fail
            job
            name
            (bytes_concat
              b"cannot operate on dangling symlink "
              (shell_escape_always_bytes name))
            report;
        False ↦ inaccessible job name reason report
      };
    Ok entry ↦
      match entry {
        Link ↦ inaccessible job name input_output report;
        File directory mode _ ↦
          change_operand_or_tree job True name AskedLink directory mode report
      }
  }

-- With -R a directory is opened first, and the tree is changed from there. It is looked at
-- again then: the name can have come to stand for another one.
proc change_operand_or_tree
      (job : Job)
      (through : Bool)
      (name : Bytes)
      (source : Source)
      (directory : Bool)
      (before : ModeBits)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match job {
    MkJob cap options _ limit _ ↦
      match bool_and directory (recursive options) {
        False ↦
          change_entry
            job
            limit
            limit
            (MkPlace FullAccess cap name)
            name
            source
            directory
            before
            report;
        True ↦
          host_bind
            FullAccess
            (Result FileError (ResourceBracketResult Report Report))
            Report
            (at_folder
              FullAccess
              Report
              through
              cap
              name
              (λinner.
                change_opened job limit (MkPlace FullAccess inner b".") name source report))
            (λleft.
              match left {
                Err problem ↦ inaccessible job name (cause problem) report;
                Ok bracket ↦ host_pure FullAccess Report (body_value Report report bracket)
              })
      }
  }

proc change_opened
      (job : Job)
      (limit : Nat)
      (place : Place FullAccess)
      (name : Bytes)
      (source : Source)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Report
    (look place)
    (λfound.
      match found {
        Err reason ↦ inaccessible job name reason report;
        Ok entry ↦
          match entry {
            Link ↦ inaccessible job name input_output report;
            File directory mode metadata ↦
              match is_kept job directory metadata {
                True ↦ keep_root name report;
                False ↦ change_entry job limit limit place name source directory mode report
              }
          }
      })

fn has_errno (number : Int) (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

const input_output : IOError = IOError.Other 5

-- A link, or something else: whether it is a directory, its mode, and all that is known.
data Entry = Link | File Bool ModeBits FileMetadata

fn entry_of (metadata : FileMetadata) : Result IOError Entry =
  match metadata_kind metadata {
    FileKind.KSymlink ↦ Ok IOError Entry Link;
    FileKind.KDirectory ↦ file_entry True metadata;
    FileKind.KFile ↦ file_entry False metadata;
    FileKind.KOther ↦ file_entry False metadata;
    FileKind.KFifo ↦ file_entry False metadata;
    FileKind.KSocket ↦ file_entry False metadata;
    FileKind.KBlockDevice ↦ file_entry False metadata;
    FileKind.KCharDevice ↦ file_entry False metadata
  }

-- A host that does not tell the mode leaves nothing to start from.
fn file_entry (directory : Bool) (metadata : FileMetadata) : Result IOError Entry =
  match metadata_mode metadata {
    None ↦ Err IOError Entry IOError.Unsupported;
    Some number ↦
      match mode_bits_from_int number {
        None ↦ Err IOError Entry IOError.Unsupported;
        Some mode ↦ Ok IOError Entry (File directory mode metadata)
      }
  }

-- What the entry itself is.
proc look (place : Place FullAccess) : HostIO FullAccess (Result IOError Entry) visits [FS] =
  host_bind
    FullAccess
    (Result FileError FileMetadata)
    (Result IOError Entry)
    (host_fs
      FullAccess
      (Result FileError FileMetadata)
      (match place {
        MkPlace cap asked ↦ file_metadata FullAccess cap asked
      }))
    (λfound.
      host_pure
        FullAccess
        (Result IOError Entry)
        (match found {
          Err problem ↦ Err IOError Entry (cause problem);
          Ok metadata ↦ entry_of metadata
        }))

-- What a link leads to. Opening for metadata needs no permission on the file.
proc follow (place : Place FullAccess) : HostIO FullAccess (Result IOError Entry) visits [FS] =
  match place {
    MkPlace cap asked ↦ follow_name cap asked
  }

proc follow_name
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  let failed : Result IOError Entry =
    Err IOError Entry input_output
  in
    host_bind
      FullAccess
      (Result FileError (ResourceBracketResult (Result IOError Entry) (Result IOError Entry)))
      (Result IOError Entry)
      (withResource
        FullAccess
        (Result IOError Entry)
        (Result IOError Entry)
        cap
        name
        ResourceOpenMode.ResourceMetadata
        (λfile.
          host_bind
            FullAccess
            (Result ResourceError FileMetadata)
            (ResourceBodyResult (Result IOError Entry) (Result IOError Entry))
            (resourceMetadata FullAccess file)
            (λfound.
              as_error
                (Result IOError Entry)
                (match found {
                  Err _ ↦ failed;
                  Ok metadata ↦ entry_of metadata
                }))))
      (λopened.
        host_pure
          FullAccess
          (Result IOError Entry)
          (match opened {
            Err problem ↦ Err IOError Entry (cause problem);
            Ok bracket ↦ body_value (Result IOError Entry) failed bracket
          }))

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }
```

A `withResource` or `withDirectory` whose release fails keeps the body's error but
not its value, so every body returns its result as an error.

```ken
fn as_error (r : Type) (value : r) : HostIO FullAccess (ResourceBodyResult r r) =
  host_pure FullAccess (ResourceBodyResult r r) (ResourceBodyErr r r value)

fn body_value (r : Type) (lost : r) (bracket : ResourceBracketResult r r) : r =
  match bracket {
    ResourceBracketOk value ↦ value;
    ResourceBracketBodyError value ↦ value;
    ResourceBracketReleaseError _ ↦ lost;
    ResourceBracketBodyAndReleaseError value _ ↦ value
  }
```

## Changing an entry

`change_entry` serves an operand and an entry of a tree alike. It asks the host
for the change even if the mode stays the same, since GNU does so and reports a
file that belongs to somebody else.

**A directory is changed before its contents are read.** `chmod -R u+rx d` can
therefore open a closed tree from the top down, and `chmod -R u-rx d` stops at
`d`, which nobody can read any more. A directory that could not be changed is
still walked.

**The host may leave a bit out.** If the group of a file is not one of the user's,
the host drops the set-group-ID bit without an error. So after a change to a mode
with one of the first three bits, `-v` and `-c` look at the file again, as GNU
does. The mode found then decides whether anything changed. The line still names
the mode that was asked for:

    mode of 't' retained as 2620 (rw--wS---)

A second look that fails is reported, and the mode counts as retained. The exit
code stays 0. This happens to a name that goes through the directory it changes,
such as `d/.` or a link `d/s` to `.`, when the new mode of `d` closes it:

    chmod: getting new attributes of 'd/s': Permission denied

The second look goes by the name again. If another process has put another file in
its place, the line is about the change and the mode of the other file. If that is a
link, in a tree or where a file was an operand, the second look counts as failed,
with `Too many levels of symbolic links`. GNU looks at what the link leads to.

```ken
-- Where a name comes from: it is an operand that is no link, or a link whose
-- target is changed, or an entry of a tree.
data Source = Asked | AskedLink | InTree

data Change = Changed | NotChanged IOError | IsLink

proc change_entry
      (job : Job)
      (rounds : Nat)
      (levels : Nat)
      (place : Place FullAccess)
      (name : Bytes)
      (source : Source)
      (directory : Bool)
      (before : ModeBits)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match job {
    MkJob cap options actions _ _ ↦
      let
        after : ModeBits = changed_mode directory actions before;
        walked : Report → HostIO FullAccess Report =
          λnext.
            match bool_and directory (recursive options) {
              False ↦ host_pure FullAccess Report next;
              True ↦
                walk job rounds levels place (place_to_read cap source place name) name next
            }
      in
        host_bind
          FullAccess
          Change
          Report
          (change place source after)
          (λdone.
            match done {
              IsLink ↦ leave_link options name report;
              Changed ↦
                host_bind
                  FullAccess
                  Report
                  Report
                  (tell_done job source place name before after report)
                  walked;
              NotChanged reason ↦
                host_bind
                  FullAccess
                  Report
                  Report
                  (tell_failure job name before after reason report)
                  walked
            })
  }

-- An operand is listed, and looked at a second time, by its own name. To list the open
-- directory from inside would need the right to search it.
fn place_to_read
      (cap : Cap FullAccess) (source : Source) (place : Place FullAccess) (name : Bytes)
    : Place FullAccess =
  match source {
    Asked ↦ MkPlace FullAccess cap name;
    AskedLink ↦ MkPlace FullAccess cap name;
    InTree ↦ place
  }

-- Changes an entry of a tree only if it is no link. The host says `Unsupported` for
-- a link, but a file system without modes can say so too. So the tool looks again.
proc change
      (place : Place FullAccess) (source : Source) (mode : ModeBits)
    : HostIO FullAccess Change
    visits [FS] =
  match place {
    MkPlace cap asked ↦
      match source {
        Asked ↦ change_followed cap asked mode;
        AskedLink ↦ change_followed cap asked mode;
        InTree ↦ change_in_tree cap asked mode
      }
  }

proc change_in_tree
      (cap : Cap FullAccess) (name : Bytes) (mode : ModeBits)
    : HostIO FullAccess Change
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Change
    (host_fs
      FullAccess
      (Result FileError Unit)
      (change_entry_mode FullAccess cap name (mode_number mode)))
    (λdone.
      match done {
        Ok _ ↦ host_pure FullAccess Change Changed;
        Err problem ↦
          match has_errno 95 (cause problem) {
            False ↦ host_pure FullAccess Change (NotChanged (cause problem));
            True ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                Change
                (look (MkPlace FullAccess cap name))
                (λseen. host_pure FullAccess Change (refused_for (cause problem) seen))
          }
      })

proc change_followed
      (cap : Cap FullAccess) (name : Bytes) (mode : ModeBits)
    : HostIO FullAccess Change
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Change
    (host_fs
      FullAccess
      (Result FileError Unit)
      (change_mode FullAccess cap name (mode_number mode)))
    (λdone.
      host_pure
        FullAccess
        Change
        (match done {
          Ok _ ↦ Changed;
          Err problem ↦ NotChanged (cause problem)
        }))

fn refused_for (reason : IOError) (seen : Result IOError Entry) : Change =
  match seen {
    Err _ ↦ NotChanged reason;
    Ok entry ↦
      match entry {
        Link ↦ IsLink;
        File _ _ _ ↦ NotChanged reason
      }
  }

proc leave_link
      (options : Options) (name : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match verbose options {
    False ↦ host_pure FullAccess Report report;
    True ↦
      put_text
        FullAccess
        (around
          b"neither symbolic link "
          (shell_escape_always_bytes name)
          b" nor referent has been changed\n")
        report
  }

proc tell_done
      (job : Job)
      (source : Source)
      (place : Place FullAccess)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match job {
    MkJob _ options _ _ _ ↦
      match bool_and (reports options) (has_first_bits after) {
        False ↦ tell_change job name (same_mode before after) before after report;
        True ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Report
            (match source {
              Asked ↦ look place;
              AskedLink ↦ follow place;
              InTree ↦ look place
            })
            (λseen. tell_seen job name before after seen report)
      }
  }

fn same_mode (one : ModeBits) (other : ModeBits) : Bool =
  eq_int (mode_number one) (mode_number other)

fn has_first_bits (mode : ModeBits) : Bool =
  match mode {
    MkModeBits special _ _ _ ↦
      match special {
        MkModeTriple first second last ↦ bool_or first (bool_or second last)
      }
  }

proc tell_seen
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (seen : Result IOError Entry)
      (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match seen {
    Err reason ↦ tell_unseen job name before after (io_error_text reason) report;
    Ok entry ↦
      match entry {
        Link ↦ tell_unseen job name before after (errno_text 40) report;
        File _ found _ ↦ tell_change job name (same_mode found before) before after report
      }
  }

proc tell_unseen
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (reason : Bytes)
      (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  host_bind
    FullAccess
    Report
    Report
    (warn_if_loud job (because b"getting new attributes of " name reason) report)
    (λnext. tell_change job name True before after next)
```

## Walking a tree

**The tree is changed from its open top.** The tool opens the directory that the
operand names, with a capability at it that follows no link, and looks at it
again: the name can have come to stand for another one. All below it is reached
from there. The operand itself is listed by its name, since listing it from
inside would need the right to search it. A wrong list does no harm: the entries
are looked for in the open directory.

`file_metadata` describes a link itself, so a link among the entries is never
taken for what it leads to. It is left alone, and `-v` says so.

**What another process can do meanwhile.** If it can write to a directory of the
tree, it can move entries, but it cannot lead the tool to a file outside the tree:

- An entry that becomes a link keeps its mode, and so does what the link leads to.
  The tool goes on as if it had found the link at first: it does not walk through
  it, and only `-v` says a word.
- If a directory above an entry becomes a link, the names below it are refused with
  `Capability denied`, and the exit code is 1.

The walk is a recursion on a count of levels: 4096 times 4098 of them, or
16,785,408. A deeper directory would be reported with `File name too long`, and
the exit code would be 1. No real run gets there. Under `ken run` a level took 0.35
seconds of processor time in a tree of 50 levels, and 0.54 seconds in one of 200,
since a longer path takes longer to resolve. Even at 0.35 seconds, the bound is 68
days away.

A `Nat` is unary, and the interpreter builds a constant again at each use. So
`main` builds `bound` once, and `rounds` counts how often `levels` starts again
from it.

```ken
const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const bound : Nat = mul sixty_four sixty_four

proc walk
      (job : Job)
      (rounds : Nat)
      (levels : Nat)
      (place : Place FullAccess)
      (to_read : Place FullAccess)
      (directory : Bytes)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match job {
    MkJob _ _ _ limit _ ↦
      host_bind
        FullAccess
        Listing
        Report
        (list_place limit to_read)
        (λlisting.
          match listing {
            Unread reason ↦
              fail job directory (because b"cannot read directory " directory reason) report;
            Names names ↦
              match levels {
                Suc fewer ↦ change_entries job rounds fewer place directory names report;
                Zero ↦
                  match rounds {
                    Suc left ↦ change_entries job left limit place directory names report;
                    Zero ↦
                      fail
                        job
                        directory
                        (because b"cannot access " directory (errno_text 36))
                        report
                  }
              }
          })
  }

proc change_entries
      (job : Job)
      (rounds : Nat)
      (levels : Nat)
      (folder : Place FullAccess)
      (directory : Bytes)
      (names : List Bytes)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match names {
    Nil ↦ host_pure FullAccess Report report;
    Cons first rest ↦
      let
        name : Bytes = name_inside directory first;
        place : Place FullAccess = place_inside folder first
      in
        host_bind
          FullAccess
          Report
          Report
          (match job {
            MkJob _ options _ _ _ ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                Report
                (look place)
                (λfound.
                  match found {
                    Err reason ↦ inaccessible job name reason report;
                    Ok entry ↦
                      match entry {
                        File is_directory mode metadata ↦
                          match is_kept job is_directory metadata {
                            True ↦ keep_root name report;
                            False ↦
                              change_entry
                                job
                                rounds
                                levels
                                place
                                name
                                InTree
                                is_directory
                                mode
                                report
                          };
                        Link ↦ leave_link options name report
                      }
                  })
          })
          (λnext. change_entries job rounds levels folder directory rest next)
  }

fn place_inside (folder : Place FullAccess) (name : Bytes) : Place FullAccess =
  match folder {
    MkPlace cap asked ↦ MkPlace FullAccess cap (asked_inside asked name)
  }
```

## Reading a directory

`readDirectoryBatch` returns the entries from one kernel `getdents64` fill,
without `.` and `..`, until it returns `DirectoryEnd`
(`spec/30-surface/38-ffi-io.md` section 1.14.2). All names are read, and the
directory is closed, before the first entry is changed: the walk holds one
directory open at a time. The names keep the host's order.

The loop is bounded like the walk, but for the batches of one directory: 4096
times 4097 of them, or 16,781,312. A larger directory would be reported with
`File too large`, and the exit code would be 1. Under `ken run` a batch took 0.06
seconds of processor time with 117 names of 250 octets in it, and longer with
1,024 short ones, so the bound is 11 days away.

```ken
data Listing = Names (List Bytes) | Unread Bytes

proc list_place
      (limit : Nat) (place : Place FullAccess)
    : HostIO FullAccess Listing
    visits [FS] =
  match place {
    MkPlace cap asked ↦ list_directory cap limit asked
  }

proc list_directory
      (cap : Cap FullAccess) (limit : Nat) (path : Bytes)
    : HostIO FullAccess Listing
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Listing Listing))
    Listing
    (withDirectory
      FullAccess
      Listing
      Listing
      cap
      path
      (λdir. read_names dir limit limit limit (Nil Bytes)))
    (λopened.
      host_pure
        FullAccess
        Listing
        (match opened {
          Err problem ↦ Unread (io_error_text (cause problem));
          Ok bracket ↦ body_value Listing (Unread (io_error_text input_output)) bracket
        }))

-- `names` holds the names so far, newest first.
proc read_names
      (dir : DirectoryHandle) (limit : Nat) (rounds : Nat) (batches : Nat) (names : List Bytes)
    : HostIO FullAccess (ResourceBodyResult Listing Listing)
    visits [FS] =
  match batches {
    Zero ↦
      match rounds {
        Zero ↦ as_error Listing (Unread (errno_text 27));
        Suc left ↦ read_names dir limit left limit names
      };
    Suc fewer ↦
      host_bind
        FullAccess
        (Result ResourceError DirectoryProgress)
        (ResourceBodyResult Listing Listing)
        (readDirectoryBatch FullAccess dir)
        (λread.
          match read {
            Err problem ↦ as_error Listing (Unread (resource_reason problem));
            Ok progress ↦
              match progress {
                DirectoryProgress.DirectoryEnd ↦ as_error Listing (Names (reverse Bytes names));
                DirectoryProgress.DirectoryEntries entries ↦
                  read_names dir limit rounds fewer (with_names entries names)
              }
          })
  }

fn with_names (entries : List DirEntry) (names : List Bytes) : List Bytes =
  match entries {
    Nil ↦ names;
    Cons entry rest ↦
      match entry {
        DirEntry.MkDirEntry name _ ↦ with_names rest (Cons Bytes name names)
      }
  }

fn resource_reason (problem : ResourceError) : Bytes =
  match resource_io_error problem {
    Some reason ↦ io_error_text reason;
    None ↦ b"Unrecognized error"
  }
```

## Messages

What `-v` and `-c` say goes to stdout, and a failure to stderr with the C
library's reason. Under `-v` a failure has a line on stdout as well:

    mode of 'f' changed from 0744 (rwxr--r--) to 0700 (rwx------)
    mode of 'f' retained as 0700 (rwx------)
    failed to change mode of 'f' from 0644 (rw-r--r--) to 0600 (rw-------)
    'nope' could not be accessed

A name is quoted as a shell word, always in quotes, with
`shell_escape_always_bytes`. `-f` leaves out the message on stderr. It does not
change the line on stdout or the exit code.

```ken
proc tell_change
      (job : Job)
      (name : Bytes)
      (same : Bool)
      (before : ModeBits)
      (after : ModeBits)
      (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match job {
    MkJob _ options _ _ _ ↦
      match options {
        MkOptions _ telling _ _ ↦
          let mode_of : Bytes =
            bytes_concat b"mode of " (shell_escape_always_bytes name)
          in
            match same {
              True ↦
                match telling {
                  Silent ↦ host_pure FullAccess Report report;
                  Changes ↦ host_pure FullAccess Report report;
                  Everything ↦
                    put_text
                      FullAccess
                      (around mode_of b" retained as " (bytes_concat (in_full after) b"\n"))
                      report
                };
              False ↦
                match telling {
                  Silent ↦ host_pure FullAccess Report report;
                  Changes ↦
                    put_text
                      FullAccess
                      (around mode_of b" changed" (from_to before after))
                      report;
                  Everything ↦
                    put_text
                      FullAccess
                      (around mode_of b" changed" (from_to before after))
                      report
                }
            }
      }
  }

proc tell_failure
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (reason : IOError)
      (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  fail_with
    job
    (because b"changing permissions of " name (io_error_text reason))
    (around
      b"failed to change mode of "
      (shell_escape_always_bytes name)
      (from_to before after))
    report

fn from_to (before : ModeBits) (after : ModeBits) : Bytes =
  bytes_concat (bytes_concat b" from " (in_full before)) (around b" to " (in_full after) b"\n")

-- A mode in four digits, and in letters.
fn in_full (mode : ModeBits) : Bytes =
  bytes_concat (four_digits (mode_octal mode)) (around b" (" (letters_of mode) b")")

fn four_digits (digits : Bytes) : Bytes =
  match bytes_length digits {
    1 ↦ bytes_concat b"000" digits;
    2 ↦ bytes_concat b"00" digits;
    3 ↦ bytes_concat b"0" digits;
    _ ↦ digits
  }

-- `mode_symbolic` puts a letter for the kind of file first.
fn letters_of (mode : ModeBits) : Bytes =
  match bytes_to_list (mode_symbolic FileKind.KFile mode) {
    Nil ↦ b"";
    Cons _ rest ↦ list_to_bytes rest
  }

proc inaccessible
      (job : Job) (name : Bytes) (reason : IOError) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  fail job name (because b"cannot access " name (io_error_text reason)) report

proc fail
      (job : Job) (name : Bytes) (message : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  fail_with
    job
    message
    (bytes_concat (shell_escape_always_bytes name) b" could not be accessed\n")
    report

-- This message comes under -f too, and has no line under -v.
proc keep_root (name : Bytes) (report : Report) : HostIO FullAccess Report visits [Console] =
  complain
    FullAccess
    b"chmod"
    (around
      (bytes_concat
        b"it is dangerous to operate recursively on "
        (shell_escape_always_bytes name))
      (match name {
        b"/" ↦ b"";
        _ ↦ b" (same as '/')"
      })
      b"\nchmod: use --no-preserve-root to override this failsafe")
    report

-- The message for stderr, but not under -f.
proc warn_if_loud
      (job : Job) (message : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match job {
    MkJob _ options _ _ _ ↦
      match quiet options {
        True ↦ host_pure FullAccess Report report;
        False ↦ warn FullAccess b"chmod" message report
      }
  }

-- The message for stderr, and the line for stdout under -v.
proc fail_with
      (job : Job) (message : Bytes) (line : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match job {
    MkJob _ options _ _ _ ↦
      host_bind
        FullAccess
        Report
        Report
        (warn_if_loud job message (report_failure report))
        (λnext.
          match verbose options {
            False ↦ host_pure FullAccess Report next;
            True ↦ put_text FullAccess line next
          })
  }

fn because (what : Bytes) (name : Bytes) (reason : Bytes) : Bytes =
  bytes_concat (around what (shell_escape_always_bytes name) b": ") reason
```

## Exit codes

- **0:** The text of `--help` or `--version` was printed. Or the host carried
  out every change, to every FILE and under `-R` to everything in it but the
  links. It may still have [left a set-group-ID bit out](#changing-an-entry).
- **1:** Something could not be changed, looked at or read, and stderr says so
  unless `-f` was given; the rest was still changed. Or an option or the mode was
  refused, or there was no FILE, and nothing was changed. Or a line could not be
  written to stdout, and stderr ends with `chmod: write error: REASON`.

`Capability.Process.Report` keeps account of this. As with GNU, the reason for a
failed write is given only if it is still known at the end. A message on stderr
after the last lost line makes it forgotten, and the line is then
`chmod: write error`.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each but the last has a test row.

- **`r`, `w`, `x`, `X` or a class without `u`, `g`, `o` or `a` before it**, such as
  `+x`, `-w` or `=u`, is refused, and nothing is changed. GNU leaves the bits of the
  umask alone. A Ken program cannot read the umask, and the tool does not guess it:

      chmod: '+x' depends on the umask, which is unknown here; write 'a+x' to ignore it

  With a usual umask, `a+x` gives what `+x` gives, but `a+w` gives more than `+w`:
  it lets everybody write.
- **An entry that another process replaces by a link** during `-R`. Both leave the
  link and what it leads to alone. If the entry was a directory, GNU also reports
  `cannot read directory 'd/s': Not a directory` and exits 1. If the tool is in
  that directory already, GNU goes on in it, since it has it open. The tool
  refuses each name below it: `cannot access 'd/s/y': Capability denied`.
- **A file system without modes.** The tool reports `changing permissions of 'f':
  Operation not supported` and exits 1. GNU takes the entry for a link, says nothing
  without `-v`, and exits 0.
- **Other options.** `-h`, `-H`, `-L`, `-P`, `--dereference`, `--no-dereference` and
  `--reference` print `chmod: unsupported option '-h'` and exit 1. `-H` is how `-R`
  works here and in GNU without it.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** Both change everything. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool exits with 1. It
  prints nothing about it either.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **The order of a large directory.** The entries of a directory are changed in the
  host's order. GNU does the same up to 10,000 entries. From 10,001 it goes by inode
  numbers on ext4, and keeps the host's order on tmpfs. The modes and the exit code
  are the same, and only the order of the messages differs. There is no row: an
  entry takes the tool 0.13 seconds, so one would take 22 minutes.

## Authoring findings

- **The umask is out of reach.** A tool that makes a file can learn it from the
  mode of that file, but `chmod` makes none.
- **The tool builds natively.** `ken native-build` took 108 s of processor time. The
  program answered as GNU does for 2,200 made-up command lines, and left the same
  modes, but for what this page lists. Most of them are refused. The rows of this
  tool's test run it in the interpreter only.
- **Reading a directory is written here again.** `du`, `ls` and `rm` have the same
  loop.
