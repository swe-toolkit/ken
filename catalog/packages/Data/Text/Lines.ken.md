# Byte lines and words

`Data.Text.Lines` splits a byte input into newline-terminated records, counts
its lines, words and bytes, and selects the prefix that ends at its `n`-th
newline. The counter and the head step work on chunks, and their laws prove
that any chunking gives the result of the whole input.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `wc` and `head -n` tools, and the record splitting for `sort` and
`uniq`, all see a file as bytes. `wc` counts newline bytes, words separated by
ASCII whitespace, and bytes. `head -n` copies the input up to and including its
`n`-th newline. Neither decodes text, so this package works on `List UInt8` and
reaches `Bytes` through the structural view `bytes_to_list`.

A tool reads a large file in bounded chunks through `System.IO.readRange`, so a
count that is only defined on the whole input does not serve it. The counter
carries one `Counts` state between chunks, including whether the last byte was
inside a word, and `count_chunked` proves that counting `a` and then `b` equals
counting their concatenation. `head_step` processes one chunk at a time and
carries the number of newlines still owed; `head_chunked` proves that two steps
emit exactly the prefix of the concatenated input.

The contract is spec §77,
[Byte lines and words](../../../../spec/50-stdlib/77-text-lines.md).

## Definition

### Counting

`Counts` holds the lines, words and bytes seen so far, and whether the last
byte was inside a word. `count_step` always counts the byte. It counts a line
exactly on an LF, so an unterminated tail is not a line, which is the `wc -l`
meaning. A whitespace byte clears the in-word flag. Any other byte sets it, and
counts a word only if the flag was clear, so a word is counted at its first
byte and the end of input needs no finalizer.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesPrimitiveContracts (bytes_concat_list_view)

import Data.Collections.Derived (filter, list_append, list_concat, reverse, take)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (min)

pub data Counts = MkCounts Nat Nat Nat Bool

export MkCounts

pub const counts_zero : Counts = MkCounts Zero Zero Zero False

pub fn counts_lines (c : Counts) : Nat =
  match c {
    MkCounts lines _ _ _ ↦ lines
  }

pub fn counts_words (c : Counts) : Nat =
  match c {
    MkCounts _ words _ _ ↦ words
  }

pub fn counts_bytes_seen (c : Counts) : Nat =
  match c {
    MkCounts _ _ seen _ ↦ seen
  }

pub fn count_step (c : Counts) (b : UInt8) : Counts =
  match c {
    MkCounts lines words seen in_word ↦
      MkCounts
        (bump_if (is_newline b) lines)
        (match is_ascii_space b {
          True ↦ words;
          False ↦
            match in_word {
              True ↦ words;
              False ↦ Suc words
            }
        })
        (Suc seen)
        (match is_ascii_space b {
          True ↦ False;
          False ↦ True
        })
  }

fn bump_if (newline : Bool) (lines : Nat) : Nat =
  match newline {
    True ↦ Suc lines;
    False ↦ lines
  }
```

`count_list` is a left fold of `count_step`. `count_bytes` folds the bytes of a
chunk into the state it is given. A reader starts from `counts_zero` and passes
each chunk's result to the next chunk unchanged: a chunk boundary is neither a
byte nor a word boundary.

```ken
pub fn count_list (c : Counts) (xs : List UInt8) : Counts =
  match xs {
    Nil ↦ c;
    Cons x rest ↦ count_list (count_step c x) rest
  }

pub fn count_bytes (c : Counts) (b : Bytes) : Counts = count_list c (bytes_to_list b)
```

### Records and head

`split_lines` cuts immediately after each LF and keeps that LF at the end of
its record. A nonempty unterminated tail is the last record. Empty input has no
records, and a final LF is not followed by an empty record. CR is an ordinary
byte. `split_cons` places one byte in front of the records of the rest of the
input: after an LF it starts a new record, and otherwise it joins the first
record.

```ken
pub fn split_lines (xs : List UInt8) : List (List UInt8) =
  match xs {
    Nil ↦ Nil (List UInt8);
    Cons x rest ↦ split_cons (is_newline x) x (split_lines rest)
  }

fn split_cons (newline : Bool) (x : UInt8) (records : List (List UInt8)) : List (List UInt8) =
  match newline {
    True ↦ Cons (List UInt8) (Cons UInt8 x (Nil UInt8)) records;
    False ↦
      match records {
        Nil ↦ Cons (List UInt8) (Cons UInt8 x (Nil UInt8)) (Nil (List UInt8));
        Cons first later ↦ Cons (List UInt8) (Cons UInt8 x first) later
      }
  }

pub fn lines (b : Bytes) : List (List UInt8) = split_lines (bytes_to_list b)
```

`head_list n xs` joins the first `n` records. It is empty for `n = 0`. For a
positive `n` it ends just after the `n`-th LF if there is one, and is otherwise
the whole input, including an unterminated tail.

```ken
pub fn head_list (n : Nat) (xs : List UInt8) : List UInt8 =
  list_concat UInt8 (take (List UInt8) n (split_lines xs))

pub fn head_bytes (n : Nat) (b : Bytes) : Bytes = list_to_bytes (head_list n (bytes_to_list b))
```

### Chunked head

`head_step k xs` processes one chunk at an allowance of `k` newlines. It
returns the bytes to emit and the newlines still owed. At zero allowance it
emits nothing and owes nothing, even on a nonempty chunk. At positive allowance
it emits each byte in order and lowers the allowance on each LF. If an LF
brings the allowance to zero, the step emits that LF and nothing after it. If
the chunk ends first, the step emits all of it and carries the rest of the
allowance. It buffers no pending record and inserts no LF.

`head_emit` and `head_owed` are the two fields of the step, and they walk the
chunk in the same way. After a byte at allowance `Suc m`, `next_allowance`
gives the allowance for the rest of the chunk: `m` after an LF and `Suc m`
otherwise.

```ken
pub data HeadStep = MkHeadStep (List UInt8) Nat

export MkHeadStep

pub fn head_step (k : Nat) (xs : List UInt8) : HeadStep =
  MkHeadStep (head_emit k xs) (head_owed k xs)

fn head_emit (k : Nat) (xs : List UInt8) : List UInt8 =
  match k {
    Zero ↦ Nil UInt8;
    Suc m ↦
      match xs {
        Nil ↦ Nil UInt8;
        Cons x rest ↦ Cons UInt8 x (head_emit (next_allowance (is_newline x) m) rest)
      }
  }

fn head_owed (k : Nat) (xs : List UInt8) : Nat =
  match k {
    Zero ↦ Zero;
    Suc m ↦
      match xs {
        Nil ↦ Suc m;
        Cons x rest ↦ head_owed (next_allowance (is_newline x) m) rest
      }
  }

fn next_allowance (newline : Bool) (m : Nat) : Nat =
  match newline {
    True ↦ m;
    False ↦ Suc m
  }
```

### Byte classifiers

`is_newline` is true exactly for LF (`0A`). `is_ascii_space` is true exactly
for the C-locale whitespace bytes HT, LF, VT, FF, CR and SP (`09` to `0D` and
`20`). Every other byte, including NUL, DEL and every byte at or above `80`, is
a word byte. Counting, splitting and head all use these two classifiers.

```ken
pub fn is_newline (b : UInt8) : Bool = eq_int (uint8_to_int b) (10 : Int)

pub fn is_ascii_space (b : UInt8) : Bool =
  bool_or
    (has_code b (9 : Int))
    (bool_or
      (is_newline b)
      (bool_or
        (has_code b (11 : Int))
        (bool_or
          (has_code b (12 : Int))
          (bool_or (has_code b (13 : Int)) (has_code b (32 : Int))))))

fn has_code (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code
```

## Using it

A `wc` client folds every chunk into one state. Two applications of
`count_chunked` show that three chunks give the counts of their concatenation;
induction on a list of chunks extends this to any finite chunking.

```ken example
theorem lines_example_three_chunks
      (a : Bytes) (b : Bytes) (c : Bytes)
    : Equal Counts
        (count_bytes (count_bytes (count_bytes counts_zero a) b) c)
        (count_bytes counts_zero (bytes_concat (bytes_concat a b) c)) =
  trans
    Counts
    (count_bytes (count_bytes (count_bytes counts_zero a) b) c)
    (count_bytes (count_bytes counts_zero (bytes_concat a b)) c)
    (count_bytes counts_zero (bytes_concat (bytes_concat a b) c))
    (cong
      Counts
      Counts
      (count_bytes (count_bytes counts_zero a) b)
      (count_bytes counts_zero (bytes_concat a b))
      (λstate. count_bytes state c)
      (count_chunked counts_zero a b))
    (count_chunked counts_zero (bytes_concat a b) c)
```

A `head` client emits each step's bytes as it goes. The `Bytes` form of
`head_chunked` follows from the list law and the byte view: writing out the two
emissions of a two-chunk read gives `head_bytes` of the whole input. The client
names its own copy of the emission composition.

```ken example
fn lines_example_emissions (n : Nat) (a : List UInt8) (b : List UInt8) : List UInt8 =
  match head_step n a {
    MkHeadStep emitted remaining ↦
      match head_step remaining b {
        MkHeadStep next _ ↦ list_append UInt8 emitted next
      }
  }

theorem lines_example_head_bytes
      (n : Nat) (a : Bytes) (b : Bytes)
    : Equal Bytes
        (list_to_bytes (lines_example_emissions n (bytes_to_list a) (bytes_to_list b)))
        (head_bytes n (bytes_concat a b)) =
  cong
    (List UInt8)
    Bytes
    (lines_example_emissions n (bytes_to_list a) (bytes_to_list b))
    (head_list n (bytes_to_list (bytes_concat a b)))
    list_to_bytes
    (trans
      (List UInt8)
      (lines_example_emissions n (bytes_to_list a) (bytes_to_list b))
      (head_list n (list_append UInt8 (bytes_to_list a) (bytes_to_list b)))
      (head_list n (bytes_to_list (bytes_concat a b)))
      (head_chunked n (bytes_to_list a) (bytes_to_list b))
      (cong
        (List UInt8)
        (List UInt8)
        (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
        (bytes_to_list (bytes_concat a b))
        (head_list n)
        (sym
          (List UInt8)
          (bytes_to_list (bytes_concat a b))
          (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
          (bytes_concat_list_view a b))))
```

## Laws & proofs

The package proves the five Completion laws of §77.4, in the spec's order.
Each induction is on the input list. Where a step depends on a classifier, the
proof does not case-split on `is_newline x` itself. It passes the classifier
result to a lemma about a step helper such as `split_cons`, and that lemma
splits on its `Bool` argument (see [Design notes](#design-notes)).

### Records reassemble the input

`lines_concat` lets a record consumer rebuild the original bytes. Joining the
records of `Cons x rest` gives `x` in front of the joined records of `rest`,
whichever record `x` lands in.

```ken
pub theorem lines_concat
      (xs : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (split_lines xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      trans
        (List UInt8)
        (list_concat UInt8 (split_cons (is_newline x) x (split_lines rest)))
        (Cons UInt8 x (list_concat UInt8 (split_lines rest)))
        (Cons UInt8 x rest)
        (concat_split_cons (is_newline x) x (split_lines rest))
        (cong
          (List UInt8)
          (List UInt8)
          (list_concat UInt8 (split_lines rest))
          rest
          (Cons UInt8 x)
          (lines_concat rest))
  }

theorem concat_split_cons
      (newline : Bool) (x : UInt8) (records : List (List UInt8))
    : Equal
        (List UInt8)
        (list_concat UInt8 (split_cons newline x records))
        (Cons UInt8 x (list_concat UInt8 records)) =
  match newline {
    True ↦ Refl;
    False ↦
      match records {
        Nil ↦ Refl;
        Cons first later ↦ Refl
      }
  }
```

### Line count

`line_count_newlines` gives `wc -l` its exact meaning: the line count from
`counts_zero` is the number of LF bytes. `count_lines_from` generalizes it to
any starting state, where the count adds to the lines already seen. In the
inductive step, `bump_keep` matches the line field of one `count_step` against
one step of `filter`; `keep_if` names that step of `filter`.

```ken
pub theorem line_count_newlines
      (xs : List UInt8)
    : Equal Nat
        (counts_lines (count_list counts_zero xs))
        (length UInt8 (filter UInt8 is_newline xs)) =
  trans
    Nat
    (counts_lines (count_list counts_zero xs))
    (add Zero (length UInt8 (filter UInt8 is_newline xs)))
    (length UInt8 (filter UInt8 is_newline xs))
    (count_lines_from counts_zero xs)
    ((proof zero_l for add) (length UInt8 (filter UInt8 is_newline xs)))

theorem count_lines_from
      (c : Counts) (xs : List UInt8)
    : Equal Nat
        (counts_lines (count_list c xs))
        (add (counts_lines c) (length UInt8 (filter UInt8 is_newline xs))) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦
      trans
        Nat
        (counts_lines (count_list (count_step c x) rest))
        (add (counts_lines (count_step c x)) (length UInt8 (filter UInt8 is_newline rest)))
        (add (counts_lines c) (length UInt8 (filter UInt8 is_newline (Cons UInt8 x rest))))
        (count_lines_from (count_step c x) rest)
        (match c {
          MkCounts lines _ _ _ ↦ bump_keep (is_newline x) lines x (filter UInt8 is_newline rest)
        })
  }

fn keep_if (newline : Bool) (x : UInt8) (kept : List UInt8) : List UInt8 =
  match newline {
    True ↦ Cons UInt8 x kept;
    False ↦ kept
  }

theorem bump_keep
      (newline : Bool) (lines : Nat) (x : UInt8) (kept : List UInt8)
    : Equal Nat
        (add (bump_if newline lines) (length UInt8 kept))
        (add lines (length UInt8 (keep_if newline x kept))) =
  match newline {
    True ↦ (proof suc_l for add) lines (length UInt8 kept);
    False ↦ Refl
  }
```

### Chunked counting

`count_chunked` lets `wc` choose its read boundaries freely, from any starting
state, including one inside a word. The list form `count_list_append` holds by
induction on the first list, because `count_list` is a left fold. The byte
view `bytes_concat_list_view` carries it to `Bytes`.

```ken
pub theorem count_chunked
      (c : Counts) (a : Bytes) (b : Bytes)
    : Equal Counts (count_bytes (count_bytes c a) b) (count_bytes c (bytes_concat a b)) =
  let joined_view : Equal
    (List UInt8)
    (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
    (bytes_to_list (bytes_concat a b)) =
    sym
      (List UInt8)
      (bytes_to_list (bytes_concat a b))
      (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
      (bytes_concat_list_view a b)
  in
    trans
      Counts
      (count_list (count_list c (bytes_to_list a)) (bytes_to_list b))
      (count_list c (list_append UInt8 (bytes_to_list a) (bytes_to_list b)))
      (count_list c (bytes_to_list (bytes_concat a b)))
      (sym
        Counts
        (count_list c (list_append UInt8 (bytes_to_list a) (bytes_to_list b)))
        (count_list (count_list c (bytes_to_list a)) (bytes_to_list b))
        (count_list_append c (bytes_to_list a) (bytes_to_list b)))
      (cong
        (List UInt8)
        Counts
        (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
        (bytes_to_list (bytes_concat a b))
        (count_list c)
        joined_view)

theorem count_list_append
      (c : Counts) (xs : List UInt8) (ys : List UInt8)
    : Equal Counts (count_list c (list_append UInt8 xs ys)) (count_list (count_list c xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦ count_list_append (count_step c x) rest ys
  }
```

### Head prefix

`head_prefix` returns the remainder after the head, with three facts: the head
and remainder join to the input, the head holds `min n` of the input's LF
bytes, and for positive `n` a proper head ends in LF. The boundary is vacuous
when the remainder is empty or `n` is zero. `head_boundary` names the
boundary's `match` for the signature.

The proof first shows each fact for `head_emit`, which walks the input exactly
as `head_step` does, and then transports it to `head_list` along
`head_list_emit` (in [Head as emission](#head-as-emission)). `head_rest` is the
matching remainder; there is no public `drop` in this package.

```ken
fn head_boundary (n : Nat) (prefix : List UInt8) (rest : List UInt8) : Bool =
  match n {
    Zero ↦ True;
    Suc _ ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦
          match reverse UInt8 prefix {
            Nil ↦ False;
            Cons last _ ↦ is_newline last
          }
      }
  }

pub fn head_prefix
      (n : Nat) (xs : List UInt8)
    : (rest : List UInt8) × (joins : Equal
          (List UInt8)
          (list_append UInt8 (head_list n xs) rest)
          xs) × (lf_count : Equal
          Nat
          (length UInt8 (filter UInt8 is_newline (head_list n xs)))
          (min n (length UInt8 (filter UInt8 is_newline xs)))) × IsTrue
        (head_boundary n (head_list n xs) rest) =
  let
    emitted_is_head : Equal (List UInt8) (head_emit n xs) (head_list n xs) =
      sym (List UInt8) (head_list n xs) (head_emit n xs) (head_list_emit n xs);
    emitted_boundary : IsTrue (head_boundary n (head_emit n xs) (head_rest n xs)) =
      J
        (λends _. IsTrue (boundary_from n ends (head_rest n xs)))
        (emit_boundary n xs False)
        (sym
          Bool
          (first_newline False (reverse UInt8 (head_emit n xs)))
          (last_newline False (head_emit n xs))
          (first_last False (head_emit n xs)))
  in
    (head_rest n xs,
      J (λhead _.Equal (List UInt8) (list_append UInt8 head (head_rest n xs)) xs) (emit_joins
        n
        xs) emitted_is_head,
      J (λhead
        _.Equal
        Nat
        (length UInt8 (filter UInt8 is_newline head))
        (min n (length UInt8 (filter UInt8 is_newline xs)))) (emit_lf n xs) emitted_is_head,
      J (λhead _.IsTrue (head_boundary n head (head_rest n xs))) emitted_boundary
      emitted_is_head)

fn head_rest (k : Nat) (xs : List UInt8) : List UInt8 =
  match k {
    Zero ↦ xs;
    Suc m ↦
      match xs {
        Nil ↦ Nil UInt8;
        Cons x rest ↦ head_rest (next_allowance (is_newline x) m) rest
      }
  }

theorem emit_joins
      (n : Nat) (xs : List UInt8)
    : Equal (List UInt8) (list_append UInt8 (head_emit n xs) (head_rest n xs)) xs =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦
          cong
            (List UInt8)
            (List UInt8)
            (list_append
              UInt8
              (head_emit (next_allowance (is_newline x) m) rest)
              (head_rest (next_allowance (is_newline x) m) rest))
            rest
            (Cons UInt8 x)
            (emit_joins (next_allowance (is_newline x) m) rest)
      }
  }
```

The LF count steps through one byte at a time. `lf_step` takes the count for
the rest of the input and adds the byte: an LF adds one to both sides and
lowers the allowance, and any other byte changes neither.

```ken
theorem emit_lf
      (n : Nat) (xs : List UInt8)
    : Equal Nat
        (length UInt8 (filter UInt8 is_newline (head_emit n xs)))
        (min n (length UInt8 (filter UInt8 is_newline xs))) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦
          lf_step
            (is_newline x)
            x
            m
            (filter UInt8 is_newline (head_emit (next_allowance (is_newline x) m) rest))
            (filter UInt8 is_newline rest)
            (emit_lf (next_allowance (is_newline x) m) rest)
      }
  }

theorem lf_step
      (newline : Bool) (x : UInt8) (m : Nat) (emitted : List UInt8) (all : List UInt8)
    : Equal Nat (length UInt8 emitted) (min (next_allowance newline m) (length UInt8 all))
      → Equal Nat
        (length UInt8 (keep_if newline x emitted))
        (min (Suc m) (length UInt8 (keep_if newline x all))) =
  match newline {
    True ↦ λcounted. cong Nat Nat (length UInt8 emitted) (min m (length UInt8 all)) Suc counted;
    False ↦ λcounted. counted
  }
```

The boundary fact needs the last byte of the head, but `head_boundary` reads
it through `reverse`. `last_newline before xs` tracks the same byte forwards,
returning `before` for an empty list, and `first_last` proves it equal to the
`reverse` form. `boundary_from` is `head_boundary` with that byte's test
abstracted. The induction carries the flag of the byte just emitted, so after
an LF that ends the allowance the remainder may be nonempty while the head
still ends in that LF.

```ken
fn boundary_from (n : Nat) (ends_in_newline : Bool) (rest : List UInt8) : Bool =
  match n {
    Zero ↦ True;
    Suc _ ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦ ends_in_newline
      }
  }

fn last_newline (before : Bool) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ before;
    Cons x rest ↦ last_newline (is_newline x) rest
  }

fn first_newline (otherwise : Bool) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ otherwise;
    Cons x _ ↦ is_newline x
  }

theorem emit_boundary
      (n : Nat) (xs : List UInt8) (before : Bool)
    : IsTrue (boundary_from n (last_newline before (head_emit n xs)) (head_rest n xs)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦
          boundary_step
            (is_newline x)
            m
            rest
            (emit_boundary (next_allowance (is_newline x) m) rest (is_newline x))
      }
  }

theorem boundary_step
      (newline : Bool) (m : Nat) (rest : List UInt8)
    : IsTrue
        (boundary_from
          (next_allowance newline m)
          (last_newline newline (head_emit (next_allowance newline m) rest))
          (head_rest (next_allowance newline m) rest))
      → IsTrue
        (boundary_from
          (Suc m)
          (last_newline newline (head_emit (next_allowance newline m) rest))
          (head_rest (next_allowance newline m) rest)) =
  match newline {
    True ↦
      match m {
        Zero ↦
          match rest {
            Nil ↦ λbounded. Proved;
            Cons _ _ ↦ λbounded. Proved
          };
        Suc _ ↦ λbounded. bounded
      };
    False ↦ λbounded. bounded
  }

theorem first_last
      (before : Bool) (xs : List UInt8)
    : Equal Bool (first_newline before (reverse UInt8 xs)) (last_newline before xs) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦
      trans
        Bool
        (first_newline
          before
          (list_append UInt8 (reverse UInt8 rest) (Cons UInt8 x (Nil UInt8))))
        (first_newline (is_newline x) (reverse UInt8 rest))
        (last_newline (is_newline x) rest)
        (first_snoc before (reverse UInt8 rest) x)
        (first_last (is_newline x) rest)
  }

theorem first_snoc
      (before : Bool) (xs : List UInt8) (x : UInt8)
    : Equal Bool
        (first_newline before (list_append UInt8 xs (Cons UInt8 x (Nil UInt8))))
        (first_newline (is_newline x) xs) =
  match xs {
    Nil ↦ Refl;
    Cons _ _ ↦ Refl
  }
```

### Chunked head

`head_chunked` lets the reader emit the prefix across a read boundary without
changing its bytes. `head_emissions` names the composition of two steps for
the signature. Both steps reduce to their fields, so the law is
`emit_chunked`, a statement about `head_emit` alone, followed by
`head_list_emit`.

```ken
fn head_emissions (n : Nat) (a : List UInt8) (b : List UInt8) : List UInt8 =
  match head_step n a {
    MkHeadStep emitted remaining ↦
      match head_step remaining b {
        MkHeadStep next _ ↦ list_append UInt8 emitted next
      }
  }

pub theorem head_chunked
      (n : Nat) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8) (head_emissions n a b) (head_list n (list_append UInt8 a b)) =
  trans
    (List UInt8)
    (list_append UInt8 (head_emit n a) (head_emit (head_owed n a) b))
    (head_emit n (list_append UInt8 a b))
    (head_list n (list_append UInt8 a b))
    (emit_chunked n a b)
    (sym
      (List UInt8)
      (head_list n (list_append UInt8 a b))
      (head_emit n (list_append UInt8 a b))
      (head_list_emit n (list_append UInt8 a b)))

theorem emit_chunked
      (n : Nat) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (head_emit n a) (head_emit (head_owed n a) b))
        (head_emit n (list_append UInt8 a b)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match a {
        Nil ↦ Refl;
        Cons x rest ↦
          cong
            (List UInt8)
            (List UInt8)
            (list_append
              UInt8
              (head_emit (next_allowance (is_newline x) m) rest)
              (head_emit (head_owed (next_allowance (is_newline x) m) rest) b))
            (head_emit (next_allowance (is_newline x) m) (list_append UInt8 rest b))
            (Cons UInt8 x)
            (emit_chunked (next_allowance (is_newline x) m) rest b)
      }
  }
```

### Head as emission

`head_list_emit` connects the record definition of the head to the step's
emission. Taking `Suc m` records of `split_cons newline x records` gives `x`
in front of `next_allowance newline m` records of the rest: after an LF, `x`
is a whole record, and otherwise it joins the first one.

```ken
theorem head_list_emit
      (n : Nat) (xs : List UInt8)
    : Equal (List UInt8) (head_list n xs) (head_emit n xs) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦
          trans
            (List UInt8)
            (list_concat
              UInt8
              (take (List UInt8) (Suc m) (split_cons (is_newline x) x (split_lines rest))))
            (Cons UInt8 x (head_list (next_allowance (is_newline x) m) rest))
            (Cons UInt8 x (head_emit (next_allowance (is_newline x) m) rest))
            (take_split_cons (is_newline x) x m (split_lines rest))
            (cong
              (List UInt8)
              (List UInt8)
              (head_list (next_allowance (is_newline x) m) rest)
              (head_emit (next_allowance (is_newline x) m) rest)
              (Cons UInt8 x)
              (head_list_emit (next_allowance (is_newline x) m) rest))
      }
  }

theorem take_split_cons
      (newline : Bool) (x : UInt8) (m : Nat) (records : List (List UInt8))
    : Equal
        (List UInt8)
        (list_concat UInt8 (take (List UInt8) (Suc m) (split_cons newline x records)))
        (Cons
          UInt8
          x
          (list_concat UInt8 (take (List UInt8) (next_allowance newline m) records))) =
  match newline {
    True ↦ Refl;
    False ↦
      match records {
        Nil ↦
          match m {
            Zero ↦ Refl;
            Suc _ ↦ Refl
          };
        Cons first later ↦ Refl
      }
  }
```

## Design notes

**Classifier results as arguments.** A dependent `match` on `is_newline x`
refines only the occurrences written as `is_newline x`. Inside `split_lines`,
`head_emit` or `filter`, the classifier is reached by unfolding, and the
`match` does not refine it there. Each definition therefore passes the
classifier result to a small helper (`split_cons`, `next_allowance`,
`bump_if`), and the proofs pass the same `is_newline x` to lemmas that
case-split on a `Bool` variable (`concat_split_cons`, `take_split_cons`,
`bump_keep`, `lf_step`, `boundary_step`). The kernel never needs to compute
`uint8_to_int` on an unknown byte.

**The head step as two fields.** `head_step` builds its result from
`head_emit` and `head_owed`, which walk the chunk in the same way. The
composition in `head_chunked` then reduces to those fields with no lemma about
the pair. A single walk that returns the pair would avoid the second pass over
a chunk, but each field's proof would then first have to rewrite the pair.

**A word is counted at its first byte.** Counting at the start of a word lets
the state carry only the in-word flag, so the count needs no finalizer at the
end of input. The flag is what makes chunking invisible: `"a b"` then `"c\n"`
continues the word `bc` instead of starting a third word. A counter that
cleared the flag at each chunk boundary would make `count_chunked` false, and
the seed's reset-flag control evaluates that case.

**Local helpers.** `Derived` keeps its `drop` private, and §77 gives this
package no public `drop`, so `head_prefix` returns the remainder computed by
the private `head_rest`. `head_boundary` and `head_emissions` name the
`match` expressions in the public signatures; a client names its own
convertible copy, as the second example does.

## References

- POSIX `wc` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/wc.html> — lines
  as newline characters, and words as runs of non-whitespace.
- POSIX `head` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/head.html> — the
  first `n` lines of the input.
- POSIX `isspace` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/functions/isspace.html> —
  the six whitespace characters of the POSIX locale.

## Trust & derivation

1. **Spec and WP.** Spec §77,
   [Byte lines and words](../../../../spec/50-stdlib/77-text-lines.md); built
   by `CAT-DATA-TEXT-LINES`. The conformance seed is
   [`seed-text-lines.md`](../../../../conformance/stdlib/text/seed-text-lines.md).
2. **Public API.** `Counts` and `MkCounts`, `counts_zero`, `counts_lines`,
   `counts_words`, `counts_bytes_seen`, `count_step`, `count_list`,
   `count_bytes`, `split_lines`, `lines`, `head_list`, `head_bytes`,
   `HeadStep` and `MkHeadStep`, `head_step`, `is_newline`, `is_ascii_space`,
   and the laws `lines_concat`, `line_count_newlines`, `count_chunked`,
   `head_prefix` and `head_chunked`. Every other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Count lines, words and bytes | [Counting](#counting) |
   | Split records or take a head | [Records and head](#records-and-head) |
   | Stream a head over chunks | [Chunked head](#chunked-head) |
   | Check the byte classes | [Byte classifiers](#byte-classifiers) |
   | Chain the chunk laws in a client | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or a case analysis on its constructors. The classifiers use
   the primitives `uint8_to_int` and `eq_int`, and `bool_or` from
   `Core.Classes.LawfulClasses`. `head_list` uses `list_concat` and `take`
   from `Data.Collections.Derived`. The `Bytes` operations use the primitives
   `bytes_to_list` and `list_to_bytes`. The proofs use `filter`,
   `list_append` and `reverse` from `Data.Collections.Derived`, `length` from
   `Data.Collections.List`, `add` and its `zero_l` and `suc_l` proofs from
   `Data.Numeric.Nat.Arithmetic`, `min` from `Data.Numeric.Nat.Order`,
   `IsTrue`, and `cong`, `sym` and `trans` from `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. `count_chunked` uses the existing
   view law `bytes_concat_list_view` from
   `Data.Binary.BytesPrimitiveContracts`, which stays in that package's trust
   ledger.
6. **Proof families.** `lines_concat` rests on `concat_split_cons`.
   `line_count_newlines` rests on `count_lines_from` and `bump_keep`.
   `count_chunked` rests on `count_list_append`. `head_prefix` rests on
   `head_list_emit` and on `emit_joins`, `emit_lf` with `lf_step`, and
   `emit_boundary` with `boundary_step`, `first_last` and `first_snoc`.
   `head_chunked` rests on `emit_chunked` and `head_list_emit`, which rests
   on `take_split_cons`.
7. **Consumers.** The coreutils `wc` and `head` clients, and record splitting
   for `sort` and `uniq`.
8. **Validation.** `crates/ken-elaborator/tests/cat_data_text_lines.rs`
   checks the trust identity set and runs the seed's cases: the evaluated
   rows, including the reset-flag control, the classifier sweep over all 256
   bytes, and the open law clients citing the owned laws.
