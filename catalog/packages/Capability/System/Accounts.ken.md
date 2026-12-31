# Users and groups in the output of a tool

`Capability.System.Accounts` finds users and the names of numbers, with the
messages for what goes wrong, and writes lines in which such names stand.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

[`Capability.System.Host`](Host.ken.md) tells three things apart: an account, no
such account, and a database that failed. Tools for people have to keep them
apart too. If a failure is reported as `no such user`, someone may create an
account that exists, or take a user for removed. Here each of the three has its
own text, once for all tools.

## Definition

Each look-up gives either the answer or the message to report. `user_named`
answers `None` if there is no such user, since a tool may then try something
else, such as a number. If it does not, `no_such_user` is the message.

```ken
import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Report (Report, complain, put_text)

import Capability.System.ErrorText (io_error_text)

import Capability.System.Host
  (group_by_number,
    group_name,
    process_identity,
    user_by_name,
    user_by_number,
    user_groups,
    user_name)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (reverse)

import Data.Text.OperandQuote (quote_operand_bytes)

pub proc user_named
      (a : Auth) (name : Bytes)
    : HostIO a (Result Bytes (Option UserAccount))
    visits [System] =
  host_bind
    a
    (Result IOError (Option UserAccount))
    (Result Bytes (Option UserAccount))
    (user_by_name a name)
    (λanswer. host_pure a (Result Bytes (Option UserAccount)) (user_or_problem name answer))

pub fn user_or_problem
      (operand : Bytes) (answer : Result IOError (Option UserAccount))
    : Result Bytes (Option UserAccount) =
  match answer {
    Ok found ↦ Ok Bytes (Option UserAccount) found;
    Err cause ↦
      Err
        Bytes
        (Option UserAccount)
        (with_cause (bytes_concat b"cannot look up user " (quote_operand_bytes operand)) cause)
  }

pub fn no_such_user (operand : Bytes) : Bytes =
  bytes_concat (quote_operand_bytes operand) b": no such user"

-- `operand` is how the user was asked for. The messages give it.

pub proc groups_of_user
      (a : Auth) (operand : Bytes) (user : UserAccount)
    : HostIO a (Result Bytes (List Int))
    visits [System] =
  host_bind
    a
    (Result IOError (Option (List Int)))
    (Result Bytes (List Int))
    (user_groups a (user_name user))
    (λanswer.
      host_pure
        a
        (Result Bytes (List Int))
        (match answer {
          Err cause ↦
            Err
              Bytes
              (List Int)
              (with_cause
                (bytes_concat b"failed to get groups for user " (quote_operand_bytes operand))
                cause);
          Ok found ↦
            match found {
              None ↦ Err Bytes (List Int) (no_such_user operand);
              Some numbers ↦ Ok Bytes (List Int) numbers
            }
        }))

pub proc this_process (a : Auth) : HostIO a (Result Bytes ProcessIdentity) visits [System] =
  host_bind
    a
    (Result IOError ProcessIdentity)
    (Result Bytes ProcessIdentity)
    (process_identity a)
    (λanswer.
      host_pure
        a
        (Result Bytes ProcessIdentity)
        (match answer {
          Ok identity ↦ Ok Bytes ProcessIdentity identity;
          Err cause ↦
            Err
              Bytes
              ProcessIdentity
              (with_cause b"cannot get the users and groups of this process" cause)
        }))

fn with_cause (problem : Bytes) (cause : IOError) : Bytes =
  bytes_concat problem (bytes_concat b": " (io_error_text cause))
```

### The name of a number

```ken
pub data AccountKind = OfUser | OfGroup

export OfUser, OfGroup

pub proc name_of
      (a : Auth) (kind : AccountKind) (number : Int)
    : HostIO a (Result IOError (Option Bytes))
    visits [System] =
  match kind {
    OfUser ↦
      host_bind
        a
        (Result IOError (Option UserAccount))
        (Result IOError (Option Bytes))
        (user_by_number a number)
        (λanswer.
          host_pure a (Result IOError (Option Bytes)) (named UserAccount user_name answer));
    OfGroup ↦
      host_bind
        a
        (Result IOError (Option GroupAccount))
        (Result IOError (Option Bytes))
        (group_by_number a number)
        (λanswer.
          host_pure a (Result IOError (Option Bytes)) (named GroupAccount group_name answer))
  }

fn named
      (t : Type) (read : t → Bytes) (answer : Result IOError (Option t))
    : Result IOError (Option Bytes) =
  match answer {
    Err cause ↦ Err IOError (Option Bytes) cause;
    Ok found ↦
      match found {
        None ↦ Ok IOError (Option Bytes) (None Bytes);
        Some account ↦ Ok IOError (Option Bytes) (Some Bytes (read account))
      }
  }

-- For a tool that needs the name: the name, or what to report.

pub fn name_or_problem
      (kind : AccountKind) (number : Int) (found : Result IOError (Option Bytes))
    : Result Bytes Bytes =
  match found {
    Err cause ↦ Err Bytes Bytes (with_cause (no_name_for kind number) cause);
    Ok name ↦
      match name {
        None ↦ Err Bytes Bytes (no_name_for kind number);
        Some text ↦ Ok Bytes Bytes text
      }
  }

fn no_name_for (kind : AccountKind) (number : Int) : Bytes =
  bytes_concat
    (match kind {
      OfUser ↦ b"cannot find name for user ID ";
      OfGroup ↦ b"cannot find name for group ID "
    })
    (decimal number)

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

### Lines with accounts

A line is a list of pieces: fixed texts and accounts. A tool makes the list
without asking the system, and `put_line` asks for the names while it reads the
list. A number whose style needs no name is not looked up.

**A number without a name is not always an error.** With `NumberAndName` it stands
alone. With `NameOnly` the number stands for the name, and there is a message.

```ken
-- `1000`, `ann` or `1000(ann)`.

pub data Style = NumberOnly | NameOnly | NumberAndName

pub data Piece = Words Bytes | Account AccountKind Style Int

export NumberOnly, NameOnly, NumberAndName, Words, Account

pub fn separated (between : Bytes) (style : Style) (groups : List Int) : List Piece =
  match groups {
    Nil ↦ Nil Piece;
    Cons group rest ↦
      Cons
        Piece
        (Account OfGroup style group)
        (after_first between rest (separated between style rest))
  }

fn after_first (between : Bytes) (rest : List Int) (later : List Piece) : List Piece =
  match rest {
    Nil ↦ Nil Piece;
    Cons _ _ ↦ Cons Piece (Words between) later
  }

-- Writes the line in one piece, after the messages for it.

pub proc put_line
      (a : Auth) (tool : Bytes) (pieces : List Piece) (report : Report)
    : HostIO a Report
    visits [System, Console] =
  host_bind
    a
    Line
    Report
    (read_pieces a tool pieces (Nil Bytes) report)
    (λline.
      match line {
        MkLine text later ↦ put_text a text later
      })

-- A line, or a part of it, and the report after the messages for it.
data Line = MkLine Bytes Report

-- `done` holds the texts of the line so far, the last one first.
proc read_pieces
      (a : Auth) (tool : Bytes) (pieces : List Piece) (done : List Bytes) (report : Report)
    : HostIO a Line
    visits [System, Console] =
  match pieces {
    Nil ↦ host_pure a Line (MkLine (bytes_join (reverse Bytes done)) report);
    Cons piece rest ↦
      match piece {
        Words text ↦ read_pieces a tool rest (Cons Bytes text done) report;
        Account kind style number ↦
          host_bind
            a
            Line
            Line
            (read_account a tool kind style number report)
            (λread.
              match read {
                MkLine text later ↦ read_pieces a tool rest (Cons Bytes text done) later
              })
      }
  }

proc read_account
      (a : Auth)
      (tool : Bytes)
      (kind : AccountKind)
      (style : Style)
      (number : Int)
      (report : Report)
    : HostIO a Line
    visits [System, Console] =
  match needs_name style {
    False ↦ host_pure a Line (MkLine (decimal number) report);
    True ↦
      host_bind
        a
        (Result IOError (Option Bytes))
        Line
        (name_of a kind number)
        (λfound.
          match text_of kind style number found {
            MkText text problem ↦
              match problem {
                None ↦ host_pure a Line (MkLine text report);
                Some message ↦
                  host_bind
                    a
                    Report
                    Line
                    (complain a tool message report)
                    (λlater. host_pure a Line (MkLine text later))
              }
          })
  }

fn needs_name (style : Style) : Bool =
  match style {
    NumberOnly ↦ False;
    NameOnly ↦ True;
    NumberAndName ↦ True
  }

-- What stands in the line for an account, and the message if a name is missing that has to
-- be there.
data Text = MkText Bytes (Option Bytes)

fn text_of
      (kind : AccountKind)
      (style : Style)
      (number : Int)
      (found : Result IOError (Option Bytes))
    : Text =
  match style {
    NumberOnly ↦ MkText (decimal number) (None Bytes);
    NumberAndName ↦ MkText (with_name number found) (None Bytes);
    NameOnly ↦
      match name_or_problem kind number found {
        Ok name ↦ MkText name (None Bytes);
        Err problem ↦ MkText (decimal number) (Some Bytes problem)
      }
  }

fn with_name (number : Int) (found : Result IOError (Option Bytes)) : Bytes =
  match found {
    Err _ ↦ decimal number;
    Ok name ↦
      match name {
        None ↦ decimal number;
        Some text ↦ bytes_concat (decimal number) (bytes_concat b"(" (bytes_concat text b")"))
      }
  }
```

## Using it

A tool that prints the owner of something asks for the name and has a message if
there is none.

```ken example
import Capability.Process.Report (finish, no_report, stop)

proc print_owner (owner : Int) : HostIO NoAccess ExitCode visits [System, Console] =
  host_bind
    NoAccess
    (Result IOError (Option Bytes))
    ExitCode
    (name_of NoAccess OfUser owner)
    (λfound.
      match name_or_problem OfUser owner found {
        Err problem ↦ stop NoAccess b"owner" problem;
        Ok name ↦
          host_bind
            NoAccess
            Report
            ExitCode
            (put_text NoAccess (bytes_concat name b"\n") no_report)
            (finish NoAccess b"owner")
      })
```

A line that shows a user as `1000(ann)`, also if the number has no name:

```ken example
proc put_owner
      (owner : Int) (report : Report)
    : HostIO NoAccess Report
    visits [System, Console] =
  put_line
    NoAccess
    b"owner"
    (Cons Piece (Account OfUser NumberAndName owner) (Cons Piece (Words b"\n") (Nil Piece)))
    report
```

## Laws & proofs

`separated` keeps the groups: the numbers of its pieces are the list that it was
given, in the same order. Together with the laws of
[`Capability.System.Groups`](Groups.ken.md), what a tool prints is what the
process has.

```ken
pub fn numbers_of (pieces : List Piece) : List Int =
  match pieces {
    Nil ↦ Nil Int;
    Cons piece rest ↦
      match piece {
        Words _ ↦ numbers_of rest;
        Account _ _ number ↦ Cons Int number (numbers_of rest)
      }
  }

pub proof keeps_numbers for separated
      (between : Bytes) (style : Style) (groups : List Int)
    : Equal (List Int) (numbers_of (separated between style groups)) groups =
  match groups {
    Nil ↦ Proved;
    Cons group rest ↦
      cong
        (List Int)
        (List Int)
        (numbers_of (after_first between rest (separated between style rest)))
        rest
        (Cons Int group)
        (after_first_keeps
          between
          rest
          (separated between style rest)
          (separated::keeps_numbers between style rest))
  }

theorem after_first_keeps
      (between : Bytes) (rest : List Int) (later : List Piece)
    : Equal (List Int) (numbers_of later) rest
      → Equal (List Int) (numbers_of (after_first between rest later)) rest =
  match rest {
    Nil ↦ λ_. Proved;
    Cons _ _ ↦ λkept. kept
  }
```

A user is missing only if the system has said so. Whenever `user_or_problem`
answers that there is no user, that was the answer of the system, and not a
look-up that failed.

```ken
pub proof missing_is_answered for user_or_problem
      (operand : Bytes) (answer : Result IOError (Option UserAccount))
    : Equal
        (Result Bytes (Option UserAccount))
        (user_or_problem operand answer)
        (Ok Bytes (Option UserAccount) (None UserAccount))
      → Equal
        (Result IOError (Option UserAccount))
        answer
        (Ok IOError (Option UserAccount) (None UserAccount)) =
  match answer {
    Err _ ↦ λimpossible. absurd impossible;
    Ok _ ↦ λsame. same
  }
```

## Design notes

**Messages, not errors.** The answers carry texts, since every caller would make
the same text of the same cause. A program that has to decide by the cause asks
`Capability.System.Host` itself.

**A message comes before its line.** The line is written when all its names are
known, in one write. So two programs that write to one terminal do not mix their
lines.

**No list with a part of the groups.** If the groups of a user cannot be read,
`groups_of_user` gives a message and no number. A line with some of them would
look like a whole one.

## References

- [Users and groups](https://www.gnu.org/software/libc/manual/html_node/Users-and-Groups.html):
  the GNU C library manual; numbers, names and the account database.
- [`Capability.Process.Report`](../Process/Report.ken.md) keeps what has failed.

## Trust & derivation

All declarations are transparent checked terms over the operations of
[`Capability.System.Host`](Host.ken.md). The look-ups visit `System` only, and
`put_line` visits `Console` too. The package adds no postulate and no primitive,
so its `trusted_base()` delta is empty. The consumers are `examples/id`,
`examples/whoami`, `examples/groups`, `examples/install` and
[`Capability.System.OwnerWords`](OwnerWords.ken.md).
