# Follow a path to the file that it names

`Capability.Filesystem.Path.Resolve` follows a path one name at a time. It gives
the whole path without links, `.` and `..`, or the text of the link that the
path names.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The host opens a path for a program, but it does not say where the path leads. A
tool that prints that place must follow the links itself, as `realpath` and
`readlink` do. This package does it with two questions about one name: what is
it, and what is the text of the link?

A program that declares the root `/` can ask them about any name. One with a smaller
root can ask only about names below it, so for some paths nobody can tell it where
they lead. **There is no guess:** a path that needs a name out of its reach gives
`CannotTell`, or `OutOfSight` for a link's text.

`Capability.Filesystem.Path.Posix` works on the text of a path alone. There,
`link/..` is the directory that holds `link`. Here it can be another one.

## Definition

### Where a path leads

A `Job` holds what stays the same for all paths: the right to look, which names
may be missing, and the working directory. `job_in` takes the working
directory's path as the system gives it, whole and without a link.

`resolve` gives the place that a path leads to, or says why there is none:

- **`Follow`** takes the steps one by one. At a link, the steps of its text come
  before those that are left. An absolute text starts at the root again.
- **`Keep`** [leaves links in the path](#links-that-stay-in-the-path) as names.
- **`FollowLater`** does as `Keep` first, which takes each `..` from the text,
  and then as `Follow` with what came out. So `link/..` is the directory that
  holds `link`.

An empty path is no file, even if any name may be missing. The names of a place
in `Resolved` stand with the innermost first.

```ken
import Capability.Filesystem.Authority (file_metadata, read_link)

import Capability.Filesystem.Path.Posix
  (MkPath,
    Path,
    path_byte_is_slash,
    path_is_absolute,
    path_join_valid,
    path_parse,
    path_parse_render_valid,
    path_render,
    path_valid)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.System.ErrorText (io_error_errno)

import Core.Classes.LawfulClasses
  (DecEq_instance_List,
    DecEq_instance_UInt8,
    IsTrue,
    bool_and,
    bool_not,
    bool_or,
    uint8_deceq_eq)

import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append, map, reverse, reverse_onto)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Numeric.Nat.Arithmetic (mul)

-- Which names of a path may be missing.

pub data Presence = LastMayMiss | AllPresent | AnyMayMiss

-- What becomes of the links in a path.

pub data Links = Follow | FollowLater | Keep

pub data Answer = Resolved (List Name) Kind | Fails IOError | CannotTell

export LastMayMiss,
  AllPresent,
  AnyMayMiss,
  Follow,
  FollowLater,
  Keep,
  Resolved,
  Fails,
  CannotTell,
  TextOf,
  NoText,
  OutOfSight

-- The names are those of the working directory, from the root down.

pub data Job (a : Auth) : Type where {
  MkJob : Cap a → Presence → List Name → Job a
}

pub fn job_in (a : Auth) (cap : Cap a) (presence : Presence) (directory : Bytes) : Job a =
  MkJob a cap presence (names_of directory)

pub proc resolve
      (a : Auth) (job : Job a) (links : Links) (path : Bytes)
    : HostIO a Answer
    visits [FS] =
  match bytes_length path {
    0 ↦ host_pure a Answer (Fails IOError.NotFound);
    _ ↦
      match links {
        Follow ↦ follow a job (start_of a job path) (steps_of path);
        Keep ↦ keep a job path;
        FollowLater ↦
          host_bind
            a
            Answer
            Answer
            (keep a job path)
            (λkept.
              match kept {
                Fails reason ↦ host_pure a Answer (Fails reason);
                CannotTell ↦ host_pure a Answer CannotTell;
                Resolved place _ ↦
                  follow
                    a
                    job
                    (Nil Name)
                    (map Name Step (λname. Enter name) (reverse Name place))
              })
      }
  }

fn start_of (a : Auth) (job : Job a) (path : Bytes) : List Name =
  match starts_at_root path {
    True ↦ Nil Name;
    False ↦
      match job {
        MkJob _ _ start ↦ reverse Name start
      }
  }

proc follow
      (a : Auth) (job : Job a) (here : List Name) (steps : List Step)
    : HostIO a Answer
    visits [FS] =
  walk a job bound bound (MkWay here Directory no_chain) steps
```

A program that is to come back to a file later, when a link on the way may be
gone, needs a path without links that the host takes. `path_without_links` gives
the one below the working directory. That directory itself is `.`, and a file
that is not below it gives `Capability denied`, as the host does.

```ken
pub proc path_without_links
      (a : Auth) (cap : Cap a) (directory : Bytes) (path : Bytes)
    : HostIO a (Result IOError Bytes)
    visits [FS] =
  host_bind
    a
    Answer
    (Result IOError Bytes)
    (resolve a (job_in a cap LastMayMiss directory) Follow path)
    (λanswer.
      host_pure
        a
        (Result IOError Bytes)
        (match answer {
          Fails reason ↦ Err IOError Bytes reason;
          CannotTell ↦ Err IOError Bytes IOError.CapabilityDenied;
          Resolved place _ ↦
            match names_after (names_of directory) (reverse Name place) {
              None ↦ Err IOError Bytes IOError.CapabilityDenied;
              Some names ↦ Ok IOError Bytes (text_below names)
            }
        }))

-- What the names of a place are after those of a directory, both from the root down.
fn names_after (directory : List Name) (place : List Name) : Option (List Name) =
  match directory {
    Nil ↦ Some (List Name) place;
    Cons first rest ↦
      match place {
        Nil ↦ None (List Name);
        Cons name more ↦ found_if (same_name first name) (names_after rest more)
      }
  }

fn found_if (good : Bool) (names : Option (List Name)) : Option (List Name) =
  match good {
    True ↦ names;
    False ↦ None (List Name)
  }

fn text_below (names : List Name) : Bytes =
  match names {
    Nil ↦ b".";
    Cons _ _ ↦ path_render (MkPath False (segments_of names))
  }
```

For a path that has to name a directory, `must_be_directory` makes an error of a
file that is none. It does so only if no name may be missing.

```ken
pub fn must_be_directory (a : Auth) (job : Job a) (answer : Answer) : Answer =
  match job {
    MkJob _ presence _ ↦
      match presence {
        LastMayMiss ↦ answer;
        AnyMayMiss ↦ answer;
        AllPresent ↦
          match answer {
            Fails _ ↦ answer;
            CannotTell ↦ answer;
            Resolved _ kind ↦
              match kind {
                NoDirectory ↦ Fails not_a_directory;
                Directory ↦ answer;
                Absent ↦ answer;
                Unseen ↦ answer;
                InLoop _ ↦ answer
              }
          }
      }
  }
```

### The text of a link

`link_text` reads the link that a path names and does not follow it. The names
before the last one are followed [as the system does
it](#links-that-stay-in-the-path), and the rule of the job for missing names
does not count. Two things are easy to miss:

- **The length that counts is that of the path as it was given.** A path of
  4,096 octets is too long, however few names it has.
- **A slash or a dot at the end follows the last link too.** So `link/` is never
  a link: it is a directory, or an error.

A program that declares the root `/` does not need this: there `read_link` answers
for every path as the system does.

```ken
-- The text, the system's reason why there is none, or neither, because the program may not
-- look there.

pub data LinkText = TextOf Bytes | NoText IOError | OutOfSight

pub proc link_text (a : Auth) (job : Job a) (path : Bytes) : HostIO a LinkText visits [FS] =
  match leq_int 4096 (bytes_length path) {
    True ↦ host_pure a LinkText (NoText name_too_long);
    False ↦
      match bytes_length path {
        0 ↦ host_pure a LinkText (NoText IOError.NotFound);
        _ ↦ text_after a job (start_of a job path) (split_last (steps_of path))
      }
  }

-- All steps but the last name, and that name if the path ends in one.
data Split = MkSplit (List Step) (Option Name)

fn split_last (steps : List Step) : Split =
  match steps {
    Nil ↦ MkSplit (Nil Step) (None Name);
    Cons step rest ↦
      match rest {
        Nil ↦
          match step {
            Enter name ↦ MkSplit (Nil Step) (Some Name name);
            Same ↦ MkSplit steps (None Name);
            Up ↦ MkSplit steps (None Name);
            Slash ↦ MkSplit steps (None Name);
            Leave ↦ MkSplit steps (None Name)
          };
        Cons _ _ ↦
          match split_last rest {
            MkSplit before last ↦ MkSplit (Cons Step step before) last
          }
      }
  }

proc text_after
      (a : Auth) (job : Job a) (start : List Name) (split : Split)
    : HostIO a LinkText
    visits [FS] =
  match split {
    MkSplit before last ↦
      host_bind
        a
        (Result Answer Stand)
        LinkText
        (arrive a job most_links start Directory before)
        (λreached.
          match reached {
            Err answer ↦
              host_pure
                a
                LinkText
                (match answer {
                  Fails reason ↦ NoText reason;
                  CannotTell ↦ OutOfSight;
                  Resolved _ _ ↦ NoText IOError.InvalidInput
                });
            Ok stand ↦
              match stand {
                Nowhere ↦ host_pure a LinkText (NoText IOError.NotFound);
                Stands here _ _ ↦
                  match last {
                    None ↦ host_pure a LinkText (NoText IOError.InvalidInput);
                    Some name ↦
                      host_bind
                        a
                        Found
                        LinkText
                        (look a job (Cons Name name here))
                        (λfound. host_pure a LinkText (text_of found))
                  }
              }
          })
  }

fn text_of (found : Found) : LinkText =
  match found {
    Leads text ↦ TextOf text;
    Refused reason ↦ NoText reason;
    Beyond ↦ OutOfSight;
    Exists kind ↦
      match kind {
        Absent ↦ NoText IOError.NotFound;
        Directory ↦ NoText IOError.InvalidInput;
        NoDirectory ↦ NoText IOError.InvalidInput;
        Unseen ↦ NoText IOError.InvalidInput;
        InLoop _ ↦ NoText IOError.InvalidInput
      }
  }
```

### Following links

What a step needs depends on the name before it:

| Next step | after a file that is no directory | after a missing name |
|---|---|---|
| a name, `.` or `..` | `Not a directory` | `No such file or directory` |
| a slash at the end | `Not a directory` | nothing |

With `AllPresent` a missing name is an error at once. With `AnyMayMiss` nothing
about a name is an error: one that the system refuses to look at is taken as it
stands. The one exception is a refusal of Ken's own, `Capability denied`. That
happens if a directory becomes a link while the program runs, and it is always
an error.

```ken
-- Where a walk stands, what is there, and the links that it came through.
data Way = MkWay (List Name) Kind Chain

proc walk
      (a : Auth) (job : Job a) (rounds : Nat) (links : Nat) (way : Way) (steps : List Step)
    : HostIO a Answer
    visits [FS] =
  match way {
    MkWay here kind chain ↦
      match steps {
        Nil ↦ host_pure a Answer (Resolved here kind);
        Cons step rest ↦
          match hindrance a job here kind step {
            Some reason ↦ host_pure a Answer (Fails reason);
            None ↦
              match step {
                Same ↦ walk a job rounds links way rest;
                Slash ↦ walk a job rounds links way rest;
                Leave ↦ walk a job rounds links (MkWay here kind (left_one chain)) rest;
                Up ↦ walk a job rounds links (MkWay (above here) (kind_above kind) chain) rest;
                Enter name ↦
                  let place : List Name =
                    Cons Name name here
                  in
                    host_bind
                      a
                      Found
                      Answer
                      (look_from a job kind place)
                      (λfound.
                        match found {
                          Beyond ↦ host_pure a Answer CannotTell;
                          Refused reason ↦ host_pure a Answer (Fails reason);
                          Exists what ↦ walk a job rounds links (MkWay place what chain) rest;
                          Leads text ↦
                            match meet (any_may_miss a job) place rest chain {
                              Endless ↦ host_pure a Answer (Fails too_many_links);
                              AsItStands ↦
                                walk a job rounds links (MkWay place (InLoop 0) chain) rest;
                              Through longer ↦
                                let
                                  next_way : Way =
                                    MkWay (link_start text here) Directory longer;
                                  next_steps : List Step =
                                    list_append Step (steps_of text) (Cons Step Leave rest)
                                in
                                  match links {
                                    Suc fewer ↦ walk a job rounds fewer next_way next_steps;
                                    Zero ↦
                                      match rounds {
                                        Suc fewer ↦ walk a job fewer bound next_way next_steps;
                                        Zero ↦ host_pure a Answer (Fails too_many_links)
                                      }
                                  }
                            }
                        })
              }
          }
      }
  }

fn hindrance
      (a : Auth) (job : Job a) (here : List Name) (kind : Kind) (step : Step)
    : Option IOError =
  match step {
    Leave ↦ None IOError;
    Enter _ ↦ needs_more kind step;
    Same ↦ hindrance_at_dot a job here kind step;
    Up ↦ hindrance_at_dot a job here kind step;
    Slash ↦ hindrance_at_dot a job here kind step
  }

fn hindrance_at_dot
      (a : Auth) (job : Job a) (here : List Name) (kind : Kind) (step : Step)
    : Option IOError =
  match any_may_miss a job {
    True ↦ None IOError;
    False ↦
      match is_as_long_as 4095 here {
        True ↦ Some IOError name_too_long;
        False ↦ needs_more kind step
      }
  }

fn needs_more (kind : Kind) (step : Step) : Option IOError =
  match kind {
    Directory ↦ None IOError;
    Unseen ↦ None IOError;
    InLoop _ ↦ None IOError;
    NoDirectory ↦
      match step {
        Leave ↦ None IOError;
        Slash ↦ Some IOError not_a_directory;
        Same ↦ Some IOError not_a_directory;
        Up ↦ Some IOError not_a_directory;
        Enter _ ↦ Some IOError not_a_directory
      };
    Absent ↦
      match step {
        Leave ↦ None IOError;
        Slash ↦ None IOError;
        Same ↦ Some IOError IOError.NotFound;
        Up ↦ Some IOError IOError.NotFound;
        Enter _ ↦ Some IOError IOError.NotFound
      }
  }

fn link_start (text : Bytes) (here : List Name) : List Name =
  match starts_at_root text {
    True ↦ Nil Name;
    False ↦ here
  }

fn kind_above (kind : Kind) : Kind =
  match kind {
    Directory ↦ Directory;
    NoDirectory ↦ Directory;
    Absent ↦ Directory;
    Unseen ↦ Directory;
    InLoop below ↦
      match leq_int below 0 {
        True ↦ Directory;
        False ↦ InLoop (sub_int below 1)
      }
  }

-- The system finds nothing below a link in a loop.
proc look_from
      (a : Auth) (job : Job a) (kind : Kind) (place : List Name)
    : HostIO a Found
    visits [FS] =
  match kind {
    InLoop below ↦ host_pure a Found (Exists (InLoop (add_int below 1)));
    Directory ↦ look_for a job place;
    NoDirectory ↦ look_for a job place;
    Absent ↦ look_for a job place;
    Unseen ↦ look_for a job place
  }

-- `look`, with what the rule for missing names makes of its answer.
proc look_for (a : Auth) (job : Job a) (place : List Name) : HostIO a Found visits [FS] =
  match job {
    MkJob _ presence _ ↦
      match is_as_long_as 4096 place {
        True ↦ host_pure a Found (judged presence (Refused name_too_long));
        False ↦
          host_bind
            a
            Found
            Found
            (look a job place)
            (λfound. host_pure a Found (judged presence found))
      }
  }

fn judged (presence : Presence) (found : Found) : Found =
  match presence {
    LastMayMiss ↦ found;
    AllPresent ↦
      match found {
        Leads _ ↦ found;
        Refused _ ↦ found;
        Beyond ↦ found;
        Exists kind ↦
          match kind {
            Absent ↦ Refused IOError.NotFound;
            Directory ↦ found;
            NoDirectory ↦ found;
            Unseen ↦ found;
            InLoop _ ↦ found
          }
      };
    AnyMayMiss ↦
      match found {
        Leads _ ↦ found;
        Beyond ↦ found;
        Exists _ ↦ Exists Unseen;
        Refused reason ↦
          -- Ken's own refusals have no number.
          match io_error_errno reason {
            None ↦ found;
            Some _ ↦ Exists Unseen
          }
      }
  }

fn any_may_miss (a : Auth) (job : Job a) : Bool =
  match job {
    MkJob _ presence _ ↦
      match presence {
        LastMayMiss ↦ False;
        AllPresent ↦ False;
        AnyMayMiss ↦ True
      }
  }
```

### Links that lead back to themselves

A walk is endless if it comes to a link while it still goes through the text of
that same link. Then the same happens again and again, as long as the links stay
as they are. A chain of links that does end may have any length.

There are two kinds, and they differ under `AnyMayMiss`:

- **Nothing is left of the link's text,** as in `one -> two` and `two -> one`.
  This is an error, but with `AnyMayMiss` one of the links is taken as it
  stands, as GNU `realpath -m` does. From its 21st link on, GNU remembers each
  link with the steps that are left, and it stops at the first one that it comes
  to again. `AsItStands` is that link.
- **Some of the text is left each time,** as in `grow -> grow/x`. GNU never ends
  here. This package gives an error.

To find a loop the walk keeps one link and compares each new one with it. The
kept link is one that the walk is still in. The next link takes its place as
soon as the walk leaves it, and also after 1, 2, 4, 8 links and so on. So at
some point a link of the loop is kept, and the loop is found one turn later. A
chain that ends costs one comparison for each link. Under `AnyMayMiss` a link is
also compared with all that are remembered.

```ken
-- How many links the walk has been through, in how many it is, the kept link, at
-- which count the next one is kept, and what is remembered for `AnyMayMiss`.
data Chain = MkChain Int Int (Option Mark) Int (List Memory)

-- A link, and how many links the walk was in with it.
data Mark = MkMark (List Name) Int

-- A link, and the steps that were left.
data Memory = MkMemory (List Name) (List Step)

const no_chain : Chain = MkChain 0 0 (None Mark) 1 (Nil Memory)

fn left_one (chain : Chain) : Chain =
  match chain {
    MkChain count depth kept next known ↦
      let still : Option Mark =
        match kept {
          None ↦ None Mark;
          Some mark ↦
            match mark {
              MkMark _ level ↦
                match leq_int depth level {
                  True ↦ None Mark;
                  False ↦ kept
                }
            }
        }
      in
        MkChain count (sub_int depth 1) still next known
  }

data Meeting = Through Chain | AsItStands | Endless

fn meet (any : Bool) (place : List Name) (rest : List Step) (chain : Chain) : Meeting =
  match chain {
    MkChain count depth kept next known ↦
      match kept {
        None ↦ remember any place rest (keep_link place chain);
        Some mark ↦
          match mark {
            MkMark link level ↦
              match same_place link place {
                True ↦
                  match bool_and any (only_leaves (sub_int depth level) rest) {
                    True ↦ remember any place rest chain;
                    False ↦ Endless
                  };
                False ↦
                  match leq_int next count {
                    True ↦ remember any place rest (keep_link place chain);
                    False ↦ remember any place rest chain
                  }
              }
          }
      }
  }

fn keep_link (place : List Name) (chain : Chain) : Chain =
  match chain {
    MkChain count depth _ next known ↦
      MkChain
        count
        depth
        (Some Mark (MkMark place (add_int depth 1)))
        (match leq_int next count {
          True ↦ mul_int next 2;
          False ↦ next
        })
        known
  }

-- Whether nothing is left of the text of a link so many levels up.
fn only_leaves (levels : Int) (rest : List Step) : Bool =
  match rest {
    Nil ↦ True;
    Cons step more ↦
      match step {
        Leave ↦
          match leq_int levels 0 {
            True ↦ True;
            False ↦ only_leaves (sub_int levels 1) more
          };
        Same ↦ False;
        Up ↦ False;
        Slash ↦ False;
        Enter _ ↦ False
      }
  }

fn remember (any : Bool) (place : List Name) (rest : List Step) (chain : Chain) : Meeting =
  match chain {
    MkChain count depth kept next known ↦
      let through : List Memory → Meeting =
        λnow. Through (MkChain (add_int count 1) (add_int depth 1) kept next now)
      in
        match bool_and any (leq_int 20 count) {
          False ↦ through known;
          True ↦
            match is_known place rest known {
              True ↦ AsItStands;
              False ↦ through (Cons Memory (MkMemory place rest) known)
            }
        }
  }

fn is_known (place : List Name) (rest : List Step) (known : List Memory) : Bool =
  match known {
    Nil ↦ False;
    Cons memory more ↦
      match memory {
        MkMemory link left ↦
          match same_place link place {
            False ↦ is_known place rest more;
            True ↦
              match same_segments (texts_of left) (texts_of rest) {
                True ↦ True;
                False ↦ is_known place rest more
              }
          }
      }
  }

-- The innermost names come first, so two places mostly differ at once.
fn same_place (a : List Name) (b : List Name) : Bool = list_eq Name same_name a b

fn texts_of (steps : List Step) : List (List UInt8) =
  match steps {
    Nil ↦ Nil (List UInt8);
    Cons step rest ↦
      match step {
        Leave ↦ texts_of rest;
        Slash ↦ Cons (List UInt8) (Nil UInt8) (texts_of rest);
        Same ↦ Cons (List UInt8) here_segment (texts_of rest);
        Up ↦ Cons (List UInt8) up_segment (texts_of rest);
        Enter name ↦ Cons (List UInt8) (octets_of name) (texts_of rest)
      }
  }

fn same_segments (a : List (List UInt8)) (b : List (List UInt8)) : Bool =
  list_eq (List UInt8) same_octets a b
```

Ken accepts a loop only if something gets smaller, and the length of a chain of
links is not known before. So `walk` counts links down from `bound * bound`.

```ken
const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const bound : Nat = mul sixty_four sixty_four
```

### Links that stay in the path

With `Keep` a link stays in the path as a name. But each name is still looked at
as the system does it, and the system does follow links for its answer. A link
in a loop is therefore an error, and so is `file/x`. A link that leads nowhere
counts as a missing name.

After a missing name, `..` is an error. A `.` is one only if no name follows it,
with nothing but `.` and slashes between:

| Path | Answer |
|---|---|
| `missing/x`, `missing/./x`, `missing/.//./x` | `missing/x` |
| `missing/.`, `missing/./.`, `missing/.//` | `No such file or directory` |
| `missing/..`, `missing/./..`, `missing/./x/.` | `No such file or directory` |

So `stroll` asks what stands before a `.` only at the last of a row of them.
With `AnyMayMiss` no name is looked at at all.

The path is kept as a list of frames. Each has a name and says where the system
stands after it. `..` takes the last frame away, and the walk goes on from the
one before.

```ken
data Frame = MkFrame Name Stand

-- A place with what is there, and how many more links the system would follow.
data Stand = Stands (List Name) Kind Nat | Nowhere

proc keep (a : Auth) (job : Job a) (path : Bytes) : HostIO a Answer visits [FS] =
  match any_may_miss a job {
    True ↦ host_pure a Answer (Resolved (travel (start_of a job path) (steps_of path)) Unseen);
    False ↦
      stroll
        a
        job
        (known_frames (reverse Name (start_of a job path)) (Nil Frame))
        (steps_of path)
  }

-- The working directory and those above it hold no link.
fn known_frames (names : List Name) (frames : List Frame) : List Frame =
  match names {
    Nil ↦ frames;
    Cons name rest ↦
      known_frames
        rest
        (Cons
          Frame
          (MkFrame name (Stands (Cons Name name (names_in frames)) Directory most_links))
          frames)
  }

fn names_in (frames : List Frame) : List Name =
  match frames {
    Nil ↦ Nil Name;
    Cons frame outer ↦
      match frame {
        MkFrame name _ ↦ Cons Name name (names_in outer)
      }
  }

fn last_stand (frames : List Frame) : Stand =
  match frames {
    Nil ↦ Stands (Nil Name) Directory most_links;
    Cons frame _ ↦
      match frame {
        MkFrame _ stand ↦ stand
      }
  }

fn without_last (frames : List Frame) : List Frame =
  match frames {
    Nil ↦ Nil Frame;
    Cons _ outer ↦ outer
  }

proc stroll
      (a : Auth) (job : Job a) (frames : List Frame) (steps : List Step)
    : HostIO a Answer
    visits [FS] =
  match steps {
    Nil ↦ host_pure a Answer (Resolved (names_in frames) (kind_at (last_stand frames)));
    Cons step rest ↦
      match step {
        Leave ↦ stroll a job frames rest;
        Same ↦
          match another_answers rest {
            True ↦ stroll a job frames rest;
            False ↦
              match hindrance a job (names_in frames) (kind_at (last_stand frames)) step {
                Some reason ↦ host_pure a Answer (Fails reason);
                None ↦ stroll a job frames rest
              }
          };
        Slash ↦
          match hindrance a job (names_in frames) (kind_at (last_stand frames)) step {
            Some reason ↦ host_pure a Answer (Fails reason);
            None ↦ stroll a job frames rest
          };
        Up ↦
          match hindrance a job (names_in frames) (kind_at (last_stand frames)) step {
            Some reason ↦ host_pure a Answer (Fails reason);
            None ↦ stroll a job (without_last frames) rest
          };
        Enter name ↦
          host_bind
            a
            (Result Answer Stand)
            Answer
            (stand_after a job frames name)
            (λreached.
              match reached {
                Err answer ↦ host_pure a Answer answer;
                Ok stand ↦ stroll a job (Cons Frame (MkFrame name stand) frames) rest
              })
      }
  }

-- Whether a `.` leaves the question to the step after it: to a name, or to another `.`.
fn another_answers (rest : List Step) : Bool =
  match rest {
    Nil ↦ False;
    Cons next _ ↦
      match next {
        Enter _ ↦ True;
        Same ↦ True;
        Up ↦ False;
        Slash ↦ False;
        Leave ↦ False
      }
  }

fn kind_at (stand : Stand) : Kind =
  match stand {
    Nowhere ↦ Absent;
    Stands _ kind _ ↦ kind
  }

-- Where the system stands after one more name.
proc stand_after
      (a : Auth) (job : Job a) (frames : List Frame) (name : Name)
    : HostIO a (Result Answer Stand)
    visits [FS] =
  match is_as_long_as 4096 (Cons Name name (names_in frames)) {
    True ↦ host_pure a (Result Answer Stand) (Err Answer Stand (Fails name_too_long));
    False ↦
      match last_stand frames {
        Nowhere ↦ host_pure a (Result Answer Stand) (Ok Answer Stand Nowhere);
        Stands here kind links ↦
          host_bind
            a
            (Result Answer Stand)
            (Result Answer Stand)
            (arrive a job links here kind (Cons Step (Enter name) (Nil Step)))
            (λreached. host_pure a (Result Answer Stand) (allowed a job reached))
      }
  }

-- With `AllPresent` no name may be missing.
fn allowed (a : Auth) (job : Job a) (reached : Result Answer Stand) : Result Answer Stand =
  match job {
    MkJob _ presence _ ↦
      match presence {
        LastMayMiss ↦ reached;
        AnyMayMiss ↦ reached;
        AllPresent ↦
          match reached {
            Err _ ↦ reached;
            Ok stand ↦
              match stand {
                Stands _ _ _ ↦ reached;
                Nowhere ↦ Err Answer Stand (Fails IOError.NotFound)
              }
          }
      }
  }
```

`arrive` follows links as the system does. It differs from `walk` in three
points:

- The system gives up after 40 links.
- A missing name ends the way, also if only a slash comes after it.
- A `.` or `..` needs the right to search the directory before it. `search` asks
  for that with `directory/.`.

```ken
const most_links : Nat = mul four (Suc (Suc (mul four (Suc (Suc Zero)))))

proc arrive
      (a : Auth)
      (job : Job a)
      (links : Nat)
      (here : List Name)
      (kind : Kind)
      (steps : List Step)
    : HostIO a (Result Answer Stand)
    visits [FS] =
  match steps {
    Nil ↦ host_pure a (Result Answer Stand) (Ok Answer Stand (Stands here kind links));
    Cons step rest ↦
      match needs_more kind step {
        Some reason ↦ halted a (Fails reason);
        None ↦
          match step {
            Leave ↦ arrive a job links here kind rest;
            Slash ↦ arrive a job links here kind rest;
            Same ↦
              host_bind
                a
                Found
                (Result Answer Stand)
                (search a job here)
                (λfound.
                  match found {
                    Exists _ ↦ arrive a job links here kind rest;
                    Leads _ ↦ halted a (Fails not_a_directory);
                    Beyond ↦ halted a CannotTell;
                    Refused reason ↦ halted a (Fails reason)
                  });
            Up ↦
              host_bind
                a
                Found
                (Result Answer Stand)
                (search a job here)
                (λfound.
                  match found {
                    Exists _ ↦ arrive a job links (above here) Directory rest;
                    Leads _ ↦ halted a (Fails not_a_directory);
                    Beyond ↦ halted a CannotTell;
                    Refused reason ↦ halted a (Fails reason)
                  });
            Enter name ↦
              host_bind
                a
                Found
                (Result Answer Stand)
                (look a job (Cons Name name here))
                (λfound.
                  match found {
                    Beyond ↦ halted a CannotTell;
                    Refused reason ↦ halted a (Fails reason);
                    Exists what ↦
                      match what {
                        Absent ↦ host_pure a (Result Answer Stand) (Ok Answer Stand Nowhere);
                        Directory ↦ arrive a job links (Cons Name name here) what rest;
                        NoDirectory ↦ arrive a job links (Cons Name name here) what rest;
                        Unseen ↦ arrive a job links (Cons Name name here) what rest;
                        InLoop _ ↦ arrive a job links (Cons Name name here) what rest
                      };
                    Leads text ↦
                      match links {
                        Zero ↦ halted a (Fails too_many_links);
                        Suc fewer ↦
                          arrive
                            a
                            job
                            fewer
                            (link_start text here)
                            Directory
                            (list_append Step (steps_of text) rest)
                      }
                  })
          }
      }
  }

fn halted (a : Auth) (answer : Answer) : HostIO a (Result Answer Stand) =
  host_pure a (Result Answer Stand) (Err Answer Stand answer)

-- Whether the directory may be searched.
proc search (a : Auth) (job : Job a) (place : List Name) : HostIO a Found visits [FS] =
  look_by a job place b"/."
```

### Where a program can look

`look` asks by the whole path of a name, as GNU does: `file_metadata` tells what it
is, without following it, and `read_link` gives the text of a link. All names on the
way are resolved already, so the host never follows a link here. A program that
declares the root `/` gets its answer there, and so also the refusal if a directory
on the way may not be searched.

A program with a smaller root may not name whole paths. The system gives the path of
the working directory without a link in it. So there are three kinds of places:

1. **Below the working directory** `look` asks by the path from there.
2. **The working directory and those above it** are directories, and no links.
3. **Anywhere else** the program cannot look.

A whole path of 4,096 octets or more is too long for the system. The length of a
path is tested before a name is looked at, but a link may lead to a deeper
place, which has a shorter path from the working directory. Where a slash or a
dot comes after a name, the others ask with a slash at the end, which is one
octet more.

```ken
-- What a name is. The last two are for `AnyMayMiss`: `Unseen` is a name about which
-- nothing matters, and `InLoop` a link that is taken as it stands, or so many names
-- below it.

pub data Kind = Directory | NoDirectory | Absent | Unseen | InLoop Int

data Found = Exists Kind | Leads Bytes | Refused IOError | Beyond

data Seat = OnTheWay | Below (List Name) | Elsewhere

fn seat (start : List Name) (place : List Name) : Seat =
  match place {
    Nil ↦ OnTheWay;
    Cons name more ↦
      match start {
        Nil ↦ Below place;
        Cons first rest ↦
          match same_name first name {
            True ↦ seat rest more;
            False ↦ Elsewhere
          }
      }
  }

proc look (a : Auth) (job : Job a) (place : List Name) : HostIO a Found visits [FS] =
  look_by a job place b""

-- `after` stands behind the path that is asked for.
proc look_by
      (a : Auth) (job : Job a) (place : List Name) (after : Bytes)
    : HostIO a Found
    visits [FS] =
  match job {
    MkJob cap _ start ↦
      host_bind
        a
        Found
        Found
        (look_at a cap (bytes_concat (whole_text (reverse Name place)) after))
        (λfound.
          match found {
            Exists _ ↦ host_pure a Found found;
            Leads _ ↦ host_pure a Found found;
            Beyond ↦ host_pure a Found found;
            Refused reason ↦
              match is_for_the_whole_path reason {
                False ↦ host_pure a Found found;
                True ↦
                  match seat start (reverse Name place) {
                    OnTheWay ↦ host_pure a Found (Exists Directory);
                    Elsewhere ↦
                      host_pure
                        a
                        Found
                        (match io_error_errno reason {
                          None ↦ Beyond;
                          Some _ ↦ found
                        });
                    Below names ↦
                      look_at
                        a
                        cap
                        (bytes_concat (path_render (MkPath False (segments_of names))) after)
                  }
              }
          })
  }

-- Whether a shorter path to the same place may get another answer: the program may not
-- name whole paths, which is Ken's own refusal and has no number, or this one is too long.
fn is_for_the_whole_path (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ True;
    Some number ↦ eq_int number 36
  }

proc look_at (a : Auth) (cap : Cap a) (path : Bytes) : HostIO a Found visits [FS] =
  host_bind
    a
    (Result FileError FileMetadata)
    Found
    (host_fs a (Result FileError FileMetadata) (file_metadata a cap path))
    (λdescribed.
      match described {
        Err problem ↦ host_pure a Found (refused_or_absent (cause problem));
        Ok metadata ↦
          match metadata_kind metadata {
            FileKind.KSymlink ↦
              host_bind
                a
                (Result FileError Bytes)
                Found
                (host_fs a (Result FileError Bytes) (read_link a cap path))
                (λread.
                  host_pure
                    a
                    Found
                    (match read {
                      Err problem ↦ refused_or_absent (cause problem);
                      Ok text ↦ Leads text
                    }));
            FileKind.KDirectory ↦ host_pure a Found (Exists Directory);
            FileKind.KFile ↦ host_pure a Found (Exists NoDirectory);
            FileKind.KOther ↦ host_pure a Found (Exists NoDirectory);
            FileKind.KFifo ↦ host_pure a Found (Exists NoDirectory);
            FileKind.KSocket ↦ host_pure a Found (Exists NoDirectory);
            FileKind.KBlockDevice ↦ host_pure a Found (Exists NoDirectory);
            FileKind.KCharDevice ↦ host_pure a Found (Exists NoDirectory)
          }
      })

fn refused_or_absent (reason : IOError) : Found =
  match has_errno 2 reason {
    True ↦ Exists Absent;
    False ↦ Refused reason
  }

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }

fn has_errno (number : Int) (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

-- `place` has its innermost name first.
fn is_as_long_as (limit : Int) (place : List Name) : Bool = leq_int limit (length_of place 0)

-- With a slash before each name.
fn length_of (place : List Name) (so_far : Int) : Int =
  match place {
    Nil ↦ so_far;
    Cons name outer ↦
      length_of
        outer
        (add_int so_far (add_int 1 (bytes_length (list_to_bytes (octets_of name)))))
  }

const not_a_directory : IOError = IOError.Other 20

const name_too_long : IOError = IOError.Other 36

const too_many_links : IOError = IOError.Other 40
```

### Steps

A path and the text of a link are read as steps. A slash at the end is a step of
its own: what stands before it must be a directory if it exists. `Leave` is in
no text. The walk puts it where the text of a link ends.

A place is the list of names from the root, with the innermost first. `travel`
takes the steps without a look at the file system.

```ken
pub data Step = Enter Name | Same | Up | Slash | Leave

pub fn steps_of (text : Bytes) : List Step =
  list_append
    Step
    (map (List UInt8) Step step_of (segments_in (path_parse text)))
    (slash_at_end (bytes_to_list text))

pub fn steps_in (segments : List (List UInt8)) : List Step =
  map (List UInt8) Step step_of segments

fn segments_in (path : Path) : List (List UInt8) =
  match path {
    MkPath _ segments ↦ segments
  }

fn step_of (octets : List UInt8) : Step = step_by octets (proper octets) Refl

fn step_by (octets : List UInt8) (good : Bool) : Equal Bool (proper octets) good → Step =
  match good {
    True ↦ λtested. Enter (MkName octets tested);
    False ↦
      λ_.
        match same_octets octets up_segment {
          True ↦ Up;
          -- `path_parse` gives no empty segment and none with a slash.
          False ↦ Same
        }
  }

fn slash_at_end (octets : List UInt8) : List Step =
  match octets {
    Nil ↦ Nil Step;
    Cons octet rest ↦
      match rest {
        Nil ↦ slash_if (path_byte_is_slash octet);
        Cons _ _ ↦ slash_at_end rest
      }
  }

fn slash_if (found : Bool) : List Step =
  match found {
    True ↦ Cons Step Slash (Nil Step);
    False ↦ Nil Step
  }

pub fn travel (here : List Name) (steps : List Step) : List Name =
  match steps {
    Nil ↦ here;
    Cons step rest ↦ travel (moved here step) rest
  }

fn moved (here : List Name) (step : Step) : List Name =
  match step {
    Enter name ↦ Cons Name name here;
    Same ↦ here;
    Up ↦ above here;
    Slash ↦ here;
    Leave ↦ here
  }

-- The root is its own parent.
fn above (here : List Name) : List Name =
  match here {
    Nil ↦ Nil Name;
    Cons _ parent ↦ parent
  }

-- From the root down.
fn names_of (path : Bytes) : List Name = reverse Name (travel (Nil Name) (steps_of path))

fn starts_at_root (text : Bytes) : Bool = path_is_absolute (path_parse text)
```

### Names

A `Name` is one name of a path, with a proof that it is a proper one: it has an
octet, it has no slash, and it is not `.` or `..`. Only `step_of` makes one, and
it tests that. All places are lists of `Name`.

```ken
pub data Name : Type where {
  MkName : (octets : List UInt8) → IsTrue (proper octets) → Name
}

fn octets_of (name : Name) : List UInt8 =
  match name {
    MkName octets _ ↦ octets
  }

fn proper (octets : List UInt8) : Bool =
  bool_and
    (path_valid (MkPath False (one_segment octets)))
    (bool_not (bool_or (same_octets octets here_segment) (same_octets octets up_segment)))

pub fn one_segment (octets : List UInt8) : List (List UInt8) =
  Cons (List UInt8) octets (Nil (List UInt8))

pub fn same_name (a : Name) (b : Name) : Bool = same_octets (octets_of a) (octets_of b)

fn same_octets (a : List UInt8) (b : List UInt8) : Bool = list_eq UInt8 uint8_deceq_eq a b

pub const here_segment : List UInt8 = Cons UInt8 46 (Nil UInt8)

pub const up_segment : List UInt8 = Cons UInt8 46 (Cons UInt8 46 (Nil UInt8))

pub fn whole_text (names : List Name) : Bytes = path_render (MkPath True (segments_of names))

pub fn segments_of (names : List Name) : List (List UInt8) =
  map Name (List UInt8) octets_of names
```

## Using it

A tool makes one job and resolves each operand with it. A place has its
innermost name first, so it is reversed before `whole_text` prints it.

```ken example
proc where_it_leads
      (a : Auth) (cap : Cap a) (directory : Bytes) (path : Bytes)
    : HostIO a Bytes
    visits [FS] =
  host_bind
    a
    Answer
    Bytes
    (resolve a (job_in a cap LastMayMiss directory) Follow path)
    (λanswer.
      host_pure
        a
        Bytes
        (match answer {
          Resolved place _ ↦ whole_text (reverse Name place);
          Fails _ ↦ b"no such path";
          CannotTell ↦ b"leads where this program may not look"
        }))
```

- **Pass the directory that the system gave** as the third part of the process
  input. A path with a link in it would make every answer wrong.
- **With a smaller root, say so when there is no answer.** `CannotTell` and
  `OutOfSight` are no errors of the system. A tool that is asked to be quiet about
  errors should still report them, or its user takes the silence for an answer.
- **Any authority will do** that lets a program look: the package needs only
  `file_metadata` and `read_link`.

## Laws & proofs

**The printed path is clean.** The text of a whole path, taken apart again,
gives exactly the names that went into it, and each of them is proper. The path
has no empty name, no `.` and no `..`, whatever the file system held.

```ken
pub proof has_these_names for whole_text
      (names : List Name)
    : Eq Path (path_parse (whole_text names)) (MkPath True (segments_of names)) =
  path_parse_render_valid (MkPath True (segments_of names)) (segments_of::valid True names)

theorem name_is_proper (name : Name) : IsTrue (proper (octets_of name)) =
  match name {
    MkName _ is_proper ↦ is_proper
  }

pub proof valid for segments_of
      (absolute : Bool) (names : List Name)
    : Eq Bool (path_valid (MkPath absolute (segments_of names))) True =
  match names {
    Nil ↦ Proved;
    Cons name rest ↦
      path_join_valid
        (MkPath False (one_segment (octets_of name)))
        (MkPath False (segments_of rest))
        (bool_and::left
          (path_valid (MkPath False (one_segment (octets_of name))))
          (bool_not
            (bool_or
              (same_octets (octets_of name) here_segment)
              (same_octets (octets_of name) up_segment)))
          (name_is_proper name))
        (segments_of::valid False rest)
  }
```

**Names lead where they should.** From any place, the steps of a list of names
go down through these names, one by one.

```ken
pub theorem names_lead
      (names : List Name) (shared : List Name)
    : Equal
        (List Name)
        (travel shared (steps_in (segments_of names)))
        (reverse_onto Name names shared) =
  match names {
    Nil ↦ Refl;
    Cons name rest ↦
      trans
        (List Name)
        (travel (moved shared (step_of (octets_of name))) (steps_in (segments_of rest)))
        (travel (Cons Name name shared) (steps_in (segments_of rest)))
        (reverse_onto Name rest (Cons Name name shared))
        (cong
          Step
          (List Name)
          (step_of (octets_of name))
          (Enter name)
          (λstep. travel (moved shared step) (steps_in (segments_of rest)))
          (step_of_name name))
        (names_lead rest (Cons Name name shared))
  }

theorem step_of_name (name : Name) : Equal Step (step_of (octets_of name)) (Enter name) =
  match name {
    MkName octets is_proper ↦ step_by_test octets (proper octets) Refl is_proper
  }

theorem step_by_test
      (octets : List UInt8) (good : Bool)
    : (tested : Equal Bool (proper octets) good)
      → (is_good : Equal Bool good True)
      → Equal Step
        (step_by octets good tested)
        (Enter (MkName octets (trans Bool (proper octets) good True tested is_good))) =
  match good {
    True ↦ λtested. λis_good. Refl;
    False ↦ λtested. λis_good. absurd is_good
  }
```

**A rendered path is read as it was meant.** The steps of its text lead where
the steps of its segments do. A slash at the end changes nothing about where
they lead.

```ken
pub theorem rendered_steps
      (segments : List (List UInt8))
      (is_valid : Eq Bool (path_valid (MkPath False segments)) True)
      (here : List Name)
    : Equal
        (List Name)
        (travel here (steps_of (path_render (MkPath False segments))))
        (travel here (steps_in segments)) =
  trans
    (List Name)
    (travel here (steps_of (path_render (MkPath False segments))))
    (travel here (steps_in (segments_in (path_parse (path_render (MkPath False segments))))))
    (travel here (steps_in segments))
    (last_slash_stays
      (steps_in (segments_in (path_parse (path_render (MkPath False segments)))))
      (bytes_to_list (path_render (MkPath False segments)))
      here)
    (cong
      Path
      (List Name)
      (path_parse (path_render (MkPath False segments)))
      (MkPath False segments)
      (λpath. travel here (steps_in (segments_in path)))
      (path_parse_render_valid (MkPath False segments) is_valid))

theorem last_slash_stays
      (steps : List Step) (octets : List UInt8) (here : List Name)
    : Equal
        (List Name)
        (travel here (list_append Step steps (slash_at_end octets)))
        (travel here steps) =
  match steps {
    Nil ↦ slash_stays octets here;
    Cons step rest ↦ last_slash_stays rest octets (moved here step)
  }

theorem slash_stays
      (octets : List UInt8) (here : List Name)
    : Equal (List Name) (travel here (slash_at_end octets)) here =
  match octets {
    Nil ↦ Refl;
    Cons octet rest ↦ slash_stays_after octet rest here (slash_stays rest here)
  }

theorem slash_stays_after
      (octet : UInt8) (rest : List UInt8) (here : List Name)
    : Equal (List Name) (travel here (slash_at_end rest)) here
      → Equal (List Name) (travel here (slash_at_end (Cons UInt8 octet rest))) here =
  match rest {
    Nil ↦ λ_. slash_if_stays (path_byte_is_slash octet) here;
    Cons _ _ ↦ λlater. later
  }

theorem slash_if_stays
      (found : Bool) (here : List Name)
    : Equal (List Name) (travel here (slash_if found)) here =
  match found {
    True ↦ Refl;
    False ↦ Refl
  }
```

**Equal octets make equal names.** The proof inside a `Name` does not tell two
of them apart.

```ken
pub proof sound for same_name (a : Name) (b : Name) : IsTrue (same_name a b) → Equal Name a b =
  match a {
    MkName a_octets a_proper ↦
      match b {
        MkName b_octets b_proper ↦
          λis_same.
            J
              (λoctets _.
                (is_proper : IsTrue (proper octets))
                  → Equal Name
                  (MkName a_octets a_proper)
                  (MkName octets is_proper))
              (λis_proper. Refl)
              ((DecEq_instance_List UInt8 DecEq_instance_UInt8).sound a_octets b_octets is_same)
              b_proper
      }
  }
```

**A path below the working directory leads to the same place.** The names that
`names_after` gives are those that the place has after the directory's own.

```ken
theorem names_after_lead
      (directory : List Name)
    : (place : List Name)
      → (names : List Name)
      → Equal (Option (List Name)) (names_after directory place) (Some (List Name) names)
      → Equal (List Name) place (list_append Name directory names) =
  match directory {
    Nil ↦ λplace. λnames. λfound. found;
    Cons first rest ↦
      λplace.
        match place {
          Nil ↦ λnames. λfound. absurd found;
          Cons name more ↦
            λnames.
              one_more_name
                first
                rest
                name
                more
                names
                (same_name first name)
                (same_name::sound first name)
                (names_after_lead rest more names)
        }
  }

theorem one_more_name
      (first : Name)
      (rest : List Name)
      (name : Name)
      (more : List Name)
      (names : List Name)
      (same : Bool)
    : (IsTrue same → Equal Name first name)
      → (Equal
          (Option (List Name))
          (names_after rest more)
          (Some (List Name) names)
          → Equal
          (List Name)
          more
          (list_append Name rest names))
      → Equal
        (Option (List Name))
        (found_if same (names_after rest more))
        (Some (List Name) names)
      → Equal
        (List Name)
        (Cons Name name more)
        (Cons Name first (list_append Name rest names)) =
  match same {
    True ↦
      λsound.
        λlater.
          λfound.
            trans
              (List Name)
              (Cons Name name more)
              (Cons Name first more)
              (Cons Name first (list_append Name rest names))
              (cong
                Name
                (List Name)
                name
                first
                (λone. Cons Name one more)
                (sym Name first name (sound Proved)))
              (cong
                (List Name)
                (List Name)
                more
                (list_append Name rest names)
                (λothers. Cons Name first others)
                (later found));
    False ↦ λsound. λlater. λfound. absurd found
  }
```

## Design notes

- **The kinds of names and the steps are abstract.** A caller learns whether a
  path leads somewhere, and not how the walk got there. `Step` and its functions
  are public because a statement about a printed path speaks of the steps that
  its text stands for.
- **One name at a time.** The host could follow the links itself, but it does
  not say where they led.
- **Why `Keep` and `link_text` share `arrive`.** Both need the system's own way
  to follow links, with its limit of 40. `Follow` has no such limit, because GNU
  `realpath` has none.
- **What is not seen.** If a directory above the working directory may not be
  searched, the system refuses every whole path. A program with a smaller root asks
  from the working directory, does not see this, and gets the right path. The system
  may also refuse to follow a link in a directory that anyone may write to, such as
  `/tmp`. The package follows it, because it only reads.
- **Long names are slow to parse.** `path_parse` puts each octet and each name
  at the end of what it has so far. So the cost grows with the square of a
  path's length.

## References

- [Symbolic link](https://en.wikipedia.org/wiki/Symbolic_link) — Wikipedia —
  what a link is, and how a system follows one.
- [Pathname
  Resolution](https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap04.html)
  — POSIX.1-2024, Base Definitions, chapter 4 — the rules for `.`, `..`, links
  and a slash at the end.
- [`path_resolution(7)`](https://man7.org/linux/man-pages/man7/path_resolution.7.html)
  — Linux man-pages — the limits of 40 links and 4,096 octets.
- GNU coreutils 9.7 `realpath` and `readlink`, measured with `LC_ALL=C` — the
  answers for missing names and for loops.

## Trust & derivation

- **Trusted base:** nothing is added. The walk uses `file_metadata` and
  `read_link` of `Capability.Filesystem.Authority`. What they answer is the
  host's word, and no law here speaks about it.
- **Derivation:** the text of paths comes from
  `Capability.Filesystem.Path.Posix`, with its law that a rendered path parses
  back.
- **Public types:** `Job`, `Kind`, `Name` and `Step`, without their
  constructors; `Presence`, `Links`, `Answer` and `LinkText`, with them.
- **Public functions:** `job_in`, `resolve`, `path_without_links`,
  `must_be_directory`, `link_text`; `whole_text`, `segments_of`, `one_segment`,
  `same_name`, `here_segment`, `up_segment`; `steps_of`, `steps_in`, `travel`.
- **Public laws:** `whole_text::has_these_names`, `segments_of::valid`,
  `same_name::sound`, `names_lead`, `rendered_steps`. `names_after_lead` is about a
  private function, the one that `path_without_links` uses. All other proofs are
  steps of these.
- **Evidence:** the laws are checked. That the answers are those of GNU is a
  finite comparison of command lines, not a theorem.
- **Users:** the tools `realpath`, `readlink`, `ln`, `ls`, `cp` and `install`. The
  last two take `path_without_links`.
