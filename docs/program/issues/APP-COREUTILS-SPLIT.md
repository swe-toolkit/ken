---
id: APP-COREUTILS-SPLIT
title: "Add split: cut a file or standard input into pieces by lines or by bytes, into numbered files or, with --filter, into one command per piece. First tool that feeds a child through a pipe piece by piece"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-SYSTEM-IO-ERROR-TEXT, APP-COREUTILS-ENV]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 6, process slot. Steward measured GNU split 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# split

## Objective

A new literate tool, `examples/split/split.ken.md`, that cuts its input into
pieces as GNU `split -l` and `split -b` do. Each piece goes to a file, or to
the standard input of its own command under `--filter`.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**Packages.** `Capability.Process.Child` runs the command: `spawn_plan`,
`with_environment`, `with_stdin ChildPipe`, `take_stdin`, `write_pipe`,
`close_pipe_write`, `wait_child`. `OperandQuote` or `ShellEscape` quotes an
operand in an error, and `Capability.System.ErrorText` gives the reason.
`Capability.Process.Signal` holds the signal names. No new host operation is
needed.

**Command line.** `split [OPTION]... [FILE [PREFIX]]`. FILE defaults to
standard input, as does `-`. PREFIX defaults to `x`.

| option | meaning |
|---|---|
| `-l N`, `--lines=N` | N lines a piece; the default is 1000 |
| `-b SIZE`, `--bytes=SIZE` | SIZE bytes a piece |
| `-a N`, `--suffix-length=N` | suffixes of exactly N; `0` means the default |
| `-d` | digits instead of letters, from 0 |
| `--additional-suffix=S` | S after each name |
| `--filter=COMMAND` | a command per piece, with the name in `FILE` |

SIZE is a decimal number, then nothing, `b` (512), a letter of `KMGTPE`
(powers of 1024, also written `KiB`), or `KB`, `MB` and so on (powers of
1000). A unit alone means one of it, and `010` is ten.

**Pieces**, from the nine bytes `a\nb\nc\nd\ne`:

| command | files |
|---|---|
| `split -l 2` | `xaa` `a\nb\n`, `xab` `c\nd\n`, `xac` `e` |
| `split -b 3 -d` | `x00` `a\nb`, `x01` `\nc\n`, `x02` `d\ne` |
| `split -b 1 -a 1 --additional-suffix=.t - p` | `pa.t` to `pi.t` |
| empty input | no file, exit 0 |

**Names.** Without `-a`, the names grow so that they still sort in order:
`xaa` to `xyz`, then `xzaaa`; with `-d`, `x00` to `x89`, then `x9000`. With
`-a 1`, the 27th piece prints `split: output file suffixes exhausted` and
exits 1; the first 26 files stay.

**Filter.** The tool runs `$SHELL -c COMMAND`, or `/bin/sh` when `SHELL` is
unset, with the tool's environment and `FILE` set to the piece's name. One
command runs at a time and shares the tool's standard output.

| command, input as above, `-l 2` | result |
|---|---|
| `--filter='cat >$FILE.z'` | `xaa.z`, `xab.z`, `xac.z` |
| `--filter='echo $FILE; cat'` | `xaa\na\nb\nxab\nc\nd\nxac\ne`, exit 0 |
| `--filter='exit 3'` | `split: with FILE=xaa, exit 3 from command: exit 3`, exit 3, no second piece |
| `--filter='kill -TERM $$'` | `split: with FILE=xaa, signal TERM from command: kill -TERM $$`, exit 143 |
| `--filter='head -c1'`, 300000 lines, `-l 100000` | the first byte of each piece, exit 0 |

The last row is a command that stops reading early: `BrokenPipe` from
`write_pipe` ends that piece without an error, and its unread rest is skipped.

**Errors**, each `split: ` and exit 1; the starred ones add GNU's `Try` line:

| cause | text |
|---|---|
| `-l 0`, `-l x`, `-l 1k` | `invalid number of lines: '0'` |
| `-b 0`, `-b 1x`, `-b -3`, `-b ''` | `invalid number of bytes: '1x'` |
| `-a x` | `invalid suffix length: 'x'` |
| two of `-l` and `-b`, also `-l 2 -l 3` (*) | `cannot split in more than one way` |
| `--additional-suffix=a/b` (*) | `invalid suffix 'a/b', contains directory separator` |
| a third operand (*) | `extra operand 'extra'` |
| `-q`, `--bogus`, `-l` alone (*) | `invalid option -- 'q'`, `unrecognized option '--bogus'`, `option requires an argument -- 'l'` |
| a missing FILE | `cannot open 'nofile' for reading: No such file or directory` |
| FILE is a directory | `.: Is a directory` |
| a name that cannot be created | `nodir/xaa: No such file or directory`, `xab: Is a directory`; earlier files stay |
| a name that is FILE itself | `'xaa' would overwrite input; aborting`, and FILE is unchanged |

**Divergences to state**, each with its own row:

- `-n`, `-C`, `-e`, `-t`, `-u`, `-x`, `--verbose`, `-NUMBER` and a start value
  for the digits are refused by name, exit 1, before any output.
- A shell that cannot be started is one error naming the shell. GNU prints two
  lines, the second from its child.
- A count above a limit the tool names is refused, exit 1. Compare it before
  any `Nat` is made from it.
- Paths stay inside the working directory, as in the other file tools.

If a fixed input is false on the landed base, stop and report the mismatch;
do not build around it.

## Acceptance

- **AC-1.** Every row above matches GNU's files, stdout, stderr and exit in
  `ken run`. Expected bytes are recorded constants; no test runs `split`.
- **AC-2.** The input is streamed. A one-line input of 1 MiB under `-b 64K`,
  and a 300000-line input under `-l 100000`, run without holding a whole piece
  in memory; the literate file says how much it holds.
- **AC-3.** A `FILE` already in the tool's environment is replaced, not
  doubled. A command that writes more than a pipe holds before it reads, such
  as `--filter='seq 100000; cat'`, finishes.
- **AC-4.** One native build is tried with `-l 2`. If it builds, its output is
  a row. If it is refused, the literate file records the diagnostic, and the
  refusal does not block this package.
- **AC-5.** Mutations, each red on a named row and green on restore: grow the
  names at `xzz` instead of after `xyz`; treat `BrokenPipe` as an error; go on
  after a command fails. The new test has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop

- A row needs a new host operation or a change to a package.

Checks: 4 fired: the child exports were read in
`catalog/packages/Capability/Process/Child.ken.md`, and `BrokenPipe` on a
closed pipe is in `spec/30-surface/38-ffi-io.md`. 8 fired: growing and fixed
names agree up to `xyz`, the 650th piece, so the row goes past it.
