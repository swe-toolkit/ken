# `chmod`: set the mode of files and trees

`chmod [-R] [-v] [-c] [-f] [--] MODE FILE...` changes the permissions of each
FILE as GNU `chmod` 9.7 does with `LC_ALL=C`. It writes the same stdout and
stderr, exits with the same status, and leaves the same modes. Run it with
filesystem write access, from the directory the operands are relative to:

```sh
ken run examples/chmod/chmod.ken.md -- [-R] [-v] [-c] [-f] [--] MODE FILE...
```

- **MODE** is a number, such as `644`, or clauses, such as `u+x,go-w`.
- **`-R`** changes a directory and everything in it.
- **`-v`** says for each file what became of its mode.
- **`-c`** says it only where the mode changed.
- **`-f`** leaves out the messages about files that could not be changed.

**A link is followed only if it is itself a FILE.** `chmod -R` changes nothing
that a link inside the tree leads to.

**`+x` is refused, and `a+x` is not.** Without `u`, `g`, `o` or `a`, permission to
read, write or execute depends on the umask, which a Ken program cannot read.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [Modes](#modes)
4. [Reading a mode](#reading-a-mode)
5. [Operands](#operands)
6. [Changing an entry](#changing-an-entry)
7. [Walking a tree](#walking-a-tree)
8. [Reading a directory](#reading-a-directory)
9. [Messages](#messages)
10. [Exit codes](#exit-codes)
11. [Divergences from GNU](#divergences-from-gnu)
12. [Authoring findings](#authoring-findings)

## The program

The mode is read before any file is looked at, so a mode that is refused changes
nothing. The operands are then changed in order, and one that fails does not
stop the later ones.

`FollowWithinScope` lets the host follow a link that stays in the working
directory. An operand such as `l` in `chmod 600 l` needs that.

```ken
program capabilities FS AFull FollowWithinScope

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (change_entry_mode, change_mode, file_metadata, withDirectory)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    errno_text,
    io_error_errno,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.IO (readDirectoryBatch)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withResource)

import Core.Classes.LawfulClasses
  (IsTrue, and_true, bool_and, bool_eq, bool_not, bool_or, bytes_deceq_eq)

import Data.Filesystem.Metadata (metadata_kind, metadata_mode)

import Data.Filesystem.ModeText
  (MkModeBits,
    MkModeTriple,
    ModeBits,
    ModeTriple,
    mode_bits_from_int,
    mode_octal,
    mode_symbolic)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match parse (is_set b"POSIXLY_CORRECT" env) no_options argv {
            Refused problem ↦ misuse problem;
            Parsed options operands ↦
              match options {
                MkOptions _ _ _ given ↦
                  match given {
                    Some mode ↦
                      match operands {
                        Nil ↦ misuse b"missing operand";
                        Cons _ _ ↦ with_mode cap options mode operands
                      };
                    None ↦
                      match operands {
                        Nil ↦ misuse b"missing operand";
                        Cons mode files ↦
                          match files {
                            Nil ↦
                              misuse
                                (bytes_concat
                                  b"missing operand after "
                                  (quote_operand_bytes mode));
                            Cons _ _ ↦ with_mode cap options mode files
                          }
                      }
                  }
              }
          }
      }
  }

proc with_mode
      (cap : Cap AFull) (options : Options) (mode : Bytes) (files : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match read_mode mode {
    Invalid ↦ misuse (bytes_concat b"invalid mode: " (quote_operand_bytes mode));
    NeedsUmask clause ↦ say (needs_umask clause);
    Actions actions ↦
      host_bind
        AFull
        Status
        ExitCode
        (change_operands (MkJob cap options actions bound) files (MkStatus False NoneLost))
        finish
  }

fn needs_umask (clause : Bytes) : Bytes =
  bytes_concat
    (around b"chmod: '" clause b"' depends on the umask, which is unknown here; ")
    (around b"write 'a" clause b"' to ignore it\n")

-- What stays the same for all files. The number is the bound of a walk.
data Job = MkJob (Cap AFull) Options (List Action) Nat

-- Whether something went wrong, and what became of the `-v` and `-c` lines.
data Status = MkStatus Bool LostOutput

proc change_operands
      (job : Job) (operands : List Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure AFull Status status;
    Cons operand rest ↦
      host_bind
        AFull
        Status
        Status
        (change_operand job (one_last_slash operand) status)
        (λnext. change_operands job rest next)
  }

fn is_set (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦ bool_or (bytes_deceq_eq key name) (is_set name rest)
      }
  }
```

## Options

GNU reads options anywhere among the operands, until `--`. If the environment has
`POSIXLY_CORRECT`, the first operand ends the options too. Of `-v` and `-c` the
later one counts.

**A mode can look like an option.** `-w` takes a permission away and is no option
letter. So GNU takes a whole argument for a mode as soon as one of its letters
could belong to a mode: `-rwx`, `-7`, `-u+x`. Several such arguments make one
mode, with commas between them. All operands are then files.

An argument such as `-vr` is therefore a mode too, and an invalid one:

    chmod: invalid mode: '-vr'

```ken
data Report = Silent | Changes | Everything

-- -R, -v or -c, -f, and the mode that was given among the options.
data Options = MkOptions Bool Report Bool (Option Bytes)

const no_options : Options = MkOptions False Silent False (None Bytes)

fn recursive (options : Options) : Bool =
  match options {
    MkOptions yes _ _ _ ↦ yes
  }

fn verbose (options : Options) : Bool =
  match options {
    MkOptions _ report _ _ ↦
      match report {
        Silent ↦ False;
        Changes ↦ False;
        Everything ↦ True
      }
  }

-- Whether a change is told, under -v or -c.
fn reports (options : Options) : Bool =
  match options {
    MkOptions _ report _ _ ↦
      match report {
        Silent ↦ False;
        Changes ↦ True;
        Everything ↦ True
      }
  }

fn quiet (options : Options) : Bool =
  match options {
    MkOptions _ _ yes _ ↦ yes
  }

data Argument = Operand | EndOfOptions | LongOption | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match second {
                45 ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

data Parse = Parsed Options (List Bytes) | Refused Bytes

fn parse (posix : Bool) (options : Options) (args : List Bytes) : Parse =
  match args {
    Nil ↦ Parsed options (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦
          match posix {
            True ↦ Parsed options args;
            False ↦
              match parse posix options rest {
                Refused problem ↦ Refused problem;
                Parsed later operands ↦ Parsed later (Cons Bytes argument operands)
              }
          };
        EndOfOptions ↦ Parsed options rest;
        LongOption ↦ Refused (around b"unrecognized option '" argument b"'");
        ShortOptions cluster ↦
          match letters options argument cluster {
            BadLetter letter ↦
              Refused
                (around
                  b"invalid option -- '"
                  (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                  b"'");
            Flags now ↦ parse posix now rest
          }
      }
  }

-- The options so far, or the first letter that is none.
data Letters = Flags Options | BadLetter UInt8

fn letters (options : Options) (argument : Bytes) (cluster : List UInt8) : Letters =
  match cluster {
    Nil ↦ Flags options;
    Cons letter more ↦
      match options {
        MkOptions walk report hush mode ↦
          match letter {
            82 ↦ letters (MkOptions True report hush mode) argument more;
            99 ↦ letters (MkOptions walk Changes hush mode) argument more;
            102 ↦ letters (MkOptions walk report True mode) argument more;
            118 ↦ letters (MkOptions walk Everything hush mode) argument more;
            _ ↦
              match is_in letter (bytes_to_list b"ugoa+=,rwxXst01234567") {
                False ↦ BadLetter letter;
                True ↦
                  Flags
                    (MkOptions
                      walk
                      report
                      hush
                      (Some
                        Bytes
                        (match mode {
                          None ↦ argument;
                          Some earlier ↦ around earlier b"," argument
                        })))
              }
          }
      }
  }

fn is_in (octet : UInt8) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      bool_or (eq_int (uint8_to_int first) (uint8_to_int octet)) (is_in octet rest)
  }
```

## Modes

A mode has twelve bits, which `ModeBits` holds in four threes: set-user-ID,
set-group-ID and sticky, then read, write and execute for the owner, the group
and the others. A MODE is a list of actions, and each works on what the one
before it left.

An action names the bits it may touch. `u` stands for the owner's three and
set-user-ID, `g` for the group's three and set-group-ID, `o` for the others'
three and the sticky bit, and `a` for all twelve. So `u+t` does nothing.

**What an action gives** is a fixed set of bits, or the three bits of a class,
as in `g=u`. `X` gives execute permission if the file is a directory or somebody
may execute it already.

**A directory keeps its set-user-ID and set-group-ID bits** when it is assigned a
mode that does not have them. `chmod 755 d` leaves a mode of 2755 as it is. A
number of five digits or more, such as `00755`, and a number after `=` do clear
them.

```ken
data Action = MkAction Operator ModeBits Gift

-- `Replace` assigns, and clears the two bits of a directory too.
data Operator = Add | Remove | Assign | Replace

-- Fixed bits, with `X` or without, or the bits of a class.
data Gift = Fixed ModeBits Bool | CopyOf Class

data Class = Owner | Group | Other

fn changed_mode (directory : Bool) (actions : List Action) (mode : ModeBits) : ModeBits =
  match actions {
    Nil ↦ mode;
    Cons action rest ↦ changed_mode directory rest (act directory action mode)
  }

fn act (directory : Bool) (action : Action) (mode : ModeBits) : ModeBits =
  match action {
    MkAction operator touched gift ↦
      combine operator directory touched (gift_bits directory gift mode) mode
  }

fn combine
      (operator : Operator)
      (directory : Bool)
      (touched : ModeBits)
      (gift : ModeBits)
      (mode : ModeBits)
    : ModeBits =
  match touched {
    MkModeBits touched_s touched_u touched_g touched_o ↦
      match gift {
        MkModeBits gift_s gift_u gift_g gift_o ↦
          match mode {
            MkModeBits s u g o ↦
              MkModeBits
                (combine_three operator directory touched_s gift_s s)
                (combine_three operator False touched_u gift_u u)
                (combine_three operator False touched_g gift_g g)
                (combine_three operator False touched_o gift_o o)
          }
      }
  }

-- `kept` says that an assignment leaves the first two bits if they are set.
fn combine_three
      (operator : Operator)
      (kept : Bool)
      (touched : ModeTriple)
      (gift : ModeTriple)
      (now : ModeTriple)
    : ModeTriple =
  match touched {
    MkModeTriple touched_1 touched_2 touched_3 ↦
      match gift {
        MkModeTriple gift_1 gift_2 gift_3 ↦
          match now {
            MkModeTriple now_1 now_2 now_3 ↦
              MkModeTriple
                (combine_bit operator kept touched_1 gift_1 now_1)
                (combine_bit operator kept touched_2 gift_2 now_2)
                (combine_bit operator False touched_3 gift_3 now_3)
          }
      }
  }

fn combine_bit
      (operator : Operator) (kept : Bool) (touched : Bool) (gift : Bool) (now : Bool)
    : Bool =
  match touched {
    False ↦ now;
    True ↦
      match operator {
        Add ↦ bool_or gift now;
        Remove ↦ bool_and now (bool_not gift);
        Assign ↦ bool_or gift (bool_and kept now);
        Replace ↦ gift
      }
  }

fn gift_bits (directory : Bool) (gift : Gift) (mode : ModeBits) : ModeBits =
  match gift {
    Fixed bits conditional ↦
      match bool_and conditional (bool_or directory (is_executable mode)) {
        True ↦ either bits all_execute;
        False ↦ bits
      };
    CopyOf whose ↦
      let three : ModeTriple = class_bits whose mode in MkModeBits no_three three three three
  }

fn class_bits (whose : Class) (mode : ModeBits) : ModeTriple =
  match mode {
    MkModeBits _ owner group other ↦
      match whose {
        Owner ↦ owner;
        Group ↦ group;
        Other ↦ other
      }
  }

fn is_executable (mode : ModeBits) : Bool =
  match mode {
    MkModeBits _ owner group other ↦ bool_or (third owner) (bool_or (third group) (third other))
  }

fn third (three : ModeTriple) : Bool =
  match three {
    MkModeTriple _ _ last ↦ last
  }

fn either (left : ModeBits) (right : ModeBits) : ModeBits =
  combine Add False all_bits left right

const no_three : ModeTriple = MkModeTriple False False False

const all_three : ModeTriple = MkModeTriple True True True

const no_bits : ModeBits = MkModeBits no_three no_three no_three no_three

const all_bits : ModeBits = MkModeBits all_three all_three all_three all_three

const all_execute : ModeBits = every_class (MkModeTriple False False True)

fn every_class (three : ModeTriple) : ModeBits = MkModeBits no_three three three three
```

`only_touched` states that an action changes no bit but those it may touch,
whatever it gives and whether or not the file is a directory. So `u=rwx` can never
open a file to others.

```ken
theorem only_touched
      (directory : Bool)
      (operator : Operator)
      (touched : ModeBits)
      (gift : Gift)
      (mode : ModeBits)
    : IsTrue (same_outside touched mode (act directory (MkAction operator touched gift) mode)) =
  combine_only_touched operator directory touched (gift_bits directory gift mode) mode

-- Whether two modes agree in every bit that is not touched.
fn same_outside (touched : ModeBits) (before : ModeBits) (after : ModeBits) : Bool =
  match touched {
    MkModeBits touched_s touched_u touched_g touched_o ↦
      match before {
        MkModeBits s u g o ↦
          match after {
            MkModeBits new_s new_u new_g new_o ↦
              bool_and
                (three_same_outside touched_s s new_s)
                (bool_and
                  (three_same_outside touched_u u new_u)
                  (bool_and
                    (three_same_outside touched_g g new_g)
                    (three_same_outside touched_o o new_o)))
          }
      }
  }

fn three_same_outside (touched : ModeTriple) (before : ModeTriple) (after : ModeTriple) : Bool =
  match touched {
    MkModeTriple touched_1 touched_2 touched_3 ↦
      match before {
        MkModeTriple old_1 old_2 old_3 ↦
          match after {
            MkModeTriple new_1 new_2 new_3 ↦
              bool_and
                (bit_same_outside touched_1 old_1 new_1)
                (bool_and
                  (bit_same_outside touched_2 old_2 new_2)
                  (bit_same_outside touched_3 old_3 new_3))
          }
      }
  }

fn bit_same_outside (touched : Bool) (before : Bool) (after : Bool) : Bool =
  bool_or touched (bool_eq before after)

theorem combine_only_touched
      (operator : Operator)
      (directory : Bool)
      (touched : ModeBits)
      (gift : ModeBits)
      (mode : ModeBits)
    : IsTrue (same_outside touched mode (combine operator directory touched gift mode)) =
  match touched {
    MkModeBits touched_s touched_u touched_g touched_o ↦
      match gift {
        MkModeBits gift_s gift_u gift_g gift_o ↦
          match mode {
            MkModeBits s u g o ↦
              and_true
                (three_same_outside
                  touched_s
                  s
                  (combine_three operator directory touched_s gift_s s))
                (bool_and
                  (three_same_outside
                    touched_u
                    u
                    (combine_three operator False touched_u gift_u u))
                  (bool_and
                    (three_same_outside
                      touched_g
                      g
                      (combine_three operator False touched_g gift_g g))
                    (three_same_outside
                      touched_o
                      o
                      (combine_three operator False touched_o gift_o o))))
                (three_only_touched operator directory touched_s gift_s s)
                (and_true
                  (three_same_outside
                    touched_u
                    u
                    (combine_three operator False touched_u gift_u u))
                  (bool_and
                    (three_same_outside
                      touched_g
                      g
                      (combine_three operator False touched_g gift_g g))
                    (three_same_outside
                      touched_o
                      o
                      (combine_three operator False touched_o gift_o o)))
                  (three_only_touched operator False touched_u gift_u u)
                  (and_true
                    (three_same_outside
                      touched_g
                      g
                      (combine_three operator False touched_g gift_g g))
                    (three_same_outside
                      touched_o
                      o
                      (combine_three operator False touched_o gift_o o))
                    (three_only_touched operator False touched_g gift_g g)
                    (three_only_touched operator False touched_o gift_o o)))
          }
      }
  }

theorem three_only_touched
      (operator : Operator)
      (kept : Bool)
      (touched : ModeTriple)
      (gift : ModeTriple)
      (now : ModeTriple)
    : IsTrue (three_same_outside touched now (combine_three operator kept touched gift now)) =
  match touched {
    MkModeTriple touched_1 touched_2 touched_3 ↦
      match gift {
        MkModeTriple gift_1 gift_2 gift_3 ↦
          match now {
            MkModeTriple now_1 now_2 now_3 ↦
              and_true
                (bit_same_outside
                  touched_1
                  now_1
                  (combine_bit operator kept touched_1 gift_1 now_1))
                (bool_and
                  (bit_same_outside
                    touched_2
                    now_2
                    (combine_bit operator kept touched_2 gift_2 now_2))
                  (bit_same_outside
                    touched_3
                    now_3
                    (combine_bit operator False touched_3 gift_3 now_3)))
                (bit_only_touched operator kept touched_1 gift_1 now_1)
                (and_true
                  (bit_same_outside
                    touched_2
                    now_2
                    (combine_bit operator kept touched_2 gift_2 now_2))
                  (bit_same_outside
                    touched_3
                    now_3
                    (combine_bit operator False touched_3 gift_3 now_3))
                  (bit_only_touched operator kept touched_2 gift_2 now_2)
                  (bit_only_touched operator False touched_3 gift_3 now_3))
          }
      }
  }

theorem bit_only_touched
      (operator : Operator) (kept : Bool) (touched : Bool) (gift : Bool) (now : Bool)
    : IsTrue (bit_same_outside touched now (combine_bit operator kept touched gift now)) =
  match touched {
    True ↦ Proved;
    False ↦
      match now {
        True ↦ Proved;
        False ↦ Proved
      }
  }
```

The host takes and gives a mode as a number.

```ken
fn mode_number (mode : ModeBits) : Int =
  match mode {
    MkModeBits s u g o ↦
      add_int
        (mul_int 64 (add_int (mul_int 8 (three_number s)) (three_number u)))
        (add_int (mul_int 8 (three_number g)) (three_number o))
  }

fn three_number (three : ModeTriple) : Int =
  match three {
    MkModeTriple first second last ↦
      add_int (mul_int 4 (bit first)) (add_int (mul_int 2 (bit second)) (bit last))
  }

fn bit (set : Bool) : Int =
  match set {
    True ↦ 1;
    False ↦ 0
  }
```

## Reading a mode

GNU has two forms of a mode, and `644,u+x` mixes them, so it is invalid:

- **a number** of octal digits, at most 7777;
- **clauses** with commas between them. A clause is any number of the letters
  `ugoa`, and then at least one action. An action is `+`, `-` or `=`, and then
  any number of the letters `rwxXst`, or one of `u`, `g` and `o`.

A clause without `u`, `g`, `o` or `a` stands for everybody, but the bits of the
umask are left alone. The umask has no other bits than those of `r`, `w` and `x`.
So an action that names only `s` and `t`, or nothing, means what it means with
`a`: `+t` is `a+t`, and `=` is `a=`. For any other action, `NeedsUmask` holds the
first one, which the message names. The whole mode is read even so, since GNU's
answer to a mistake further on is that the mode is invalid.

**A number after the sign** ends such a clause, as in `+111` or `=644`. It does
not depend on the umask, so it is carried out.

```ken
data Reading = Invalid | NeedsUmask Bytes | Actions (List Action)

fn read_mode (mode : Bytes) : Reading =
  let octets : List UInt8 =
    bytes_to_list mode
  in
    match starts_with_digit octets {
      False ↦ read_clause nobody octets;
      True ↦
        match all_digits octets {
          False ↦ Invalid;
          True ↦
            read_number
              (match leq_int 5 (bytes_length mode) {
                True ↦ Replace;
                False ↦ Assign
              })
              0
              octets
        }
    }

fn numeric (operator : Operator) (number : Int) (later : Reading) : Reading =
  match mode_bits_from_int number {
    None ↦ Invalid;
    Some bits ↦ preceded (MkAction operator all_bits (Fixed bits False)) later
  }

fn preceded (action : Action) (later : Reading) : Reading =
  match later {
    Invalid ↦ Invalid;
    NeedsUmask clause ↦ NeedsUmask clause;
    Actions actions ↦ Actions (Cons Action action actions)
  }

-- The digits of a number, and the clauses after them. `so_far` is the value of
-- the digits before.
fn read_number (operator : Operator) (so_far : Int) (octets : List UInt8) : Reading =
  match octets {
    Nil ↦ numeric operator so_far (Actions (Nil Action));
    Cons octet rest ↦
      match is_digit octet {
        True ↦
          read_number
            operator
            (add_int (mul_int 8 so_far) (sub_int (uint8_to_int octet) 48))
            rest;
        False ↦
          match octet {
            44 ↦ numeric operator so_far (read_clause nobody rest);
            _ ↦ Invalid
          }
      }
  }

fn is_digit (octet : UInt8) : Bool =
  bool_and (leq_int 48 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 55)

fn starts_with_digit (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet _ ↦ is_digit octet
  }

fn all_digits (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons octet rest ↦ bool_and (is_digit octet) (all_digits rest)
  }

-- Whether a clause names the owner, the group and the others.
data Who = MkWho Bool Bool Bool

const nobody : Who = MkWho False False False

const everybody : Who = MkWho True True True

fn touched_by (who : Who) : ModeBits =
  match who {
    MkWho u g o ↦
      MkModeBits
        (MkModeTriple u g o)
        (MkModeTriple u u u)
        (MkModeTriple g g g)
        (MkModeTriple o o o)
  }

fn is_nobody (who : Who) : Bool =
  match who {
    MkWho u g o ↦ bool_not (bool_or u (bool_or g o))
  }

fn read_clause (who : Who) (octets : List UInt8) : Reading =
  match octets {
    Nil ↦ Invalid;
    Cons octet rest ↦
      match who {
        MkWho u g o ↦
          match octet {
            117 ↦ read_clause (MkWho True g o) rest;
            103 ↦ read_clause (MkWho u True o) rest;
            111 ↦ read_clause (MkWho u g True) rest;
            97 ↦ read_clause (MkWho True True True) rest;
            _ ↦ read_action who octet rest
          }
      }
  }

fn operator_of (octet : UInt8) : Option Operator =
  match octet {
    43 ↦ Some Operator Add;
    45 ↦ Some Operator Remove;
    61 ↦ Some Operator Assign;
    _ ↦ None Operator
  }

fn read_action (who : Who) (sign : UInt8) (octets : List UInt8) : Reading =
  match operator_of sign {
    None ↦ Invalid;
    Some operator ↦
      match bool_and (is_nobody who) (starts_with_digit octets) {
        False ↦ read_gift who sign operator octets;
        True ↦ read_number (and_clears operator) 0 octets
      }
  }

fn and_clears (operator : Operator) : Operator =
  match operator {
    Assign ↦ Replace;
    Add ↦ Add;
    Remove ↦ Remove;
    Replace ↦ Replace
  }

fn read_gift (who : Who) (sign : UInt8) (operator : Operator) (octets : List UInt8) : Reading =
  match octets {
    Nil ↦ read_letters who operator no_bits False (Cons UInt8 sign (Nil UInt8)) octets;
    Cons octet rest ↦
      match class_of octet {
        Some whose ↦
          end_action
            who
            (MkAction operator (touched_by who) (CopyOf whose))
            (Cons UInt8 sign (Cons UInt8 octet (Nil UInt8)))
            rest;
        None ↦ read_letters who operator no_bits False (Cons UInt8 sign (Nil UInt8)) octets
      }
  }

fn class_of (octet : UInt8) : Option Class =
  match octet {
    117 ↦ Some Class Owner;
    103 ↦ Some Class Group;
    111 ↦ Some Class Other;
    _ ↦ None Class
  }

-- `text` is the action as it was written, up to here.
fn read_letters
      (who : Who)
      (operator : Operator)
      (bits : ModeBits)
      (conditional : Bool)
      (text : List UInt8)
      (octets : List UInt8)
    : Reading =
  match octets {
    Nil ↦
      end_action who (MkAction operator (touched_by who) (Fixed bits conditional)) text octets;
    Cons octet rest ↦
      match letter_bits octet {
        Some more ↦
          read_letters who operator (either bits more) conditional (with_last text octet) rest;
        None ↦
          match octet {
            88 ↦ read_letters who operator bits True (with_last text octet) rest;
            _ ↦
              end_action
                who
                (MkAction operator (touched_by who) (Fixed bits conditional))
                text
                octets
          }
      }
  }

fn letter_bits (octet : UInt8) : Option ModeBits =
  match octet {
    114 ↦ Some ModeBits (every_class (MkModeTriple True False False));
    119 ↦ Some ModeBits (every_class (MkModeTriple False True False));
    120 ↦ Some ModeBits all_execute;
    115 ↦ Some ModeBits (MkModeBits (MkModeTriple True True False) no_three no_three no_three);
    116 ↦ Some ModeBits (MkModeBits (MkModeTriple False False True) no_three no_three no_three);
    _ ↦ None ModeBits
  }

fn with_last (octets : List UInt8) (last : UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 last (Nil UInt8);
    Cons first rest ↦ Cons UInt8 first (with_last rest last)
  }

fn end_action
      (who : Who) (action : Action) (text : List UInt8) (octets : List UInt8)
    : Reading =
  let later : Reading =
    match octets {
      Nil ↦ Actions (Nil Action);
      Cons octet rest ↦
        match octet {
          44 ↦ read_clause nobody rest;
          _ ↦ read_action who octet rest
        }
    }
  in
    match is_nobody who {
      False ↦ preceded action later;
      True ↦
        match action {
          MkAction operator _ gift ↦
            match gives_no_permission gift {
              True ↦ preceded (MkAction operator (touched_by everybody) gift) later;
              False ↦
                match later {
                  Invalid ↦ Invalid;
                  NeedsUmask _ ↦ NeedsUmask (list_to_bytes text);
                  Actions _ ↦ NeedsUmask (list_to_bytes text)
                }
            }
        }
    }

-- Whether an action names none of `r`, `w`, `x` and `X`, and no class.
fn gives_no_permission (gift : Gift) : Bool =
  match gift {
    CopyOf _ ↦ False;
    Fixed bits conditional ↦
      match bits {
        MkModeBits _ u g o ↦
          bool_not (bool_or conditional (bool_or (has_any u) (bool_or (has_any g) (has_any o))))
      }
  }

fn has_any (three : ModeTriple) : Bool =
  match three {
    MkModeTriple first second last ↦ bool_or first (bool_or second last)
  }
```

## Operands

An operand goes to the host as it was written, but that slashes at its end become
one, as in GNU's messages. The host follows a link that stays in the working
directory, refuses a path that leaves it, and takes `f/` for an error if `f` is
no directory.

**An empty operand never reaches the host**, which would take it for the working
directory. GNU finds no such file.

A link that leads nowhere has a message of its own, unless there is a slash after
it:

    chmod: cannot operate on dangling symlink 'dl'

```ken
proc change_operand
      (job : Job) (name : Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match name {
    b"" ↦ inaccessible job name IOError.NotFound status;
    _ ↦
      match job {
        MkJob cap _ _ limit ↦
          host_bind
            AFull
            (Result IOError Entry)
            Status
            (look cap name)
            (λfound.
              match found {
                Err reason ↦ inaccessible job name reason status;
                Ok entry ↦
                  match entry {
                    File directory mode ↦
                      change_entry job limit limit name Asked directory mode status;
                    Link ↦
                      host_bind
                        AFull
                        (Result IOError Entry)
                        Status
                        (follow cap name)
                        (λled. change_target job name led status)
                  }
              })
      }
  }

proc change_target
      (job : Job) (name : Bytes) (led : Result IOError Entry) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match led {
    Err reason ↦
      match has_errno 2 reason {
        True ↦
          fail
            job
            name
            (bytes_concat
              b"cannot operate on dangling symlink "
              (shell_escape_always_bytes name))
            status;
        False ↦ inaccessible job name reason status
      };
    Ok entry ↦
      match entry {
        Link ↦ inaccessible job name input_output status;
        File directory mode ↦
          match job {
            MkJob _ _ _ limit ↦
              change_entry job limit limit name AskedLink directory mode status
          }
      }
  }

fn has_errno (number : Int) (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

const input_output : IOError = IOError.Other 5

-- A link, or something else: whether it is a directory, and its mode.
data Entry = Link | File Bool ModeBits

fn entry_of (metadata : FileMetadata) : Result IOError Entry =
  match metadata_kind metadata {
    FileKind.KSymlink ↦ Ok IOError Entry Link;
    FileKind.KDirectory ↦ file_entry True metadata;
    FileKind.KFile ↦ file_entry False metadata;
    FileKind.KOther ↦ file_entry False metadata;
    FileKind.KFifo ↦ file_entry False metadata;
    FileKind.KSocket ↦ file_entry False metadata;
    FileKind.KBlockDevice ↦ file_entry False metadata;
    FileKind.KCharDevice ↦ file_entry False metadata
  }

-- A host that does not tell the mode leaves nothing to start from.
fn file_entry (directory : Bool) (metadata : FileMetadata) : Result IOError Entry =
  match metadata_mode metadata {
    None ↦ Err IOError Entry IOError.Unsupported;
    Some number ↦
      match mode_bits_from_int number {
        None ↦ Err IOError Entry IOError.Unsupported;
        Some mode ↦ Ok IOError Entry (File directory mode)
      }
  }

-- What the entry itself is.
proc look (cap : Cap AFull) (name : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  host_bind
    AFull
    (Result FileError FileMetadata)
    (Result IOError Entry)
    (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap name))
    (λfound.
      host_pure
        AFull
        (Result IOError Entry)
        (match found {
          Err problem ↦ Err IOError Entry (cause problem);
          Ok metadata ↦ entry_of metadata
        }))

-- What a link leads to. Opening for metadata needs no permission on the file.
proc follow (cap : Cap AFull) (name : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  let failed : Result IOError Entry =
    Err IOError Entry input_output
  in
    host_bind
      AFull
      (Result FileError (ResourceBracketResult (Result IOError Entry) (Result IOError Entry)))
      (Result IOError Entry)
      (withResource
        AFull
        (Result IOError Entry)
        (Result IOError Entry)
        cap
        name
        ResourceOpenMode.ResourceMetadata
        (λfile.
          host_bind
            AFull
            (Result ResourceError FileMetadata)
            (ResourceBodyResult (Result IOError Entry) (Result IOError Entry))
            (resourceMetadata AFull file)
            (λfound.
              as_error
                (Result IOError Entry)
                (match found {
                  Err _ ↦ failed;
                  Ok metadata ↦ entry_of metadata
                }))))
      (λopened.
        host_pure
          AFull
          (Result IOError Entry)
          (match opened {
            Err problem ↦ Err IOError Entry (cause problem);
            Ok bracket ↦ body_value (Result IOError Entry) failed bracket
          }))

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }

fn one_last_slash (name : Bytes) : Bytes = list_to_bytes (one_slash_at_end (bytes_to_list name))

fn one_slash_at_end (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match is_slash octet {
        False ↦ Cons UInt8 octet (one_slash_at_end rest);
        True ↦ slash_before octet (one_slash_at_end rest)
      }
  }

fn slash_before (slash : UInt8) (rest : List UInt8) : List UInt8 =
  match rest {
    Nil ↦ Cons UInt8 slash rest;
    Cons next more ↦
      match more {
        Nil ↦
          match is_slash next {
            True ↦ rest;
            False ↦ Cons UInt8 slash rest
          };
        Cons _ _ ↦ Cons UInt8 slash rest
      }
  }

fn is_slash (octet : UInt8) : Bool = eq_int (uint8_to_int octet) 47
```

A `withResource` or `withDirectory` whose release fails keeps the body's error but
not its value, so every body returns its result as an error.

```ken
fn as_error (r : Type) (value : r) : HostIO AFull (ResourceBodyResult r r) =
  host_pure AFull (ResourceBodyResult r r) (ResourceBodyErr r r value)

fn body_value (r : Type) (lost : r) (bracket : ResourceBracketResult r r) : r =
  match bracket {
    ResourceBracketOk value ↦ value;
    ResourceBracketBodyError value ↦ value;
    ResourceBracketReleaseError _ ↦ lost;
    ResourceBracketBodyAndReleaseError value _ ↦ value
  }
```

## Changing an entry

`change_entry` serves an operand and an entry of a tree alike. It asks the host
for the change even if the mode stays the same, since GNU does so and reports a
file that belongs to somebody else.

**The working directory itself cannot be changed.** The host answers `Invalid
argument`. If its mode is already the right one, there is nothing to change, and
the tool goes on as if it had done so.

**A directory is changed before its contents are read.** `chmod -R u+rx d` can
therefore open a closed tree from the top down, and `chmod -R u-rx d` stops at
`d`, which nobody can read any more. A directory that could not be changed is
still walked.

**The host may leave a bit out.** If the group of a file is not one of the user's,
the host drops the set-group-ID bit without an error. So after a change to a mode
with one of the first three bits, `-v` and `-c` look at the file again, as GNU
does. The mode found then decides whether anything changed. The line still names
the mode that was asked for:

    mode of 't' retained as 2620 (rw--wS---)

A second look that fails is reported, and the mode counts as retained. The exit
code stays 0. This happens to a name that goes through the directory it changes,
such as `d/.` or a link `d/s` to `.`, when the new mode of `d` closes it:

    chmod: getting new attributes of 'd/s': Permission denied

The second look goes by the name again. If another process has put another file in
its place, the line is about the change and the mode of the other file. If that is a
link, in a tree or where a file was an operand, the second look counts as failed,
with `Too many levels of symbolic links`. GNU looks at what the link leads to.

```ken
-- Where a name comes from: it is an operand that is no link, or a link whose
-- target is changed, or an entry of a tree.
data Place = Asked | AskedLink | InTree

data Change = Changed | NotChanged IOError | IsLink

proc change_entry
      (job : Job)
      (rounds : Nat)
      (levels : Nat)
      (name : Bytes)
      (place : Place)
      (directory : Bool)
      (before : ModeBits)
      (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match job {
    MkJob cap options actions _ ↦
      let
        after : ModeBits = changed_mode directory actions before;
        walked : Status → HostIO AFull Status =
          λnext.
            match bool_and directory (recursive options) {
              False ↦ host_pure AFull Status next;
              True ↦ walk job rounds levels name next
            }
      in
        host_bind
          AFull
          Change
          Status
          (change cap place name after)
          (λdone.
            match done {
              IsLink ↦ leave_link options name status;
              Changed ↦
                host_bind
                  AFull
                  Status
                  Status
                  (tell_done job place name before after status)
                  walked;
              NotChanged reason ↦
                host_bind
                  AFull
                  Status
                  Status
                  (tell_not_done job name before after reason status)
                  walked
            })
  }

-- Changes an entry of a tree only if it is no link. The host says `Unsupported` for
-- a link, but a file system without modes can say so too. So the tool looks again.
proc change
      (cap : Cap AFull) (place : Place) (name : Bytes) (mode : ModeBits)
    : HostIO AFull Change
    visits [FS] =
  match place {
    Asked ↦ change_followed cap name mode;
    AskedLink ↦ change_followed cap name mode;
    InTree ↦
      host_bind
        AFull
        (Result FileError Unit)
        Change
        (host_fs
          AFull
          (Result FileError Unit)
          (change_entry_mode AFull cap name (mode_number mode)))
        (λdone.
          match done {
            Ok _ ↦ host_pure AFull Change Changed;
            Err problem ↦
              match has_errno 95 (cause problem) {
                False ↦ host_pure AFull Change (NotChanged (cause problem));
                True ↦
                  host_bind
                    AFull
                    (Result IOError Entry)
                    Change
                    (look cap name)
                    (λseen. host_pure AFull Change (refused_for (cause problem) seen))
              }
          })
  }

proc change_followed
      (cap : Cap AFull) (name : Bytes) (mode : ModeBits)
    : HostIO AFull Change
    visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    Change
    (host_fs AFull (Result FileError Unit) (change_mode AFull cap name (mode_number mode)))
    (λdone.
      host_pure
        AFull
        Change
        (match done {
          Ok _ ↦ Changed;
          Err problem ↦ NotChanged (cause problem)
        }))

fn refused_for (reason : IOError) (seen : Result IOError Entry) : Change =
  match seen {
    Err _ ↦ NotChanged reason;
    Ok entry ↦
      match entry {
        Link ↦ IsLink;
        File _ _ ↦ NotChanged reason
      }
  }

proc leave_link
      (options : Options) (name : Bytes) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match verbose options {
    False ↦ host_pure AFull Status status;
    True ↦
      announce
        (around
          b"neither symbolic link "
          (shell_escape_always_bytes name)
          b" nor referent has been changed\n")
        status
  }

proc tell_done
      (job : Job)
      (place : Place)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match job {
    MkJob cap options _ _ ↦
      match bool_and (reports options) (has_first_bits after) {
        False ↦ tell_change job name (same_mode before after) before after status;
        True ↦
          host_bind
            AFull
            (Result IOError Entry)
            Status
            (match place {
              Asked ↦ look cap name;
              AskedLink ↦ follow cap name;
              InTree ↦ look cap name
            })
            (λseen. tell_seen job name before after seen status)
      }
  }

proc tell_not_done
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (reason : IOError)
      (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match bool_and (same_mode before after) (has_errno 22 reason) {
    True ↦ tell_change job name True before after status;
    False ↦ tell_failure job name before after reason status
  }

fn same_mode (one : ModeBits) (other : ModeBits) : Bool =
  eq_int (mode_number one) (mode_number other)

fn has_first_bits (mode : ModeBits) : Bool =
  match mode {
    MkModeBits s _ _ _ ↦ has_any s
  }

proc tell_seen
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (seen : Result IOError Entry)
      (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match seen {
    Err reason ↦ tell_unseen job name before after (io_error_text reason) status;
    Ok entry ↦
      match entry {
        Link ↦ tell_unseen job name before after (errno_text 40) status;
        File _ found ↦ tell_change job name (same_mode found before) before after status
      }
  }

proc tell_unseen
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (reason : Bytes)
      (status : Status)
    : HostIO AFull Status
    visits [Console] =
  host_bind
    AFull
    Status
    Status
    (warn job (because b"getting new attributes of " name reason) status)
    (λnext. tell_change job name True before after next)
```

## Walking a tree

**Two things keep the walk inside the tree:**

- `file_metadata` describes a link itself, so a link among the entries is never
  taken for what it leads to. It is left alone, and `-v` says so.
- The host resolves every name from the working directory and never leaves it.

**An entry that becomes a link.** Another process can put a link in the place of an
entry after the tool has looked at it. `change_entry_mode` does not follow it, and
what it leads to keeps its mode. The tool then goes on as if it had found the link
at first: it does not walk through it, and only `-v` says a word.

**What another process can still redirect.** Every name goes from the working
directory, through the directories above the entry. If one of those is replaced by a
link, the names below it lead through the link, and so does the reading of a
directory that is replaced after its change. The entries there are then changed. They
are inside the working directory, since the host never leaves it. It takes the right
to write to a directory of the tree. A tree that others may write to is therefore not
safe to change with `-R` while they work in it.

The walk is a recursion on a count of levels: 4096 times 4098 of them, or
16,785,408. A deeper directory would be reported with `File name too long`, and
the exit code would be 1. No real run gets there. Under `ken run` a level took 0.35
seconds of processor time in a tree of 50 levels, and 0.54 seconds in one of 200,
since a longer path takes longer to resolve. Even at 0.35 seconds, the bound is 68
days away.

A `Nat` is unary, and the interpreter builds a constant again at each use. So
`main` builds `bound` once, and `rounds` counts how often `levels` starts again
from it.

```ken
const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const bound : Nat = mul sixty_four sixty_four

proc walk
      (job : Job) (rounds : Nat) (levels : Nat) (directory : Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match job {
    MkJob cap _ _ limit ↦
      host_bind
        AFull
        Listing
        Status
        (list_directory cap limit directory)
        (λlisting.
          match listing {
            Unread reason ↦
              fail job directory (because b"cannot read directory " directory reason) status;
            Names names ↦
              match levels {
                Suc fewer ↦ change_entries job rounds fewer directory names status;
                Zero ↦
                  match rounds {
                    Suc left ↦ change_entries job left limit directory names status;
                    Zero ↦
                      fail
                        job
                        directory
                        (because b"cannot access " directory (errno_text 36))
                        status
                  }
              }
          })
  }

proc change_entries
      (job : Job)
      (rounds : Nat)
      (levels : Nat)
      (directory : Bytes)
      (names : List Bytes)
      (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match names {
    Nil ↦ host_pure AFull Status status;
    Cons first rest ↦
      let name : Bytes =
        inside directory first
      in
        host_bind
          AFull
          Status
          Status
          (match job {
            MkJob cap options _ _ ↦
              host_bind
                AFull
                (Result IOError Entry)
                Status
                (look cap name)
                (λfound.
                  match found {
                    Err reason ↦ inaccessible job name reason status;
                    Ok entry ↦
                      match entry {
                        File is_directory mode ↦
                          change_entry job rounds levels name InTree is_directory mode status;
                        Link ↦ leave_link options name status
                      }
                  })
          })
          (λnext. change_entries job rounds levels directory rest next)
  }

fn inside (directory : Bytes) (name : Bytes) : Bytes =
  match ends_in_slash (bytes_to_list directory) {
    True ↦ bytes_concat directory name;
    False ↦ around directory b"/" name
  }

fn ends_in_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match rest {
        Nil ↦ is_slash octet;
        Cons _ _ ↦ ends_in_slash rest
      }
  }
```

## Reading a directory

`readDirectoryBatch` returns the entries from one kernel `getdents64` fill,
without `.` and `..`, until it returns `DirectoryEnd`
(`spec/30-surface/38-ffi-io.md` section 1.14.2). All names are read, and the
directory is closed, before the first entry is changed: the walk holds one
directory open at a time. The names keep the host's order.

The loop is bounded like the walk, but for the batches of one directory: 4096
times 4097 of them, or 16,781,312. A larger directory would be reported with
`File too large`, and the exit code would be 1. Under `ken run` a batch took 0.06
seconds of processor time with 117 names of 250 octets in it, and longer with
1,024 short ones, so the bound is 11 days away.

```ken
data Listing = Names (List Bytes) | Unread Bytes

proc list_directory
      (cap : Cap AFull) (limit : Nat) (path : Bytes)
    : HostIO AFull Listing
    visits [FS] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult Listing Listing))
    Listing
    (withDirectory
      AFull
      Listing
      Listing
      cap
      path
      (λdir. read_names dir limit limit limit (Nil Bytes)))
    (λopened.
      host_pure
        AFull
        Listing
        (match opened {
          Err problem ↦ Unread (io_error_text (cause problem));
          Ok bracket ↦ body_value Listing (Unread (io_error_text input_output)) bracket
        }))

-- `names` holds the names so far, newest first.
proc read_names
      (dir : DirectoryHandle) (limit : Nat) (rounds : Nat) (batches : Nat) (names : List Bytes)
    : HostIO AFull (ResourceBodyResult Listing Listing)
    visits [FS] =
  match batches {
    Zero ↦
      match rounds {
        Zero ↦ as_error Listing (Unread (errno_text 27));
        Suc left ↦ read_names dir limit left limit names
      };
    Suc fewer ↦
      host_bind
        AFull
        (Result ResourceError DirectoryProgress)
        (ResourceBodyResult Listing Listing)
        (readDirectoryBatch AFull dir)
        (λread.
          match read {
            Err problem ↦ as_error Listing (Unread (resource_reason problem));
            Ok progress ↦
              match progress {
                DirectoryProgress.DirectoryEnd ↦
                  as_error Listing (Names (in_order names (Nil Bytes)));
                DirectoryProgress.DirectoryEntries entries ↦
                  read_names dir limit rounds fewer (with_names entries names)
              }
          })
  }

fn with_names (entries : List DirEntry) (names : List Bytes) : List Bytes =
  match entries {
    Nil ↦ names;
    Cons entry rest ↦
      match entry {
        DirEntry.MkDirEntry name _ ↦ with_names rest (Cons Bytes name names)
      }
  }

fn in_order (newest : List Bytes) (later : List Bytes) : List Bytes =
  match newest {
    Nil ↦ later;
    Cons name older ↦ in_order older (Cons Bytes name later)
  }

fn resource_reason (problem : ResourceError) : Bytes =
  match resource_io_error problem {
    Some reason ↦ io_error_text reason;
    None ↦ b"Unrecognized error"
  }
```

## Messages

What `-v` and `-c` say goes to stdout, and a failure to stderr with the C
library's reason. Under `-v` a failure has a line on stdout as well:

    mode of 'f' changed from 0744 (rwxr--r--) to 0700 (rwx------)
    mode of 'f' retained as 0700 (rwx------)
    failed to change mode of 'f' from 0644 (rw-r--r--) to 0600 (rw-------)
    'nope' could not be accessed

A name is quoted as a shell word, always in quotes, with
`shell_escape_always_bytes`. `-f` leaves out the message on stderr. It does not
change the line on stdout or the exit code.

```ken
proc tell_change
      (job : Job)
      (name : Bytes)
      (same : Bool)
      (before : ModeBits)
      (after : ModeBits)
      (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match job {
    MkJob _ options _ _ ↦
      match options {
        MkOptions _ report _ _ ↦
          let mode_of : Bytes =
            bytes_concat b"mode of " (shell_escape_always_bytes name)
          in
            match same {
              True ↦
                match report {
                  Silent ↦ host_pure AFull Status status;
                  Changes ↦ host_pure AFull Status status;
                  Everything ↦
                    announce
                      (around mode_of b" retained as " (bytes_concat (in_full after) b"\n"))
                      status
                };
              False ↦
                match report {
                  Silent ↦ host_pure AFull Status status;
                  Changes ↦ announce (around mode_of b" changed" (from_to before after)) status;
                  Everything ↦
                    announce (around mode_of b" changed" (from_to before after)) status
                }
            }
      }
  }

proc tell_failure
      (job : Job)
      (name : Bytes)
      (before : ModeBits)
      (after : ModeBits)
      (reason : IOError)
      (status : Status)
    : HostIO AFull Status
    visits [Console] =
  fail_with
    job
    (because b"changing permissions of " name (io_error_text reason))
    (around
      b"failed to change mode of "
      (shell_escape_always_bytes name)
      (from_to before after))
    status

fn from_to (before : ModeBits) (after : ModeBits) : Bytes =
  bytes_concat (bytes_concat b" from " (in_full before)) (around b" to " (in_full after) b"\n")

-- A mode in four digits, and in letters.
fn in_full (mode : ModeBits) : Bytes =
  bytes_concat (four_digits (mode_octal mode)) (around b" (" (letters_of mode) b")")

fn four_digits (digits : Bytes) : Bytes =
  match bytes_length digits {
    1 ↦ bytes_concat b"000" digits;
    2 ↦ bytes_concat b"00" digits;
    3 ↦ bytes_concat b"0" digits;
    _ ↦ digits
  }

-- `mode_symbolic` puts a letter for the kind of file first.
fn letters_of (mode : ModeBits) : Bytes =
  match bytes_to_list (mode_symbolic FileKind.KFile mode) {
    Nil ↦ b"";
    Cons _ rest ↦ list_to_bytes rest
  }

proc inaccessible
      (job : Job) (name : Bytes) (reason : IOError) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  fail job name (because b"cannot access " name (io_error_text reason)) status

proc fail
      (job : Job) (name : Bytes) (message : Bytes) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  fail_with
    job
    message
    (bytes_concat (shell_escape_always_bytes name) b" could not be accessed\n")
    status

-- The message for stderr, but not under -f.
proc warn
      (job : Job) (message : Bytes) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match job {
    MkJob _ options _ _ ↦
      match quiet options {
        True ↦ host_pure AFull Status status;
        False ↦
          host_bind
            AFull
            (Result IOError Unit)
            Status
            (report_problem (around b"chmod: " message b"\n"))
            (λ_.
              host_pure
                AFull
                Status
                (match status {
                  MkStatus failed output ↦ MkStatus failed (after_message output)
                }))
      }
  }

-- The message for stderr, and the line for stdout under -v.
proc fail_with
      (job : Job) (message : Bytes) (line : Bytes) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match job {
    MkJob _ options _ _ ↦
      host_bind
        AFull
        Status
        Status
        (warn
          job
          message
          (match status {
            MkStatus _ output ↦ MkStatus True output
          }))
        (λnext.
          match verbose options {
            False ↦ host_pure AFull Status next;
            True ↦ announce line next
          })
  }

proc announce (line : Bytes) (status : Status) : HostIO AFull Status visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Status
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout line))
    (λwritten.
      host_pure
        AFull
        Status
        (match status {
          MkStatus failed output ↦ MkStatus failed (after_write written output)
        }))

proc report_problem (text : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stderr text)

fn because (what : Bytes) (name : Bytes) (reason : Bytes) : Bytes =
  bytes_concat (around what (shell_escape_always_bytes name) b": ") reason

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

## Exit codes

- **0:** The host carried out every change, to every FILE and under `-R` to
  everything in it but the links. It may still have [left a set-group-ID bit
  out](#changing-an-entry).
- **1:** Something could not be changed, looked at or read, and stderr says so
  unless `-f` was given; the rest was still changed. Or an option or the mode was
  refused, or there was no FILE, and nothing was changed. Or a line could not be
  written to stdout, and stderr ends with `chmod: write error: REASON`.

GNU gives the reason for a failed write only if it is still known at the end.
A message on stderr after the last lost line makes GNU forget it, and the line
is then `chmod: write error`.

```ken
proc finish (status : Status) : HostIO AFull ExitCode visits [Console] =
  match status {
    MkStatus failed output ↦
      match write_error_text output {
        Some problem ↦ say (around b"chmod: " problem b"\n");
        None ↦
          host_pure
            AFull
            ExitCode
            (match failed {
              True ↦ ExitCode.Failure 1;
              False ↦ ExitCode.Success
            })
      }
  }

proc misuse (problem : Bytes) : HostIO AFull ExitCode visits [Console] =
  say (around b"chmod: " problem b"\nTry 'chmod --help' for more information.\n")

-- Writes `text` to stderr and exits with 1. A failure to write it is not
-- reported.
proc say (text : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (report_problem text)
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each but the last has a test row.

- **`r`, `w`, `x`, `X` or a class without `u`, `g`, `o` or `a` before it**, such as
  `+x`, `-w` or `=u`, is refused, and nothing is changed. GNU leaves the bits of the
  umask alone. A Ken program cannot read the umask, and the tool does not guess it:

      chmod: '+x' depends on the umask, which is unknown here; write 'a+x' to ignore it

  With a usual umask, `a+x` gives what `+x` gives, but `a+w` gives more than `+w`:
  it lets everybody write.
- **The working directory itself.** `chmod 700 .` fails with `Invalid argument`
  unless `.` has that mode already. So does a link to it. With `-R` its contents
  are changed all the same. Run the tool one directory higher to change it.
- **Only paths under the working directory.** An absolute operand, one with a `..`,
  and one that a link leads out of the directory fail with `Capability denied`.
- **An entry that another process replaces by a link** during `-R`. Both leave the
  link and what it leads to alone. If the entry was a directory, GNU also reports
  `cannot read directory 'd/s': Not a directory` and exits 1.
- **A file system without modes.** The tool reports `changing permissions of 'f':
  Operation not supported` and exits 1. GNU takes the entry for a link, says nothing
  without `-v`, and exits 0.
- **Other options.** `-h`, `-H`, `-L`, `-P` and every long option, `--reference` and
  `--help` included, are refused in the words GNU has for an option that it does
  not know. `-H` is how `-R` works here and in GNU without it.
- **A pipe whose reader has gone.** Both change everything. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool reports
  `write error: Broken pipe` and exits 1, as GNU does where SIGPIPE is ignored.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **The order of a large directory.** The entries of a directory are changed in the
  host's order. GNU does the same up to 10,000 entries. From 10,001 it goes by inode
  numbers on ext4, and keeps the host's order on tmpfs. The modes and the exit code
  are the same, and only the order of the messages differs. There is no row: an
  entry takes the tool 0.13 seconds, so one would take 22 minutes.

## Authoring findings

- **The umask is out of reach.** A tool that makes a file can learn it from the
  mode of that file, but `chmod` makes none.
- **A directory cannot be opened without following a link.** `withDirectory` follows
  one under `FollowWithinScope`, which `chmod 600 l` needs, and a program declares
  one policy for all it does. An open that leaves a link alone, and names that go
  from an open directory, would close the gap that [the walk](#walking-a-tree)
  describes.
- **The native build.** `ken native-build` was stopped after 20 minutes, with no
  program and no refusal, as with `examples/head` and `examples/wc`. The cause is
  not known. The tool runs under `ken run` and makes no native claim.
- **Reading a directory is written here again.** `du`, `ls` and `rm` have the same
  loop.
