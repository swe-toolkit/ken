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
3. [The groups](#the-groups)
4. [Names](#names)
5. [Finding a user](#finding-a-user)
6. [Options](#options)
7. [Long options](#long-options)
8. [Writing](#writing)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU](#divergences-from-gnu)
11. [Authoring findings](#authoring-findings)

## The program

The options give a `Manner`, which needs no host. Then the tool asks for the
process or for one user after the other, and writes a line for each.

It touches no file, so it declares no right to any. Nothing it does is dangerous
as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS ANone, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText
  (LostOutput, NoneLost, after_message, after_write, io_error_text, write_error_text)

import Capability.System.Host
  (group_by_number,
    group_name,
    identity_effective_group,
    identity_effective_user,
    identity_groups,
    identity_real_group,
    identity_real_user,
    process_identity,
    user_by_name,
    user_by_number,
    user_group,
    user_groups,
    user_name,
    user_number)

import Core.Classes.LawfulClasses (bool_and, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_append, reverse)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ANone)
    : HostIO ANone ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_options
        (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
        no_settings argv {
        Err ending ↦ finish_early ending;
        Ok settings ↦
          match plan_of settings {
            Err ending ↦ finish_early ending;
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
which numbers stand where, and whether a name belongs to them.

```ken
data Choice = Everything | User | OwnGroup | Groups

-- What to print, whether as names, whether the real numbers, whether zeros end the
-- entries, and whether there is more than one USER.
data Manner = MkManner Choice Bool Bool Bool Bool

-- The real and the effective user, the real and the effective group, and all groups in
-- the order in which they are printed.
data Subject = MkSubject Int Int Int Int (List Int)

data Kind = OfUser | OfGroup

-- `1000`, `ann` or `1000(ann)`.
data Style = Bare | Name | WithName

data Piece = Words Bytes | Account Kind Style Int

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

fn one_entry (kind : Kind) (names : Bool) (zero : Bool) (number : Int) : List Piece =
  Cons Piece (Account kind (style_of names) number)
  (Cons Piece (Words (ending_of zero))
  (Nil Piece))

fn style_of (names : Bool) : Style =
  match names {
    True ↦ Name;
    False ↦ Bare
  }

fn ending_of (zero : Bool) : Bytes =
  match zero {
    True ↦ b"\x00";
    False ↦ b"\n"
  }

fn separated (between : Bytes) (style : Style) (groups : List Int) : List Piece =
  match groups {
    Nil ↦ Nil Piece;
    Cons group rest ↦
      Cons
        Piece
        (Account OfGroup style group)
        (match rest {
          Nil ↦ Nil Piece;
          Cons _ _ ↦ Cons Piece (Words between) (separated between style rest)
        })
  }

fn full_line (subject : Subject) : List Piece =
  match subject {
    MkSubject real_user user real_group group groups ↦
      Cons Piece (Words b"uid=")
      (Cons Piece (Account OfUser WithName real_user)
      (Cons Piece (Words b" gid=")
      (Cons Piece (Account OfGroup WithName real_group)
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
              (separated b"," WithName groups)
              (Cons Piece (Words b"\n") (Nil Piece)))))))))
  }

fn unless_same
      (before : Bytes) (kind : Kind) (real : Int) (effective : Int) (rest : List Piece)
    : List Piece =
  match eq_int effective real {
    True ↦ rest;
    False ↦ Cons Piece (Words before) (Cons Piece (Account kind WithName effective) rest)
  }
```

## The groups

The system gives a list of groups for the process. It need not hold the
effective group, and it can hold a number twice. `process_groups` puts the
effective group first and leaves out each number that is equal to the first one
or to the last one kept.

`-G` begins with the real group and the effective one, and leaves these two out
of the rest. A number that comes twice, but not in a row, is therefore printed
twice, as GNU does.

```ken
fn process_groups (effective : Int) (groups : List Int) : List Int =
  Cons Int effective (shortened effective effective groups)

fn shortened (first : Int) (last : Int) (groups : List Int) : List Int =
  match groups {
    Nil ↦ Nil Int;
    Cons group rest ↦
      match eq_int group first {
        True ↦ shortened first last rest;
        False ↦
          match eq_int group last {
            True ↦ shortened first last rest;
            False ↦ Cons Int group (shortened first group rest)
          }
      }
  }

fn own_groups_first (real : Int) (effective : Int) (groups : List Int) : List Int =
  after_own (eq_int effective real) real effective groups

fn after_own (same : Bool) (real : Int) (effective : Int) (groups : List Int) : List Int =
  match same {
    True ↦ Cons Int real (without real groups);
    False ↦ Cons Int real (Cons Int effective (without real (without effective groups)))
  }

fn without (number : Int) (groups : List Int) : List Int =
  match groups {
    Nil ↦ Nil Int;
    Cons group rest ↦
      match eq_int group number {
        True ↦ without number rest;
        False ↦ Cons Int group (without number rest)
      }
  }
```

**No group is lost, and none is added.** A number is in the list that is printed
exactly if it is the process's own group or in the list of the system. Someone
who reads the line to learn what a process may do can rely on that.

```ken
theorem process_groups_are_all
      (number : Int) (effective : Int) (groups : List Int)
    : Equal Bool
        (is_in number (process_groups effective groups))
        (is_in number (Cons Int effective groups)) =
  once_is_enough
    (eq_int number effective)
    (is_in number (shortened effective effective groups))
    (is_in number groups)
    (shortened_keeps number effective effective groups)

theorem own_groups_first_are_all
      (number : Int) (real : Int) (effective : Int) (groups : List Int)
    : Equal Bool
        (is_in number (own_groups_first real effective groups))
        (is_in number (Cons Int real (Cons Int effective groups))) =
  after_own_are_all number real effective groups (eq_int effective real) Refl

fn is_in (number : Int) (groups : List Int) : Bool =
  match groups {
    Nil ↦ False;
    Cons group rest ↦ bool_or (eq_int number group) (is_in number rest)
  }
```

The proof goes along the list. A number that is left out is equal to one that
stands in the list already, so it changes nothing. Each step takes the answers
of the comparisons as arguments, with the equations that they come from.

```ken
theorem shortened_keeps
      (number : Int) (first : Int) (last : Int) (groups : List Int)
    : Equal Bool
        (with_two number first last (shortened first last groups))
        (with_two number first last groups) =
  match groups {
    Nil ↦ Refl;
    Cons group rest ↦
      shortened_step
        number
        first
        last
        group
        rest
        (shortened first last rest)
        (shortened first group rest)
        (shortened_keeps number first last rest)
        (shortened_keeps number first group rest)
        (eq_int group first)
        (eq_int group last)
        Refl
        Refl
  }

-- Whether the number is one of the two or in the list.
fn with_two (number : Int) (first : Int) (last : Int) (groups : List Int) : Bool =
  bool_or (eq_int number first) (bool_or (eq_int number last) (is_in number groups))

fn shorten_once
      (is_first : Bool) (is_last : Bool) (group : Int) (skipped : List Int) (taken : List Int)
    : List Int =
  match is_first {
    True ↦ skipped;
    False ↦
      match is_last {
        True ↦ skipped;
        False ↦ Cons Int group taken
      }
  }

theorem shortened_step
      (number : Int)
      (first : Int)
      (last : Int)
      (group : Int)
      (rest : List Int)
      (skipped : List Int)
      (taken : List Int)
      (skip : Equal Bool (with_two number first last skipped) (with_two number first last rest))
      (take : Equal Bool (with_two number first group taken) (with_two number first group rest))
      (is_first : Bool)
      (is_last : Bool)
    : Equal Bool (eq_int group first) is_first
      → Equal Bool (eq_int group last) is_last
      → Equal Bool
        (with_two number first last (shorten_once is_first is_last group skipped taken))
        (with_two number first last (Cons Int group rest)) =
  match is_first {
    True ↦
      λsame _.
        first_again
          (eq_int number first)
          (eq_int number last)
          (eq_int number group)
          (is_in number skipped)
          (is_in number rest)
          (cong Int Bool group first (eq_int number) (int_eq_sound group first same))
          skip;
    False ↦
      match is_last {
        True ↦
          λ_ same.
            last_again
              (eq_int number first)
              (eq_int number last)
              (eq_int number group)
              (is_in number skipped)
              (is_in number rest)
              (cong Int Bool group last (eq_int number) (int_eq_sound group last same))
              skip;
        False ↦
          λ_ _.
            another
              (eq_int number first)
              (eq_int number last)
              (bool_or (eq_int number group) (is_in number taken))
              (bool_or (eq_int number group) (is_in number rest))
              take
      }
  }

theorem without_keeps
      (number : Int) (left_out : Int) (groups : List Int)
    : Equal Bool
        (is_in number (Cons Int left_out (without left_out groups)))
        (is_in number (Cons Int left_out groups)) =
  match groups {
    Nil ↦ Refl;
    Cons group rest ↦
      without_step
        number
        left_out
        group
        rest
        (without left_out rest)
        (without_keeps number left_out rest)
        (eq_int group left_out)
        Refl
  }

fn leave_out (same : Bool) (group : Int) (kept : List Int) : List Int =
  match same {
    True ↦ kept;
    False ↦ Cons Int group kept
  }

theorem without_step
      (number : Int)
      (left_out : Int)
      (group : Int)
      (rest : List Int)
      (kept : List Int)
      (so_far : Equal
        Bool
        (is_in number (Cons Int left_out kept))
        (is_in number (Cons Int left_out rest)))
      (decision : Bool)
    : Equal Bool (eq_int group left_out) decision
      → Equal Bool
        (is_in number (Cons Int left_out (leave_out decision group kept)))
        (is_in number (Cons Int left_out (Cons Int group rest))) =
  match decision {
    True ↦
      λsame.
        trans
          Bool
          (is_in number (Cons Int left_out kept))
          (is_in number (Cons Int left_out rest))
          (is_in number (Cons Int left_out (Cons Int group rest)))
          so_far
          (repeated_first
            (eq_int number left_out)
            (eq_int number group)
            (is_in number rest)
            (cong Int Bool group left_out (eq_int number) (int_eq_sound group left_out same)));
    False ↦
      λ_.
        another
          (eq_int number left_out)
          (eq_int number group)
          (is_in number kept)
          (is_in number rest)
          so_far
  }

theorem after_own_are_all
      (number : Int) (real : Int) (effective : Int) (groups : List Int) (decision : Bool)
    : Equal Bool (eq_int effective real) decision
      → Equal Bool
        (is_in number (after_own decision real effective groups))
        (is_in number (Cons Int real (Cons Int effective groups))) =
  match decision {
    True ↦
      λsame.
        trans
          Bool
          (is_in number (Cons Int real (without real groups)))
          (is_in number (Cons Int real groups))
          (is_in number (Cons Int real (Cons Int effective groups)))
          (without_keeps number real groups)
          (repeated_first
            (eq_int number real)
            (eq_int number effective)
            (is_in number groups)
            (cong Int Bool effective real (eq_int number) (int_eq_sound effective real same)));
    False ↦
      λ_.
        both_kept
          (eq_int number real)
          (eq_int number effective)
          (is_in number (without real (without effective groups)))
          (is_in number (without effective groups))
          (is_in number groups)
          (without_keeps number real (without effective groups))
          (without_keeps number effective groups)
  }
```

The rest is about `or` alone. Each truth value is tried.

```ken
theorem once_is_enough
      (a : Bool) (kept : Bool) (all : Bool)
    : Equal Bool (bool_or a (bool_or a kept)) (bool_or a (bool_or a all))
      → Equal Bool (bool_or a kept) (bool_or a all) =
  match a {
    True ↦ λ_. Proved;
    False ↦ λsame. same
  }

theorem repeated_first
      (a : Bool) (b : Bool) (rest : Bool)
    : Equal Bool b a → Equal Bool (bool_or a rest) (bool_or a (bool_or b rest)) =
  match a {
    True ↦ λ_. Proved;
    False ↦
      match b {
        True ↦ λsame. absurd same;
        False ↦ λ_. Refl
      }
  }

theorem first_again
      (a : Bool) (b : Bool) (c : Bool) (kept : Bool) (all : Bool)
    : Equal Bool c a
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b all))
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b (bool_or c all))) =
  match a {
    True ↦ λ_ _. Proved;
    False ↦
      match c {
        True ↦ λsame _. absurd same;
        False ↦ λ_ so_far. so_far
      }
  }

theorem last_again
      (a : Bool) (b : Bool) (c : Bool) (kept : Bool) (all : Bool)
    : Equal Bool c b
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b all))
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b (bool_or c all))) =
  match a {
    True ↦ λ_ _. Proved;
    False ↦
      match b {
        True ↦ λ_ _. Proved;
        False ↦
          match c {
            True ↦ λsame _. absurd same;
            False ↦ λ_ so_far. so_far
          }
      }
  }

theorem another
      (a : Bool) (b : Bool) (kept : Bool) (all : Bool)
    : Equal Bool (bool_or a kept) (bool_or a all)
      → Equal Bool (bool_or a (bool_or b kept)) (bool_or a (bool_or b all)) =
  match a {
    True ↦ λ_. Proved;
    False ↦
      match b {
        True ↦ λ_. Proved;
        False ↦ λsame. same
      }
  }

theorem both_kept
      (a : Bool) (b : Bool) (twice : Bool) (once : Bool) (all : Bool)
    : Equal Bool (bool_or a twice) (bool_or a once)
      → Equal Bool (bool_or b once) (bool_or b all)
      → Equal Bool (bool_or a (bool_or b twice)) (bool_or a (bool_or b all)) =
  match a {
    True ↦ λ_ _. Proved;
    False ↦
      match b {
        True ↦ λ_ _. Proved;
        False ↦ λfirst second. trans Bool twice once all first second
      }
  }
```

## Names

The pieces are read one after the other. A number that needs a name is looked up
at that moment, so `id -u` asks for no name at all.

**A number without a name is not always an error.** In the full line it stands
alone. With `-n` the tool says that it finds no name, prints the number, and
exits with 1.

```ken
-- What is known of the run so far: whether something failed, and what became of the
-- lines on standard output.
data Report = MkReport Bool LostOutput

const no_report : Report = MkReport False NoneLost

data Line = MkLine Bytes Report

-- `done` holds the texts of the line so far, the last one first.
proc read_pieces
      (pieces : List Piece) (done : List Bytes) (report : Report)
    : HostIO ANone Line
    visits [System, Console] =
  match pieces {
    Nil ↦ host_pure ANone Line (MkLine (bytes_join (reverse Bytes done)) report);
    Cons piece rest ↦
      match piece {
        Words text ↦ read_pieces rest (Cons Bytes text done) report;
        Account kind style number ↦
          match style {
            Bare ↦ read_pieces rest (Cons Bytes (decimal number) done) report;
            WithName ↦
              host_bind
                ANone
                (Result IOError (Option Bytes))
                Line
                (name_of kind number)
                (λfound. read_pieces rest (Cons Bytes (with_name number found) done) report);
            Name ↦
              host_bind
                ANone
                (Result IOError (Option Bytes))
                Line
                (name_of kind number)
                (λfound.
                  match name_or_problem kind number found {
                    Ok name ↦ read_pieces rest (Cons Bytes name done) report;
                    Err problem ↦
                      host_bind
                        ANone
                        Report
                        Line
                        (complain problem report)
                        (λlater. read_pieces rest (Cons Bytes (decimal number) done) later)
                  })
          }
      }
  }

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))

proc name_of
      (kind : Kind) (number : Int)
    : HostIO ANone (Result IOError (Option Bytes))
    visits [System] =
  match kind {
    OfUser ↦
      host_bind
        ANone
        (Result IOError (Option UserAccount))
        (Result IOError (Option Bytes))
        (user_by_number ANone number)
        (λanswer.
          host_pure ANone (Result IOError (Option Bytes)) (named UserAccount user_name answer));
    OfGroup ↦
      host_bind
        ANone
        (Result IOError (Option GroupAccount))
        (Result IOError (Option Bytes))
        (group_by_number ANone number)
        (λanswer.
          host_pure
            ANone
            (Result IOError (Option Bytes))
            (named GroupAccount group_name answer))
  }

fn named
      (a : Type) (read : a → Bytes) (answer : Result IOError (Option a))
    : Result IOError (Option Bytes) =
  match answer {
    Err cause ↦ Err IOError (Option Bytes) cause;
    Ok found ↦
      match found {
        None ↦ Ok IOError (Option Bytes) (None Bytes);
        Some account ↦ Ok IOError (Option Bytes) (Some Bytes (read account))
      }
  }

fn with_name (number : Int) (found : Result IOError (Option Bytes)) : Bytes =
  match found {
    Err _ ↦ decimal number;
    Ok name ↦
      match name {
        None ↦ decimal number;
        Some text ↦ bytes_concat (decimal number) (around b"(" text b")")
      }
  }

fn name_or_problem
      (kind : Kind) (number : Int) (found : Result IOError (Option Bytes))
    : Result Bytes Bytes =
  match found {
    Err cause ↦ Err Bytes Bytes (around (no_name_for kind number) b": " (io_error_text cause));
    Ok name ↦
      match name {
        None ↦ Err Bytes Bytes (no_name_for kind number);
        Some text ↦ Ok Bytes Bytes text
      }
  }

fn no_name_for (kind : Kind) (number : Int) : Bytes =
  around
    b"cannot find name for "
    (match kind {
      OfUser ↦ b"user";
      OfGroup ↦ b"group"
    })
    (bytes_concat b" ID " (decimal number))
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

proc find_user (operand : Bytes) : HostIO ANone Found visits [System] =
  match bytes_to_list operand {
    Nil ↦
      host_pure
        ANone
        Found
        (NotFound (bytes_concat (missing operand) b": No such file or directory"));
    Cons first _ ↦
      match first {
        43 ↦ find_by_number operand;
        _ ↦
          host_bind
            ANone
            (Result IOError (Option UserAccount))
            Found
            (user_by_name ANone operand)
            (λanswer.
              match answer {
                Err cause ↦ host_pure ANone Found (NotFound (not_looked_up operand cause));
                Ok found ↦
                  match found {
                    Some user ↦ host_pure ANone Found (FoundUser user);
                    None ↦ find_by_number operand
                  }
              })
      }
  }

proc find_by_number (operand : Bytes) : HostIO ANone Found visits [System] =
  match number_in (bytes_to_list operand) {
    NoNumber ↦ host_pure ANone Found (NotFound (missing operand));
    TooLong ↦
      host_pure
        ANone
        Found
        (NotFound (bytes_concat (missing operand) b": Numerical result out of range"));
    Number number ↦
      host_bind
        ANone
        (Result IOError (Option UserAccount))
        Found
        (user_by_number ANone number)
        (λanswer.
          host_pure
            ANone
            Found
            (match answer {
              Err cause ↦ NotFound (not_looked_up operand cause);
              Ok found ↦
                match found {
                  Some user ↦ FoundUser user;
                  None ↦ NotFound (missing operand)
                }
            }))
  }

fn missing (operand : Bytes) : Bytes =
  bytes_concat (quote_operand_bytes operand) b": no such user"

fn not_looked_up (operand : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (bytes_concat b"cannot look up user " (quote_operand_bytes operand))
    (bytes_concat b": " (io_error_text cause))
```

### One line for each user

The groups of a user are asked for only if they are to be printed. If they
cannot be read, the user gets a message and no line, since a line with some of
the groups would look like a whole one.

A user who cannot be found does not stop the others.

```ken
proc of_users
      (manner : Manner) (operands : List Bytes) (report : Report)
    : HostIO ANone ExitCode
    visits [System, Console] =
  match operands {
    Nil ↦ finish report;
    Cons operand rest ↦
      host_bind
        ANone
        Report
        ExitCode
        (of_user manner operand report)
        (λlater. of_users manner rest later)
  }

proc of_user
      (manner : Manner) (operand : Bytes) (report : Report)
    : HostIO ANone Report
    visits [System, Console] =
  host_bind
    ANone
    Found
    Report
    (find_user operand)
    (λfound.
      match found {
        NotFound problem ↦ complain problem report;
        FoundUser user ↦
          match needs_groups manner {
            False ↦ put_line manner (subject_of user (Nil Int)) report;
            True ↦
              host_bind
                ANone
                (Result IOError (Option (List Int)))
                Report
                (user_groups ANone (user_name user))
                (λanswer.
                  match answer {
                    Err cause ↦
                      complain
                        (around
                          (bytes_concat
                            b"failed to get groups for user "
                            (quote_operand_bytes operand))
                          b": "
                          (io_error_text cause))
                        report;
                    Ok groups ↦
                      match groups {
                        None ↦ complain (missing operand) report;
                        Some numbers ↦ put_line manner (subject_of user numbers) report
                      }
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
proc of_process (manner : Manner) : HostIO ANone ExitCode visits [System, Console] =
  host_bind
    ANone
    (Result IOError ProcessIdentity)
    ExitCode
    (process_identity ANone)
    (λanswer.
      match answer {
        Err cause ↦
          stop
            (bytes_concat
              b"cannot get the users and groups of this process: "
              (io_error_text cause));
        Ok identity ↦
          host_bind
            ANone
            Report
            ExitCode
            (put_line manner (subject_of_process identity) no_report)
            finish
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

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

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

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Settings (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Ending Settings (with_operands seen rest);
        ShortOptions letters ↦
          match read_letters seen letters {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption name
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Result Ending Settings =
  match letters {
    Nil ↦ Ok Ending Settings seen;
    Cons letter more ↦
      match letter {
        97 ↦ read_letters seen more;
        117 ↦ read_letters (with_choice User seen) more;
        103 ↦ read_letters (with_choice OwnGroup seen) more;
        71 ↦ read_letters (with_choice Groups seen) more;
        110 ↦ read_letters (with_switch Names seen) more;
        114 ↦ read_letters (with_switch Real seen) more;
        122 ↦ read_letters (with_switch Zeros seen) more;
        90 ↦ Err Ending Settings (Refusal no_context);
        _ ↦
          Err
            Ending
            Settings
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

const no_context : Bytes = b"--context (-Z) works only on an SELinux-enabled kernel"

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'id --help' for more information.")

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

## Long options

A long option may be shortened to any start that fits one name only. `--group`
is a whole name and the start of `--groups`, and a whole name wins. The table
has the order in which GNU lists the names if a start fits several.

```ken
data LongKind = LongChoice Choice | LongSwitch Switch | LongText Bytes | LongRefusal Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--context" (LongRefusal no_context))
    (Cons LongName (MkLongName b"--group" (LongChoice OwnGroup))
    (Cons LongName (MkLongName b"--groups" (LongChoice Groups))
    (Cons LongName (MkLongName b"--name" (LongSwitch Names))
    (Cons LongName (MkLongName b"--real" (LongSwitch Real))
    (Cons LongName (MkLongName b"--user" (LongChoice User))
    (Cons LongName (MkLongName b"--zero" (LongSwitch Zeros))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"id (Ken examples)\n"))
    (Nil LongName)))))))))

-- A long option's name without its dashes, and whether a `=` follows.
data Long = MkLong (List UInt8) Bool

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) False;
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) True;
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Result Ending Settings =
  match long {
    MkLong octets value ↦
      match fitting (bytes_concat b"--" (list_to_bytes octets)) {
        Nil ↦ Err Ending Settings (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen_long seen only value;
            Cons _ _ ↦
              Err
                Ending
                Settings
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

-- The entry with this whole name, or else all that start with it.
fn fitting (start : Bytes) : List LongName =
  match filter LongName (is_named start) long_names {
    Nil ↦ filter LongName (long_starts_with start) long_names;
    Cons only _ ↦ Cons LongName only (Nil LongName)
  }

fn is_named (whole : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ bytes_deceq_eq name whole
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦
      match bytes_slice name 0 (bytes_length start) {
        None ↦ False;
        Some found ↦ bytes_deceq_eq found start
      }
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen_long (seen : Settings) (found : LongName) (value : Bool) : Result Ending Settings =
  match found {
    MkLongName name kind ↦
      match value {
        True ↦
          Err Ending Settings (misuse (around b"option '" name b"' doesn't allow an argument"));
        False ↦
          match kind {
            LongChoice choice ↦ Ok Ending Settings (with_choice choice seen);
            LongSwitch switch ↦ Ok Ending Settings (with_switch switch seen);
            LongText text ↦ Err Ending Settings (OwnText text);
            LongRefusal text ↦ Err Ending Settings (Refusal text)
          }
      }
  }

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

## Writing

Each line goes out in one write. A failed write does not stop the run, and it is
reported once, at the end.

```ken
proc put_line
      (manner : Manner) (subject : Subject) (report : Report)
    : HostIO ANone Report
    visits [System, Console] =
  host_bind
    ANone
    Line
    Report
    (read_pieces (line_of manner subject) (Nil Bytes) report)
    (λline.
      match line {
        MkLine text later ↦ put_text text later
      })

proc put_text (text : Bytes) (report : Report) : HostIO ANone Report visits [Console] =
  match report {
    MkReport failed lost ↦
      host_bind
        ANone
        (Result IOError Unit)
        Report
        (host_console ANone (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λwritten. host_pure ANone Report (MkReport failed (after_write written lost)))
  }

-- Writes `id: ` and the message to stderr. The run goes on.
proc complain (message : Bytes) (report : Report) : HostIO ANone Report visits [Console] =
  match report {
    MkReport _ lost ↦
      host_bind
        ANone
        (Result IOError Unit)
        Report
        (host_console
          ANone
          (Result IOError Unit)
          (write ConsoleStream.Stderr (around b"id: " message b"\n")))
        (λ_. host_pure ANone Report (MkReport True (after_message lost)))
  }

proc finish (report : Report) : HostIO ANone ExitCode visits [Console] =
  match report {
    MkReport failed lost ↦
      match write_error_text lost {
        Some problem ↦ stop problem;
        None ↦
          host_pure
            ANone
            ExitCode
            (match failed {
              True ↦ ExitCode.Failure 1;
              False ↦ ExitCode.Success
            })
      }
  }

proc finish_early (ending : Ending) : HostIO ANone ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ stop problem;
    OwnText text ↦ host_bind ANone Report ExitCode (put_text text no_report) finish
  }

proc stop (message : Bytes) : HostIO ANone ExitCode visits [Console] =
  host_bind
    ANone
    Report
    ExitCode
    (complain message no_report)
    (λ_. host_pure ANone ExitCode (ExitCode.Failure 1))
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

- **The tool builds natively.** `ken native-build` took 23 s with an optimized
  compiler. The program gives GNU's output, messages and exit code for all 299
  recorded command lines of this tool's test. The rows of the test itself run it
  under `ken run` only.
- **A line is a list of pieces**, and only one procedure reads them. So the
  order, the signs between the parts and the choice of the numbers are pure
  functions, and the laws about the groups speak of the numbers that are
  printed.
- **A hypothesis belongs after the colon if a `match` in a `match` is to refine
  it.** As an argument, `(same : Equal Bool c a)` keeps its old type in the
  inner arms, and the kernel refuses the proof. As `Equal Bool c a → …` it
  works.
- **Copied code.** The option loop follows `examples/uname`. No catalog package
  holds an option parser.
