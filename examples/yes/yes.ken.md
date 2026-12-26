# `yes`: write a line until the reader goes

`yes [--] [STRING]...` writes what GNU `yes` 9.7 writes with `LC_ALL=C`: the
STRINGs with one space between them and a newline, or `y` and a newline if there is
no STRING. It writes this line again and again until a write fails.

```sh
ken run examples/yes/yes.ken.md -- [--] [STRING]...
```

A run has no end of its own. It ends when the reader goes, as in `yes | head -n 3`,
when a file or a device is full, or when somebody stops it. The tool works in the
interpreter and as a native program, but a native run [should not be a long
one](#time-and-memory).

## Contents

1. [The entry point](#the-entry-point)
2. [Arguments](#arguments)
3. [The line and the block](#the-line-and-the-block)
4. [Writing](#writing)
5. [Exit codes](#exit-codes)
6. [Divergences from GNU](#divergences-from-gnu)
7. [Time and memory](#time-and-memory)
8. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, as the other coreutils
examples do, and never uses the filesystem. All that it will write is known before
the first write.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Arguments (process_arguments)

import Capability.Process.Environment (environment_value, process_environment)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (io_error_text)

import Capability.System.IO (Again, Done, Turn, loop_doublings, repeat_turns)

import Data.Sums.Combinators (is_some)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  let posix : Bool =
    is_some Bytes (environment_value b"POSIXLY_CORRECT" (process_environment input))
  in
    match read_strings posix (process_arguments input) {
      Err problem ↦ misuse problem;
      Ok strings ↦ write_on (block_of loop_doublings (line_of strings))
    }
```

## Arguments

There is no option but `--`, which ends the options and is not a STRING itself. It
may stand after a STRING, so `yes a -- b` writes `a b`. Every argument after it is a
STRING, a second `--` too. A lone `-` and an empty argument are STRINGs.

Any other argument that starts with `-` is refused with GNU's message, even after a
STRING, and nothing is written. The first one that is refused is named. If
`POSIXLY_CORRECT` is in the environment, even empty, the first STRING ends the
options, so `yes a -n` writes `a -n`.

```ken
-- The STRINGs, or what is wrong with the arguments.
fn read_strings (posix : Bool) (argv : List Bytes) : Result Bytes (List Bytes) =
  match argv {
    Nil ↦ Ok Bytes (List Bytes) (Nil Bytes);
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Bytes (List Bytes) (Cons Bytes first rest);
            False ↦
              match read_strings posix rest {
                Err problem ↦ Err Bytes (List Bytes) problem;
                Ok strings ↦ Ok Bytes (List Bytes) (Cons Bytes first strings)
              }
          };
        EndOfOptions ↦ Ok Bytes (List Bytes) rest;
        LongOption ↦ Err Bytes (List Bytes) (quoted b"unrecognized option '" first);
        ShortOption letter ↦
          Err
            Bytes
            (List Bytes)
            (quoted b"invalid option -- '" (list_to_bytes (Cons UInt8 letter (Nil UInt8))))
      }
  }

data Argument = Operand | EndOfOptions | LongOption | ShortOption UInt8

fn argument_kind (argument : Bytes) : Argument =
  match bytes_at argument (0 : Int) {
    None ↦ Operand;
    Some first ↦
      match first {
        45 ↦
          match bytes_at argument (1 : Int) {
            None ↦ Operand;
            Some second ↦
              match second {
                45 ↦
                  match bytes_at argument (2 : Int) {
                    None ↦ EndOfOptions;
                    Some _ ↦ LongOption
                  };
                _ ↦ ShortOption second
              }
          };
        _ ↦ Operand
      }
  }

fn quoted (before : Bytes) (text : Bytes) : Bytes = bytes_concat before (bytes_concat text b"'")
```

## The line and the block

The STRINGs are octets and are written as they are, a newline inside one too.

Putting each STRING in front of the text already joined would copy every octet again
for each STRING before it. `joined` puts neighbours together in pairs instead, round
after round, and each round halves the number of parts.

A turn of the loop costs about the same whatever it writes. So the line is doubled
until it has at least 64 KiB, which is what a pipe holds on Linux, and each turn
writes that block. A line that is longer is a block by itself. A line has at least
one octet, so 16 doublings are always enough. `loop_doublings`, which is 54, is only
a bound for them.

```ken
fn line_of (strings : List Bytes) : Bytes =
  match strings {
    Nil ↦ b"y\n";
    Cons first rest ↦ bytes_concat (joined rest (Cons Bytes first (spaced rest))) b"\n"
  }

fn spaced (strings : List Bytes) : List Bytes =
  match strings {
    Nil ↦ Nil Bytes;
    Cons next more ↦ Cons Bytes (bytes_concat b" " next) (spaced more)
  }

-- `rounds` only bounds the recursion. It has one element fewer than `parts`,
-- which is never too few.
fn joined (rounds : List Bytes) (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first more ↦
      match more {
        Nil ↦ first;
        Cons _ _ ↦
          match rounds {
            Nil ↦ first;
            Cons _ fewer ↦ joined fewer (paired parts)
          }
      }
  }

fn paired (parts : List Bytes) : List Bytes =
  match parts {
    Nil ↦ Nil Bytes;
    Cons first more ↦
      match more {
        Nil ↦ parts;
        Cons second rest ↦ Cons Bytes (bytes_concat first second) (paired rest)
      }
  }

const block_size : Int = 65536

fn block_of (doublings : Nat) (lines : Bytes) : Bytes =
  match leq_int block_size (bytes_length lines) {
    True ↦ lines;
    False ↦
      match doublings {
        Zero ↦ lines;
        Suc fewer ↦ block_of fewer (bytes_concat lines lines)
      }
  }
```

## Writing

`write_block` is one turn of `repeat_turns` from `Capability.System.IO`. It carries
nothing from one turn to the next. The write that fails ends the loop, and its
reason goes to standard error, after `standard output` and not after `write error`,
as from GNU. A message that cannot be written is dropped, and the exit is the same.

The loop makes at most 2^54 writes. Past that the run would end with
`yes: stopped after 2^54 writes` and exit 1. No real run gets there. A turn took
0.04 seconds of processor time under `ken run`, and a native run made about 730
turns a second, so the bound is over 700,000 years away.

```ken
proc write_on (block : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Turn Unit IOError)
    ExitCode
    (repeat_turns APartial Unit IOError (write_block block) loop_doublings MkUnit)
    (λturn.
      match turn {
        Done cause ↦ complain (bytes_concat b"standard output: " (io_error_text cause));
        Again _ ↦ complain b"stopped after 2^54 writes"
      })

proc write_block
      (block : Bytes) (_none : Unit)
    : HostIO APartial (Turn Unit IOError)
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    (Turn Unit IOError)
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout block))
    (λwritten.
      match written {
        Ok _ ↦ host_pure APartial (Turn Unit IOError) (Again Unit IOError MkUnit);
        Err cause ↦ host_pure APartial (Turn Unit IOError) (Done Unit IOError cause)
      })

proc misuse (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  complain (bytes_concat problem b"\nTry 'yes --help' for more information.")

proc complain (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat b"yes: " (bytes_concat problem b"\n"))))
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))
```

## Exit codes

- **1:** Always. A write to standard output failed, an option was refused, or the
  loop reached its bound. Stderr says which.

A run that is stopped by a signal has no exit code of its own.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Long options** are refused like unknown ones, with exit 1. GNU has `--help` and
  `--version`, takes any start of them, and exits 0. It has words of its own for
  `--help=1` and for `--=1`, also with exit 1.
- **A reader that goes away.** GNU dies of SIGPIPE without a message, as it does in
  `yes | head -n 3`. Ken ignores that signal, so the tool prints
  `yes: standard output: Broken pipe` and exits 1. GNU does the same where the
  signal is ignored.
- **A standard output that is closed, or open only for reading,** takes every
  write, so the tool runs on until it is stopped. GNU prints
  `yes: standard output: Bad file descriptor` and exits 1.
- **Many STRINGs in a native run.** The resource profile that `ken native-build` is
  given fixes the memory for them. When it runs out, the program exits 1 without a
  message. With the profile of this tool's test it took 11,376 STRINGs of two octets,
  and not one more. This one has no row, since it depends on the profile. The
  interpreter has no such limit.

## Time and memory

Measured on a busy machine, with a debug build of `ken`:

- **Memory under `ken run`** does not grow with the turns. The resident size was
  81,128 KiB after 200 turns and after 800.
- **Memory of a native run** grows by one block for each turn, because the host
  keeps a copy of every write until the program ends. The resident size was
  157,736 KiB after 2,000 turns and 404,732 KiB after 5,830, which took ten seconds.
- **A turn under `ken run`** took 0.04 s of processor time and about 0.1 s in all,
  for 64 KiB. With a block of 8 KiB a turn took as long, and wrote an eighth.
- **Before the first write** `ken run` checks the tool, for about 12 s of processor
  time.
- **A native run** wrote 37 MB in its first second. GNU wrote 4.2 GB.

## Authoring findings

- **The native build works.** `ken native-build` took 65 s of processor time. The
  program gives the same lines, messages and exits as the interpreter.
