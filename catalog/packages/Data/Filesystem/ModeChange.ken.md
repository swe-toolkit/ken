# A change of a file's mode

`Data.Filesystem.ModeChange` reads the mode that a user gives to `chmod` or
`install -m`, such as `644` or `u+x,go-w`, and applies it to the twelve bits of a
file's mode.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A tool that gets a mode wrong can open a private file to everybody. The language
of modes is small, but it has corners: `X` looks at the file, `g=u` copies bits,
and a directory keeps two of its bits when a file would lose them. So the tools
that take a mode share this one reader, and one law says which bits an action
leaves alone.

## Definition

A mode has twelve bits, which `ModeBits` holds in four threes: set-user-ID,
set-group-ID and sticky, then read, write and execute for the owner, the group
and the others. A mode that a user gives is a list of actions, and each works on
what the one before it left.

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
import Core.Classes.LawfulClasses (IsTrue, and_true, bool_and, bool_eq, bool_not, bool_or)

import Core.Logic.Transport (cong, trans)

import Data.Collections.List (list_append)

import Data.Filesystem.ModeText
  (MkModeBits, MkModeTriple, ModeBits, ModeTriple, mode_bits_from_int)

pub data Action = MkAction Operator ModeBits Gift

-- `Replace` assigns, and clears the two bits of a directory too.

pub data Operator = Add | Remove | Assign | Replace

-- Fixed bits, with `X` or without, or the bits of a class.

pub data Gift = Fixed ModeBits Bool | CopyOf Class

pub data Class = Owner | Group | Other

export MkAction, Add, Remove, Assign, Replace, Fixed, CopyOf, Owner, Group, Other

pub fn changed_mode (directory : Bool) (actions : List Action) (mode : ModeBits) : ModeBits =
  match actions {
    Nil ↦ mode;
    Cons action rest ↦ changed_mode directory rest (act directory action mode)
  }

pub fn act (directory : Bool) (action : Action) (mode : ModeBits) : ModeBits =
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

pub const no_bits : ModeBits = MkModeBits no_three no_three no_three no_three

pub const all_bits : ModeBits = MkModeBits all_three all_three all_three all_three

const all_execute : ModeBits = every_class (MkModeTriple False False True)

fn every_class (three : ModeTriple) : ModeBits = MkModeBits no_three three three three
```

The host takes and gives a mode as a number.

```ken
pub fn mode_number (mode : ModeBits) : Int =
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

### Reading a mode

GNU has two forms of a mode, and `644,u+x` mixes them, so it is no mode:

- **a number** of octal digits, at most 7777;
- **clauses** with commas between them. A clause is any number of the letters
  `ugoa`, and then at least one action. An action is `+`, `-` or `=`, and then
  any number of the letters `rwxXst`, or one of `u`, `g` and `o`.

A clause without `u`, `g`, `o` or `a` stands for everybody, but `chmod` leaves
alone the bits of the umask. The umask has no other bits than those of `r`, `w`
and `x`. So an action that names only `s` and `t`, or nothing, means what it means
with `a`: `+t` is `a+t`, and `=` is `a=`. For any other action, `ModeActions` holds
the text of the first one, and **the actions are those for an empty umask**. A tool
to which the umask matters must not carry them out if there is such a text.

**A number after the sign** ends such a clause, as in `+111` or `=644`. It does
not depend on the umask.

```ken
-- Nothing, or the actions, with the first of them that the umask would limit.

pub data ModeReading = NoMode | ModeActions (Option Bytes) (List Action)

export NoMode, ModeActions

pub fn read_mode (mode : Bytes) : ModeReading =
  let octets : List UInt8 =
    bytes_to_list mode
  in
    match starts_with_digit octets {
      False ↦ read_clause nobody octets;
      True ↦
        match all_digits octets {
          False ↦ NoMode;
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

fn numeric (operator : Operator) (number : Int) (later : ModeReading) : ModeReading =
  match mode_bits_from_int number {
    None ↦ NoMode;
    Some bits ↦ preceded (MkAction operator all_bits (Fixed bits False)) later
  }

fn preceded (action : Action) (later : ModeReading) : ModeReading =
  match later {
    NoMode ↦ NoMode;
    ModeActions limited actions ↦ ModeActions limited (Cons Action action actions)
  }

-- Notes that the umask would limit this action. An earlier note is of a later action.
fn limited_by_umask (action : Bytes) (reading : ModeReading) : ModeReading =
  match reading {
    NoMode ↦ NoMode;
    ModeActions _ actions ↦ ModeActions (Some Bytes action) actions
  }

-- The digits of a number, and the clauses after them. `so_far` is the value of
-- the digits before.
fn read_number (operator : Operator) (so_far : Int) (octets : List UInt8) : ModeReading =
  match octets {
    Nil ↦ numeric operator so_far (ModeActions (None Bytes) (Nil Action));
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
            _ ↦ NoMode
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

fn read_clause (who : Who) (octets : List UInt8) : ModeReading =
  match octets {
    Nil ↦ NoMode;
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

fn read_action (who : Who) (sign : UInt8) (octets : List UInt8) : ModeReading =
  match operator_of sign {
    None ↦ NoMode;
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

fn read_gift
      (who : Who) (sign : UInt8) (operator : Operator) (octets : List UInt8)
    : ModeReading =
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
    : ModeReading =
  match octets {
    Nil ↦
      end_action who (MkAction operator (touched_by who) (Fixed bits conditional)) text octets;
    Cons octet rest ↦
      match letter_bits octet {
        Some more ↦
          read_letters
            who
            operator
            (either bits more)
            conditional
            (list_append UInt8 text (Cons UInt8 octet (Nil UInt8)))
            rest;
        None ↦
          match octet {
            88 ↦
              read_letters
                who
                operator
                bits
                True
                (list_append UInt8 text (Cons UInt8 octet (Nil UInt8)))
                rest;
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

fn end_action
      (who : Who) (action : Action) (text : List UInt8) (octets : List UInt8)
    : ModeReading =
  let later : ModeReading =
    match octets {
      Nil ↦ ModeActions (None Bytes) (Nil Action);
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
                limited_by_umask
                  (list_to_bytes text)
                  (preceded (MkAction operator (touched_by everybody) gift) later)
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

### Modes that begin with nothing

`install -m MODE` and `install -d -m MODE` do not change the mode that a file has.
They work out MODE from no bits at all, so `a+x` is 111. For a directory, which may
be there already, the result counts only for the bits that MODE settles, and the
others stay. So `-d -m u+x` gives the owner of a directory one right more.

**An action settles a bit** if the bit comes out the same whatever it was before.
`g=u` settles the three bits of the group, `u+x` one bit, and an assignment to a
directory leaves the set-user-ID and set-group-ID bits unsettled.

```ken
-- The one action that gives these twelve bits and clears the others.

pub fn replacing (bits : ModeBits) : List Action =
  Cons Action (MkAction Replace all_bits (Fixed bits False)) (Nil Action)

pub fn given_mode (directory : Bool) (actions : List Action) : ModeBits =
  changed_mode directory actions no_bits

pub fn settled_bits (directory : Bool) (actions : List Action) : ModeBits =
  settled_after directory actions no_bits no_bits

-- What an entry has afterwards that has the mode `now`.

pub fn settled_mode (directory : Bool) (actions : List Action) (now : ModeBits) : ModeBits =
  combine Replace False (settled_bits directory actions) (given_mode directory actions) now

-- `mode` is what the actions before gave, and `settled` the bits that they settled.
fn settled_after
      (directory : Bool) (actions : List Action) (mode : ModeBits) (settled : ModeBits)
    : ModeBits =
  match actions {
    Nil ↦ settled;
    Cons action rest ↦
      settled_after
        directory
        rest
        (act directory action mode)
        (either settled (settles directory action mode))
  }

fn settles (directory : Bool) (action : Action) (mode : ModeBits) : ModeBits =
  match action {
    MkAction operator touched gift ↦
      let given : ModeBits =
        gift_bits directory gift mode
      in
        agreeing
          (combine operator directory touched given no_bits)
          (combine operator directory touched given all_bits)
  }

-- The bits that are the same in both.
fn agreeing (left : ModeBits) (right : ModeBits) : ModeBits =
  match left {
    MkModeBits left_s left_u left_g left_o ↦
      match right {
        MkModeBits right_s right_u right_g right_o ↦
          MkModeBits
            (agreeing_three left_s right_s)
            (agreeing_three left_u right_u)
            (agreeing_three left_g right_g)
            (agreeing_three left_o right_o)
      }
  }

fn agreeing_three (left : ModeTriple) (right : ModeTriple) : ModeTriple =
  match left {
    MkModeTriple left_1 left_2 left_3 ↦
      match right {
        MkModeTriple right_1 right_2 right_3 ↦
          MkModeTriple
            (bool_eq left_1 right_1)
            (bool_eq left_2 right_2)
            (bool_eq left_3 right_3)
      }
  }
```

## Using it

`chmod` applies the actions to the mode that the file has, and refuses what depends
on the umask:

```ken example
fn chmod_to (directory : Bool) (text : Bytes) (now : ModeBits) : Option ModeBits =
  match read_mode text {
    NoMode ↦ None ModeBits;
    ModeActions limited actions ↦
      match limited {
        None ↦ Some ModeBits (changed_mode directory actions now);
        Some _ ↦ None ModeBits
      }
  }
```

`install` takes no notice of the umask, and the mode of a new file is the given one:

```ken example
fn mode_of_new_file (text : Bytes) : Option ModeBits =
  match read_mode text {
    NoMode ↦ None ModeBits;
    ModeActions _ actions ↦ Some ModeBits (given_mode False actions)
  }
```

## Laws & proofs

`act::only_touched` states that an action changes no bit but those it may touch,
whatever it gives and whether or not the file is a directory. So `u=rwx` can never
open a file to others. `settled_mode::leaves_the_rest` states it for a whole list:
a bit that no action settles stays as it is.

```ken
-- Whether two modes agree in every bit that is not touched.

pub fn same_outside (touched : ModeBits) (before : ModeBits) (after : ModeBits) : Bool =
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

pub proof only_touched for act
      (directory : Bool)
      (operator : Operator)
      (touched : ModeBits)
      (gift : Gift)
      (mode : ModeBits)
    : IsTrue (same_outside touched mode (act directory (MkAction operator touched gift) mode)) =
  combine_only_touched operator directory touched (gift_bits directory gift mode) mode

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

pub proof leaves_the_rest for settled_mode
      (directory : Bool) (actions : List Action) (now : ModeBits)
    : IsTrue
        (same_outside
          (settled_bits directory actions)
          now
          (settled_mode directory actions now)) =
  combine_only_touched
    Replace
    False
    (settled_bits directory actions)
    (given_mode directory actions)
    now
```

`settled_mode::replaces` states that a mode which clears everything, such as `00755`,
is what the entry has afterwards, whatever it had.

```ken
pub proof replaces for settled_mode
      (directory : Bool) (bits : ModeBits) (now : ModeBits)
    : Equal ModeBits (settled_mode directory (replacing bits) now) bits =
  match bits {
    MkModeBits s u g o ↦
      match now {
        MkModeBits now_s now_u now_g now_o ↦
          four_equal
            (replaced directory s now_s)
            (replaced False u now_u)
            (replaced False g now_g)
            (replaced False o now_o)
            s
            u
            g
            o
            (replaced_is_given directory s now_s)
            (replaced_is_given False u now_u)
            (replaced_is_given False g now_g)
            (replaced_is_given False o now_o)
      }
  }

-- What `settled_mode` does to three of the bits.
fn replaced (kept : Bool) (three : ModeTriple) (now : ModeTriple) : ModeTriple =
  combine_three
    Replace
    False
    (combine_three
      Add
      False
      all_three
      no_three
      (agreeing_three
        (combine_three Replace kept all_three three no_three)
        (combine_three Replace kept all_three three all_three)))
    (combine_three Replace kept all_three three no_three)
    now

theorem replaced_is_given
      (kept : Bool) (three : ModeTriple) (now : ModeTriple)
    : Equal ModeTriple (replaced kept three now) three =
  match three {
    MkModeTriple first second last ↦
      match now {
        MkModeTriple now_1 now_2 now_3 ↦
          match first {
            True ↦
              match second {
                True ↦
                  match last {
                    True ↦ Refl;
                    False ↦ Refl
                  };
                False ↦
                  match last {
                    True ↦ Refl;
                    False ↦ Refl
                  }
              };
            False ↦
              match second {
                True ↦
                  match last {
                    True ↦ Refl;
                    False ↦ Refl
                  };
                False ↦
                  match last {
                    True ↦ Refl;
                    False ↦ Refl
                  }
              }
          }
      }
  }

theorem four_equal
      (s : ModeTriple)
      (u : ModeTriple)
      (g : ModeTriple)
      (o : ModeTriple)
      (s2 : ModeTriple)
      (u2 : ModeTriple)
      (g2 : ModeTriple)
      (o2 : ModeTriple)
      (same_s : Equal ModeTriple s s2)
      (same_u : Equal ModeTriple u u2)
      (same_g : Equal ModeTriple g g2)
      (same_o : Equal ModeTriple o o2)
    : Equal ModeBits (MkModeBits s u g o) (MkModeBits s2 u2 g2 o2) =
  trans
    ModeBits
    (MkModeBits s u g o)
    (MkModeBits s2 u g o)
    (MkModeBits s2 u2 g2 o2)
    (cong ModeTriple ModeBits s s2 (λx. MkModeBits x u g o) same_s)
    (trans
      ModeBits
      (MkModeBits s2 u g o)
      (MkModeBits s2 u2 g o)
      (MkModeBits s2 u2 g2 o2)
      (cong ModeTriple ModeBits u u2 (λx. MkModeBits s2 x g o) same_u)
      (trans
        ModeBits
        (MkModeBits s2 u2 g o)
        (MkModeBits s2 u2 g2 o)
        (MkModeBits s2 u2 g2 o2)
        (cong ModeTriple ModeBits g g2 (λx. MkModeBits s2 u2 x o) same_g)
        (cong ModeTriple ModeBits o o2 (λx. MkModeBits s2 u2 g2 x) same_o)))
```

## Design notes

**The reader does not refuse for the umask.** A Ken program cannot read it. `chmod`
therefore has to refuse `+x`, but for `install` the umask does not count. So the
reader says which action it would limit, and the tool decides.

**A bit is settled by definition, not by a second table.** `settles` applies an
action to no bits and to all bits and compares. A list of what each operator
settles would have to agree with `combine_bit` in every corner, and nothing would
check that it does.

**The mode is a list of actions, not a function.** So the laws can speak of one
action, and a tool can state its usual mode without reading text.

## References

- [chmod](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/chmod.html):
  POSIX; the grammar of the clauses, and the umask.
- [Changing Special Mode Bits](https://www.gnu.org/software/coreutils/manual/html_node/Directory-Setuid-and-Setgid.html):
  the GNU manual; a directory keeps two bits, and how to clear them.
- [File mode text](ModeText.ken.md): the twelve bits, and their text.

## Trust & derivation

All declarations are transparent checked terms over `ModeBits`, `Bytes` and `List`.
The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. The laws are proved by cases on the bits. `combine`, `gift_bits` and the
functions that read single clauses are private. The consumers are `examples/chmod`
and `examples/install`. The tests of `chmod` compare the reader with GNU 9.7 for
every clause that has one action.
