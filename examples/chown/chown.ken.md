# `chown`: give files to another owner

`chown` gives each FILE another owner, another group, or both, as GNU `chown`
9.7 does with `LC_ALL=C`. With `-R` it does so for folders and all that is in
them. Run it from the folder that the names begin in:

```sh
ken run examples/chown/chown.ken.md -- [OPTION]... [OWNER][:[GROUP]] FILE...
ken run examples/chown/chown.ken.md -- [OPTION]... --reference=RFILE FILE...
```

| Word | Owner | Group |
|---|---|---|
| `ann` | `ann` | stays |
| `ann:staff` | `ann` | `staff` |
| `:staff` | stays | `staff` |
| `ann:` | `ann` | the login group of `ann` |
| `:`, or `''` | stays | stays |

A name counts before a number, and `+1003` is always the number.

**Who may do it.** The owner of a file can give it to another group that the
owner is in. Linux lets only root and a process with the right `CAP_CHOWN` give it
to another user, or to any group.

| Option | Effect |
|---|---|
| `-R`, `--recursive` | change folders with all that is in them |
| `-P` | with `-R`, follow no link; this is the default |
| `-H` | with `-R`, follow a FILE that is a link to a folder |
| `-L` | with `-R`, follow every link to a folder |
| `-h`, `--no-dereference` | change a link itself, not what it leads to |
| `--dereference` | change what a link leads to; the default without `-R` |
| `-v`, `--verbose` | print a line for each file |
| `-c`, `--changes` | print a line for each file that changes |
| `-f`, `--silent`, `--quiet` | leave out most messages |
| `--from=OWNER:GROUP` | change only files that belong to these, or to one of them |
| `--reference=RFILE` | take the owner and the group of RFILE |
| `--preserve-root` | with `-R`, refuse to change all of `/` |
| `--no-preserve-root` | do not refuse it; this is the default |
| `--help`, `--version` | print a text about the tool |

Several `--from` add up. Where links are followed, the owner is compared once
more right before the change, since a long walk may have seen the file some time
ago.

**A change is asked for even if nothing is new.** Linux then takes the set-user
bit from a program, and the set-group bit if the group may run it. `chown` does
the same as GNU's here, and does not put the bits back.

## Contents

1. [The program](#the-program)
2. [Exit codes](#exit-codes)
3. [What another process can change](#what-another-process-can-change)
4. [Divergences from GNU](#divergences-from-gnu)
5. [Authoring findings](#authoring-findings)

## The program

[`Capability.Filesystem.OwnerChange`](../../catalog/packages/Capability/Filesystem/OwnerChange.ken.md)
has all that `chown` and `chgrp` share: the options, the change and the lines of
`-v`.
[`Capability.System.OwnerWords`](../../catalog/packages/Capability/System/OwnerWords.ken.md)
reads the words for an owner, and
[`Capability.Filesystem.TreeWalk`](../../catalog/packages/Capability/Filesystem/TreeWalk.ken.md)
goes through a tree, the contents of a folder before the folder. This page says
that the first operand is an owner, with a group or without, and has the help.

`FollowWithinScope` lets the host follow a link that stays in the working
folder, and `RootExecution Allow` lets root run the tool.

```ken
program capabilities FS AFull FollowWithinScope, RootExecution Allow

import Capability.Filesystem.OwnerChange (OwnerWord, MkTool, change_owners)

import Data.Binary.BytesJoin (bytes_join)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, System, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      change_owners AFull cap (MkTool b"chown" help_text OwnerWord) input
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: chown [OPTION]... [OWNER][:[GROUP]] FILE...\n"
    (Cons Bytes b"       chown [OPTION]... --reference=RFILE FILE...\n"
    (Cons
      Bytes
      b"Give each FILE to OWNER and GROUP, or to those that RFILE has. What is missing\n"
    (Cons Bytes b"stays as it is. OWNER: stands for OWNER and the login group of OWNER.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -R, --recursive         change folders with all that is in them\n"
    (Cons Bytes b"  -P                      with -R, follow no link (the default)\n"
    (Cons Bytes b"  -H                      with -R, follow a FILE that is a link to a folder\n"
    (Cons Bytes b"  -L                      with -R, follow every link to a folder\n"
    (Cons Bytes b"  -h, --no-dereference    change a link itself, not what it leads to\n"
    (Cons
      Bytes
      b"      --dereference       change what a link leads to (the default without -R)\n"
    (Cons Bytes b"  -v, --verbose           print a line for each file\n"
    (Cons Bytes b"  -c, --changes           print a line for each file that changes\n"
    (Cons Bytes b"  -f, --silent, --quiet   leave out most messages\n"
    (Cons
      Bytes
      b"      --from=OWNER:GROUP  change only files that belong to these, or to one of\n"
    (Cons Bytes b"                          them if the other is missing\n"
    (Cons Bytes b"      --reference=RFILE   take the owner and the group of RFILE\n"
    (Cons Bytes b"      --preserve-root     with -R, refuse to change all of /\n"
    (Cons Bytes b"      --no-preserve-root  do not refuse it (the default)\n"
    (Cons Bytes b"      --help              print this text\n"
    (Cons Bytes b"      --version           print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"Names count before numbers. A + in front, as in +1000, makes it a number.\n"
    (Nil Bytes))))))))))))))))))))))))
```

## Exit codes

- **0:** The host carried out every change that was asked for. A file that
  `--from` leaves out is no failure, and neither is a folder that `-L` would
  enter a second time from within.
- **1:** A file could not be found, read or changed, and stderr says so unless
  `-f` was given. The other files were still changed. Or an option, OWNER or
  RFILE was refused, or there was no FILE, and nothing was changed. Or a line
  could not be written to stdout.

## What another process can change

With `-R` the tool opens the folder that an operand names, and goes on from
there. It follows no link on the way to an entry. Somebody else who can write to
a folder of the tree can still move entries in it and out of it while the tool
works. But a link in the place of a folder leads nowhere: the names below it are
refused with `Capability denied`, and the exit code is 1. An entry that becomes a
link itself is changed as a link, or not at all.

**Two kinds of links are followed, and these can be led anywhere** in the working
folder:

- **With `-L` every link is followed**, so each name goes from the working folder,
  through whatever is there then. If `ann` can write to a folder in `home`, then
  `ann` can lead a `chown -RL` of root to any other file below the working folder,
  and no message tells. So do not use `-RL` as root on a tree in which somebody
  else can write, above all not with `/` as the working folder.
- **With `-H` and without `-h`** the target of a link in the tree gets the owner,
  as with GNU. Whoever can write to the tree can make such a link.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row unless it
says otherwise.

- **Only paths under the working folder.** An absolute operand, one that goes
  through `..`, and a link that leads out of the folder fail with `Capability
  denied`. So `/` itself is no operand, and `--preserve-root` matters only if
  `/` is the working folder. Then `.` is refused as by GNU. No test names an
  absolute path, so that part has no row.
- **A tree in which somebody else can write.** With `-RL` the tool [can be led to
  other files](#what-another-process-can-change) of the working folder, without a
  message. GNU goes on from open folders and is not led away.
- **A folder that somebody replaces by a link** during `-R`. The tool refuses the
  names below it: `changing ownership of 'd/s/f': Capability denied`, with exit 1. GNU
  has the folder open and goes on in it.
- **`-v` and a link that leads nowhere.** GNU prints a number from memory that
  nothing was written to: `failed to change group of 'n' from 3921206832 to
  staff`. The tool leaves out `from` and the number.
- **`--help` and `--version`** print this tool's own text.
- **Entries that are looked at late.** GNU takes the kind of an entry from its
  folder where it can. The tool looks at each entry. The answers are the same,
  and only somebody who counts the system calls sees it, so there is no row.
- **The order of a large folder.** The entries of a folder come in the order of
  the file system, as with `examples/chmod`. From 10,001 entries on GNU can take
  another one. Only the order of the lines depends on it. There is no row, since
  it would take too long.
- **A pipe whose reader has gone.** Both change everything. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool reports `write
  error: Broken pipe` and exits with 1.
- **A closed standard output** takes every line, with exit 0. GNU prints `write
  error: Bad file descriptor` and exits with 1.

## Authoring findings

- **The two tools are one package and two short pages.** They differ in the
  reading of the first operand, and in that `chown ann:` needs the login group.
- **The walk is a procedure with a function as its parameter.** The language
  allows it as it stands: the effects of the function come to those of the
  caller. The walks of the older tools stay as they are. That of `chmod` could
  not be replaced by this one, since it changes a folder before its contents.
- **There is no operation that changes an owner only if it is a certain one,**
  and Linux has none either. So `--from` compares first and changes then, as GNU
  does.
