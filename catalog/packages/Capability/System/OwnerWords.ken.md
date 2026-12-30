# The words for an owner

`Capability.System.OwnerWords` reads words such as `ann`, `ann:staff`, `:staff`
and `1000:100`, with which a user says who is to have a file, as GNU `chown` and
`chgrp` do.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A file has the number of a user and the number of a group. People write names,
and one word can hold both of them, one of them, or none. Each part that is not
there has to leave the file as it is. If a tool takes a mistyped name for a
missing one, or a name for a number, it gives files to somebody else, and often
only `root` can take them back.

## Definition

| Word | User | Group |
|---|---|---|
| `ann` | `ann` | stays |
| `ann:staff` | `ann` | `staff` |
| `:staff` | stays | `staff` |
| `ann:` | `ann` | the group that `ann` has in the account database |
| `:`, or nothing | stays | stays |

- **A name counts before a number.** There can be a user with the name `1003`.
  With a `+` in front, as in `+1003`, it is always the number.
- **A number** has decimal digits, and may have blanks and one `+` before them.
  The largest one is 4294967294, because Linux reads the next one as "leave it".
- **`1000:` is refused.** There is no account to take the group from.
- **A `.` can stand for the `:`,** as in `ann.staff`, if there is no `:` and no
  user has the whole word for a name. The caller gets a warning for that.

`NewOwner` has the two numbers, each only if it is to change, and how a tool
shows what was asked for.

```ken
import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Accounts (AccountKind, OfGroup, OfUser, name_of)

import Capability.System.Host
  (group_by_name, group_number, user_by_name, user_group, user_number)

import Core.Classes.LawfulClasses (bool_and)

import Data.Collections.Derived (reverse)

import Data.Text.OperandQuote (quote_operand_bytes)

-- The text for what was asked: nothing, a group, a user, or both with a `:`.

pub data Shown = NoneShown | GroupShown Bytes | UserShown Bytes | BothShown Bytes

pub data NewOwner = MkNewOwner (Option Int) (Option Int) Shown

export NoneShown, GroupShown, UserShown, BothShown, MkNewOwner

pub const nobody_new : NewOwner = MkNewOwner (None Int) (None Int) NoneShown
```

### Reading a word

`read_owner` reads the word for a user and a group, and `read_group` one for a
group alone. The answer is the owner, perhaps with a warning, or the message for
the word.

If the account database cannot be read, every name counts as unknown, as it does
for GNU's tools. The word is then refused unless it is a number.

```ken
pub data ReadOwner = OwnerIs (Option Bytes) NewOwner | NoOwner Bytes

export OwnerIs, NoOwner

pub proc read_owner (a : Auth) (word : Bytes) : HostIO a ReadOwner visits [System] =
  let octets : List UInt8 =
    bytes_to_list word
  in
    match has_octet colon octets {
      True ↦
        host_bind
          a
          (Result Bytes NewOwner)
          ReadOwner
          (find_owner a word (owner_words colon octets))
          (λfound. host_pure a ReadOwner (read_without_warning found));
      False ↦
        host_bind
          a
          (Result Bytes NewOwner)
          ReadOwner
          (find_owner a word (MkOwnerWords (some_text octets) (None Bytes) False))
          (λfound.
            match found {
              Ok owner ↦ host_pure a ReadOwner (OwnerIs (None Bytes) owner);
              Err problem ↦
                match has_octet full_stop octets {
                  False ↦ host_pure a ReadOwner (NoOwner problem);
                  True ↦
                    host_bind
                      a
                      (Result Bytes NewOwner)
                      ReadOwner
                      (find_owner a word (owner_words full_stop octets))
                      (λseparated.
                        host_pure
                          a
                          ReadOwner
                          (match separated {
                            Err _ ↦ NoOwner problem;
                            Ok owner ↦ OwnerIs (Some Bytes (stop_warning word)) owner
                          }))
                }
            })
    }

fn stop_warning (word : Bytes) : Bytes =
  bytes_concat b"warning: '.' should be ':': " (quote_operand_bytes word)

fn read_without_warning (found : Result Bytes NewOwner) : ReadOwner =
  match found {
    Ok owner ↦ OwnerIs (None Bytes) owner;
    Err problem ↦ NoOwner problem
  }

pub proc read_group (a : Auth) (word : Bytes) : HostIO a ReadOwner visits [System] =
  match word {
    b"" ↦ host_pure a ReadOwner (OwnerIs (None Bytes) nobody_new);
    _ ↦
      host_bind
        a
        Found
        ReadOwner
        (find_group a word)
        (λfound.
          host_pure
            a
            ReadOwner
            (match found {
              NotFound ↦ NoOwner (invalid b"group" word);
              ByName number ↦ OwnerIs (None Bytes) (group_alone number (GroupShown word));
              ByNumber number ↦
                OwnerIs (None Bytes) (group_alone number (GroupShown (decimal number)))
            }))
  }

fn group_alone (number : Int) (shown : Shown) : NewOwner =
  MkNewOwner (None Int) (Some Int number) shown

fn invalid (what : Bytes) (word : Bytes) : Bytes =
  bytes_concat b"invalid " (bytes_concat what (bytes_concat b": " (quote_operand_bytes word)))

-- What a name came to.
data Found = ByName Int | ByNumber Int | NotFound

-- The same for a user, who has a group.
data FoundUser = UserByName Int Int | UserByNumber Int | NoUser

-- `word` is what the messages show.

pub proc find_owner
      (a : Auth) (word : Bytes) (words : OwnerWords)
    : HostIO a (Result Bytes NewOwner)
    visits [System] =
  match words {
    MkOwnerWords user group separated ↦
      match user {
        None ↦
          match group {
            None ↦ host_pure a (Result Bytes NewOwner) (Ok Bytes NewOwner nobody_new);
            Some name ↦
              host_bind
                a
                Found
                (Result Bytes NewOwner)
                (find_group a name)
                (λfound. host_pure a (Result Bytes NewOwner) (only_group word name found))
          };
        Some name ↦
          host_bind
            a
            FoundUser
            (Result Bytes NewOwner)
            (find_user a name)
            (λfound. with_user a word name found group separated)
      }
  }

fn only_group (word : Bytes) (name : Bytes) (found : Found) : Result Bytes NewOwner =
  match found {
    NotFound ↦ Err Bytes NewOwner (invalid b"group" word);
    ByName number ↦ Ok Bytes NewOwner (group_alone number (BothShown (bytes_concat b":" name)));
    ByNumber number ↦ Ok Bytes NewOwner (group_alone number (GroupShown (decimal number)))
  }

proc with_user
      (a : Auth)
      (word : Bytes)
      (name : Bytes)
      (user : FoundUser)
      (group : Option Bytes)
      (separated : Bool)
    : HostIO a (Result Bytes NewOwner)
    visits [System] =
  match group {
    Some group_name ↦
      match user {
        NoUser ↦
          host_pure a (Result Bytes NewOwner) (Err Bytes NewOwner (invalid b"user" word));
        UserByName number _ ↦ with_group a word (Some Bytes name) number group_name;
        UserByNumber number ↦ with_group a word (None Bytes) number group_name
      };
    None ↦
      match separated {
        False ↦ host_pure a (Result Bytes NewOwner) (only_user word name user);
        True ↦
          match user {
            NoUser ↦
              host_pure a (Result Bytes NewOwner) (Err Bytes NewOwner (invalid b"spec" word));
            UserByNumber _ ↦
              host_pure a (Result Bytes NewOwner) (Err Bytes NewOwner (invalid b"spec" word));
            UserByName number own_group ↦
              host_bind
                a
                Bytes
                (Result Bytes NewOwner)
                (account_text a OfGroup own_group)
                (λtext.
                  host_pure
                    a
                    (Result Bytes NewOwner)
                    (Ok Bytes NewOwner (both number own_group name text)))
          }
      }
  }

fn only_user (word : Bytes) (name : Bytes) (user : FoundUser) : Result Bytes NewOwner =
  match user {
    NoUser ↦ Err Bytes NewOwner (invalid b"user" word);
    UserByName number _ ↦
      Ok Bytes NewOwner (MkNewOwner (Some Int number) (None Int) (UserShown name));
    UserByNumber number ↦
      Ok Bytes NewOwner (MkNewOwner (Some Int number) (None Int) (UserShown (decimal number)))
  }

fn both (user : Int) (group : Int) (user_text : Bytes) (group_text : Bytes) : NewOwner =
  MkNewOwner (Some Int user) (Some Int group) (BothShown (joined user_text group_text))

fn joined (user : Bytes) (group : Bytes) : Bytes = bytes_concat user (bytes_concat b":" group)

-- GNU leaves a user out of the text who was given as a number beside the name of a group.
proc with_group
      (a : Auth) (word : Bytes) (user_name : Option Bytes) (user : Int) (group : Bytes)
    : HostIO a (Result Bytes NewOwner)
    visits [System] =
  host_bind
    a
    Found
    (Result Bytes NewOwner)
    (find_group a group)
    (λfound.
      host_pure
        a
        (Result Bytes NewOwner)
        (match found {
          NotFound ↦ Err Bytes NewOwner (invalid b"group" word);
          ByName number ↦
            Ok
              Bytes
              NewOwner
              (both
                user
                number
                (match user_name {
                  Some name ↦ name;
                  None ↦ b""
                })
                group);
          ByNumber number ↦
            Ok
              Bytes
              NewOwner
              (both
                user
                number
                (match user_name {
                  Some name ↦ name;
                  None ↦ decimal user
                })
                (decimal number))
        }))

proc find_user (a : Auth) (name : Bytes) : HostIO a FoundUser visits [System] =
  match is_only_number name {
    True ↦ host_pure a FoundUser (user_of_number (account_number name));
    False ↦
      host_bind
        a
        (Result IOError (Option UserAccount))
        FoundUser
        (user_by_name a name)
        (λanswer.
          host_pure
            a
            FoundUser
            (match known UserAccount answer {
              Some account ↦ UserByName (user_number account) (user_group account);
              None ↦ user_of_number (account_number name)
            }))
  }

proc find_group (a : Auth) (name : Bytes) : HostIO a Found visits [System] =
  match is_only_number name {
    True ↦ host_pure a Found (of_number (account_number name));
    False ↦
      host_bind
        a
        (Result IOError (Option GroupAccount))
        Found
        (group_by_name a name)
        (λanswer.
          host_pure
            a
            Found
            (match known GroupAccount answer {
              Some account ↦ ByName (group_number account);
              None ↦ of_number (account_number name)
            }))
  }

fn is_only_number (name : Bytes) : Bool =
  match bytes_to_list name {
    Nil ↦ False;
    Cons first _ ↦ eq_int (uint8_to_int first) 43
  }

fn user_of_number (number : Option Int) : FoundUser =
  match number {
    None ↦ NoUser;
    Some user ↦ UserByNumber user
  }

fn of_number (number : Option Int) : Found =
  match number {
    None ↦ NotFound;
    Some account ↦ ByNumber account
  }

fn known (t : Type) (answer : Result IOError (Option t)) : Option t =
  match answer {
    Err _ ↦ None t;
    Ok found ↦ found
  }

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

### Taking a word apart

```ken
-- The user, the group, and whether there is a `:` or `.` between them.

pub data OwnerWords = MkOwnerWords (Option Bytes) (Option Bytes) Bool

export MkOwnerWords

pub const colon : Int = 58

pub const full_stop : Int = 46

-- Takes a word apart at the first separator.

pub fn owner_words (separator : Int) (word : List UInt8) : OwnerWords =
  words_after (Nil UInt8) separator word

-- `taken` holds the octets of the user so far, the last one first.
fn words_after (taken : List UInt8) (separator : Int) (octets : List UInt8) : OwnerWords =
  match octets {
    Nil ↦ MkOwnerWords (some_text (reverse UInt8 taken)) (None Bytes) False;
    Cons octet rest ↦
      match eq_int (uint8_to_int octet) separator {
        True ↦ MkOwnerWords (some_text (reverse UInt8 taken)) (some_text rest) True;
        False ↦ words_after (Cons UInt8 octet taken) separator rest
      }
  }

fn some_text (octets : List UInt8) : Option Bytes =
  match octets {
    Nil ↦ None Bytes;
    Cons _ _ ↦ Some Bytes (list_to_bytes octets)
  }

fn has_octet (wanted : Int) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match eq_int (uint8_to_int octet) wanted {
        True ↦ True;
        False ↦ has_octet wanted rest
      }
  }

-- The number that a word stands for.

pub fn account_number (word : Bytes) : Option Int =
  match without_plus (without_blanks (bytes_to_list word)) {
    Nil ↦ None Int;
    Cons first rest ↦ digits_from 0 (Cons UInt8 first rest)
  }

const largest_number : Int = 4294967294

fn digits_from (so_far : Int) (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ Some Int so_far;
    Cons octet rest ↦
      let digit : Int =
        sub_int (uint8_to_int octet) 48
      in
        match bool_and (leq_int 0 digit) (leq_int digit 9) {
          False ↦ None Int;
          True ↦
            let number : Int =
              add_int (mul_int so_far 10) digit
            in
              match leq_int number largest_number {
                False ↦ None Int;
                True ↦ digits_from number rest
              }
        }
  }

fn without_plus (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        43 ↦ rest;
        _ ↦ octets
      }
  }

fn without_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match is_blank (uint8_to_int first) {
        True ↦ without_blanks rest;
        False ↦ octets
      }
  }

fn is_blank (octet : Int) : Bool =
  match eq_int octet 32 {
    True ↦ True;
    False ↦ bool_and (leq_int 9 octet) (leq_int octet 13)
  }
```

### Showing who has a file

`account_text` gives the name of a number, and the number if it has none.
`owner_shown` does that for a file, in the form of a `Shown` that was asked for:
the user, the group, or both.

```ken
pub proc account_text
      (a : Auth) (kind : AccountKind) (number : Int)
    : HostIO a Bytes
    visits [System] =
  host_bind
    a
    (Result IOError (Option Bytes))
    Bytes
    (name_of a kind number)
    (λfound.
      host_pure
        a
        Bytes
        (match known Bytes found {
          Some name ↦ name;
          None ↦ decimal number
        }))

pub proc both_texts (a : Auth) (user : Int) (group : Int) : HostIO a Bytes visits [System] =
  host_bind
    a
    Bytes
    Bytes
    (account_text a OfUser user)
    (λuser_text.
      host_bind
        a
        Bytes
        Bytes
        (account_text a OfGroup group)
        (λgroup_text. host_pure a Bytes (joined user_text group_text)))

pub proc owner_shown
      (a : Auth) (shown : Shown) (user : Int) (group : Int)
    : HostIO a (Option Bytes)
    visits [System] =
  match shown {
    NoneShown ↦ host_pure a (Option Bytes) (None Bytes);
    GroupShown _ ↦ some_of a (account_text a OfGroup group);
    UserShown _ ↦ some_of a (account_text a OfUser user);
    BothShown _ ↦ some_of a (both_texts a user group)
  }

fn some_of (a : Auth) (text : HostIO a Bytes) : HostIO a (Option Bytes) =
  host_bind
    a
    Bytes
    (Option Bytes)
    text
    (λknown_text. host_pure a (Option Bytes) (Some Bytes known_text))

-- The owner that a file with these numbers has, as something to give to another file.

pub proc owner_like (a : Auth) (user : Int) (group : Int) : HostIO a NewOwner visits [System] =
  host_bind
    a
    Bytes
    NewOwner
    (both_texts a user group)
    (λtext. host_pure a NewOwner (MkNewOwner (Some Int user) (Some Int group) (BothShown text)))

pub proc group_like (a : Auth) (group : Int) : HostIO a NewOwner visits [System] =
  host_bind
    a
    Bytes
    NewOwner
    (account_text a OfGroup group)
    (λtext. host_pure a NewOwner (group_alone group (GroupShown text)))
```

## Using it

A tool reads the word before it looks at any file, so that a mistake in it
changes nothing.

```ken example
import Capability.Process.Report (Report, complain, no_report, stop, warn)

proc owner_or_stop
      (word : Bytes) (go_on : NewOwner → HostIO ANone ExitCode)
    : HostIO ANone ExitCode
    visits [System, Console] =
  host_bind
    ANone
    ReadOwner
    ExitCode
    (read_owner ANone word)
    (λanswer.
      match answer {
        NoOwner problem ↦ stop ANone b"give" problem;
        OwnerIs warning owner ↦
          match warning {
            None ↦ go_on owner;
            Some text ↦
              host_bind
                ANone
                Report
                ExitCode
                (warn ANone b"give" text no_report)
                (λ_. go_on owner)
          }
      })
```

## Laws & proofs

**A word without a name or a number changes nothing.** The empty word and `:`
have neither, and for such a word `find_owner` answers `nobody_new`, which has
no number. It asks the system nothing.

```ken
pub proof nobody_named for find_owner
      (a : Auth) (word : Bytes) (separated : Bool)
    : Equal
        (HostIO a (Result Bytes NewOwner))
        (find_owner a word (MkOwnerWords (None Bytes) (None Bytes) separated))
        (host_pure a (Result Bytes NewOwner) (Ok Bytes NewOwner nobody_new)) =
  Refl

pub proof of_nothing for owner_words
      (separator : Int)
    : Equal OwnerWords
        (owner_words separator (Nil UInt8))
        (MkOwnerWords (None Bytes) (None Bytes) False) =
  Refl

pub proof of_a_colon for owner_words
    : Equal OwnerWords
        (owner_words colon only_a_colon)
        (MkOwnerWords (None Bytes) (None Bytes) True) =
  Refl

pub const only_a_colon : List UInt8 = Cons UInt8 (58 : UInt8) (Nil UInt8)
```

## Design notes

**An unknown name is an error, never a missing part.** `find_owner` has an
answer for each part that is there, and none of them leaves the part out.

**The largest number is refused, not cut.** 4294967295 is what Linux takes for
"leave it". A tool that passed it on would report a change and make none.

**Names are not looked up twice.** The words come once, before the first file.

## References

- [`chown`
  invocation](https://www.gnu.org/software/coreutils/manual/html_node/chown-invocation.html):
  the GNU coreutils manual; the forms of the word.
- [Disambiguating names and
  numbers](https://www.gnu.org/software/coreutils/manual/html_node/Disambiguating-names-and-IDs.html):
  the GNU coreutils manual; what the `+` is for.
- [`Capability.System.Host`](Host.ken.md) has the look-ups.

## Trust & derivation

All declarations are transparent checked terms over the operations of
[`Capability.System.Host`](Host.ken.md). The look-ups visit `System` only. The
package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. The consumer is
[`Capability.Filesystem.OwnerChange`](../Filesystem/OwnerChange.ken.md).
