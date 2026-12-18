# `ls`: list directory contents

`ls [FILE]...` prints what GNU `ls` prints when standard output is not a
terminal and `LC_ALL=C` is set. Each operand names a file or a directory
under the working directory. A file operand prints its name as given. A
directory operand prints the names of its entries, one per line, in byte
order, leaving out the entries whose names begin with `.`. Run it from the
directory whose contents it may see:

```sh
ken run examples/ls/ls.ken.md -- [FILE]...
```

File operands come first, in byte order. The directories follow, also in
byte order. With more than one operand each directory's listing goes under
a `NAME:` header, and a blank line comes before each listing that follows
other output. An operand that does not exist is reported on stderr, the
others are still listed, and the exit code is 2. Listing the working
directory itself is not supported: `ls` with no operand reports that it
cannot open `.` and exits 2. The [authoring findings](#authoring-findings)
give the cause.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Operands](#operands)
4. [Reading a directory](#reading-a-directory)
5. [Output](#output)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU ls](#divergences-from-gnu-ls)
9. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`. The filesystem
capability is scoped to the working directory, and opening a directory for
reading needs `Enumerate`, which `APartial` holds. `main` splits the
arguments into operands, and an option ends the run with the usage line and
exit 2.

```ken
program capabilities FS APartial

import Algorithm.Sorting.MergeSort (merge_sort)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata, withDirectory)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.IO (readDirectoryBatch)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

import Core.Classes.LawfulClasses (bytes_ord_leq)

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.Nat.Arithmetic (mul)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation argv {
            Usage ↦ usage;
            Run operands ↦ ls cap operands
          }
      }
  }

proc usage : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Unit
    ExitCode
    (say_error (t "usage: ls [FILE]..."))
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 2))
```

## Options

No option is supported. As in GNU `ls`, an option may come after an
operand, so any argument that begins with a dash and has more after it is
an option, wherever it stands, and the run ends with the usage line. The
first `--` ends the options and is not an operand. A lone dash is an
operand, the file named `-`.

```ken
data Invocation = Usage | Run (List Bytes)

data Argument = Operand | EndOfOptions | OptionArgument

fn invocation (argv : List Bytes) : Invocation = scan argv False (Nil Bytes)

-- The operands so far, newest first. `ended` says whether `--` was seen.
fn scan (arguments : List Bytes) (ended : Bool) (found : List Bytes) : Invocation =
  match arguments {
    Nil ↦ Run (reverse Bytes found);
    Cons argument rest ↦
      match ended {
        True ↦ scan rest True (Cons Bytes argument found);
        False ↦
          match argument_kind argument {
            Operand ↦ scan rest False (Cons Bytes argument found);
            EndOfOptions ↦ scan rest True found;
            OptionArgument ↦ Usage
          }
      }
  }

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match is_byte first (45 : Int) {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match is_byte second (45 : Int) {
                False ↦ OptionArgument;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ OptionArgument
                  }
              }
          }
      }
  }
```

## Operands

With no operand the tool takes `.` as its operand, as GNU `ls` does, but
the working directory cannot be opened as a directory, so the open fails
and the run reports it and exits 2. The [divergences](#divergences-from-gnu-ls)
and [authoring findings](#authoring-findings) give the cause. Headers are
printed when more than one operand was given, counting the operands that
turn out to be missing.

Each operand is first opened as a directory with `withDirectory`. If that
works, the operand is a directory, and its names are read at once. If the
open fails with `IOError.NotDirectory`, the operand is a file or a path
through a file, such as `lsd/b/x` where `lsd/b` is a file. `file_metadata`
tells the two apart: it succeeds on the file and fails with `NotDirectory`
on the path through it. Any other failure to open is reported later, in the
directory's place in the output, as GNU reports a directory it cannot open.
A missing operand is reported at once, in argument order.

```ken
-- A directory operand: its sorted names, or the stderr line saying why it
-- could not be listed.
data Section = Listed Bytes (List Bytes) | Unlisted Bytes Bytes

-- What one operand turned out to be.
data Found = Missing Bytes | AFile Bytes | ASection Section

-- The file operands, the directory sections, and whether anything failed.
data Survey = MkSurvey (List Bytes) (List Section) Bool

data OpenFailure = Absent | NotADirectory | Unopenable

proc ls
      (cap : Cap APartial) (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ ls_operands cap False (Cons Bytes (t ".") (Nil Bytes));
    Cons _ rest ↦
      match rest {
        Nil ↦ ls_operands cap False operands;
        Cons _ _ ↦ ls_operands cap True operands
      }
  }

proc ls_operands
      (cap : Cap APartial) (headers : Bool) (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    Survey
    ExitCode
    (survey cap operands (Nil Bytes) (Nil Section) False)
    (λfound. report headers found)

proc survey
      (cap : Cap APartial)
      (operands : List Bytes)
      (files : List Bytes)
      (sections : List Section)
      (failed : Bool)
    : HostIO APartial Survey
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure APartial Survey (MkSurvey files sections failed);
    Cons operand rest ↦
      host_bind
        APartial
        Found
        Survey
        (classify cap operand)
        (λfound.
          match found {
            Missing message ↦
              host_bind
                APartial
                Unit
                Survey
                (say_error message)
                (λ_. survey cap rest files sections True);
            AFile name ↦ survey cap rest (Cons Bytes name files) sections failed;
            ASection section ↦ survey cap rest files (Cons Section section sections) failed
          })
  }

proc classify (cap : Cap APartial) (operand : Bytes) : HostIO APartial Found visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Bytes (List Bytes)))
    Found
    (withDirectory
      APartial
      Bytes
      (List Bytes)
      cap
      operand
      (λdir. read_names operand dir batch_bound (Nil Bytes)))
    (λopened.
      match opened {
        Ok bracket ↦ host_pure APartial Found (ASection (settled operand bracket));
        Err failure ↦
          match failure {
            MkFileError _ _ cause ↦
              match open_failure cause {
                Absent ↦ host_pure APartial Found (Missing (cannot_access operand cause));
                NotADirectory ↦ file_or_missing cap operand;
                Unopenable ↦
                  host_pure
                    APartial
                    Found
                    (ASection (Unlisted operand (cannot_open operand cause)))
              }
          }
      })

proc file_or_missing
      (cap : Cap APartial) (operand : Bytes)
    : HostIO APartial Found
    visits [FS] =
  host_bind
    APartial
    (Result FileError FileMetadata)
    Found
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap operand))
    (λobserved.
      host_pure
        APartial
        Found
        (match observed {
          Ok _ ↦ AFile operand;
          Err failure ↦
            match failure {
              MkFileError _ _ cause ↦ Missing (cannot_access operand cause)
            }
        }))

fn settled (operand : Bytes) (bracket : ResourceBracketResult Bytes (List Bytes)) : Section =
  match bracket {
    ResourceBracketOk names ↦ Listed operand (merge_sort Bytes bytes_ord_leq names);
    ResourceBracketBodyError message ↦ Unlisted operand message;
    ResourceBracketReleaseError _ ↦
      Unlisted operand (bytes_concat (t "ls: cannot close directory ") (quoted operand));
    ResourceBracketBodyAndReleaseError message _ ↦ Unlisted operand message
  }

fn open_failure (cause : IOError) : OpenFailure =
  match cause {
    IOError.NotFound ↦ Absent;
    IOError.NotDirectory ↦ NotADirectory;
    IOError.PermissionDenied ↦ Unopenable;
    IOError.CapabilityDenied ↦ Unopenable;
    IOError.BrokenPipe ↦ Unopenable;
    IOError.Interrupted ↦ Unopenable;
    IOError.AlreadyExists ↦ Unopenable;
    IOError.InvalidInput ↦ Unopenable;
    IOError.IsDirectory ↦ Unopenable;
    IOError.NotEmpty ↦ Unopenable;
    IOError.Unsupported ↦ Unopenable;
    IOError.Revoked ↦ Unopenable;
    IOError.Other _ ↦ Unopenable
  }
```

## Reading a directory

`readDirectoryBatch` returns the entries from one kernel `getdents64` fill
of at most 32768 bytes of records, without `.` and `..`, until it returns
`DirectoryEnd` (`spec/30-surface/38-ffi-io.md` section 1.14.2). A record is
19 bytes, then the name and a NUL, rounded up to a multiple of 8. An entry
with an 8-byte name therefore takes 32 bytes, so a directory of 1100 such
entries holds 35200 bytes of records, and its listing needs at least two
batches. The tests list such a directory.

The names of every batch are kept, except those that begin with `.`. The
order the batches return is unspecified, so the names are sorted once all
are read, with `merge_sort` and `bytes_ord_leq`, the ordering
`examples/sort` uses.

Each batch has at least one entry, so a directory of N entries ends within
N + 1 calls. `Int` has no destructor, so the loop counts down a `Nat`
instead, and a directory that has not ended after 65536 batches is
reported rather than listed in part.

```ken
const four : Nat = Suc (Suc (Suc (Suc Zero)))

const batch_bound : Nat =
  mul (mul (mul four four) (mul four four)) (mul (mul four four) (mul four four))

proc read_names
      (operand : Bytes) (dir : DirectoryHandle) (calls : Nat) (names : List Bytes)
    : HostIO APartial (ResourceBodyResult Bytes (List Bytes))
    visits [FS] =
  match calls {
    Zero ↦
      host_pure
        APartial
        (ResourceBodyResult Bytes (List Bytes))
        (ResourceBodyErr
          Bytes
          (List Bytes)
          (bytes_concat (t "ls: directory exceeds the batch bound: ") (quoted operand)));
    Suc remaining ↦
      host_bind
        APartial
        (Result ResourceError DirectoryProgress)
        (ResourceBodyResult Bytes (List Bytes))
        (readDirectoryBatch APartial dir)
        (λread.
          match read {
            Err _ ↦
              host_pure
                APartial
                (ResourceBodyResult Bytes (List Bytes))
                (ResourceBodyErr
                  Bytes
                  (List Bytes)
                  (bytes_concat (t "ls: reading directory ") (quoted operand)));
            Ok progress ↦
              match progress {
                DirectoryProgress.DirectoryEntries entries ↦
                  read_names operand dir remaining (visible entries names);
                DirectoryProgress.DirectoryEnd ↦
                  host_pure
                    APartial
                    (ResourceBodyResult Bytes (List Bytes))
                    (ResourceBodyOk Bytes (List Bytes) names)
              }
          })
  }

-- The names of entries, except those that begin with a dot, added to names.
fn visible (entries : List DirEntry) (names : List Bytes) : List Bytes =
  match entries {
    Nil ↦ names;
    Cons entry rest ↦
      match entry {
        DirEntry.MkDirEntry name _ ↦
          match is_dot_name name {
            True ↦ visible rest names;
            False ↦ visible rest (Cons Bytes name names)
          }
      }
  }

fn is_dot_name (name : Bytes) : Bool =
  match bytes_to_list name {
    Nil ↦ False;
    Cons first _ ↦ is_byte first (46 : Int)
  }
```

## Output

The file operands print first, sorted, one per line, as given. Then each
directory section, sorted by operand: a blank line if anything was printed
before it, the `NAME:` header when there are headers, and the names. An
empty directory under a header prints the header alone. A directory that
could not be listed prints nothing on stdout; its stderr line takes its
place. Each section is one console write.

```ken
proc report (headers : Bool) (found : Survey) : HostIO APartial ExitCode visits [Console] =
  match found {
    MkSurvey files sections failed ↦
      host_bind
        APartial
        Bool
        ExitCode
        (put (lines (merge_sort Bytes bytes_ord_leq files)))
        (λwritten.
          match written {
            False ↦ write_failed;
            True ↦
              list_sections
                headers
                (is_nonempty files)
                (merge_sort Section section_leq sections)
                failed
          })
  }

proc list_sections
      (headers : Bool) (printed : Bool) (sections : List Section) (failed : Bool)
    : HostIO APartial ExitCode
    visits [Console] =
  match sections {
    Nil ↦ finish failed;
    Cons section rest ↦
      match section {
        Unlisted _ message ↦
          host_bind
            APartial
            Unit
            ExitCode
            (say_error message)
            (λ_. list_sections headers printed rest True);
        Listed operand names ↦
          host_bind
            APartial
            Bool
            ExitCode
            (put (section_text headers printed operand names))
            (λwritten.
              match written {
                False ↦ write_failed;
                True ↦ list_sections headers True rest failed
              })
      }
  }

fn section_text
      (headers : Bool) (printed : Bool) (operand : Bytes) (names : List Bytes)
    : Bytes =
  bytes_concat
    (match printed {
      True ↦ t "\n";
      False ↦ t ""
    })
    (bytes_concat
      (match headers {
        True ↦ bytes_concat operand (t ":\n");
        False ↦ t ""
      })
      (lines names))

-- Each name followed by one LF.
fn lines (names : List Bytes) : Bytes = list_to_bytes (lines_into names (Nil UInt8))

fn lines_into (names : List Bytes) (tail : List UInt8) : List UInt8 =
  match names {
    Nil ↦ tail;
    Cons name rest ↦
      list_append UInt8 (bytes_to_list name) (Cons UInt8 (10 : UInt8) (lines_into rest tail))
  }

fn section_operand (section : Section) : Bytes =
  match section {
    Listed operand _ ↦ operand;
    Unlisted operand _ ↦ operand
  }

fn section_leq (left : Section) (right : Section) : Bool =
  bytes_ord_leq (section_operand left) (section_operand right)

fn is_nonempty (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

-- Writes to stdout and says whether the write succeeded. Empty output is
-- not written.
proc put (output : Bytes) : HostIO APartial Bool visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure APartial Bool True;
    False ↦
      host_bind
        APartial
        (Result IOError Unit)
        Bool
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output))
        (λwritten.
          host_pure
            APartial
            Bool
            (match written {
              Err _ ↦ False;
              Ok _ ↦ True
            }))
  }

-- Writes one line to stderr. A failure to write it is not reported.
proc say_error (message : Bytes) : HostIO APartial Unit visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Unit
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. host_pure APartial Unit MkUnit)
```

## Messages

The messages are GNU's: `ls: cannot access NAME: REASON` for an operand
that does not exist, and `ls: cannot open directory NAME: REASON` for a
directory that cannot be opened. NAME is quoted as GNU quotes it in
messages: in single quotes, or in double quotes when it holds a single
quote and none of `"`, `$`, `\`, `` ` `` and `!`. Otherwise it is in single
quotes with each single quote written `'\''`. REASON is the C library's
text for the error, except in three `IOError` cases that print the tool's
own text. `CapabilityDenied` and `Revoked` are Ken's refusals with no errno
of their own, and print `Capability denied` and `Capability revoked`.
`Other` carries an errno the tool does not map, and prints `Unrecognized
error`.

```ken
fn cannot_access (operand : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (t "ls: cannot access ")
    (bytes_concat (quoted operand) (bytes_concat (t ": ") (reason cause)))

fn cannot_open (operand : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (t "ls: cannot open directory ")
    (bytes_concat (quoted operand) (bytes_concat (t ": ") (reason cause)))

fn quoted (name : Bytes) : Bytes =
  let octets =
    bytes_to_list name
  in
    match any_byte is_single_quote octets {
      False ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (single_quoted octets));
      True ↦
        match any_byte is_shell_special octets {
          False ↦
            list_to_bytes
              (Cons
                UInt8
                (34 : UInt8)
                (list_append UInt8 octets (Cons UInt8 (34 : UInt8) (Nil UInt8))));
          True ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (single_quoted octets))
        }
    }

-- The octets, each single quote written as '\'', then the closing quote.
fn single_quoted (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦
      match is_single_quote octet {
        True ↦
          Cons UInt8 (39 : UInt8)
          (Cons UInt8 (92 : UInt8)
          (Cons UInt8 (39 : UInt8)
          (Cons UInt8 (39 : UInt8)
          (single_quoted rest))));
        False ↦ Cons UInt8 octet (single_quoted rest)
      }
  }

fn any_byte (p : UInt8 → Bool) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match p octet {
        True ↦ True;
        False ↦ any_byte p rest
      }
  }

fn is_single_quote (octet : UInt8) : Bool = is_byte octet (39 : Int)

fn is_shell_special (octet : UInt8) : Bool =
  match is_byte octet (34 : Int) {
    True ↦ True;
    False ↦
      match is_byte octet (36 : Int) {
        True ↦ True;
        False ↦
          match is_byte octet (92 : Int) {
            True ↦ True;
            False ↦
              match is_byte octet (96 : Int) {
                True ↦ True;
                False ↦ is_byte octet (33 : Int)
              }
          }
      }
  }

fn reason (cause : IOError) : Bytes =
  match cause {
    IOError.NotFound ↦ t "No such file or directory";
    IOError.NotDirectory ↦ t "Not a directory";
    IOError.PermissionDenied ↦ t "Permission denied";
    IOError.CapabilityDenied ↦ t "Capability denied";
    IOError.BrokenPipe ↦ t "Broken pipe";
    IOError.Interrupted ↦ t "Interrupted system call";
    IOError.AlreadyExists ↦ t "File exists";
    IOError.InvalidInput ↦ t "Invalid argument";
    IOError.IsDirectory ↦ t "Is a directory";
    IOError.NotEmpty ↦ t "Directory not empty";
    IOError.Unsupported ↦ t "Operation not supported";
    IOError.Revoked ↦ t "Capability revoked";
    IOError.Other _ ↦ t "Unrecognized error"
  }

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every operand was listed.
- **2:** An option was given, and stderr is the usage line. Or an operand
  was missing or a directory could not be opened or read, and stderr says
  which; the other operands were still listed. Or a write to stdout failed,
  and stderr is `ls: write error`.

```ken
proc finish (failed : Bool) : HostIO APartial ExitCode visits [Console] =
  host_pure
    APartial
    ExitCode
    (match failed {
      True ↦ ExitCode.Failure 2;
      False ↦ ExitCode.Success
    })

proc write_failed : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Unit
    ExitCode
    (say_error (t "ls: write error"))
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 2))
```

## Divergences from GNU ls

- **The working directory cannot be listed.** `ls` with no operand, and the
  operands `.`, `./` and `./.`, print `ls: cannot open directory '.':
  Invalid argument` (with the operand as given) and exit 2. GNU lists the
  working directory. The empty operand prints `ls: cannot open directory
  '': Invalid argument`, where GNU prints `ls: cannot access '': No such
  file or directory`. The cause is in the authoring findings.
- **Only paths under the working directory.** The capability is scoped to
  the working directory, so an absolute path or a path through `..` is
  refused, and the tool prints `ls: cannot open directory NAME: Capability
  denied` and exits 2, where GNU lists it.
- **Symbolic links are not followed.** An operand that is a symbolic link,
  to a directory or dangling, is refused the same way. GNU lists the
  directory a link points to, and lists a dangling link's name. Links
  inside a listed directory are listed by name, as GNU lists them.
- **No options.** Every option, including `-a`, `-l` and `-1`, and the long
  options, exits 2 with the usage line, where GNU accepts them. There is no
  column output; the tool prints what GNU prints when stdout is not a
  terminal.
- **Messages.** A name that needs more than quotes, such as one holding a
  control character, is printed as it is inside the quotes, where GNU
  escapes it. A failed write prints `ls: write error` without the C
  library's reason. A directory that fails part way through reading prints
  `ls: reading directory NAME` and nothing of its listing.

## Authoring findings

- **The working directory cannot be opened as a directory.** At base
  `6cc0b1797`, `withDirectory` on `.`, `./`, `./.` and the empty path
  returns `IOError.InvalidInput`, while `file_metadata` on the same paths
  returns `KDirectory`. The directory open resolves its path to a parent
  directory plus a leaf, and the root of the capability has no leaf: the
  native host's `ProcessHost::components` in
  `crates/ken-host/src/abi_v1.rs` and the interpreter's `open_resource_at`
  in `crates/ken-interp/src/eval.rs` both return `InvalidInput` when no
  named component is left. `spec/30-surface/38-ffi-io.md` section 1.14.1
  states no case for opening the root. The tool does not work around it:
  it reports the failed open as GNU reports any directory it cannot open.
  The Architect has ruled root-open a spec gap, framed as
  `RT-FS-AUTHORITY-ROOT-OPEN`.
- **`IOError.NotDirectory` alone does not identify a file operand.**
  `withDirectory` fails with `NotDirectory` both on a regular file and on a
  path through one, such as `lsd/b/x` where `lsd/b` is a file, which GNU
  reports as `cannot access 'lsd/b/x': Not a directory`. The tool asks
  `file_metadata`, which returns `KFile` for the file and fails with
  `NotDirectory` for the path through it.
- **A wildcard arm is refused at the top of a match.** A `match` whose last
  arm is `_ ↦` fails to elaborate with "non-constructor pattern in match
  (wildcard/var not yet supported at top level; use constructor patterns)",
  so `open_failure` and `reason` list all thirteen `IOError` cases. A
  wildcard inside a constructor pattern, as in `Cons _ _`, is accepted.
- **The native build accepts the entry but cannot emit it.**
  `ken native-build` reads `main` from the plain `ken` fence and checks the
  program, then fails in object emission: "unsupported runtime-IR lowering:
  ClosureArgument: the argument at parameter 1 of
  `Algorithm::Sorting::MergeSort::merge_into` is not a static lexical
  closure". The comparator `merge_sort` passes down its recursion is not a
  closure the native planner can place
  (`crates/ken-runtime/src/cranelift_backend/planning/static_transition/closure_arguments.rs`).
  `examples/sort`, which uses the same sort, fails native emission earlier,
  on "recursive call template checked endpoints do not compose". The tool
  runs under `ken run` and makes no native parity claim.
- **Directory batches need a structural bound.** As in `seq`, `Int` has no
  destructor, so the batch loop counts down a `Nat` bound instead of
  recursing on an entry count.
