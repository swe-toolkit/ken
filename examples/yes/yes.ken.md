# `yes`: write a line until the reader goes

`yes [STRING]...` writes what GNU `yes` 9.7 writes with `LC_ALL=C`: the
STRINGs with one space between them and a newline, or `y` and a newline if there is
no STRING. It writes this line again and again until a write fails.

```sh
ken run examples/yes/yes.ken.md -- [STRING]...
ken run examples/yes/yes.ken.md -- OPTION
```

A run has no end of its own. It ends when the reader goes, as in `yes | head -n 3`,
when a file or a device is full, or when somebody stops it. The tool works in the
interpreter and as a native program.

`--help` and `--version` are the only options. They print this tool's text and exit.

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

The program declares `program capabilities FS ReadOnly`, as the other coreutils
examples do, and never uses the filesystem. `RootExecution Allow` lets root run
it. All that it will write is known before the first write.

```ken
program capabilities FS ReadOnly, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Options (Ending, first_operand_ends, read_operands)

import Capability.Process.Report (finish_early, stop)

import Capability.System.ErrorText (io_error_text)

import Capability.System.IO (Again, Done, Turn, loop_doublings, repeat_turns)

import Data.Binary.BytesJoin (bytes_join)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_operands b"yes" help_text version_text (first_operand_ends env) argv {
        Err ending ↦ finish_early ReadOnly b"yes" ending;
        Ok strings ↦ write_on (block_of loop_doublings (line_of strings))
      }
  }
```

## Arguments

`read_operands` of `Capability.Process.Options` reads the arguments, as for every
tool that has no options of its own. An option may stand after a STRING, so
`yes a --help` prints the help. `--` ends the options and is not a STRING itself:
`yes a -- b` writes `a b`. Every argument after it is a STRING, a second `--` too. A
lone `-` and an empty argument are STRINGs.

Any other argument that starts with `-` is refused with GNU's message, and nothing is
written. The first one that is refused is named. If `POSIXLY_CORRECT` is in the
environment, even empty, the first STRING ends the options, so `yes a -n` writes
`a -n`.

```ken
const version_text : Bytes = b"yes (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: yes [STRING]...\n"
    (Cons Bytes b"   or: yes OPTION\n"
    (Cons Bytes b"Write a line with the STRINGs, or y, again and again until a write fails.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"      --help     print this text\n"
    (Cons Bytes b"      --version  print the tool's name\n"
    (Nil Bytes)))))))
```

## The line and the block

The STRINGs are octets and are written as they are, a newline inside one too.

A turn of the loop costs about the same whatever it writes. So the line is doubled
until it has at least 64 KiB, which is what a pipe holds on Linux, and each turn
writes that block. A line that is longer is a block by itself. A line has at least
one octet, so 16 doublings are always enough. `loop_doublings`, which is 54, is only
a bound for them.

```ken
fn line_of (strings : List Bytes) : Bytes =
  match strings {
    Nil ↦ b"y\n";
    Cons first rest ↦ bytes_concat (bytes_join (Cons Bytes first (spaced rest))) b"\n"
  }

fn spaced (strings : List Bytes) : List Bytes =
  match strings {
    Nil ↦ Nil Bytes;
    Cons next more ↦ Cons Bytes (bytes_concat b" " next) (spaced more)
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

`write_block` is one turn of `repeat_turns` from `Capability.System.IO`. It
carries nothing from one turn to the next. The write that fails ends the loop,
and its reason goes to standard error, after `standard output` and not after
`write error`, as from GNU. That is why the loop does not write with
`Capability.Process.Report`, which has GNU's usual words, and says nothing if
the reader has gone. A message that cannot be written is dropped, and the exit
is the same.

The loop makes at most 2^54 writes. Past that the run would end with
`yes: stopped after 2^54 writes` and exit 1. No real run gets there. A turn took
0.04 seconds of processor time under `ken run`, and a native run made about 730
turns a second, so the bound is over 700,000 years away.

```ken
proc write_on (block : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Turn Unit IOError)
    ExitCode
    (repeat_turns ReadOnly Unit IOError (write_block block) loop_doublings MkUnit)
    (λturn.
      match turn {
        Done cause ↦
          stop ReadOnly b"yes" (bytes_concat b"standard output: " (io_error_text cause));
        Again _ ↦ stop ReadOnly b"yes" b"stopped after 2^54 writes"
      })

proc write_block
      (block : Bytes) (_none : Unit)
    : HostIO ReadOnly (Turn Unit IOError)
    visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    (Turn Unit IOError)
    (host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout block))
    (λwritten.
      match written {
        Ok _ ↦ host_pure ReadOnly (Turn Unit IOError) (Again Unit IOError MkUnit);
        Err cause ↦ host_pure ReadOnly (Turn Unit IOError) (Done Unit IOError cause)
      })
```

## Exit codes

- **0:** The text of `--help` or `--version` was printed.
- **1:** A write to standard output failed, an option was refused, or the loop
  reached its bound. Stderr says which.

A run that is stopped by a signal has no exit code of its own.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **`--help` and `--version`** print this tool's own text.
- **A reader that goes away.** GNU dies of SIGPIPE without a message, as it does in
  `yes | head -n 3`. Ken ignores that signal, so the tool prints
  `yes: standard output: Broken pipe` and exits 1. GNU does the same where the
  signal is ignored.
- **A standard output that is closed, or open only for reading,** takes every
  write, so the tool runs on until it is stopped. GNU prints
  `yes: standard output: Bad file descriptor` and exits 1.
- **Many STRINGs in a native run.** The resource profile that `ken native-build` is
  given fixes the memory for them. When it runs out, the program names the limit on
  standard error and ends by SIGABRT. With the profile of this tool's test it took
  12,544 STRINGs of two octets, and not one more. This one has no row, since it
  depends on the profile. The interpreter has no such limit.

## Time and memory

Measured on a busy machine, with a debug build of `ken`:

- **Memory** does not grow with the turns. Under `ken run` the resident size was
  81,128 KiB after 200 turns and after 800. In a native run it was 28,812 KiB after
  200 turns and after 6,513, which took ten seconds.
- **A turn under `ken run`** took 0.04 s of processor time and about 0.1 s in all,
  for 64 KiB. With a block of 8 KiB a turn took as long, and wrote an eighth.
- **Before the first write** `ken run` checks the tool, for about 12 s of processor
  time.
- **A native run** wrote 37 MB in its first second. GNU wrote 4.2 GB.

## Authoring findings

- **The native build works.** `ken native-build` took 4 s of processor time with an
  optimized compiler. The program gives the same lines, messages and exits as the
  interpreter, and as GNU on 400 generated command lines.
