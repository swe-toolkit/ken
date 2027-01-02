# `tee`: copy standard input to several outputs

`tee [-a] [-p] [FILE]...` copies standard input to standard output and to
each FILE, as GNU `tee` 9.7 does with `LC_ALL=C`. Each piece of input is
written to every output before the next is read, so the tool works in the
middle of a live pipeline. An output that fails is reported, and the others
go on. A FILE is looked for from the directory where the tool starts:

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

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`:
it creates and writes files wherever its user may, and follows symbolic links.
`RootExecution Allow` lets root run it. The tool builds natively, and its test
compares that program with `ken run`.

`main` reads all the options before it opens a file. Then every FILE is
opened, in order, before the first read.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (append_file)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    ValueMayFollow,
    Valueless,
    first_operand_ends,
    letter_and_name,
    only_letter,
    only_name,
    options_help,
    read_described,
    refused,
    refused_name)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, report_failure)

import Capability.System.Buffer (BufferHandle)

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
    repeat_turns,
    writeNextBytes)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (reverse)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv environment _ ↦
          match read_options (first_operand_ends environment) argv {
            Err ending ↦ finish_early FullAccess b"tee" ending;
            Ok settings ↦
              host_bind
                FullAccess
                Progress
                ExitCode
                (run cap settings)
                (λended. finish FullAccess b"tee" (report_of ended))
          }
      }
  }

proc run
      (cap : Cap FullAccess) (settings : Settings)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match settings {
    MkSettings append pipe newest_first ↦
      match append {
        True ↦ open_appended cap pipe (reverse Bytes newest_first) (Nil Output) no_report;
        False ↦
          with_write_buffer (open_replaced cap pipe 1 (reverse Bytes newest_first) (Nil Output))
      }
  }
```

## Options and operands

`-a` or `--append` adds to the end of each FILE instead of replacing it.
`-p` goes on when standard output is a pipe that nobody reads any more. Options
may come before or after the operands. After `--` every argument is an operand, and
if `POSIXLY_CORRECT` is set, the first operand ends the options too. A lone `-` is an
operand, and it names a file, not standard output. A wrong option ends the run before
a file is opened.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. GNU's other options are in the list too, without a line in the help, so a
start such as `--=` is ambiguous here as it is there.

```ken
-- Whether -a was given, whether -p was, and the operands, the last one first.
data Settings = MkSettings Bool Bool (List Bytes)

-- The tool's own name for each option.
data Meaning = Appends | AllowsGoneReader | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'a'
      Proved
      b"--append"
      Valueless
      b"add to the end of each FILE"
      Appends)
  (Cons (Described Meaning) (refused Meaning 'i' Proved b"--ignore-interrupts" Valueless)
  (Cons
    (Described Meaning)
    (only_letter
      Meaning
      'p'
      Proved
      Valueless
      b"go on when nobody reads standard output"
      AllowsGoneReader)
  (Cons (Described Meaning) (refused_name Meaning b"--output-error" (ValueMayFollow b""))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: tee [OPTION]... [FILE]...\n"
    (Cons Bytes b"Copy standard input to standard output and to each FILE.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))

fn read_options (first_ends : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described
    Meaning
    Settings
    b"tee"
    options
    first_ends
    after_argument
    (MkSettings False False (Nil Bytes))
    argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings append pipe names ↦
      match chosen {
        ChosenOperand name ↦
          Ok Ending Settings (MkSettings append pipe (Cons Bytes name names));
        ChosenOption meaning _ ↦
          match meaning {
            Appends ↦ Ok Ending Settings (MkSettings True pipe names);
            AllowsGoneReader ↦ Ok Ending Settings (MkSettings append True names);
            PrintsHelp ↦ Err Ending Settings (OwnText help_text);
            PrintsVersion ↦ Err Ending Settings (OwnText b"tee (Ken examples)\n")
          }
      }
  }
```

## Outputs

An `Output` is a number, a name for messages and a writer. The writer takes
a chunk of the input. Standard output is number
0 and comes first, as in GNU. The three writers are:

- `write_stdout` writes the chunk to standard output. The host delivers it at
  once, so a reader downstream need not wait for the end of the line.
- `write_replaced` writes at the position of an open file, so FILE may also be a
  pipe or a terminal, as in `tee /dev/stderr`. Each output has its own open file,
  so a FILE named twice gets the input once, written twice in the same place.
- `write_appended` appends to the file by name. The host opens the file for
  appending each time, so octets that another program adds meanwhile are
  kept, and a FILE named twice gets every chunk twice.

```ken
data Written = Kept | Lost Bytes | ReaderGone

data Output = MkOutput Int Bytes (Bytes → HostIO FullAccess Written)

proc write_stdout (chunk : Bytes) : HostIO FullAccess Written visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Written
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout chunk))
    (λwritten.
      host_pure
        FullAccess
        Written
        (match written {
          Err cause ↦ stdout_failure cause;
          Ok _ ↦ Kept
        }))

fn stdout_failure (cause : IOError) : Written =
  match cause {
    IOError.BrokenPipe ↦ ReaderGone;
    IOError.NotFound ↦ Lost (io_error_text cause);
    IOError.NotDirectory ↦ Lost (io_error_text cause);
    IOError.PermissionDenied ↦ Lost (io_error_text cause);
    IOError.CapabilityDenied ↦ Lost (io_error_text cause);
    IOError.Interrupted ↦ Lost (io_error_text cause);
    IOError.AlreadyExists ↦ Lost (io_error_text cause);
    IOError.InvalidInput ↦ Lost (io_error_text cause);
    IOError.IsDirectory ↦ Lost (io_error_text cause);
    IOError.NotEmpty ↦ Lost (io_error_text cause);
    IOError.Unsupported ↦ Lost (io_error_text cause);
    IOError.Revoked ↦ Lost (io_error_text cause);
    IOError.Other _ ↦ Lost (io_error_text cause)
  }

proc write_replaced
      (buffer : BufferHandle) (file : Resource ResourceKind.FsHandle) (chunk : Bytes)
    : HostIO FullAccess Written
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    Written
    (writeNextBytes FullAccess file buffer chunk)
    (λwritten.
      host_pure
        FullAccess
        Written
        (match written {
          Err e ↦ Lost (resource_reason e);
          Ok _ ↦ Kept
        }))

proc write_appended
      (cap : Cap FullAccess) (name : Bytes) (chunk : Bytes)
    : HostIO FullAccess Written
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Written
    (host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap name chunk))
    (λwritten.
      host_pure
        FullAccess
        Written
        (match written {
          Err (MkFileError _ _ cause) ↦ Lost (io_error_text cause);
          Ok _ ↦ Kept
        }))
```

## Opening the files

`Progress` holds the outputs that still work, in the order they are written, and
the record of what failed so far. A FILE that does not open is reported and is
never in the list.

With `-a`, a file is opened by appending nothing to it, which creates it or
says why it cannot be written.

```ken
data Progress = MkProgress (List Output) Report

fn report_of (progress : Progress) : Report =
  match progress {
    MkProgress _ report ↦ report
  }

-- `opened` holds the outputs opened so far, the last one first.
proc open_appended
      (cap : Cap FullAccess)
      (pipe : Bool)
      (names : List Bytes)
      (opened : List Output)
      (report : Report)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match names {
    Nil ↦ copy_input pipe opened report;
    Cons name rest ↦
      host_bind
        FullAccess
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
                (Cons Output (MkOutput 1 name (λchunk. write_appended cap name chunk)) opened)
                report;
            ReaderGone ↦ open_appended cap pipe rest opened (report_failure report);
            Lost why ↦
              host_bind
                FullAccess
                Report
                Progress
                (complain FullAccess b"tee" (about name why) report)
                (open_appended cap pipe rest opened)
          })
  }

proc append_nothing
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess Written
    visits [FS] =
  match is_empty name {
    True ↦ host_pure FullAccess Written (Lost (io_error_text IOError.NotFound));
    False ↦ write_appended cap name b""
  }

fn is_empty (name : Bytes) : Bool = eq_int (bytes_length name) 0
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
      (cap : Cap FullAccess)
      (pipe : Bool)
      (number : Int)
      (names : List Bytes)
      (opened : List Output)
      (report : Report)
      (buffer : BufferHandle)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match names {
    Nil ↦ copy_input pipe opened report;
    Cons name rest ↦
      match is_empty name {
        True ↦
          host_bind
            FullAccess
            Report
            Progress
            (complain FullAccess b"tee" (about name (io_error_text IOError.NotFound)) report)
            (λlater. open_replaced cap pipe number rest opened later buffer);
        False ↦
          host_bind
            FullAccess
            (Result FileError (ResourceBracketResult Progress Progress))
            Progress
            (withResource
              FullAccess
              Progress
              Progress
              cap
              name
              (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
              (λfile.
                resource_as_error
                  FullAccess
                  Progress
                  (open_replaced
                    cap
                    pipe
                    (add_int number 1)
                    rest
                    (Cons Output (MkOutput number name (write_replaced buffer file)) opened)
                    report
                    buffer)))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦
                  host_bind
                    FullAccess
                    Report
                    Progress
                    (complain FullAccess b"tee" (about name (io_error_text cause)) report)
                    (λlater. open_replaced cap pipe number rest opened later buffer);
                Ok bracket ↦ closed number name report bracket
              })
      }
  }

proc closed
      (number : Int)
      (name : Bytes)
      (before : Report)
      (bracket : ResourceBracketResult Progress Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match resource_bracket_end Progress bracket {
    ResourceReleased progress ↦ host_pure FullAccess Progress progress;
    ResourceNoValue e ↦ not_closed name e (Nil Output) before;
    ResourceUnreleased progress e ↦
      match progress {
        MkProgress working report ↦
          match has_number number working {
            False ↦ host_pure FullAccess Progress progress;
            True ↦ not_closed name e working report
          }
      }
  }

proc not_closed
      (name : Bytes) (e : ResourceError) (working : List Output) (report : Report)
    : HostIO FullAccess Progress
    visits [Console] =
  say_last (about name (resource_reason e)) working report

proc say_last
      (message : Bytes) (working : List Output) (report : Report)
    : HostIO FullAccess Progress
    visits [Console] =
  host_bind
    FullAccess
    Report
    Progress
    (complain FullAccess b"tee" message report)
    (λlater. host_pure FullAccess Progress (MkProgress working later))

fn has_number (number : Int) (outputs : List Output) : Bool =
  match outputs {
    Nil ↦ False;
    Cons (MkOutput other _ _) rest ↦
      match eq_int number other {
        True ↦ True;
        False ↦ has_number number rest
      }
  }
```

One buffer serves every file, since each write fills it again. If the host
gives no buffer, nothing is opened or read, and the tool says why. A failed
release of the buffer loses no output and is ignored.

```ken
proc with_write_buffer
      (body : Report → BufferHandle → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult Progress Progress))
    Progress
    (withBuffer
      FullAccess
      Progress
      Progress
      chunk_capacity
      (λbuffer. resource_as_error FullAccess Progress (body no_report buffer)))
    (λdone.
      match done {
        Err e ↦ no_buffer e;
        Ok bracket ↦
          match resource_bracket_end Progress bracket {
            ResourceReleased progress ↦ host_pure FullAccess Progress progress;
            ResourceUnreleased progress _ ↦ host_pure FullAccess Progress progress;
            ResourceNoValue e ↦ no_buffer e
          }
      })

proc no_buffer (e : ResourceError) : HostIO FullAccess Progress visits [Console] =
  say_last (resource_reason e) (Nil Output) no_report

-- The size of the buffer, and the most octets that a read gives.
const chunk_capacity : Int = 4096
```

## Copying

`copy_chunk` reads a chunk, writes it to every output and goes on with those that
still work. It stops at the end of the input, at a read error, or when no
output is left, so `yes | tee -p | true` ends. It is one turn of the loop
`repeat_turns` from `Capability.System.IO`. The memory in use does not grow with
the input.

The loop makes at most 2^54 reads. Past that the run would end with
`tee: read error: File too large` and exit 1. No real run gets there. Under
`ken run` a read of a single octet, with the write of it, took 0.1 seconds of
processor time, so the bound is over 50 million years away.

```ken
proc copy_input
      (pipe : Bool) (opened : List Output) (report : Report)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Turn Progress Progress)
    Progress
    (repeat_turns
      FullAccess
      Progress
      Progress
      (copy_chunk pipe)
      loop_doublings
      (MkProgress
        (Cons
          Output
          (MkOutput 0 b"standard output" (λchunk. write_stdout chunk))
          (reverse Output opened))
        report))
    (λturn.
      match turn {
        Done progress ↦ host_pure FullAccess Progress progress;
        Again (MkProgress outputs later) ↦ read_failed outputs file_too_large later
      })

proc copy_chunk
      (pipe : Bool) (progress : Progress)
    : HostIO FullAccess (Turn Progress Progress)
    visits [FS, Console] =
  match progress {
    MkProgress outputs report ↦
      match outputs {
        Nil ↦ end_copy (host_pure FullAccess Progress progress);
        Cons _ _ ↦
          host_bind
            FullAccess
            InputChunk
            (Turn Progress Progress)
            (readStdinChunk FullAccess)
            (λchunk.
              match chunk {
                InputFailed e ↦ end_copy (read_failed outputs (resource_reason e) report);
                InputEnd ↦ end_copy (host_pure FullAccess Progress progress);
                InputOctets octets ↦
                  host_bind
                    FullAccess
                    Progress
                    (Turn Progress Progress)
                    (write_each pipe octets outputs report)
                    (λwritten.
                      host_pure
                        FullAccess
                        (Turn Progress Progress)
                        (Again Progress Progress written))
              })
      }
  }

proc end_copy
      (ending : HostIO FullAccess Progress)
    : HostIO FullAccess (Turn Progress Progress)
    visits [FS, Console] =
  host_bind
    FullAccess
    Progress
    (Turn Progress Progress)
    ending
    (λprogress. host_pure FullAccess (Turn Progress Progress) (Done Progress Progress progress))

proc read_failed
      (outputs : List Output) (why : Bytes) (report : Report)
    : HostIO FullAccess Progress
    visits [Console] =
  say_last (bytes_concat b"read error: " why) outputs report
```

`write_each` writes one chunk to the outputs in turn. An output that fails
is reported once and left out of the result, so it gets no further writes.

When nobody reads standard output any more, `-p` drops it without a message
and without changing the exit code. Without `-p` the run stops there:
standard output is written first, so no file gets the chunk, and an empty
list of outputs ends the copy.

```ken
proc write_each
      (pipe : Bool) (chunk : Bytes) (outputs : List Output) (report : Report)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match outputs {
    Nil ↦ host_pure FullAccess Progress (MkProgress (Nil Output) report);
    Cons output rest ↦
      match output {
        MkOutput _ name write_chunk ↦
          host_bind
            FullAccess
            Written
            Progress
            (write_chunk chunk)
            (λwritten.
              match written {
                Kept ↦
                  host_bind
                    FullAccess
                    Progress
                    Progress
                    (write_each pipe chunk rest report)
                    (λothers. host_pure FullAccess Progress (with_output output others));
                Lost why ↦
                  host_bind
                    FullAccess
                    Report
                    Progress
                    (complain FullAccess b"tee" (about name why) report)
                    (write_each pipe chunk rest);
                ReaderGone ↦
                  match pipe {
                    True ↦ write_each pipe chunk rest report;
                    False ↦
                      host_pure
                        FullAccess
                        Progress
                        (MkProgress (Nil Output) (report_failure report))
                  }
              })
      }
  }

fn with_output (output : Output) (others : Progress) : Progress =
  match others {
    MkProgress outputs report ↦ MkProgress (Cons Output output outputs) report
  }
```

## Messages

A message about an output is `tee: NAME: REASON`, GNU's form. NAME is quoted
by `shell_escape_bytes` from `Data.Text.ShellEscape`, as GNU quotes it: bare
when it needs no quotes, so standard output is `'standard output'`. REASON
is the C library's text for the error the host gave. A message that cannot
be written is dropped and the copy goes on, as in GNU.

```ken
fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

-- A host error and a failed release carry the host's IOError; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

const file_too_large : Bytes = errno_text 27
```

## Exit codes

- **0:** Every output got the whole input. With `-p`, standard output may
  have lost its reader.
- **1:** An option was refused and nothing was read; or an output or the
  input failed, and the outputs that still worked got all that was read.
  Stderr says which. Or nobody reads standard output any more, and `-p` was not
  given: then the run stopped there without a message.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **A reader that goes away.** Without `-p`, GNU dies of SIGPIPE. Ken
  ignores that signal, so the tool sees the failed write, stops and exits 1.
  With `-p`, GNU also notices a gone reader while it waits for input; the
  tool notices at the next chunk.
- **Options.** `-i`, `--ignore-interrupts` and `--output-error` end the run with
  `tee: unsupported option '-i'` and exit 1.
- **`--help` and `--version`** print this tool's own text.
- **`-a` with a FILE that is a pipe or a terminal.** The host appends only to a
  file with offsets, so the tool prints `Illegal seek` for it and exits 1. GNU
  writes to it. Without `-a` the tool does too.
- **A file removed while the tool runs** is created again under `-a`, with
  the chunks from then on. GNU goes on writing to the removed file.
- **Failed closes** are reported from the last FILE to the first. GNU goes
  from the first to the last.
- **Closed standard streams.** A closed standard input reads as empty, a
  closed standard output takes every write, and the exit is 0. GNU prints
  `Bad file descriptor` for either and exits 1.

## Authoring findings

- **Each FILE costs the chunk once more.** `writeNextBytes` copies it into the
  buffer for every file, although all of them get the same octets. For 160 KiB
  that took about 0.6 s of processor time for each FILE, with an optimized
  build. `writeNext` takes a filled buffer, so the tool could fill it once, if
  it also went on after a write that took only a part.
- **`append_file` has no handle.** It opens the file by name for each chunk,
  which is why a removed file comes back. No `ResourceOpenMode` opens for
  appending, so the tool cannot hold such a file open.
- **An unbounded number of open files is recursion.** `withResource` holds
  one file for the length of its body, so holding a list of them means
  opening each inside the body of the one before. A run with 100 files
  worked.
- **A failed release drops the body's value.** `withResource` returns the
  body's error beside the release error, but not the body's value. A client
  that needs the value has to return it as an error, with `resource_as_error` from
  `Capability.System.Resource`.
