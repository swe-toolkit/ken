# Last component and parent prefix of a path

`Capability.Filesystem.Path.Name` gives the raw-byte operations behind
`basename` and `dirname`. `base_name` returns the last component of a path
and `dir_name` the prefix before it, byte for byte, after discarding trailing
slashes. `strip_suffix` removes a suffix from a name when something remains.
The operations never decode bytes as text and never inspect the filesystem.
Five laws fix both name operations on every path that contains a byte other
than slash, and the suffix rule outright.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `basename` and `dirname` tools work on the bytes of their
operand, not on a parsed path. For `//usr/lib`, `dirname` prints `//usr`:
the leading slashes and any repeated slashes inside the prefix survive.
`Capability.Filesystem.Path.Posix` parses a path into segments and loses that
multiplicity, so rendering its parent gives `/usr`. This package keeps the
operand's bytes and cuts them at the right places instead.

The definition fixes the empty operand and operands made only of slashes:
`base_name` gives empty bytes or `/`, and `dir_name` gives `.` or `/`. On
every other operand, `name_split`, `name_bare` and `name_root` give both
results for the three shapes a path can take once its trailing slashes are
gone, and `trailing_slash_inert` removes those trailing slashes one at a
time. `suffix_strip` gives the result of `strip_suffix` in both of its cases.
Parsing options, reporting errors and writing the terminator are client work.

The contract is spec §83, [Last component and parent prefix of a
path](../../../../../spec/50-stdlib/83-path-names.md).

## Definition

### The three operations

Both name operations look at the end of the path, so they work on the
reversed byte list. There, the trailing slashes come first, then the last
component, then the separator run, then the parent prefix, reversed.
`base_name` and `dir_name` reverse the operand once and drop its leading
slashes, which were the trailing ones; `name_last` and `name_dir` then read
the rest. `strip_suffix suffix name` compares the reversed suffix with the
reversed name through `name_strip`.

```ken
import Capability.Filesystem.Path.Posix (path_byte_is_slash, path_slash_byte)

import Core.Classes.LawfulClasses
  (DecEq_instance_UInt8,
    bytes_to_list_injective,
    uint8_deceq_complete,
    uint8_deceq_eq,
    uint8_deceq_sound)

import Core.Logic.And (Both)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesPrimitiveContracts (bytes_concat_list_view)

import Data.Collections.Derived (list_all, list_append, reverse)

pub fn base_name (path : Bytes) : Bytes =
  name_last
    (reverse UInt8 (bytes_to_list path))
    (name_drop_slashes (reverse UInt8 (bytes_to_list path)))

pub fn dir_name (path : Bytes) : Bytes =
  name_dir
    (reverse UInt8 (bytes_to_list path))
    (name_drop_slashes (reverse UInt8 (bytes_to_list path)))

pub fn strip_suffix (suffix : Bytes) (name : Bytes) : Bytes =
  name_strip (reverse UInt8 (bytes_to_list suffix)) (reverse UInt8 (bytes_to_list name)) name
```

### The slash test and the scans

A slash is byte `0x2F`. The package tests for it with `path_byte_is_slash`
from `Capability.Filesystem.Path.Posix`, so there is one slash classifier,
and `name_slash_byte` is Posix's `path_slash_byte` under the spec's name.
`name_slash` and `name_dot` are the one-byte results `/` and `.`, built with
`list_to_bytes` so that their byte lists are known.

Three scans take the reversed path apart: `name_drop_slashes` drops a
leading run of slashes, `name_take_run` keeps a leading run of other bytes,
and `name_drop_run` drops it. Each scan passes the slash test of the byte in
front to `name_pick`, which selects the slash case or the other case.

```ken
const name_slash_byte : UInt8 = path_slash_byte

const name_slash : Bytes = list_to_bytes (Cons UInt8 name_slash_byte (Nil UInt8))

const name_dot : Bytes = list_to_bytes (Cons UInt8 (46 : UInt8) (Nil UInt8))

const name_empty : Bytes = list_to_bytes (Nil UInt8)

fn name_drop_slashes (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons byte rest ↦
      name_pick (name_drop_slashes rest) (Cons UInt8 byte rest) (path_byte_is_slash byte)
  }

fn name_take_run (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons byte rest ↦
      name_pick (Nil UInt8) (Cons UInt8 byte (name_take_run rest)) (path_byte_is_slash byte)
  }

fn name_drop_run (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons byte rest ↦
      name_pick (Cons UInt8 byte rest) (name_drop_run rest) (path_byte_is_slash byte)
  }

fn name_pick (on_slash : List UInt8) (otherwise : List UInt8) (slash : Bool) : List UInt8 =
  match slash {
    True ↦ on_slash;
    False ↦ otherwise
  }
```

### The last component and the parent

If nothing is left once the trailing slashes are dropped, `name_whole` tells
the empty operand from an all-slash one. Otherwise `name_last` keeps the run
of other bytes that follows and reverses it back. `name_dir` drops that run
instead, and `name_parent` decides on what remains:

- **Nothing remains.** There was no separator, so the parent is `.`.
- **A separator run remains.** `name_parent` drops the whole run, and
  `name_prefix` returns `/` if nothing precedes it, and otherwise the rest of
  the path in its original order, repeated slashes included.

```ken
fn name_last (reversed : List UInt8) (kept : List UInt8) : Bytes =
  match kept {
    Nil ↦ name_whole reversed name_empty;
    Cons byte rest ↦ list_to_bytes (reverse UInt8 (name_take_run (Cons UInt8 byte rest)))
  }

fn name_dir (reversed : List UInt8) (kept : List UInt8) : Bytes =
  match kept {
    Nil ↦ name_whole reversed name_dot;
    Cons byte rest ↦ name_parent (name_drop_run (Cons UInt8 byte rest))
  }

fn name_parent (after : List UInt8) : Bytes =
  match after {
    Nil ↦ name_dot;
    Cons byte rest ↦ name_prefix (name_drop_slashes rest)
  }

fn name_prefix (reversed : List UInt8) : Bytes =
  match reversed {
    Nil ↦ name_slash;
    Cons byte rest ↦ list_to_bytes (reverse UInt8 (Cons UInt8 byte rest))
  }

fn name_whole (reversed : List UInt8) (on_empty : Bytes) : Bytes =
  match reversed {
    Nil ↦ on_empty;
    Cons byte rest ↦ name_slash
  }
```

### Removing a suffix

`name_strip` walks the reversed suffix and the reversed name together, and
`name_choose` keeps going while the bytes are equal. When the suffix runs out
with name bytes left over, those bytes are the result. When the suffix runs
out exactly at the start of the name, or a byte differs, or the name runs out
first, the name is returned unchanged. An empty suffix therefore never changes
the name.

```ken
fn name_strip (suffix : List UInt8) (reversed : List UInt8) (name : Bytes) : Bytes =
  match suffix {
    Nil ↦
      match reversed {
        Nil ↦ name;
        Cons byte rest ↦ list_to_bytes (reverse UInt8 (Cons UInt8 byte rest))
      };
    Cons wanted suffix_rest ↦
      match reversed {
        Nil ↦ name;
        Cons byte rest ↦
          name_choose (name_strip suffix_rest rest name) name (uint8_deceq_eq wanted byte)
      }
  }

fn name_choose (stripped : Bytes) (kept : Bytes) (same : Bool) : Bytes =
  match same {
    True ↦ stripped;
    False ↦ kept
  }
```

## Using it

A `basename` client calls `strip_suffix` on the result of `base_name`, so the
trailing slashes are gone before the suffix is compared. To read the result
from `suffix_strip`, the client supplies the remainder `m`, a proof that it
is nonempty, and the split of the name. The example states the nonempty test
in its own words; it is the one `suffix_strip` asks for.

```ken example
fn name_example_nonempty (path : Bytes) : Omega =
  match bytes_to_list path {
    Nil ↦ Bottom;
    Cons _ _ ↦ Top
  }

fn name_example_basename (path : Bytes) (suffix : Bytes) : Bytes =
  strip_suffix suffix (base_name path)

theorem name_example_stripped
      (s : Bytes)
      (n : Bytes)
      (m : Bytes)
      (nonempty : name_example_nonempty m)
      (split : Equal Bytes n (bytes_concat m s))
    : Equal Bytes (strip_suffix s n) m =
  (suffix_strip s n).1 m (nonempty, split)
```

## Laws & proofs

### Side conditions

These are the spec's predicates for the law statements. `name_is_slash`
compares a byte with `name_slash_byte`. `name_all_slash` and `name_no_slash`
hold when every byte is, or no byte is, a slash. `name_nonempty` asks for at
least one byte, and `name_last_non_slash` for a last byte that is not a slash.
`name_suffix_match s n m` says that `m` is nonempty and `n` is `m` followed by
`s`.

```ken
fn name_is_slash (byte : UInt8) : Omega = Equal UInt8 byte name_slash_byte

fn name_is_not_slash (byte : UInt8) : Omega = name_is_slash byte → Bottom

fn name_all_slash (path : Bytes) : Omega = list_all UInt8 name_is_slash (bytes_to_list path)

fn name_no_slash (path : Bytes) : Omega = list_all UInt8 name_is_not_slash (bytes_to_list path)

fn name_nonempty (path : Bytes) : Omega =
  match bytes_to_list path {
    Nil ↦ Bottom;
    Cons _ _ ↦ Top
  }

fn name_last_non_slash (bytes : List UInt8) : Omega =
  match bytes {
    Nil ↦ Bottom;
    Cons byte rest ↦
      match rest {
        Nil ↦ name_is_not_slash byte;
        Cons _ _ ↦ name_last_non_slash rest
      }
  }

fn name_suffix_match (s : Bytes) (n : Bytes) (m : Bytes) : Omega =
  And (name_nonempty m) (Equal Bytes n (bytes_concat m s))
```

### The five laws

**Split.** When a path is a prefix `d` ending in a byte other than slash, a
nonempty run of slashes `s`, and a nonempty component `b` with no slash, the
last component is `b` and the parent is exactly `d`.

```ken
pub theorem name_split
      (d : Bytes)
      (s : Bytes)
      (b : Bytes)
      (d_end : name_last_non_slash (bytes_to_list d))
      (s_nonempty : name_nonempty s)
      (s_slashes : name_all_slash s)
      (b_nonempty : name_nonempty b)
      (b_no_slash : name_no_slash b)
    : And
        (Equal Bytes (base_name (bytes_concat (bytes_concat d s) b)) b)
        (Equal Bytes (dir_name (bytes_concat (bytes_concat d s) b)) d) =
  split_both
    d
    s
    b
    (name_last_head (bytes_to_list d) d_end)
    (name_slash_run (bytes_to_list s) s_nonempty s_slashes)
    (name_other_run (bytes_to_list b) b_nonempty b_no_slash)
```

**A bare name.** A nonempty component with no slash is its own last component,
and its parent is `.`.

```ken
pub theorem name_bare
      (b : Bytes) (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
    : And (Equal Bytes (base_name b) b) (Equal Bytes (dir_name b) name_dot) =
  bare_both b (name_other_run (bytes_to_list b) b_nonempty b_no_slash)
```

**A name at the root.** A nonempty run of slashes followed by a component gives
that component and `/`.

```ken
pub theorem name_root
      (s : Bytes)
      (b : Bytes)
      (s_nonempty : name_nonempty s)
      (s_slashes : name_all_slash s)
      (b_nonempty : name_nonempty b)
      (b_no_slash : name_no_slash b)
    : And
        (Equal Bytes (base_name (bytes_concat s b)) b)
        (Equal Bytes (dir_name (bytes_concat s b)) name_slash) =
  root_both
    s
    b
    (name_slash_run (bytes_to_list s) s_nonempty s_slashes)
    (name_other_run (bytes_to_list b) b_nonempty b_no_slash)
```

**Trailing slashes.** On a path with a byte other than slash, appending a
slash changes neither result.

```ken
pub theorem trailing_slash_inert
      (p : Bytes) (has_non_slash : name_all_slash p → Bottom)
    : And
        (Equal Bytes (base_name (bytes_concat p name_slash)) (base_name p))
        (Equal Bytes (dir_name (bytes_concat p name_slash)) (dir_name p)) =
  trailing_both
    p
    (name_kept_nonempty
      (reverse UInt8 (bytes_to_list p))
      (λall. has_non_slash (name_all_back (bytes_to_list p) all)))
```

**Suffixes.** When the name is a nonempty remainder followed by the suffix,
`strip_suffix` gives the remainder; when no such remainder exists, it gives
the name.

```ken
pub theorem suffix_strip
      (s : Bytes) (n : Bytes)
    : And
        ((m : Bytes) → name_suffix_match s n m → Equal Bytes (strip_suffix s n) m)
        (((m : Bytes) → name_suffix_match s n m → Bottom) → Equal Bytes (strip_suffix s n) n) =
  (λm.λfound.suffix_found s n m found, λnone.suffix_absent s n none)
```

### Slash facts

`name_is_slash_complete` and `name_is_slash_sound` turn the Posix slash test
into the spec's byte equality and back, through the lawful `DecEq UInt8`
instance. `name_is_not_slash_false` gives the test's result for a byte known
not to be a slash. `name_pick_slash` and `name_pick_other` then reduce a scan
step from the test's result. `name_slash_facts` and `name_other_facts` bundle
what a law premise says about a reversed run: every byte, and the first byte.

```ken
theorem name_slash_bridge : Equal UInt8 name_slash_byte path_slash_byte = Proved

theorem name_is_slash_complete
      (byte : UInt8) (same : Equal UInt8 byte name_slash_byte)
    : Eq Bool (path_byte_is_slash byte) True =
  (DecEq_instance_UInt8).complete byte path_slash_byte same

theorem name_is_slash_sound
      (byte : UInt8) (is_slash : Eq Bool (path_byte_is_slash byte) True)
    : Equal UInt8 byte name_slash_byte =
  (DecEq_instance_UInt8).sound byte path_slash_byte is_slash

theorem name_is_not_slash_false
      (byte : UInt8) (not_slash : Equal UInt8 byte name_slash_byte → Bottom)
    : Eq Bool (path_byte_is_slash byte) False =
  match path_byte_is_slash byte eqn : slash_case {
    True ↦ absurd (not_slash ((DecEq_instance_UInt8).sound byte path_slash_byte slash_case));
    False ↦ Proved
  }

fn name_list_nonempty (xs : List UInt8) : Omega =
  match xs {
    Nil ↦ Bottom;
    Cons byte rest ↦ Top
  }

fn name_head_slash (xs : List UInt8) : Omega =
  match xs {
    Nil ↦ Bottom;
    Cons byte rest ↦ name_is_slash byte
  }

fn name_head_other (xs : List UInt8) : Omega =
  match xs {
    Nil ↦ Bottom;
    Cons byte rest ↦ name_is_not_slash byte
  }

fn name_list_cons (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons byte rest ↦ True
  }

fn name_slash_facts (xs : List UInt8) : Omega =
  And (list_all UInt8 name_is_slash xs) (name_head_slash xs)

fn name_other_facts (xs : List UInt8) : Omega =
  And (list_all UInt8 name_is_not_slash xs) (name_head_other xs)

theorem name_pick_slash
      (on_slash : List UInt8) (otherwise : List UInt8)
    : (slash : Bool)
      → Eq Bool slash True
      → Equal (List UInt8) (name_pick on_slash otherwise slash) on_slash =
  λslash.
    match slash {
      True ↦ λe. Refl;
      False ↦ λe. absurd e
    }

theorem name_pick_other
      (on_slash : List UInt8) (otherwise : List UInt8)
    : (slash : Bool)
      → Eq Bool slash False
      → Equal (List UInt8) (name_pick on_slash otherwise slash) otherwise =
  λslash.
    match slash {
      True ↦ λe. absurd e;
      False ↦ λe. Refl
    }

theorem name_choose_same
      (stripped : Bytes) (kept : Bytes)
    : (same : Bool)
      → Eq Bool same True
      → Equal Bytes (name_choose stripped kept same) stripped =
  λsame.
    match same {
      True ↦ λe. Refl;
      False ↦ λe. absurd e
    }

theorem name_cons_eq
      (y1 : UInt8)
      (y2 : UInt8)
      (r1 : List UInt8)
      (r2 : List UInt8)
      (ey : Equal UInt8 y1 y2)
      (er : Equal (List UInt8) r1 r2)
    : Equal (List UInt8) (Cons UInt8 y1 r1) (Cons UInt8 y2 r2) =
  J
    (λy _. Equal (List UInt8) (Cons UInt8 y1 r1) (Cons UInt8 y r2))
    (cong (List UInt8) (List UInt8) r1 r2 (Cons UInt8 y1) er)
    ey

theorem name_nonempty_of_head (xs : List UInt8) : name_head_other xs → name_list_nonempty xs =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦ λhead. Proved
  }

theorem name_nonempty_append
      (xs : List UInt8) (ys : List UInt8)
    : name_list_nonempty xs → name_list_nonempty (list_append UInt8 xs ys) =
  match xs {
    Nil ↦ λne. absurd ne;
    Cons byte rest ↦ λne. Proved
  }

theorem name_nonempty_snoc
      (xs : List UInt8) (y : UInt8)
    : name_list_nonempty (list_append UInt8 xs (Cons UInt8 y (Nil UInt8))) =
  match xs {
    Nil ↦ Proved;
    Cons byte rest ↦ Proved
  }

theorem name_nonempty_reverse
      (xs : List UInt8)
    : name_list_nonempty xs → name_list_nonempty (reverse UInt8 xs) =
  match xs {
    Nil ↦ λne. absurd ne;
    Cons byte rest ↦ λne. name_nonempty_snoc (reverse UInt8 rest) byte
  }

theorem name_head_other_append
      (xs : List UInt8) (ys : List UInt8)
    : name_head_other xs → name_head_other (list_append UInt8 xs ys) =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦ λhead. head
  }

theorem name_head_slash_append
      (xs : List UInt8) (ys : List UInt8)
    : name_head_slash xs → name_head_slash (list_append UInt8 xs ys) =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦ λhead. head
  }

theorem name_head_other_of_all
      (xs : List UInt8)
    : list_all UInt8 name_is_not_slash xs → name_list_nonempty xs → name_head_other xs =
  match xs {
    Nil ↦ λall. λne. absurd ne;
    Cons byte rest ↦
      λall.
        λne.
          elim_trunc
            (name_is_not_slash byte)
            (λpair.
              match pair {
                Both first others ↦ first
              })
            all
  }

theorem name_head_slash_of_all
      (xs : List UInt8)
    : list_all UInt8 name_is_slash xs → name_list_nonempty xs → name_head_slash xs =
  match xs {
    Nil ↦ λall. λne. absurd ne;
    Cons byte rest ↦
      λall.
        λne.
          elim_trunc
            (name_is_slash byte)
            (λpair.
              match pair {
                Both first others ↦ first
              })
            all
  }
```

### Reversed runs

A law premise describes a byte list; the scans see it reversed.
`name_reverse_append` reverses a concatenation, and `name_all_reverse` keeps a
property of every byte. `name_other_run` and `name_slash_run` turn a component
or a slash run premise into facts about its reverse, and `name_last_head`
turns `name_last_non_slash` into a first byte that is not a slash.

```ken
theorem name_all_append
      (p : UInt8 → Omega) (xs : List UInt8) (ys : List UInt8)
    : list_all UInt8 p xs → list_all UInt8 p ys → list_all UInt8 p (list_append UInt8 xs ys) =
  match xs {
    Nil ↦ λleft. λright. right;
    Cons byte rest ↦
      λleft.
        λright.
          elim_trunc
            (list_all UInt8 p (list_append UInt8 (Cons UInt8 byte rest) ys))
            (λpair.
              match pair {
                Both first others ↦
                  trunc_intro
                    (Both
                      (p byte)
                      (list_all UInt8 p (list_append UInt8 rest ys))
                      first
                      (name_all_append p rest ys others right))
              })
            left
  }

theorem name_all_reverse
      (p : UInt8 → Omega) (xs : List UInt8)
    : list_all UInt8 p xs → list_all UInt8 p (reverse UInt8 xs) =
  match xs {
    Nil ↦ λall. all;
    Cons byte rest ↦
      λall.
        elim_trunc
          (list_all UInt8 p (reverse UInt8 (Cons UInt8 byte rest)))
          (λpair.
            match pair {
              Both first others ↦
                name_all_append
                  p
                  (reverse UInt8 rest)
                  (Cons UInt8 byte (Nil UInt8))
                  (name_all_reverse p rest others)
                  (trunc_intro (Both (p byte) (list_all UInt8 p (Nil UInt8)) first Proved))
            })
          all
  }

theorem name_reverse_append
      (xs : List UInt8) (ys : List UInt8)
    : Equal
        (List UInt8)
        (reverse UInt8 (list_append UInt8 xs ys))
        (list_append UInt8 (reverse UInt8 ys) (reverse UInt8 xs)) =
  match xs {
    Nil ↦
      sym
        (List UInt8)
        (list_append UInt8 (reverse UInt8 ys) (Nil UInt8))
        (reverse UInt8 ys)
        ((proof right_unit for list_append) UInt8 (reverse UInt8 ys));
    Cons byte rest ↦
      trans
        (List UInt8)
        (list_append
          UInt8
          (reverse UInt8 (list_append UInt8 rest ys))
          (Cons UInt8 byte (Nil UInt8)))
        (list_append
          UInt8
          (list_append UInt8 (reverse UInt8 ys) (reverse UInt8 rest))
          (Cons UInt8 byte (Nil UInt8)))
        (list_append
          UInt8
          (reverse UInt8 ys)
          (list_append UInt8 (reverse UInt8 rest) (Cons UInt8 byte (Nil UInt8))))
        (cong
          (List UInt8)
          (List UInt8)
          (reverse UInt8 (list_append UInt8 rest ys))
          (list_append UInt8 (reverse UInt8 ys) (reverse UInt8 rest))
          (λw. list_append UInt8 w (Cons UInt8 byte (Nil UInt8)))
          (name_reverse_append rest ys))
        ((proof assoc for list_append)
          UInt8
          (reverse UInt8 ys)
          (reverse UInt8 rest)
          (Cons UInt8 byte (Nil UInt8)))
  }

theorem name_other_run
      (xs : List UInt8) (ne : name_list_nonempty xs) (all : list_all UInt8 name_is_not_slash xs)
    : name_other_facts (reverse UInt8 xs) =
  (name_all_reverse name_is_not_slash xs all,
    name_head_other_of_all
      (reverse UInt8 xs)
      (name_all_reverse name_is_not_slash xs all)
      (name_nonempty_reverse xs ne))

theorem name_slash_run
      (xs : List UInt8) (ne : name_list_nonempty xs) (all : list_all UInt8 name_is_slash xs)
    : name_slash_facts (reverse UInt8 xs) =
  (name_all_reverse name_is_slash xs all,
    name_head_slash_of_all
      (reverse UInt8 xs)
      (name_all_reverse name_is_slash xs all)
      (name_nonempty_reverse xs ne))

theorem name_last_step
      (byte : UInt8)
    : (rest : List UInt8)
      → (name_last_non_slash rest → name_head_other (reverse UInt8 rest))
      → name_last_non_slash (Cons UInt8 byte rest)
      → name_head_other (reverse UInt8 (Cons UInt8 byte rest)) =
  λrest.
    match rest {
      Nil ↦ λih. λlast. last;
      Cons next more ↦
        λih.
          λlast.
            name_head_other_append
              (reverse UInt8 (Cons UInt8 next more))
              (Cons UInt8 byte (Nil UInt8))
              (ih last)
    }

theorem name_last_head
      (xs : List UInt8)
    : name_last_non_slash xs → name_head_other (reverse UInt8 xs) =
  match xs {
    Nil ↦ λlast. absurd last;
    Cons byte rest ↦ name_last_step byte rest (name_last_head rest)
  }
```

### Scanning a reversed path

Each scan lemma follows the byte test through a run. `name_drop_kept` says a
list starting with another byte has no slashes to drop. `name_take_all` and
`name_run_all` pass over a run of other bytes, and `name_take_stop` and
`name_run_stop` stop at a slash. `name_drop_all` passes over a run of slashes.

```ken
theorem name_drop_kept
      (xs : List UInt8)
    : name_head_other xs → Equal (List UInt8) (name_drop_slashes xs) xs =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦
      λhead.
        name_pick_other
          (name_drop_slashes rest)
          (Cons UInt8 byte rest)
          (path_byte_is_slash byte)
          (name_is_not_slash_false byte head)
  }

theorem name_drop_all
      (xs : List UInt8) (ys : List UInt8)
    : list_all UInt8 name_is_slash xs
      → Equal
        (List UInt8)
        (name_drop_slashes (list_append UInt8 xs ys))
        (name_drop_slashes ys) =
  match xs {
    Nil ↦ λall. Refl;
    Cons byte rest ↦
      λall.
        elim_trunc
          (Equal
            (List UInt8)
            (name_drop_slashes (list_append UInt8 (Cons UInt8 byte rest) ys))
            (name_drop_slashes ys))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  (List UInt8)
                  (name_drop_slashes (list_append UInt8 (Cons UInt8 byte rest) ys))
                  (name_drop_slashes (list_append UInt8 rest ys))
                  (name_drop_slashes ys)
                  (name_pick_slash
                    (name_drop_slashes (list_append UInt8 rest ys))
                    (Cons UInt8 byte (list_append UInt8 rest ys))
                    (path_byte_is_slash byte)
                    (name_is_slash_complete byte first))
                  (name_drop_all rest ys others)
            })
          all
  }

theorem name_drop_only
      (xs : List UInt8)
    : list_all UInt8 name_is_slash xs → Equal (List UInt8) (name_drop_slashes xs) (Nil UInt8) =
  match xs {
    Nil ↦ λall. Proved;
    Cons byte rest ↦
      λall.
        elim_trunc
          (Equal (List UInt8) (name_drop_slashes (Cons UInt8 byte rest)) (Nil UInt8))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  (List UInt8)
                  (name_drop_slashes (Cons UInt8 byte rest))
                  (name_drop_slashes rest)
                  (Nil UInt8)
                  (name_pick_slash
                    (name_drop_slashes rest)
                    (Cons UInt8 byte rest)
                    (path_byte_is_slash byte)
                    (name_is_slash_complete byte first))
                  (name_drop_only rest others)
            })
          all
  }

theorem name_take_all
      (xs : List UInt8) (ys : List UInt8)
    : list_all UInt8 name_is_not_slash xs
      → Equal
        (List UInt8)
        (name_take_run (list_append UInt8 xs ys))
        (list_append UInt8 xs (name_take_run ys)) =
  match xs {
    Nil ↦ λall. Refl;
    Cons byte rest ↦
      λall.
        elim_trunc
          (Equal
            (List UInt8)
            (name_take_run (list_append UInt8 (Cons UInt8 byte rest) ys))
            (list_append UInt8 (Cons UInt8 byte rest) (name_take_run ys)))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  (List UInt8)
                  (name_take_run (list_append UInt8 (Cons UInt8 byte rest) ys))
                  (Cons UInt8 byte (name_take_run (list_append UInt8 rest ys)))
                  (list_append UInt8 (Cons UInt8 byte rest) (name_take_run ys))
                  (name_pick_other
                    (Nil UInt8)
                    (Cons UInt8 byte (name_take_run (list_append UInt8 rest ys)))
                    (path_byte_is_slash byte)
                    (name_is_not_slash_false byte first))
                  (cong
                    (List UInt8)
                    (List UInt8)
                    (name_take_run (list_append UInt8 rest ys))
                    (list_append UInt8 rest (name_take_run ys))
                    (Cons UInt8 byte)
                    (name_take_all rest ys others))
            })
          all
  }

theorem name_take_whole
      (xs : List UInt8)
    : list_all UInt8 name_is_not_slash xs → Equal (List UInt8) (name_take_run xs) xs =
  match xs {
    Nil ↦ λall. Proved;
    Cons byte rest ↦
      λall.
        elim_trunc
          (Equal (List UInt8) (name_take_run (Cons UInt8 byte rest)) (Cons UInt8 byte rest))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  (List UInt8)
                  (name_take_run (Cons UInt8 byte rest))
                  (Cons UInt8 byte (name_take_run rest))
                  (Cons UInt8 byte rest)
                  (name_pick_other
                    (Nil UInt8)
                    (Cons UInt8 byte (name_take_run rest))
                    (path_byte_is_slash byte)
                    (name_is_not_slash_false byte first))
                  (cong
                    (List UInt8)
                    (List UInt8)
                    (name_take_run rest)
                    rest
                    (Cons UInt8 byte)
                    (name_take_whole rest others))
            })
          all
  }

theorem name_take_stop
      (xs : List UInt8)
    : name_head_slash xs → Equal (List UInt8) (name_take_run xs) (Nil UInt8) =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦
      λhead.
        name_pick_slash
          (Nil UInt8)
          (Cons UInt8 byte (name_take_run rest))
          (path_byte_is_slash byte)
          (name_is_slash_complete byte head)
  }

theorem name_run_all
      (xs : List UInt8) (ys : List UInt8)
    : list_all UInt8 name_is_not_slash xs
      → Equal (List UInt8) (name_drop_run (list_append UInt8 xs ys)) (name_drop_run ys) =
  match xs {
    Nil ↦ λall. Refl;
    Cons byte rest ↦
      λall.
        elim_trunc
          (Equal
            (List UInt8)
            (name_drop_run (list_append UInt8 (Cons UInt8 byte rest) ys))
            (name_drop_run ys))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  (List UInt8)
                  (name_drop_run (list_append UInt8 (Cons UInt8 byte rest) ys))
                  (name_drop_run (list_append UInt8 rest ys))
                  (name_drop_run ys)
                  (name_pick_other
                    (Cons UInt8 byte (list_append UInt8 rest ys))
                    (name_drop_run (list_append UInt8 rest ys))
                    (path_byte_is_slash byte)
                    (name_is_not_slash_false byte first))
                  (name_run_all rest ys others)
            })
          all
  }

theorem name_run_whole
      (xs : List UInt8)
    : list_all UInt8 name_is_not_slash xs → Equal (List UInt8) (name_drop_run xs) (Nil UInt8) =
  match xs {
    Nil ↦ λall. Proved;
    Cons byte rest ↦
      λall.
        elim_trunc
          (Equal (List UInt8) (name_drop_run (Cons UInt8 byte rest)) (Nil UInt8))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  (List UInt8)
                  (name_drop_run (Cons UInt8 byte rest))
                  (name_drop_run rest)
                  (Nil UInt8)
                  (name_pick_other
                    (Cons UInt8 byte rest)
                    (name_drop_run rest)
                    (path_byte_is_slash byte)
                    (name_is_not_slash_false byte first))
                  (name_run_whole rest others)
            })
          all
  }

theorem name_run_stop
      (xs : List UInt8)
    : name_head_slash xs → Equal (List UInt8) (name_drop_run xs) xs =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦
      λhead.
        name_pick_slash
          (Cons UInt8 byte rest)
          (name_drop_run rest)
          (path_byte_is_slash byte)
          (name_is_slash_complete byte head)
  }
```

### Assembling the results

`name_base_at` and `name_dir_at` reduce a law to the reversed shape of its
operand. `name_concat_reverse` gives that shape for a concatenation through
the byte view of `bytes_concat`, and `name_reversed_is` turns a reversed
reverse back into the original bytes. `bare_both`, `root_both` and
`split_both` then follow each shape through the scans.

```ken
theorem name_bytes_of
      (xs : List UInt8) (b : Bytes) (same : Equal (List UInt8) xs (bytes_to_list b))
    : Equal Bytes (list_to_bytes xs) b =
  trans
    Bytes
    (list_to_bytes xs)
    (list_to_bytes (bytes_to_list b))
    b
    (cong (List UInt8) Bytes xs (bytes_to_list b) list_to_bytes same)
    (bytes_list_roundtrip b)

theorem name_reversed_is
      (b : Bytes)
      (xs : List UInt8)
      (same : Equal (List UInt8) xs (reverse UInt8 (bytes_to_list b)))
    : Equal Bytes (list_to_bytes (reverse UInt8 xs)) b =
  name_bytes_of
    (reverse UInt8 xs)
    b
    (trans
      (List UInt8)
      (reverse UInt8 xs)
      (reverse UInt8 (reverse UInt8 (bytes_to_list b)))
      (bytes_to_list b)
      (cong (List UInt8) (List UInt8) xs (reverse UInt8 (bytes_to_list b)) (reverse UInt8) same)
      ((proof involutive for reverse) UInt8 (bytes_to_list b)))

theorem name_last_kept
      (reversed : List UInt8)
    : (kept : List UInt8)
      → name_list_nonempty kept
      → Equal Bytes
        (name_last reversed kept)
        (list_to_bytes (reverse UInt8 (name_take_run kept))) =
  λkept.
    match kept {
      Nil ↦ λne. absurd ne;
      Cons byte rest ↦ λne. Refl
    }

theorem name_dir_kept
      (reversed : List UInt8)
    : (kept : List UInt8)
      → name_list_nonempty kept
      → Equal Bytes (name_dir reversed kept) (name_parent (name_drop_run kept)) =
  λkept.
    match kept {
      Nil ↦ λne. absurd ne;
      Cons byte rest ↦ λne. Refl
    }

theorem name_prefix_kept
      (xs : List UInt8)
    : name_head_other xs → Equal Bytes (name_prefix xs) (list_to_bytes (reverse UInt8 xs)) =
  match xs {
    Nil ↦ λhead. absurd head;
    Cons byte rest ↦ λhead. Refl
  }

theorem name_parent_root
      (xs : List UInt8)
    : list_all UInt8 name_is_slash xs
      → name_head_slash xs
      → Equal Bytes (name_parent xs) name_slash =
  match xs {
    Nil ↦ λall. λhead. absurd head;
    Cons byte rest ↦
      λall.
        λhead.
          elim_trunc
            (Equal Bytes (name_parent (Cons UInt8 byte rest)) name_slash)
            (λpair.
              match pair {
                Both first others ↦
                  cong
                    (List UInt8)
                    Bytes
                    (name_drop_slashes rest)
                    (Nil UInt8)
                    name_prefix
                    (name_drop_only rest others)
              })
            all
  }

theorem name_parent_split
      (xs : List UInt8) (ys : List UInt8) (ys_head : name_head_other ys)
    : list_all UInt8 name_is_slash xs
      → name_head_slash xs
      → Equal Bytes (name_parent (list_append UInt8 xs ys)) (list_to_bytes (reverse UInt8 ys)) =
  match xs {
    Nil ↦ λall. λhead. absurd head;
    Cons byte rest ↦
      λall.
        λhead.
          elim_trunc
            (Equal
              Bytes
              (name_parent (list_append UInt8 (Cons UInt8 byte rest) ys))
              (list_to_bytes (reverse UInt8 ys)))
            (λpair.
              match pair {
                Both first others ↦
                  trans
                    Bytes
                    (name_prefix (name_drop_slashes (list_append UInt8 rest ys)))
                    (name_prefix ys)
                    (list_to_bytes (reverse UInt8 ys))
                    (cong
                      (List UInt8)
                      Bytes
                      (name_drop_slashes (list_append UInt8 rest ys))
                      ys
                      name_prefix
                      (trans
                        (List UInt8)
                        (name_drop_slashes (list_append UInt8 rest ys))
                        (name_drop_slashes ys)
                        ys
                        (name_drop_all rest ys others)
                        (name_drop_kept ys ys_head)))
                    (name_prefix_kept ys ys_head)
              })
            all
  }

theorem name_base_from
      (kept : List UInt8)
      (b : Bytes)
      (head : name_head_other kept)
      (taken : Equal (List UInt8) (name_take_run kept) (reverse UInt8 (bytes_to_list b)))
    : Equal Bytes (name_last kept (name_drop_slashes kept)) b =
  trans
    Bytes
    (name_last kept (name_drop_slashes kept))
    (name_last kept kept)
    b
    (cong
      (List UInt8)
      Bytes
      (name_drop_slashes kept)
      kept
      (λk. name_last kept k)
      (name_drop_kept kept head))
    (trans
      Bytes
      (name_last kept kept)
      (list_to_bytes (reverse UInt8 (name_take_run kept)))
      b
      (name_last_kept kept kept (name_nonempty_of_head kept head))
      (name_reversed_is b (name_take_run kept) taken))

theorem name_dir_from
      (kept : List UInt8)
      (target : Bytes)
      (head : name_head_other kept)
      (parent : Equal Bytes (name_parent (name_drop_run kept)) target)
    : Equal Bytes (name_dir kept (name_drop_slashes kept)) target =
  trans
    Bytes
    (name_dir kept (name_drop_slashes kept))
    (name_dir kept kept)
    target
    (cong
      (List UInt8)
      Bytes
      (name_drop_slashes kept)
      kept
      (λk. name_dir kept k)
      (name_drop_kept kept head))
    (trans
      Bytes
      (name_dir kept kept)
      (name_parent (name_drop_run kept))
      target
      (name_dir_kept kept kept (name_nonempty_of_head kept head))
      parent)

theorem name_base_at
      (path : Bytes)
      (kept : List UInt8)
      (b : Bytes)
      (reversed : Equal (List UInt8) (reverse UInt8 (bytes_to_list path)) kept)
      (head : name_head_other kept)
      (taken : Equal (List UInt8) (name_take_run kept) (reverse UInt8 (bytes_to_list b)))
    : Equal Bytes (base_name path) b =
  trans
    Bytes
    (base_name path)
    (name_last kept (name_drop_slashes kept))
    b
    (cong
      (List UInt8)
      Bytes
      (reverse UInt8 (bytes_to_list path))
      kept
      (λr. name_last r (name_drop_slashes r))
      reversed)
    (name_base_from kept b head taken)

theorem name_dir_at
      (path : Bytes)
      (kept : List UInt8)
      (target : Bytes)
      (reversed : Equal (List UInt8) (reverse UInt8 (bytes_to_list path)) kept)
      (head : name_head_other kept)
      (parent : Equal Bytes (name_parent (name_drop_run kept)) target)
    : Equal Bytes (dir_name path) target =
  trans
    Bytes
    (dir_name path)
    (name_dir kept (name_drop_slashes kept))
    target
    (cong
      (List UInt8)
      Bytes
      (reverse UInt8 (bytes_to_list path))
      kept
      (λr. name_dir r (name_drop_slashes r))
      reversed)
    (name_dir_from kept target head parent)

theorem name_concat_reverse
      (a : Bytes) (b : Bytes)
    : Equal
        (List UInt8)
        (reverse UInt8 (bytes_to_list (bytes_concat a b)))
        (list_append
          UInt8
          (reverse UInt8 (bytes_to_list b))
          (reverse UInt8 (bytes_to_list a))) =
  trans
    (List UInt8)
    (reverse UInt8 (bytes_to_list (bytes_concat a b)))
    (reverse UInt8 (list_append UInt8 (bytes_to_list a) (bytes_to_list b)))
    (list_append UInt8 (reverse UInt8 (bytes_to_list b)) (reverse UInt8 (bytes_to_list a)))
    (cong
      (List UInt8)
      (List UInt8)
      (bytes_to_list (bytes_concat a b))
      (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
      (reverse UInt8)
      (bytes_concat_list_view a b))
    (name_reverse_append (bytes_to_list a) (bytes_to_list b))

theorem name_taken_before
      (rb : List UInt8)
      (rest : List UInt8)
      (b_facts : name_other_facts rb)
      (rest_head : name_head_slash rest)
    : Equal (List UInt8) (name_take_run (list_append UInt8 rb rest)) rb =
  trans
    (List UInt8)
    (name_take_run (list_append UInt8 rb rest))
    (list_append UInt8 rb (name_take_run rest))
    rb
    (name_take_all rb rest b_facts.1)
    (trans
      (List UInt8)
      (list_append UInt8 rb (name_take_run rest))
      (list_append UInt8 rb (Nil UInt8))
      rb
      (cong
        (List UInt8)
        (List UInt8)
        (name_take_run rest)
        (Nil UInt8)
        (list_append UInt8 rb)
        (name_take_stop rest rest_head))
      ((proof right_unit for list_append) UInt8 rb))

theorem name_parent_before
      (rb : List UInt8)
      (rest : List UInt8)
      (target : Bytes)
      (b_facts : name_other_facts rb)
      (rest_head : name_head_slash rest)
      (parent : Equal Bytes (name_parent rest) target)
    : Equal Bytes (name_parent (name_drop_run (list_append UInt8 rb rest))) target =
  trans
    Bytes
    (name_parent (name_drop_run (list_append UInt8 rb rest)))
    (name_parent rest)
    target
    (cong
      (List UInt8)
      Bytes
      (name_drop_run (list_append UInt8 rb rest))
      rest
      name_parent
      (trans
        (List UInt8)
        (name_drop_run (list_append UInt8 rb rest))
        (name_drop_run rest)
        rest
        (name_run_all rb rest b_facts.1)
        (name_run_stop rest rest_head)))
    parent

theorem bare_both
      (b : Bytes) (b_facts : name_other_facts (reverse UInt8 (bytes_to_list b)))
    : And (Equal Bytes (base_name b) b) (Equal Bytes (dir_name b) name_dot) =
  (name_base_at
    b
    (reverse UInt8 (bytes_to_list b))
    b
    Refl
    b_facts.2
    (name_take_whole (reverse UInt8 (bytes_to_list b)) b_facts.1),
    name_dir_at
      b
      (reverse UInt8 (bytes_to_list b))
      name_dot
      Refl
      b_facts.2
      (cong
        (List UInt8)
        Bytes
        (name_drop_run (reverse UInt8 (bytes_to_list b)))
        (Nil UInt8)
        name_parent
        (name_run_whole (reverse UInt8 (bytes_to_list b)) b_facts.1)))

theorem root_both
      (s : Bytes)
      (b : Bytes)
      (s_facts : name_slash_facts (reverse UInt8 (bytes_to_list s)))
      (b_facts : name_other_facts (reverse UInt8 (bytes_to_list b)))
    : And
        (Equal Bytes (base_name (bytes_concat s b)) b)
        (Equal Bytes (dir_name (bytes_concat s b)) name_slash) =
  (name_base_at
    (bytes_concat s b)
    (list_append UInt8 (reverse UInt8 (bytes_to_list b)) (reverse UInt8 (bytes_to_list s)))
    b
    (name_concat_reverse s b)
    (name_head_other_append
      (reverse UInt8 (bytes_to_list b))
      (reverse UInt8 (bytes_to_list s))
      b_facts.2)
    (name_taken_before
      (reverse UInt8 (bytes_to_list b))
      (reverse UInt8 (bytes_to_list s))
      b_facts
      s_facts.2),
    name_dir_at
      (bytes_concat s b)
      (list_append UInt8 (reverse UInt8 (bytes_to_list b)) (reverse UInt8 (bytes_to_list s)))
      name_slash
      (name_concat_reverse s b)
      (name_head_other_append
        (reverse UInt8 (bytes_to_list b))
        (reverse UInt8 (bytes_to_list s))
        b_facts.2)
      (name_parent_before
        (reverse UInt8 (bytes_to_list b))
        (reverse UInt8 (bytes_to_list s))
        name_slash
        b_facts
        s_facts.2
        (name_parent_root (reverse UInt8 (bytes_to_list s)) s_facts.1 s_facts.2)))

theorem name_split_reverse
      (d : Bytes) (s : Bytes) (b : Bytes)
    : Equal
        (List UInt8)
        (reverse UInt8 (bytes_to_list (bytes_concat (bytes_concat d s) b)))
        (list_append
          UInt8
          (reverse UInt8 (bytes_to_list b))
          (list_append
            UInt8
            (reverse UInt8 (bytes_to_list s))
            (reverse UInt8 (bytes_to_list d)))) =
  trans
    (List UInt8)
    (reverse UInt8 (bytes_to_list (bytes_concat (bytes_concat d s) b)))
    (list_append
      UInt8
      (reverse UInt8 (bytes_to_list b))
      (reverse UInt8 (bytes_to_list (bytes_concat d s))))
    (list_append
      UInt8
      (reverse UInt8 (bytes_to_list b))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d))))
    (name_concat_reverse (bytes_concat d s) b)
    (cong
      (List UInt8)
      (List UInt8)
      (reverse UInt8 (bytes_to_list (bytes_concat d s)))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d)))
      (list_append UInt8 (reverse UInt8 (bytes_to_list b)))
      (name_concat_reverse d s))

theorem split_both
      (d : Bytes)
      (s : Bytes)
      (b : Bytes)
      (d_head : name_head_other (reverse UInt8 (bytes_to_list d)))
      (s_facts : name_slash_facts (reverse UInt8 (bytes_to_list s)))
      (b_facts : name_other_facts (reverse UInt8 (bytes_to_list b)))
    : And
        (Equal Bytes (base_name (bytes_concat (bytes_concat d s) b)) b)
        (Equal Bytes (dir_name (bytes_concat (bytes_concat d s) b)) d) =
  (name_base_at
    (bytes_concat (bytes_concat d s) b)
    (list_append
      UInt8
      (reverse UInt8 (bytes_to_list b))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d))))
    b
    (name_split_reverse d s b)
    (name_head_other_append
      (reverse UInt8 (bytes_to_list b))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d)))
      b_facts.2)
    (name_taken_before
      (reverse UInt8 (bytes_to_list b))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d)))
      b_facts
      (name_head_slash_append
        (reverse UInt8 (bytes_to_list s))
        (reverse UInt8 (bytes_to_list d))
        s_facts.2)),
    name_dir_at
      (bytes_concat (bytes_concat d s) b)
      (list_append
        UInt8
        (reverse UInt8 (bytes_to_list b))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d))))
      d
      (name_split_reverse d s b)
      (name_head_other_append
        (reverse UInt8 (bytes_to_list b))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d)))
        b_facts.2)
      (name_parent_before
        (reverse UInt8 (bytes_to_list b))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list d)))
        d
        b_facts
        (name_head_slash_append
          (reverse UInt8 (bytes_to_list s))
          (reverse UInt8 (bytes_to_list d))
          s_facts.2)
        (trans
          Bytes
          (name_parent
            (list_append
              UInt8
              (reverse UInt8 (bytes_to_list s))
              (reverse UInt8 (bytes_to_list d))))
          (list_to_bytes (reverse UInt8 (reverse UInt8 (bytes_to_list d))))
          d
          (name_parent_split
            (reverse UInt8 (bytes_to_list s))
            (reverse UInt8 (bytes_to_list d))
            d_head
            s_facts.1
            s_facts.2)
          (name_reversed_is d (reverse UInt8 (bytes_to_list d)) Refl))))
```

### Trailing slashes

An appended slash becomes the first byte of the reversed path, and
`name_drop_slashes` drops it with the others. Both operations read only the
remaining list, provided it is not empty, and `name_kept_nonempty` shows it is
not when the path has a byte other than slash.

```ken
theorem name_nonempty_of
      (xs : List UInt8)
    : (Equal (List UInt8) xs (Nil UInt8) → Bottom) → name_list_nonempty xs =
  match xs {
    Nil ↦ λnot_nil. absurd (not_nil Proved);
    Cons byte rest ↦ λnot_nil. Proved
  }

theorem name_drop_nil_step
      (byte : UInt8)
      (rest : List UInt8)
      (ih : Equal
        (List UInt8)
        (name_drop_slashes rest)
        (Nil UInt8)
        → list_all
        UInt8
        name_is_slash
        rest)
    : Equal
        (List UInt8)
        (name_pick (name_drop_slashes rest) (Cons UInt8 byte rest) (path_byte_is_slash byte))
        (Nil UInt8)
      → list_all UInt8 name_is_slash (Cons UInt8 byte rest) =
  match path_byte_is_slash byte eqn : slash_case {
    True ↦
      λempty.
        trunc_intro
          (Both
            (name_is_slash byte)
            (list_all UInt8 name_is_slash rest)
            (name_is_slash_sound byte slash_case)
            (ih empty));
    False ↦
      λempty.
        absurd (cong (List UInt8) Bool (Cons UInt8 byte rest) (Nil UInt8) name_list_cons empty)
  }

theorem name_drop_nil_all
      (xs : List UInt8)
    : Equal (List UInt8) (name_drop_slashes xs) (Nil UInt8) → list_all UInt8 name_is_slash xs =
  match xs {
    Nil ↦ λempty. Proved;
    Cons byte rest ↦ name_drop_nil_step byte rest (name_drop_nil_all rest)
  }

theorem name_kept_nonempty
      (xs : List UInt8) (not_all : list_all UInt8 name_is_slash xs → Bottom)
    : name_list_nonempty (name_drop_slashes xs) =
  name_nonempty_of (name_drop_slashes xs) (λempty. not_all (name_drop_nil_all xs empty))

theorem name_all_back
      (xs : List UInt8) (all : list_all UInt8 name_is_slash (reverse UInt8 xs))
    : list_all UInt8 name_is_slash xs =
  J
    (λys _. list_all UInt8 name_is_slash ys)
    (name_all_reverse name_is_slash (reverse UInt8 xs) all)
    ((proof involutive for reverse) UInt8 xs)

theorem name_slash_reverse
      (p : Bytes)
    : Equal
        (List UInt8)
        (reverse UInt8 (bytes_to_list (bytes_concat p name_slash)))
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p))) =
  trans
    (List UInt8)
    (reverse UInt8 (bytes_to_list (bytes_concat p name_slash)))
    (list_append
      UInt8
      (reverse UInt8 (bytes_to_list name_slash))
      (reverse UInt8 (bytes_to_list p)))
    (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
    (name_concat_reverse p name_slash)
    (cong
      (List UInt8)
      (List UInt8)
      (bytes_to_list name_slash)
      (Cons UInt8 name_slash_byte (Nil UInt8))
      (λx. list_append UInt8 (reverse UInt8 x) (reverse UInt8 (bytes_to_list p)))
      (list_bytes_roundtrip (Cons UInt8 name_slash_byte (Nil UInt8))))

theorem name_drop_slash_head
      (rest : List UInt8)
    : Equal
        (List UInt8)
        (name_drop_slashes (Cons UInt8 name_slash_byte rest))
        (name_drop_slashes rest) =
  name_pick_slash
    (name_drop_slashes rest)
    (Cons UInt8 name_slash_byte rest)
    (path_byte_is_slash name_slash_byte)
    (name_is_slash_complete name_slash_byte Proved)

theorem trailing_both
      (p : Bytes)
      (kept_nonempty : name_list_nonempty (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
    : And
        (Equal Bytes (base_name (bytes_concat p name_slash)) (base_name p))
        (Equal Bytes (dir_name (bytes_concat p name_slash)) (dir_name p)) =
  (trans
    Bytes
    (base_name (bytes_concat p name_slash))
    (name_last
      (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
      (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
    (base_name p)
    (trans
      Bytes
      (base_name (bytes_concat p name_slash))
      (name_last
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
        (name_drop_slashes (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))))
      (name_last
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
        (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
      (cong
        (List UInt8)
        Bytes
        (reverse UInt8 (bytes_to_list (bytes_concat p name_slash)))
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
        (λr.name_last r (name_drop_slashes r))
        (name_slash_reverse p))
      (cong
        (List UInt8)
        Bytes
        (name_drop_slashes (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p))))
        (name_drop_slashes (reverse UInt8 (bytes_to_list p)))
        (λk.name_last (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p))) k)
        (name_drop_slash_head (reverse UInt8 (bytes_to_list p)))))
    (trans
      Bytes
      (name_last
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
        (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
      (list_to_bytes
        (reverse UInt8 (name_take_run (name_drop_slashes (reverse UInt8 (bytes_to_list p))))))
      (base_name p)
      (name_last_kept
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
        (name_drop_slashes (reverse UInt8 (bytes_to_list p)))
        kept_nonempty)
      (sym
        Bytes
        (base_name p)
        (list_to_bytes
          (reverse UInt8 (name_take_run (name_drop_slashes (reverse UInt8 (bytes_to_list p))))))
        (name_last_kept
          (reverse UInt8 (bytes_to_list p))
          (name_drop_slashes (reverse UInt8 (bytes_to_list p)))
          kept_nonempty))),
    trans
      Bytes
      (dir_name (bytes_concat p name_slash))
      (name_dir
        (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
        (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
      (dir_name p)
      (trans
        Bytes
        (dir_name (bytes_concat p name_slash))
        (name_dir
          (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
          (name_drop_slashes (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))))
        (name_dir
          (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
          (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
        (cong
          (List UInt8)
          Bytes
          (reverse UInt8 (bytes_to_list (bytes_concat p name_slash)))
          (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
          (λr.name_dir r (name_drop_slashes r))
          (name_slash_reverse p))
        (cong
          (List UInt8)
          Bytes
          (name_drop_slashes (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p))))
          (name_drop_slashes (reverse UInt8 (bytes_to_list p)))
          (λk.name_dir (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p))) k)
          (name_drop_slash_head (reverse UInt8 (bytes_to_list p)))))
      (trans
        Bytes
        (name_dir
          (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
          (name_drop_slashes (reverse UInt8 (bytes_to_list p))))
        (name_parent (name_drop_run (name_drop_slashes (reverse UInt8 (bytes_to_list p)))))
        (dir_name p)
        (name_dir_kept
          (Cons UInt8 name_slash_byte (reverse UInt8 (bytes_to_list p)))
          (name_drop_slashes (reverse UInt8 (bytes_to_list p)))
          kept_nonempty)
        (sym
          Bytes
          (dir_name p)
          (name_parent (name_drop_run (name_drop_slashes (reverse UInt8 (bytes_to_list p)))))
          (name_dir_kept
            (reverse UInt8 (bytes_to_list p))
            (name_drop_slashes (reverse UInt8 (bytes_to_list p)))
            kept_nonempty))))
```

### Suffixes

`name_strip_match` follows a matching suffix to its end and returns the
remainder. `name_strip_keep` shows the name comes back unchanged whenever no
nonempty remainder exists, and `name_found_of` builds the remainder that a
successful strip would give, which the second arm rules out.

```ken
theorem name_strip_rest
      (name : Bytes)
    : (xs : List UInt8)
      → name_list_nonempty xs
      → Equal Bytes (name_strip (Nil UInt8) xs name) (list_to_bytes (reverse UInt8 xs)) =
  λxs.
    match xs {
      Nil ↦ λne. absurd ne;
      Cons byte rest ↦ λne. Refl
    }

theorem name_strip_match
      (rest_suffix : List UInt8) (name : Bytes)
    : (suffix : List UInt8)
      → name_list_nonempty rest_suffix
      → Equal Bytes
        (name_strip suffix (list_append UInt8 suffix rest_suffix) name)
        (list_to_bytes (reverse UInt8 rest_suffix)) =
  λsuffix.
    match suffix {
      Nil ↦ λne. name_strip_rest name rest_suffix ne;
      Cons wanted more ↦
        λne.
          trans
            Bytes
            (name_choose
              (name_strip more (list_append UInt8 more rest_suffix) name)
              name
              (uint8_deceq_eq wanted wanted))
            (name_strip more (list_append UInt8 more rest_suffix) name)
            (list_to_bytes (reverse UInt8 rest_suffix))
            (name_choose_same
              (name_strip more (list_append UInt8 more rest_suffix) name)
              name
              (uint8_deceq_eq wanted wanted)
              (uint8_deceq_complete wanted wanted Refl))
            (name_strip_match rest_suffix name more ne)
    }

theorem name_keep_step
      (wanted : UInt8)
      (byte : UInt8)
      (more : List UInt8)
      (rest : List UInt8)
      (name : Bytes)
      (ih : ((tail : List UInt8)
        → name_list_nonempty
        tail
        → Equal
        (List UInt8)
        rest
        (list_append UInt8 more tail)
        → Bottom)
        → Equal
        Bytes
        (name_strip more rest name)
        name)
      (no_split : (tail : List UInt8)
        → name_list_nonempty
        tail
        → Equal
        (List UInt8)
        (Cons UInt8 byte rest)
        (Cons UInt8 wanted (list_append UInt8 more tail))
        → Bottom)
    : Equal Bytes
        (name_choose (name_strip more rest name) name (uint8_deceq_eq wanted byte))
        name =
  match uint8_deceq_eq wanted byte eqn : same {
    True ↦
      ih
        (λtail.
          λne.
            λsplit.
              no_split
                tail
                ne
                (name_cons_eq
                  byte
                  wanted
                  rest
                  (list_append UInt8 more tail)
                  (sym UInt8 wanted byte (uint8_deceq_sound wanted byte same))
                  split));
    False ↦ Refl
  }

theorem name_strip_keep
      (suffix : List UInt8)
    : (reversed : List UInt8)
      → (name : Bytes)
      → ((tail : List UInt8)
          → name_list_nonempty
          tail
          → Equal
          (List UInt8)
          reversed
          (list_append UInt8 suffix tail)
          → Bottom)
      → Equal Bytes (name_strip suffix reversed name) name =
  match suffix {
    Nil ↦
      λreversed.
        match reversed {
          Nil ↦ λname. λno_split. Refl;
          Cons byte rest ↦
            λname. λno_split. absurd (no_split (Cons UInt8 byte rest) Proved Refl)
        };
    Cons wanted more ↦
      λreversed.
        match reversed {
          Nil ↦ λname. λno_split. Refl;
          Cons byte rest ↦
            λname.
              λno_split.
                name_keep_step
                  wanted
                  byte
                  more
                  rest
                  name
                  (name_strip_keep more rest name)
                  no_split
        }
  }

theorem suffix_found
      (s : Bytes) (n : Bytes) (m : Bytes) (found : name_suffix_match s n m)
    : Equal Bytes (strip_suffix s n) m =
  trans
    Bytes
    (strip_suffix s n)
    (name_strip
      (reverse UInt8 (bytes_to_list s))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list m)))
      n)
    m
    (cong
      (List UInt8)
      Bytes
      (reverse UInt8 (bytes_to_list n))
      (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list m)))
      (λr. name_strip (reverse UInt8 (bytes_to_list s)) r n)
      (trans
        (List UInt8)
        (reverse UInt8 (bytes_to_list n))
        (reverse UInt8 (bytes_to_list (bytes_concat m s)))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list m)))
        (cong
          Bytes
          (List UInt8)
          n
          (bytes_concat m s)
          (λx. reverse UInt8 (bytes_to_list x))
          found.2)
        (name_concat_reverse m s)))
    (trans
      Bytes
      (name_strip
        (reverse UInt8 (bytes_to_list s))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) (reverse UInt8 (bytes_to_list m)))
        n)
      (list_to_bytes (reverse UInt8 (reverse UInt8 (bytes_to_list m))))
      m
      (name_strip_match
        (reverse UInt8 (bytes_to_list m))
        n
        (reverse UInt8 (bytes_to_list s))
        (name_nonempty_reverse (bytes_to_list m) found.1))
      (name_reversed_is m (reverse UInt8 (bytes_to_list m)) Refl))

theorem name_found_of
      (s : Bytes)
      (n : Bytes)
      (tail : List UInt8)
      (ne : name_list_nonempty tail)
      (split : Equal
        (List UInt8)
        (reverse UInt8 (bytes_to_list n))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) tail))
    : name_suffix_match s n (list_to_bytes (reverse UInt8 tail)) =
  (J
    (λxs _.name_list_nonempty xs)
    (name_nonempty_reverse tail ne)
    (sym
      (List UInt8)
      (bytes_to_list (list_to_bytes (reverse UInt8 tail)))
      (reverse UInt8 tail)
      (list_bytes_roundtrip (reverse UInt8 tail))),
    bytes_to_list_injective
      n
      (bytes_concat (list_to_bytes (reverse UInt8 tail)) s)
      (name_found_list s n tail split))

theorem name_found_list
      (s : Bytes)
      (n : Bytes)
      (tail : List UInt8)
      (split : Equal
        (List UInt8)
        (reverse UInt8 (bytes_to_list n))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) tail))
    : Equal
        (List UInt8)
        (bytes_to_list n)
        (bytes_to_list (bytes_concat (list_to_bytes (reverse UInt8 tail)) s)) =
  trans
    (List UInt8)
    (bytes_to_list n)
    (reverse UInt8 (reverse UInt8 (bytes_to_list n)))
    (bytes_to_list (bytes_concat (list_to_bytes (reverse UInt8 tail)) s))
    (sym
      (List UInt8)
      (reverse UInt8 (reverse UInt8 (bytes_to_list n)))
      (bytes_to_list n)
      ((proof involutive for reverse) UInt8 (bytes_to_list n)))
    (trans
      (List UInt8)
      (reverse UInt8 (reverse UInt8 (bytes_to_list n)))
      (reverse UInt8 (list_append UInt8 (reverse UInt8 (bytes_to_list s)) tail))
      (bytes_to_list (bytes_concat (list_to_bytes (reverse UInt8 tail)) s))
      (cong
        (List UInt8)
        (List UInt8)
        (reverse UInt8 (bytes_to_list n))
        (list_append UInt8 (reverse UInt8 (bytes_to_list s)) tail)
        (reverse UInt8)
        split)
      (trans
        (List UInt8)
        (reverse UInt8 (list_append UInt8 (reverse UInt8 (bytes_to_list s)) tail))
        (list_append
          UInt8
          (reverse UInt8 tail)
          (reverse UInt8 (reverse UInt8 (bytes_to_list s))))
        (bytes_to_list (bytes_concat (list_to_bytes (reverse UInt8 tail)) s))
        (name_reverse_append (reverse UInt8 (bytes_to_list s)) tail)
        (trans
          (List UInt8)
          (list_append
            UInt8
            (reverse UInt8 tail)
            (reverse UInt8 (reverse UInt8 (bytes_to_list s))))
          (list_append
            UInt8
            (bytes_to_list (list_to_bytes (reverse UInt8 tail)))
            (bytes_to_list s))
          (bytes_to_list (bytes_concat (list_to_bytes (reverse UInt8 tail)) s))
          (trans
            (List UInt8)
            (list_append
              UInt8
              (reverse UInt8 tail)
              (reverse UInt8 (reverse UInt8 (bytes_to_list s))))
            (list_append UInt8 (reverse UInt8 tail) (bytes_to_list s))
            (list_append
              UInt8
              (bytes_to_list (list_to_bytes (reverse UInt8 tail)))
              (bytes_to_list s))
            (cong
              (List UInt8)
              (List UInt8)
              (reverse UInt8 (reverse UInt8 (bytes_to_list s)))
              (bytes_to_list s)
              (list_append UInt8 (reverse UInt8 tail))
              ((proof involutive for reverse) UInt8 (bytes_to_list s)))
            (cong
              (List UInt8)
              (List UInt8)
              (reverse UInt8 tail)
              (bytes_to_list (list_to_bytes (reverse UInt8 tail)))
              (λx. list_append UInt8 x (bytes_to_list s))
              (sym
                (List UInt8)
                (bytes_to_list (list_to_bytes (reverse UInt8 tail)))
                (reverse UInt8 tail)
                (list_bytes_roundtrip (reverse UInt8 tail)))))
          (sym
            (List UInt8)
            (bytes_to_list (bytes_concat (list_to_bytes (reverse UInt8 tail)) s))
            (list_append
              UInt8
              (bytes_to_list (list_to_bytes (reverse UInt8 tail)))
              (bytes_to_list s))
            (bytes_concat_list_view (list_to_bytes (reverse UInt8 tail)) s)))))

theorem suffix_absent
      (s : Bytes) (n : Bytes) (none : (m : Bytes) → name_suffix_match s n m → Bottom)
    : Equal Bytes (strip_suffix s n) n =
  name_strip_keep
    (reverse UInt8 (bytes_to_list s))
    (reverse UInt8 (bytes_to_list n))
    n
    (λtail.
      λne. λsplit. none (list_to_bytes (reverse UInt8 tail)) (name_found_of s n tail ne split))
```

## Design notes

**Bytes, not segments.** A parsed `Path` forgets how many slashes separate
two segments and how many lead the path. `dir_name` must return those bytes,
so it works on the operand's byte list and returns a cut of it.

**One slash classifier.** The package reuses Posix's `path_byte_is_slash`,
and `name_slash_byte` is Posix's `path_slash_byte` by name. Two constants
whose bodies are both the literal `47` would not be convertible; the alias
is.

**Reversed scans.** The last component and the parent are found from the end.
Reversing once turns each into a scan from the front, structural on the list,
and the law premises become facts about the reversed runs.

**Test results as arguments.** `name_pick` and `name_choose` take the byte
test's result as an argument, as Posix's `path_split_next_current` and
`path_split_next_segments` do. A proof can then reduce a scan step from a
lemma about that result, without matching on a computed test.

**The byte view, not `Refl`.** `bytes_concat` is opaque to the kernel. Every
law passes through `bytes_concat_list_view` and the two round trips of the
structural `Bytes` view.

## References

- POSIX `basename` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/basename.html> —
  trailing slashes, the all-slash operand, and suffix removal.
- POSIX `dirname` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/dirname.html> —
  the parent prefix, the root, and the current directory.

## Trust & derivation

1. **Spec.** Spec §83, [Last component and parent prefix of a
   path](../../../../../spec/50-stdlib/83-path-names.md).
2. **Public API.** `base_name`, `dir_name` and `strip_suffix`, and the
   theorems `name_split`, `name_bare`, `name_root`, `trailing_slash_inert`
   and `suffix_strip`. Every other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Read the three operations | [The three operations](#the-three-operations) |
   | Read how the slash test and scans work | [The slash test and the scans](#the-slash-test-and-the-scans) |
   | Read the two name operations | [The last component and the parent](#the-last-component-and-the-parent) |
   | Remove a suffix | [Removing a suffix](#removing-a-suffix) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8`, or a case analysis on constructors, over the structural
   `Bytes` view `bytes_to_list` and `list_to_bytes`. The package uses
   `path_byte_is_slash` and `path_slash_byte` from
   `Capability.Filesystem.Path.Posix`; `DecEq_instance_UInt8`,
   `bytes_to_list_injective`, `uint8_deceq_eq`, `uint8_deceq_sound` and
   `uint8_deceq_complete` from `Core.Classes.LawfulClasses`; `Both` from
   `Core.Logic.And`; `And` from `Core.Logic.Conjunction`; `cong`, `sym` and
   `trans` from `Core.Logic.Transport`; `bytes_concat_list_view` from
   `Data.Binary.BytesPrimitiveContracts`; and `list_all`, `list_append`, its
   `assoc` and `right_unit` proofs, `reverse` and its `involutive` proof from
   `Data.Collections.Derived`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. The proofs use the existing byte
   view facts `bytes_list_roundtrip`, `list_bytes_roundtrip` and
   `bytes_concat_list_view`, which are already in the identity set.
6. **Proof families.** `name_split`, `name_bare` and `name_root` rest on
   `name_base_at`, `name_dir_at` and the scan lemmas. `trailing_slash_inert`
   rests on `name_slash_reverse`, `name_drop_slash_head` and
   `name_kept_nonempty`. `suffix_strip` rests on `name_strip_match`,
   `name_strip_keep` and `name_found_of`.
7. **Consumers.** The coreutils `basename` and `dirname` clients.
8. **Validation.** A targeted elaborator test checks the trust identity set,
   that the slash test is Posix's, and the five laws at their stated types. It
   evaluates the seed's path and suffix vectors, and runs mutation controls for
   a rendered structured parent, a whole-name suffix, a parent that keeps
   separator slashes, and a root-attached name read as bare.
