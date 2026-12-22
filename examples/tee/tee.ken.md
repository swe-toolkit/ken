# `tee`: copy standard input to several outputs

`tee [-a] [-p] [FILE]...` copies standard input to standard output and to
each FILE, as GNU `tee` 9.7 does with `LC_ALL=C`. Each piece of input is
written to every output before the next is read, so the tool works in the
middle of a live pipeline. An output that fails is reported, and the others
go on. Run it from the filesystem grant root:

```sh
ken run examples/tee/tee.ken.md -- [-a] [-p] [FILE]...
```

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Outputs](#outputs)
4. [Opening the files](#opening-the-files)
5. [Copying](#copying)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS AFull`, because it creates and
writes files under the working directory. It uses the interpreter and makes
no native parity claim.

`main` reads all the options before it opens a file. Then every FILE is
opened, in order, before the first read.

```ken
program capabilities FS AFull

import Capability.Console.Text (flush, read, write)

import Capability.Filesystem.Authority (append_file)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.Buffer (BufferHandle)

import Capability.System.IO (writeBytesAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (DecEq, DecEq_instance_Bytes)

import Data.Collections.Derived (reverse)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation (MkSettings False False) argv {
            Usage ↦
              complain
                ExitCode
                (t "usage: tee [-a] [-p] [FILE]...")
                (host_pure AFull ExitCode (ExitCode.Failure 1));
            Run settings names ↦
              host_bind
                AFull
                Progress
                ExitCode
                (run cap settings names)
                (λended. host_pure AFull ExitCode (exit_code ended))
          }
      }
  }

proc run
      (cap : Cap AFull) (settings : Settings) (names : List Bytes)
    : HostIO AFull Progress
    visits [FS, Console] =
  match settings {
    MkSettings append pipe ↦
      match append {
        True ↦ open_appended cap pipe names (Nil Output) ExitCode.Success;
        False ↦ with_write_buffer (open_replaced cap pipe (1 : Int) names (Nil Output))
      }
  }
```

## Options and operands

`-a` or `--append` adds to the end of each FILE instead of replacing it.
`-p` goes on when standard output is a pipe that nobody reads any more. The
letters may share one cluster, and options may come before or after the
operands. After `--` every argument is an operand. A lone `-` is one
anywhere, and it names a file, not standard output. Any other option ends
the run before a file is opened.

```ken
-- Whether -a was given, and whether -p was.
data Settings = MkSettings Bool Bool

data Invocation = Usage | Run Settings (List Bytes)

fn invocation (settings : Settings) (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦ Run settings (Nil Bytes);
    Cons first rest ↦
      match bytes_to_list first {
        Nil ↦ with_operand first (invocation settings rest);
        Cons dash letters ↦
          match is_byte (45 : Int) dash {
            False ↦ with_operand first (invocation settings rest);
            True ↦
              match letters {
                Nil ↦ with_operand first (invocation settings rest);
                Cons _ _ ↦
                  match equals (t "--") first {
                    True ↦ Run settings rest;
                    False ↦
                      match equals (t "--append") first {
                        True ↦ invocation (with_append settings) rest;
                        False ↦ with_letters settings letters rest
                      }
                  }
              }
          }
      }
  }

fn with_operand (operand : Bytes) (later : Invocation) : Invocation =
  match later {
    Usage ↦ Usage;
    Run settings operands ↦ Run settings (Cons Bytes operand operands)
  }

fn with_letters (settings : Settings) (letters : List UInt8) (rest : List Bytes) : Invocation =
  match letters {
    Nil ↦ invocation settings rest;
    Cons letter more ↦
      match is_byte (97 : Int) letter {
        True ↦ with_letters (with_append settings) more rest;
        False ↦
          match is_byte (112 : Int) letter {
            True ↦ with_letters (with_pipe settings) more rest;
            False ↦ Usage
          }
      }
  }

fn with_append (settings : Settings) : Settings =
  match settings {
    MkSettings _ pipe ↦ MkSettings True pipe
  }

fn with_pipe (settings : Settings) : Settings =
  match settings {
    MkSettings append _ ↦ MkSettings append True
  }

fn equals (left : Bytes) (right : Bytes) : Bool = (DecEq_instance_Bytes).eq left right

fn is_byte (code : Int) (octet : UInt8) : Bool = eq_int (uint8_to_int octet) code
```

## Outputs

An `Output` is a number, a name for messages and a writer. The writer takes
the offset of a chunk in the input and the chunk. Standard output is number
0 and comes first, as in GNU. The three writers are:

- `write_stdout` writes the chunk and flushes it. The host's buffer writes
  out whole lines, but without the flush the octets after the last newline
  stay there until the program ends. A reader downstream would wait for
  them, and an error would go unseen.
- `write_replaced` writes at the chunk's offset in an open file. Each output
  has its own open file, so a FILE named twice gets the input once, written
  twice in the same place.
- `write_appended` appends to the file by name. The host opens the file for
  appending each time, so octets that another program adds meanwhile are
  kept, and a FILE named twice gets every chunk twice.

```ken
data Written = Kept | Lost Bytes | ReaderGone

data Output = MkOutput Int Bytes (Int → Bytes → HostIO AFull Written)

proc write_stdout (chunk : Bytes) : HostIO AFull Written visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Written
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout chunk))
    (λwritten.
      match written {
        Err cause ↦ host_pure AFull Written (stdout_failure cause);
        Ok _ ↦
          host_bind
            AFull
            (Result IOError Unit)
            Written
            (host_console AFull (Result IOError Unit) (flush ConsoleStream.Stdout))
            (λflushed.
              host_pure
                AFull
                Written
                (match flushed {
                  Err cause ↦ stdout_failure cause;
                  Ok _ ↦ Kept
                }))
      })

fn stdout_failure (cause : IOError) : Written =
  match cause {
    IOError.BrokenPipe ↦ ReaderGone;
    IOError.NotFound ↦ Lost (reason cause);
    IOError.NotDirectory ↦ Lost (reason cause);
    IOError.PermissionDenied ↦ Lost (reason cause);
    IOError.CapabilityDenied ↦ Lost (reason cause);
    IOError.Interrupted ↦ Lost (reason cause);
    IOError.AlreadyExists ↦ Lost (reason cause);
    IOError.InvalidInput ↦ Lost (reason cause);
    IOError.IsDirectory ↦ Lost (reason cause);
    IOError.NotEmpty ↦ Lost (reason cause);
    IOError.Unsupported ↦ Lost (reason cause);
    IOError.Revoked ↦ Lost (reason cause);
    IOError.Other _ ↦ Lost (reason cause)
  }

proc write_replaced
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
      (offset : Int)
      (chunk : Bytes)
    : HostIO AFull Written
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    Written
    (writeBytesAt AFull file offset buffer chunk)
    (λwritten.
      host_pure
        AFull
        Written
        (match written {
          Err e ↦ Lost (resource_reason e);
          Ok _ ↦ Kept
        }))

proc write_appended
      (cap : Cap AFull) (name : Bytes) (chunk : Bytes)
    : HostIO AFull Written
    visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    Written
    (host_fs AFull (Result FileError Unit) (append_file AFull cap name chunk))
    (λwritten.
      host_pure
        AFull
        Written
        (match written {
          Err (MkFileError _ _ cause) ↦ Lost (reason cause);
          Ok _ ↦ Kept
        }))
```

## Opening the files

`Progress` holds the outputs that still work, in the order they are written,
and the exit code so far. A FILE that does not open is reported and is never
in the list.

With `-a`, a file is opened by appending nothing to it, which creates it or
says why it cannot be written.

```ken
data Progress = MkProgress (List Output) ExitCode

fn exit_code (progress : Progress) : ExitCode =
  match progress {
    MkProgress _ code ↦ code
  }

-- `opened` holds the outputs opened so far, the last one first.
proc open_appended
      (cap : Cap AFull)
      (pipe : Bool)
      (names : List Bytes)
      (opened : List Output)
      (code : ExitCode)
    : HostIO AFull Progress
    visits [FS, Console] =
  match names {
    Nil ↦ copy_input pipe opened code;
    Cons name rest ↦
      host_bind
        AFull
        Written
        Progress
        (append_nothing cap name)
        (λtried.
          match tried {
            Kept ↦
              open_appended
                cap
                pipe
                rest
                (Cons
                  Output
                  (MkOutput (1 : Int) name (λ_ chunk. write_appended cap name chunk))
                  opened)
                code;
            ReaderGone ↦ open_appended cap pipe rest opened failed;
            Lost why ↦
              complain Progress (about name why) (open_appended cap pipe rest opened failed)
          })
  }

proc append_nothing (cap : Cap AFull) (name : Bytes) : HostIO AFull Written visits [FS] =
  match is_empty name {
    True ↦ host_pure AFull Written (Lost (reason IOError.NotFound));
    False ↦ write_appended cap name (t "")
  }

fn is_empty (name : Bytes) : Bool = eq_int (bytes_length name) (0 : Int)

const failed : ExitCode = ExitCode.Failure 1
```

Without `-a`, each file is held open by `withResource`, and the rest of the
run happens inside it: the next FILE is opened there, and after the last one
the input is copied. So the number of files has no limit in this source.

`withResource` closes the file when its body ends. A close that fails is
reported unless the file had failed already, as in GNU. When a close fails,
`withResource` keeps the body's error but not its value, so every body here
returns its `Progress` as an error.

An empty name gets the message for a missing file without asking the host,
for which it would name the working directory.

```ken
-- `number` is the number of the next output.
proc open_replaced
      (cap : Cap AFull)
      (pipe : Bool)
      (number : Int)
      (names : List Bytes)
      (opened : List Output)
      (code : ExitCode)
      (buffer : BufferHandle)
    : HostIO AFull Progress
    visits [FS, Console] =
  match names {
    Nil ↦ copy_input pipe opened code;
    Cons name rest ↦
      match is_empty name {
        True ↦
          complain
            Progress
            (about name (reason IOError.NotFound))
            (open_replaced cap pipe number rest opened failed buffer);
        False ↦
          host_bind
            AFull
            (Result FileError (ResourceBracketResult Progress Progress))
            Progress
            (withResource
              AFull
              Progress
              Progress
              cap
              name
              (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
              (λfile.
                as_error
                  (open_replaced
                    cap
                    pipe
                    (add_int number (1 : Int))
                    rest
                    (Cons Output (MkOutput number name (write_replaced buffer file)) opened)
                    code
                    buffer)))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦
                  complain
                    Progress
                    (about name (reason cause))
                    (open_replaced cap pipe number rest opened failed buffer);
                Ok bracket ↦ closed number name bracket
              })
      }
  }

proc closed
      (number : Int) (name : Bytes) (bracket : ResourceBracketResult Progress Progress)
    : HostIO AFull Progress
    visits [Console] =
  match bracket {
    ResourceBracketOk progress ↦ host_pure AFull Progress progress;
    ResourceBracketBodyError progress ↦ host_pure AFull Progress progress;
    ResourceBracketReleaseError e ↦ not_closed name e (Nil Output);
    ResourceBracketBodyAndReleaseError progress e ↦
      match progress {
        MkProgress working _ ↦
          match has_number number working {
            False ↦ host_pure AFull Progress progress;
            True ↦ not_closed name e working
          }
      }
  }

proc not_closed
      (name : Bytes) (e : ResourceError) (working : List Output)
    : HostIO AFull Progress
    visits [Console] =
  complain
    Progress
    (about name (resource_reason e))
    (host_pure AFull Progress (MkProgress working failed))

fn has_number (number : Int) (outputs : List Output) : Bool =
  match outputs {
    Nil ↦ False;
    Cons (MkOutput other _ _) rest ↦
      match eq_int number other {
        True ↦ True;
        False ↦ has_number number rest
      }
  }

proc as_error
      (action : HostIO AFull Progress)
    : HostIO AFull (ResourceBodyResult Progress Progress)
    visits [FS, Console] =
  host_bind
    AFull
    Progress
    (ResourceBodyResult Progress Progress)
    action
    (λprogress.
      host_pure
        AFull
        (ResourceBodyResult Progress Progress)
        (ResourceBodyErr Progress Progress progress))
```

One buffer serves every file, since each write fills it again. If the host
gives no buffer, nothing is opened or read, and the tool says why. A failed
release of the buffer loses no output and is ignored.

```ken
proc with_write_buffer
      (body : ExitCode → BufferHandle → HostIO AFull Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult Progress Progress))
    Progress
    (withBuffer
      AFull
      Progress
      Progress
      chunk_capacity
      (λbuffer. as_error (body ExitCode.Success buffer)))
    (λdone.
      match done {
        Err e ↦ no_buffer e;
        Ok bracket ↦
          match bracket {
            ResourceBracketOk progress ↦ host_pure AFull Progress progress;
            ResourceBracketBodyError progress ↦ host_pure AFull Progress progress;
            ResourceBracketBodyAndReleaseError progress _ ↦ host_pure AFull Progress progress;
            ResourceBracketReleaseError e ↦ no_buffer e
          }
      })

proc no_buffer (e : ResourceError) : HostIO AFull Progress visits [Console] =
  complain
    Progress
    (bytes_concat (t "tee: ") (resource_reason e))
    (host_pure AFull Progress (MkProgress (Nil Output) failed))

-- The octets asked for in one read, and the size of the buffer.
const chunk_capacity : Int = 4096
```

## Copying

`copy` reads a chunk, writes it to every output and goes on with those that
still work. It stops at the end of the input, at a read error, or when no
output is left, so `yes | tee -p | true` ends.

The loop is structural recursion on a closed depth, as in
`Capability.System.IO.readRange`: each level runs the level below it twice,
so 54 levels make at most `2^54` reads. Each read returns at least one octet
before the end, so an input shorter than `2^54` octets is always copied
whole. The memory in use does not grow with the input.

```ken
proc copy_input
      (pipe : Bool) (opened : List Output) (code : ExitCode)
    : HostIO AFull Progress
    visits [FS, Console] =
  copy
    pipe
    copy_doublings
    (0 : Int)
    (MkProgress
      (Cons
        Output
        (MkOutput (0 : Int) (t "standard output") (λ_ chunk. write_stdout chunk))
        (reverse Output opened))
      code)
    too_long

proc copy
      (pipe : Bool)
      (depth : Nat)
      (offset : Int)
      (progress : Progress)
      (next : Int → Progress → HostIO AFull Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match depth {
    Suc half ↦
      copy pipe half offset progress (λreached carried. copy pipe half reached carried next);
    Zero ↦
      match progress {
        MkProgress outputs code ↦
          match outputs {
            Nil ↦ host_pure AFull Progress progress;
            Cons _ _ ↦
              host_bind
                AFull
                (Result IOError ReadResult)
                Progress
                (host_console
                  AFull
                  (Result IOError ReadResult)
                  (read ConsoleStream.Stdin chunk_capacity))
                (λobserved.
                  match observed {
                    Err cause ↦ read_failed outputs (reason cause);
                    Ok ReadResult.Eof ↦ host_pure AFull Progress progress;
                    Ok (ReadResult.Chunk chunk) ↦
                      host_bind
                        AFull
                        Progress
                        Progress
                        (write_each pipe offset chunk outputs code)
                        (λwritten. next (add_int offset (bytes_length chunk)) written)
                  })
          }
      }
  }

proc read_failed
      (outputs : List Output) (why : Bytes)
    : HostIO AFull Progress
    visits [Console] =
  complain
    Progress
    (bytes_concat (t "tee: read error: ") why)
    (host_pure AFull Progress (MkProgress outputs failed))

-- Reached only after 2^54 reads.
proc too_long (_offset : Int) (progress : Progress) : HostIO AFull Progress visits [Console] =
  match progress {
    MkProgress outputs _ ↦ read_failed outputs (t "File too large")
  }

const copy_doublings : Nat = mul six (Suc (Suc (Suc six)))

const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))
```

`write_each` writes one chunk to the outputs in turn. An output that fails
is reported once and left out of the result, so it gets no further writes.

When nobody reads standard output any more, `-p` drops it without a message
and without changing the exit code. Without `-p` the run stops there:
standard output is written first, so no file gets the chunk, and an empty
list of outputs ends the copy.

```ken
proc write_each
      (pipe : Bool) (offset : Int) (chunk : Bytes) (outputs : List Output) (code : ExitCode)
    : HostIO AFull Progress
    visits [FS, Console] =
  match outputs {
    Nil ↦ host_pure AFull Progress (MkProgress (Nil Output) code);
    Cons output rest ↦
      match output {
        MkOutput _ name write_chunk ↦
          host_bind
            AFull
            Written
            Progress
            (write_chunk offset chunk)
            (λwritten.
              match written {
                Kept ↦
                  host_bind
                    AFull
                    Progress
                    Progress
                    (write_each pipe offset chunk rest code)
                    (λothers. host_pure AFull Progress (with_output output others));
                Lost why ↦
                  complain Progress (about name why) (write_each pipe offset chunk rest failed);
                ReaderGone ↦
                  match pipe {
                    True ↦ write_each pipe offset chunk rest code;
                    False ↦ host_pure AFull Progress (MkProgress (Nil Output) reader_gone)
                  }
              })
      }
  }

fn with_output (output : Output) (others : Progress) : Progress =
  match others {
    MkProgress outputs code ↦ MkProgress (Cons Output output outputs) code
  }

const reader_gone : ExitCode = ExitCode.Failure 3
```

## Messages

A message about an output is `tee: NAME: REASON`, GNU's form. NAME is quoted
by `shell_escape_bytes` from `Data.Text.ShellEscape`, as GNU quotes it: bare
when it needs no quotes, so standard output is `'standard output'`. REASON
is the C library's text for the error the host gave. A message that cannot
be written is dropped and the copy goes on, as in GNU.

```ken
-- Writes one line to stderr, then goes on with `next`.
proc complain
      (a : Type) (line : Bytes) (next : HostIO AFull a)
    : HostIO AFull a
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    a
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat line (t "\n"))))
    (λ_. next)

fn about (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (t "tee: ") (bytes_concat (shell_escape_bytes name) (bytes_concat (t ": ") why))

-- The C library's text for each IOError, except three of the tool's own:
-- CapabilityDenied and Revoked have no errno, and Other carries an errno,
-- of which the tool maps one, ENOSPC.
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
    IOError.Other errno ↦
      match eq_int errno (28 : Int) {
        True ↦ t "No space left on device";
        False ↦ t "Unrecognized error"
      }
  }

-- A host error and a failed release carry the host's IOError; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO cause ↦ reason cause;
    ResourceError.Closed ↦ t "Unrecognized error";
    ResourceError.MalformedResource ↦ t "Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ t "Unrecognized error";
    ResourceError.ReleaseFailed _ _ cause ↦ reason cause;
    ResourceError.ResourceKindMismatch _ _ ↦ t "Unrecognized error";
    ResourceError.BufferLimit ↦ t "Unrecognized error";
    ResourceError.AllocationFailed ↦ t "Unrecognized error";
    ResourceError.InvalidOffset ↦ t "Unrecognized error";
    ResourceError.InvalidBounds ↦ t "Unrecognized error";
    ResourceError.NoProgress ↦ t "Unrecognized error";
    ResourceError.MappingLimit ↦ t "Unrecognized error"
  }

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every output got the whole input. With `-p`, standard output may
  have lost its reader.
- **1:** An option was refused and nothing was read; or an output or the
  input failed, and the outputs that still worked got all that was read.
  Stderr says which.
- **3:** Nobody reads standard output any more, and `-p` was not given. The
  run stopped there without a message.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **A reader that goes away.** Without `-p`, GNU dies of SIGPIPE. Ken
  ignores that signal, so the tool sees the failed write, stops and exits 3.
  With `-p`, GNU also notices a gone reader while it waits for input; the
  tool notices at the next chunk.
- **Other options** print the usage line and exit 1, where GNU names an
  unknown option and exits 1. GNU accepts `-i`, `--output-error`, shortened
  long names such as `--app`, `--help` and `--version`; the tool does not.
- **Paths outside the grant.** The host refuses an absolute path, such as
  `/dev/null`, or one that leaves the working directory through `..`. It
  also refuses to write through a symbolic link. The tool prints
  `tee: /dev/null: Capability denied`. GNU writes to all of these. The
  refusal has no errno, so the text is the tool's own.
- **A FILE that is a pipe** opens, but has no offsets to write at, so the
  tool prints `Unrecognized error` for it and exits 1, with and without
  `-a`. GNU writes to it.
- **A file removed while the tool runs** is created again under `-a`, with
  the chunks from then on. GNU goes on writing to the removed file.
- **Failed closes** are reported from the last FILE to the first. GNU goes
  from the first to the last.
- **Closed standard streams.** A closed standard input reads as empty, a
  closed standard output takes every write, and the exit is 0. GNU prints
  `Bad file descriptor` for either and exits 1.
- **Errors that `IOError` does not name**, except a full device, print
  `Unrecognized error`. GNU prints the C library's text.

## Authoring findings

- **`writeBytesAt` is slow per octet.** It took about 70 microseconds for
  each octet and file with the debug build, on a busy machine: copying
  160,000 octets took 12 s more of processor time with one FILE than with
  none, and 46 s more with four. Each call copies the chunk into the buffer
  again, although every file gets the same octets, and then counts the
  octets left as a `Nat`. `append_file`, which takes the octets whole, took
  about 11 microseconds. A write that takes a filled buffer would let the
  tool fill it once for all the files.
- **`append_file` has no handle.** It opens the file by name for each chunk,
  which is why a removed file comes back. No `ResourceOpenMode` opens for
  appending, so the tool cannot hold such a file open.
- **An unbounded number of open files is recursion.** `withResource` holds
  one file for the length of its body, so holding a list of them means
  opening each inside the body of the one before. A run with 100 files
  worked.
- **A failed release drops the body's value.** `withResource` returns the
  body's error beside the release error, but not the body's value. A client
  that needs the value has to return it as an error, as `as_error` does.
- **Copied code.** `reason` and `resource_reason` are copied from
  `examples/base64`, with ENOSPC and the cause of a failed release added.
  The options loop and the loop over standard input are the ones in
  `examples/unexpand`. No catalog function turns an `IOError` into the C
  library's text, or reads standard input to its end.
