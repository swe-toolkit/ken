# `groups`: print the groups of users

`groups` prints the names of the groups that this process has. With USERNAME it
prints the groups of other users. It prints what GNU `groups` 9.7 prints with
`LC_ALL=C`.

```sh
ken run examples/groups/groups.ken.md -- [OPTION] [USERNAME]...
```

| Option | Effect |
|---|---|
| `--help`, `--version` | print this tool's text and exit |

```text
$ groups
ann sudo docker
$ groups ann bob
ann : ann sudo docker users
bob : users sudo
```

**`groups` and `groups ann` can differ for the same user.** Without USERNAME the
groups are those that this process has, which were set at login. With USERNAME
they are those that the account database has now.

**USERNAME is a name and never a number.** `groups 0` says that there is no user
`0`, where `id 0` finds root.

## Contents

1. [The program](#the-program)
2. [The process itself](#the-process-itself)
3. [One line for each user](#one-line-for-each-user)
4. [The texts](#the-texts)
5. [Exit codes](#exit-codes)
6. [Divergences from GNU](#divergences-from-gnu)
7. [Authoring findings](#authoring-findings)

## The program

The tool touches no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Process.Exit (host_bind)

import Capability.Process.Options (Ending, first_operand_ends, read_operands)

import Capability.Process.Report (Report, complain, finish, finish_early, no_report, stop)

import Capability.System.Accounts
  (NameOnly,
    Piece,
    Words,
    groups_of_user,
    no_such_user,
    put_line,
    separated,
    this_process,
    user_named)

import Capability.System.Groups (own_groups_first, process_groups)

import Capability.System.Host
  (identity_effective_group, identity_groups, identity_real_group, user_group)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (list_append)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_operands b"groups" help_text version_text (first_operand_ends env) argv {
        Err ending ↦ finish_early NoAccess b"groups" ending;
        Ok operands ↦
          match operands {
            Nil ↦ of_process;
            Cons _ _ ↦ of_users operands no_report
          }
      }
  }
```

A line has the names with a space between them. A group without a name stands
there with its number, and a message says so. The exit code is 1 then.

```ken
fn names_of (groups : List Int) : List Piece =
  list_append Piece (separated b" " NameOnly groups) (Cons Piece (Words b"\n") (Nil Piece))
```

## The process itself

The real group comes first, then the effective one if it differs, and then the
others. No group is lost on the way: `Capability.System.Groups` proves it for the
order, and `separated` keeps every number that it gets.

```ken
proc of_process : HostIO NoAccess ExitCode visits [System, Console] =
  host_bind
    NoAccess
    (Result Bytes ProcessIdentity)
    ExitCode
    (this_process NoAccess)
    (λanswer.
      match answer {
        Err problem ↦ stop NoAccess b"groups" problem;
        Ok identity ↦
          host_bind
            NoAccess
            Report
            ExitCode
            (put_line NoAccess b"groups" (names_of (groups_of_process identity)) no_report)
            (finish NoAccess b"groups")
      })

fn groups_of_process (identity : ProcessIdentity) : List Int =
  own_groups_first
    (identity_real_group identity)
    (identity_effective_group identity)
    (process_groups (identity_effective_group identity) (identity_groups identity))
```

## One line for each user

A user who cannot be found does not stop the others. The line begins with the
name as it was given.

If the groups of a user cannot be read, there is a message and no line, since a
line with some of the groups would look like a whole one.

```ken
proc of_users
      (names : List Bytes) (report : Report)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match names {
    Nil ↦ finish NoAccess b"groups" report;
    Cons name rest ↦
      host_bind NoAccess Report ExitCode (of_user name report) (λlater. of_users rest later)
  }

proc of_user
      (name : Bytes) (report : Report)
    : HostIO NoAccess Report
    visits [System, Console] =
  host_bind
    NoAccess
    (Result Bytes (Option UserAccount))
    Report
    (user_named NoAccess name)
    (λanswer.
      match answer {
        Err problem ↦ complain NoAccess b"groups" problem report;
        Ok found ↦
          match found {
            None ↦ complain NoAccess b"groups" (no_such_user name) report;
            Some user ↦
              host_bind
                NoAccess
                (Result Bytes (List Int))
                Report
                (groups_of_user NoAccess name user)
                (λgroups.
                  match groups {
                    Err problem ↦ complain NoAccess b"groups" problem report;
                    Ok numbers ↦
                      put_line
                        NoAccess
                        b"groups"
                        (line_for name (user_group user) numbers)
                        report
                  })
          }
      })

fn line_for (name : Bytes) (own : Int) (groups : List Int) : List Piece =
  Cons Piece (Words name)
  (Cons Piece (Words b" : ")
  (names_of (own_groups_first own own groups)))
```

## The texts

```ken
const version_text : Bytes = b"groups (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: groups [OPTION] [USERNAME]...\n"
    (Cons Bytes b"Print the names of the groups of this process, or of each USERNAME.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"      --help     print this text\n"
    (Cons Bytes b"      --version  print the tool's name\n"
    (Nil Bytes))))))
```

## Exit codes

- **0:** Everything was printed, or the text of `--help` or `--version`.
- **1:** An option was refused, a user or the name of a group was not found, a
  look-up failed, or standard output could not be written. Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **An account database that fails.** GNU says `no such user` if the look-up of
  a name fails. The tool says `cannot look up user` with the reason. It also
  gives the reason after `cannot find name for group ID`, where GNU leaves it
  out.
- **Groups that cannot be read.** `groups ann` then says `failed to get groups
  for user` and prints no line. GNU prints a line with those groups that the C
  library still knows, often the user's own group alone, and exits with 0.
- **Two users with one number.** The groups are those of the user that was named.
  GNU looks the user up again by number, and that gives the first one with it. It
  also prints the group of that one. So if `root` and `toor` are both user 0, GNU
  lists `root` for `toor`, who need not be in that group.
- **The numbers of the process** come from one call. If the system refuses the
  list of groups, `groups` prints a message and no line. GNU prints a message
  and the process's own group.
- **A message comes before its line.** With a nameless group GNU writes the
  first part of the line, then the message, then the rest. The two streams have
  the same text, so it shows only where both go to one place.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word.
  `ken` ignores that signal, so the tool reports `write error: Broken pipe` and
  exits with 1.
- **A closed standard output** takes the lines, with exit 0. GNU prints `write
  error: Bad file descriptor` and exits with 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 13 s with an optimized
  compiler. The program gives GNU's output, messages and exit code for all 72
  recorded command lines of this tool. The rows of the test itself run it under
  `ken run` only.
- **An arm that no program path reaches can stop the native build.** `put_line`
  had an arm with a look-up of its own for each style, and `groups` never uses
  the style `NumberAndName`. The compiler then refused the tool with `a carried
  Match join has a continuing native predecessor without a result kind`. With one
  look-up, and a pure function for what the styles make of it, the tool builds.
