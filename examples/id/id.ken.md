# `id`: print the numbers and names of users and groups

`id` says as which user a program runs, and which groups that user has. With
USER it says this of other users. It prints what GNU `id` 9.7 prints with
`LC_ALL=C`.

```sh
ken run examples/id/id.ken.md -- [OPTION]... [USER]...
```

| Option | Effect |
|---|---|
| `-u`, `--user` | print only the number of the user |
| `-g`, `--group` | print only the number of the user's own group |
| `-G`, `--groups` | print only the numbers of all groups |
| `-n`, `--name` | with `-u`, `-g` or `-G`: print names, not numbers |
| `-r`, `--real` | with `-u` or `-g`: the real number, not the effective one; no change to `-G` |
| `-z`, `--zero` | with `-u`, `-g` or `-G`: end each entry with a zero octet |
| `-a` | nothing; other systems have it |
| `-Z`, `--context` | refused, since it is for SELinux only |
| `--help`, `--version` | print this tool's text and exit |

USER is a name or a number. Without an option the line has everything:

```text
uid=1000(ann) gid=1000(ann) groups=1000(ann),27(sudo)
```

A process has two users. The real one started it, and the effective one gives it
its rights. They differ in a program that runs with the rights of its owner.
Then the line has `euid=` too, and `egid=` if the two groups differ.

**`id` and `id ann` can differ for the same user.** Without USER the groups are
those that this process has, which were set at login. With USER they are those
that the account database has now.

## Contents

1. [The program](#the-program)
2. [The line](#the-line)
3. [Finding a user](#finding-a-user)
4. [Options](#options)
5. [Long options](#long-options)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU](#divergences-from-gnu)
8. [Authoring findings](#authoring-findings)

## The program

The options give a `Manner`, which needs no host. Then the tool asks for the
process or for one user after the other, and writes a line for each.

What `id` shares with `whoami` and `groups` comes from the catalog: the reading
of the options, the messages and the exit code, the look-ups of accounts, and
the rule for the groups of a process.

It touches no file, so it declares no right to any. Nothing it does is dangerous
as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Argument,
    Ending,
    Letter,
    Long,
    LongName,
    MkLongName,
    Operand,
    OwnText,
    Refusal,
    first_operand_ends,
    invalid_letter,
    misuse,
    read_arguments)

import Capability.Process.Report (Report, complain, finish, finish_early, no_report, stop)

import Capability.System.Accounts
  (Account,
    AccountKind,
    NameOnly,
    NumberAndName,
    NumberOnly,
    OfGroup,
    OfUser,
    Piece,
    Style,
    Words,
    groups_of_user,
    no_such_user,
    put_line,
    separated,
    this_process,
    user_named,
    user_or_problem)

import Capability.System.Groups (own_groups_first, process_groups)

import Capability.System.Host
  (identity_effective_group,
    identity_effective_user,
    identity_groups,
    identity_real_group,
    identity_real_user,
    user_by_number,
    user_group,
    user_number)

import Core.Classes.LawfulClasses (bool_and, bool_or)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (list_append, reverse)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_arguments LongKind Settings b"id" long_names
        (first_operand_ends env)
        settings_after no_settings argv {
        Err ending ↦ finish_early NoAccess b"id" ending;
        Ok settings ↦
          match plan_of settings {
            Err ending ↦ finish_early NoAccess b"id" ending;
            Ok plan ↦
              match plan {
                MkPlan manner users ↦
                  match users {
                    Nil ↦ of_process manner;
                    Cons _ _ ↦ of_users manner users no_report
                  }
              }
          }
      }
  }
```

## The line

A line is a list of pieces: fixed texts and accounts. This part is pure. It says
which numbers stand where, and whether a name belongs to them. `put_line` of
`Capability.System.Accounts` reads the list. It looks up a name only for an
account that needs one, so `id -u` asks for no name at all.

**A number without a name is not always an error.** In the full line it stands
alone. With `-n` the tool says that it finds no name, prints the number, and
exits with 1.

**No group is lost, and none is added.** `-G` begins with the real group and the
effective one, and leaves these two out of the rest. `Capability.System.Groups`
proves that a number is in the list exactly if it is the process's own group or
in the list of the system. Someone who reads the line to learn what a process may
do can rely on that. A number that comes twice, but not in a row, is printed
twice, as GNU does.

```ken
data Choice = Everything | User | OwnGroup | Groups

-- What to print, whether as names, whether the real numbers, whether zeros end the
-- entries, and whether there is more than one USER.
data Manner = MkManner Choice Bool Bool Bool Bool

-- The real and the effective user, the real and the effective group, and all groups in
-- the order in which they are printed.
data Subject = MkSubject Int Int Int Int (List Int)

fn line_of (manner : Manner) (subject : Subject) : List Piece =
  match manner {
    MkManner choice names real zero several ↦
      match subject {
        MkSubject real_user user real_group group groups ↦
          match choice {
            Everything ↦ full_line subject;
            User ↦ one_entry OfUser names zero (chosen_number real real_user user);
            OwnGroup ↦ one_entry OfGroup names zero (chosen_number real real_group group);
            Groups ↦
              list_append
                Piece
                (separated
                  (match zero {
                    True ↦ b"\x00";
                    False ↦ b" "
                  })
                  (style_of names)
                  (own_groups_first real_group group groups))
                (Cons
                  Piece
                  (Words
                    (match bool_and zero several {
                      True ↦ b"\x00\x00";
                      False ↦ ending_of zero
                    }))
                  (Nil Piece))
          }
      }
  }

fn chosen_number (real : Bool) (real_number : Int) (effective_number : Int) : Int =
  match real {
    True ↦ real_number;
    False ↦ effective_number
  }

fn one_entry (kind : AccountKind) (names : Bool) (zero : Bool) (number : Int) : List Piece =
  Cons Piece (Account kind (style_of names) number)
  (Cons Piece (Words (ending_of zero))
  (Nil Piece))

fn style_of (names : Bool) : Style =
  match names {
    True ↦ NameOnly;
    False ↦ NumberOnly
  }

fn ending_of (zero : Bool) : Bytes =
  match zero {
    True ↦ b"\x00";
    False ↦ b"\n"
  }

fn full_line (subject : Subject) : List Piece =
  match subject {
    MkSubject real_user user real_group group groups ↦
      Cons Piece (Words b"uid=")
      (Cons Piece (Account OfUser NumberAndName real_user)
      (Cons Piece (Words b" gid=")
      (Cons Piece (Account OfGroup NumberAndName real_group)
      (unless_same
        b" euid="
        OfUser
        real_user
        user
        (unless_same
          b" egid="
          OfGroup
          real_group
          group
          (Cons
            Piece
            (Words b" groups=")
            (list_append
              Piece
              (separated b"," NumberAndName groups)
              (Cons Piece (Words b"\n") (Nil Piece)))))))))
  }

fn unless_same
      (before : Bytes) (kind : AccountKind) (real : Int) (effective : Int) (rest : List Piece)
    : List Piece =
  match eq_int effective real {
    True ↦ rest;
    False ↦ Cons Piece (Words before) (Cons Piece (Account kind NumberAndName effective) rest)
  }
```

## Finding a user

USER is tried as a name first, also if it is made of digits, for a system can
have a user named `2007`. If no user has the name, it is read as a number. A `+`
at the start skips the names: `+2007` is the user with this number.

A number has decimal digits only. White space may stand before it, and a `+`.
The greatest number of 32 bits stands for no user, as in GNU and in the kernel.

```ken
data Written = NoNumber | TooLong | Number Int

fn number_in (octets : List UInt8) : Written =
  match octets {
    Nil ↦ NoNumber;
    Cons first rest ↦
      match is_space first {
        True ↦ number_in rest;
        False ↦
          match first {
            43 ↦ digits_in rest;
            _ ↦ digits_in octets
          }
      }
  }

-- Space, tab, newline and the three after it.
fn is_space (octet : UInt8) : Bool =
  bool_or
    (eq_int (uint8_to_int octet) 32)
    (bool_and (leq_int 9 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 13))

fn digits_in (octets : List UInt8) : Written =
  match octets {
    Nil ↦ NoNumber;
    Cons first _ ↦
      match is_digit first {
        True ↦ digits_after 0 octets;
        False ↦ NoNumber
      }
  }

-- GNU has a word of its own for a number beyond 64 bits, whatever stands behind it.
fn digits_after (number : Int) (octets : List UInt8) : Written =
  match leq_int 18446744073709551616 number {
    True ↦ TooLong;
    False ↦
      match octets {
        Nil ↦
          match leq_int number 4294967294 {
            True ↦ Number number;
            False ↦ NoNumber
          };
        Cons first rest ↦
          match is_digit first {
            False ↦ NoNumber;
            True ↦
              digits_after (add_int (mul_int number 10) (sub_int (uint8_to_int first) 48)) rest
          }
      }
  }

fn is_digit (octet : UInt8) : Bool =
  bool_and (leq_int 48 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 57)
```

**A look-up that fails is not a missing user.** The host tells the two apart,
and so does the tool: it says `no such user` only if the account database has
answered that there is none.

```ken
data Found = FoundUser UserAccount | NotFound Bytes

proc find_user (operand : Bytes) : HostIO NoAccess Found visits [System] =
  match bytes_to_list operand {
    Nil ↦
      host_pure
        NoAccess
        Found
        (NotFound (bytes_concat (no_such_user operand) b": No such file or directory"));
    Cons first _ ↦
      match first {
        43 ↦ find_by_number operand;
        _ ↦
          host_bind
            NoAccess
            (Result Bytes (Option UserAccount))
            Found
            (user_named NoAccess operand)
            (λanswer.
              match answer {
                Err problem ↦ host_pure NoAccess Found (NotFound problem);
                Ok found ↦
                  match found {
                    Some user ↦ host_pure NoAccess Found (FoundUser user);
                    None ↦ find_by_number operand
                  }
              })
      }
  }

proc find_by_number (operand : Bytes) : HostIO NoAccess Found visits [System] =
  match number_in (bytes_to_list operand) {
    NoNumber ↦ host_pure NoAccess Found (NotFound (no_such_user operand));
    TooLong ↦
      host_pure
        NoAccess
        Found
        (NotFound (bytes_concat (no_such_user operand) b": Numerical result out of range"));
    Number number ↦
      host_bind
        NoAccess
        (Result IOError (Option UserAccount))
        Found
        (user_by_number NoAccess number)
        (λanswer.
          host_pure
            NoAccess
            Found
            (match user_or_problem operand answer {
              Err problem ↦ NotFound problem;
              Ok found ↦
                match found {
                  Some user ↦ FoundUser user;
                  None ↦ NotFound (no_such_user operand)
                }
            }))
  }
```

### One line for each user

The groups of a user are asked for only if they are to be printed. If they
cannot be read, the user gets a message and no line, since a line with some of
the groups would look like a whole one.

A user who cannot be found does not stop the others.

```ken
proc of_users
      (manner : Manner) (operands : List Bytes) (report : Report)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match operands {
    Nil ↦ finish NoAccess b"id" report;
    Cons operand rest ↦
      host_bind
        NoAccess
        Report
        ExitCode
        (of_user manner operand report)
        (λlater. of_users manner rest later)
  }

proc of_user
      (manner : Manner) (operand : Bytes) (report : Report)
    : HostIO NoAccess Report
    visits [System, Console] =
  host_bind
    NoAccess
    Found
    Report
    (find_user operand)
    (λfound.
      match found {
        NotFound problem ↦ complain NoAccess b"id" problem report;
        FoundUser user ↦
          match needs_groups manner {
            False ↦ put_line NoAccess b"id" (line_of manner (subject_of user (Nil Int))) report;
            True ↦
              host_bind
                NoAccess
                (Result Bytes (List Int))
                Report
                (groups_of_user NoAccess operand user)
                (λanswer.
                  match answer {
                    Err problem ↦ complain NoAccess b"id" problem report;
                    Ok groups ↦
                      put_line NoAccess b"id" (line_of manner (subject_of user groups)) report
                  })
          }
      })

fn needs_groups (manner : Manner) : Bool =
  match manner {
    MkManner choice _ _ _ _ ↦
      match choice {
        Everything ↦ True;
        Groups ↦ True;
        User ↦ False;
        OwnGroup ↦ False
      }
  }

fn subject_of (user : UserAccount) (groups : List Int) : Subject =
  MkSubject (user_number user) (user_number user) (user_group user) (user_group user) groups
```

### The process itself

One call gives all numbers of the process.

```ken
proc of_process (manner : Manner) : HostIO NoAccess ExitCode visits [System, Console] =
  host_bind
    NoAccess
    (Result Bytes ProcessIdentity)
    ExitCode
    (this_process NoAccess)
    (λanswer.
      match answer {
        Err problem ↦ stop NoAccess b"id" problem;
        Ok identity ↦
          host_bind
            NoAccess
            Report
            ExitCode
            (put_line NoAccess b"id" (line_of manner (subject_of_process identity)) no_report)
            (finish NoAccess b"id")
      })

fn subject_of_process (identity : ProcessIdentity) : Subject =
  MkSubject
    (identity_real_user identity)
    (identity_effective_user identity)
    (identity_real_group identity)
    (identity_effective_group identity)
    (process_groups (identity_effective_group identity) (identity_groups identity))
```

## Options

Letters may share an argument, as in `-un`, and options may come after USER.
After `--` no argument is an option. If `POSIXLY_CORRECT` is set, even to
nothing, the first USER ends them too. A lone `-` is a USER.

The arguments are read in order. The first `--help`, `--version`, `-Z` or
refused option ends the run.

```ken
-- Of `-u`, `-g` and `-G`: none, one, or two that differ.
data Chosen = NoChoice | One Choice | TooMany

data Switch = Names | Real | Zeros | Nothing

-- What to print, whether names, whether real numbers, whether zeros, and the operands,
-- newest first.
data Settings = MkSettings Chosen Bool Bool Bool (List Bytes)

const no_settings : Settings = MkSettings NoChoice False False False (Nil Bytes)

data Plan = MkPlan Manner (List Bytes)

fn plan_of (settings : Settings) : Result Ending Plan =
  match settings {
    MkSettings chosen names real zeros operands ↦
      match chosen {
        TooMany ↦ Err Ending Plan (Refusal b"cannot print \"only\" of more than one choice");
        One choice ↦
          Ok
            Ending
            Plan
            (MkPlan
              (MkManner choice names real zeros (is_several operands))
              (reverse Bytes operands));
        NoChoice ↦
          match bool_or names real {
            True ↦
              Err
                Ending
                Plan
                (Refusal b"printing only names or real IDs requires -u, -g, or -G");
            False ↦
              match zeros {
                True ↦
                  Err Ending Plan (Refusal b"option --zero not permitted in default format");
                False ↦
                  Ok
                    Ending
                    Plan
                    (MkPlan
                      (MkManner Everything False False False (is_several operands))
                      (reverse Bytes operands))
              }
          }
      }
  }

fn is_several (operands : List Bytes) : Bool =
  match operands {
    Nil ↦ False;
    Cons _ rest ↦
      match rest {
        Nil ↦ False;
        Cons _ _ ↦ True
      }
  }

fn with_choice (choice : Choice) (seen : Settings) : Settings =
  match seen {
    MkSettings chosen names real zeros operands ↦
      MkSettings (and_choice choice chosen) names real zeros operands
  }

fn and_choice (choice : Choice) (chosen : Chosen) : Chosen =
  match chosen {
    NoChoice ↦ One choice;
    TooMany ↦ TooMany;
    One earlier ↦
      match eq_int (choice_number choice) (choice_number earlier) {
        True ↦ chosen;
        False ↦ TooMany
      }
  }

fn choice_number (choice : Choice) : Int =
  match choice {
    Everything ↦ 0;
    User ↦ 1;
    OwnGroup ↦ 2;
    Groups ↦ 3
  }

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings chosen names real zeros operands ↦
      match switch {
        Names ↦ MkSettings chosen True real zeros operands;
        Real ↦ MkSettings chosen names True zeros operands;
        Zeros ↦ MkSettings chosen names real True operands;
        Nothing ↦ seen
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings chosen names real zeros operands ↦
      MkSettings chosen names real zeros (Cons Bytes operand operands)
  }

fn settings_after (seen : Settings) (argument : Argument LongKind) : Result Ending Settings =
  match argument {
    Operand operand ↦ Ok Ending Settings (with_operand seen operand);
    Letter letter ↦ read_letter seen letter;
    Long kind ↦
      match kind {
        LongChoice choice ↦ Ok Ending Settings (with_choice choice seen);
        LongSwitch switch ↦ Ok Ending Settings (with_switch switch seen);
        LongEnd ending ↦ Err Ending Settings ending
      }
  }

fn read_letter (seen : Settings) (letter : UInt8) : Result Ending Settings =
  match letter {
    97 ↦ Ok Ending Settings seen;
    117 ↦ Ok Ending Settings (with_choice User seen);
    103 ↦ Ok Ending Settings (with_choice OwnGroup seen);
    71 ↦ Ok Ending Settings (with_choice Groups seen);
    110 ↦ Ok Ending Settings (with_switch Names seen);
    114 ↦ Ok Ending Settings (with_switch Real seen);
    122 ↦ Ok Ending Settings (with_switch Zeros seen);
    90 ↦ Err Ending Settings (Refusal no_context);
    _ ↦ Err Ending Settings (misuse b"id" (invalid_letter letter))
  }

const no_context : Bytes = b"--context (-Z) works only on an SELinux-enabled kernel"
```

## Long options

A long option may be shortened to any start that fits one name only. `--group`
is a whole name and the start of `--groups`, and a whole name wins. The table
has the order in which GNU lists the names if a start fits several.

```ken
data LongKind = LongChoice Choice | LongSwitch Switch | LongEnd Ending

const long_names : List (LongName LongKind) =
  Cons (LongName LongKind) (MkLongName LongKind b"--context" (LongEnd (Refusal no_context)))
  (Cons (LongName LongKind) (MkLongName LongKind b"--group" (LongChoice OwnGroup))
  (Cons (LongName LongKind) (MkLongName LongKind b"--groups" (LongChoice Groups))
  (Cons (LongName LongKind) (MkLongName LongKind b"--name" (LongSwitch Names))
  (Cons (LongName LongKind) (MkLongName LongKind b"--real" (LongSwitch Real))
  (Cons (LongName LongKind) (MkLongName LongKind b"--user" (LongChoice User))
  (Cons (LongName LongKind) (MkLongName LongKind b"--zero" (LongSwitch Zeros))
  (Cons (LongName LongKind) (MkLongName LongKind b"--help" (LongEnd (OwnText help_text)))
  (Cons
    (LongName LongKind)
    (MkLongName LongKind b"--version" (LongEnd (OwnText b"id (Ken examples)\n")))
  (Nil (LongName LongKind))))))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: id [OPTION]... [USER]...\n"
    (Cons Bytes b"Print the numbers and names of the user and the groups of this process,\n"
    (Cons Bytes b"or of each USER, which is a name or a number.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -u, --user     only the user\n"
    (Cons Bytes b"  -g, --group    only the user's own group\n"
    (Cons Bytes b"  -G, --groups   only the groups, all of them\n"
    (Cons Bytes b"  -n, --name     with -u, -g or -G: names, not numbers\n"
    (Cons Bytes b"  -r, --real     with -u or -g: the real one, not the effective one\n"
    (Cons Bytes b"  -z, --zero     with -u, -g or -G: end each entry with a zero octet\n"
    (Cons Bytes b"  -a             ignored\n"
    (Cons Bytes b"  -Z, --context  refused; it is for SELinux\n"
    (Cons Bytes b"      --help     print this text\n"
    (Cons Bytes b"      --version  print the tool's name\n"
    (Nil Bytes)))))))))))))))
```

## Exit codes

- **0:** Everything was printed, or the text of `--help` or `--version`.
- **1:** An argument was refused, a user or a name was not found, a look-up
  failed, or standard output could not be written. Stderr says which.

A number without a name in the full line does not count, as with GNU.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **An account database that fails.** GNU says `no such user` if the look-up of
  a name fails, and adds the reason only after the look-up of a number. The tool
  says `cannot look up user` with the reason. It also gives the reason after
  `cannot find name for user ID`, where GNU leaves it out.
- **Groups that cannot be read.** `id ann` then says `failed to get groups for
  user` and prints no line. GNU prints a line with those groups that the C
  library still knows, often the user's own group alone, and exits with 0.
- **Two users with one number.** The groups are those of the user that was named.
  GNU looks the user up again by number, and that gives the first one with it. The
  group of that one then counts as the user's own. So if `root` and `toor` are both
  user 0, GNU lists the group of `root` for `toor`, who need not be in it, and
  `groups=` lacks the group that `gid=` names.
- **The numbers of the process** come from one call. If the system refuses the
  list of groups, `id -u` fails too, although it needs no group. GNU prints the
  user.
- **An empty USER** always gets the reason `No such file or directory`. GNU
  leaves it out if it has looked up another user before.
- **A message comes before its line.** For `id -Gn` with a nameless group, GNU
  writes the first part of the line, then the message, then the rest. The two
  streams have the same text, so it shows only where both go to one place.
- **`--help` and `--version`** print this tool's own text.
- **SELinux.** `-Z` is refused on every system. This is what GNU does without
  SELinux.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word.
  `ken` ignores that signal, so the tool reports `write error: Broken pipe` and
  exits with 1.
- **A closed standard output** takes the lines, with exit 0. GNU prints `write
  error: Bad file descriptor` and exits with 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 19 s with an optimized
  compiler. The program gives GNU's output, messages and exit code for all 297
  recorded command lines of this tool's test. The rows of the test itself run it
  under `ken run` only.
- **A line is a list of pieces**, and only one procedure reads them. So the
  order, the signs between the parts and the choice of the numbers are pure
  functions, and the laws about the groups speak of the numbers that are
  printed.
- **The reading of a number stays here.** `parse_digits_at` in
  `Capability.Parsing.Numeric` works on `Char` and gives a diagnostic. USER is
  octets, and GNU has words of its own for a number that is too long.
