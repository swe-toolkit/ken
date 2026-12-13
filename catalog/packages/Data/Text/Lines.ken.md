# Byte lines and words

`Data.Text.Lines` splits a byte input into newline-terminated records, counts
its lines, words and bytes, selects the prefix that ends at its `n`-th
newline, keeps its last `n` records, and cuts a record into delimited fields.
The counter, the head step and the tail step work on chunks, and their laws
prove that any chunking gives the result of the whole input.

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

`tail -n` cannot emit anything until the input ends, so its state must stay
small however long the input is. `tail_step` keeps at most `n` complete
records and the bytes after the last LF; `tail_bounded` proves that bound, and
`tail_chunked` proves that the chunk boundaries do not change the state.
`cut -d` splits one record at a delimiter byte and keeps the fields a
selector picks; `fields_join` proves that the split loses no byte.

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
import Core.Classes.LawfulClasses (IsTrue, bool_or, leq_nat, uint8_deceq_sound)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesPrimitiveContracts (bytes_concat_list_view)

import Data.Collections.Derived (filter, list_append, list_concat, reverse, take)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (leq_nat_successor_bound, min)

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

### Last records

`tail_list n xs` joins the last `n` records of `xs` in input order, with the
record boundaries of `split_lines`. It is empty for `n = 0` or empty input,
and is the whole input when `n` is at least the number of records. A nonempty
unterminated last record counts toward `n`, and a final LF does not add an
empty record. It runs the chunked tail below over the whole input as one
chunk.

```ken
pub fn tail_list (n : Nat) (xs : List UInt8) : List UInt8 =
  tail_finish n (tail_step n tail_start xs)

pub fn tail_bytes (n : Nat) (b : Bytes) : Bytes = list_to_bytes (tail_list n (bytes_to_list b))
```

### Chunked tail

A `TailState` holds the complete records kept so far, oldest first, each
ending in LF, and the pending bytes after the most recent LF. A reader starts
from `tail_start`, passes every chunk to `tail_step` with the same allowance
`n`, and calls `tail_finish` at the end of input.

`tail_step` is a left fold of `tail_byte`. A byte extends the pending record.
`tail_place` takes the byte's `is_newline` result: after an LF it closes the
record, appends it to the kept records and keeps only the last `n` of them;
otherwise the extended record stays pending. A chunk boundary closes no
record and drops or inserts no byte.

```ken
pub data TailState = MkTailState (List (List UInt8)) (List UInt8)

export MkTailState

pub const tail_start : TailState = MkTailState (Nil (List UInt8)) (Nil UInt8)

pub fn tail_step (n : Nat) (s : TailState) (xs : List UInt8) : TailState =
  match xs {
    Nil ↦ s;
    Cons x rest ↦ tail_step n (tail_byte n s x) rest
  }

fn tail_byte (n : Nat) (s : TailState) (x : UInt8) : TailState =
  match s {
    MkTailState done pend ↦
      tail_place (is_newline x) n done (list_append UInt8 pend (Cons UInt8 x (Nil UInt8)))
  }

fn tail_place
      (newline : Bool) (n : Nat) (done : List (List UInt8)) (line : List UInt8)
    : TailState =
  match newline {
    True ↦
      MkTailState
        (keep_last
          n
          (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8)))))
        (Nil UInt8);
    False ↦ MkTailState done line
  }

fn keep_last (n : Nat) (rs : List (List UInt8)) : List (List UInt8) =
  reverse (List UInt8) (take (List UInt8) n (reverse (List UInt8) rs))
```

`tail_finish` joins the kept records. A nonempty pending record is the last
record of the input, so it takes one of the `n` slots: at zero allowance the
result is empty, and otherwise it follows the last `n - 1` kept records.

```ken
pub fn tail_finish (n : Nat) (s : TailState) : List UInt8 =
  match s {
    MkTailState done pend ↦
      match pend {
        Nil ↦ list_concat UInt8 (keep_last n done);
        Cons _ _ ↦
          match n {
            Zero ↦ Nil UInt8;
            Suc m ↦ list_append UInt8 (list_concat UInt8 (keep_last m done)) pend
          }
      }
  }
```

### Fields of a record

`split_fields d r` cuts the record at every byte equal to the delimiter `d`,
removes that byte and keeps every other byte in order. `k` delimiters give
`k + 1` fields, empty ones included, so an empty record has one empty field.
`field_cons` places one byte in front of the fields of the rest of the record:
a delimiter starts a new empty field, and any other byte joins the first
field. `is_delim` compares the two bytes' `uint8_to_int` codes with `eq_int`.

`join_fields d fs` puts one `d` between consecutive fields. `fields d sel r`
keeps the field at index `i`, counting from `Zero`, exactly when `sel i` is
true; `select_from` visits each field once, in order. LF is an ordinary byte
here, unless it is the delimiter.

```ken
pub fn split_fields (d : UInt8) (r : List UInt8) : List (List UInt8) =
  match r {
    Nil ↦ Cons (List UInt8) (Nil UInt8) (Nil (List UInt8));
    Cons x rest ↦ field_cons (is_delim x d) x (split_fields d rest)
  }

fn field_cons (delim : Bool) (x : UInt8) (fs : List (List UInt8)) : List (List UInt8) =
  match delim {
    True ↦ Cons (List UInt8) (Nil UInt8) fs;
    False ↦
      match fs {
        Nil ↦ Cons (List UInt8) (Cons UInt8 x (Nil UInt8)) (Nil (List UInt8));
        Cons first later ↦ Cons (List UInt8) (Cons UInt8 x first) later
      }
  }

fn is_delim (x : UInt8) (d : UInt8) : Bool = eq_int (uint8_to_int x) (uint8_to_int d)

pub fn join_fields (d : UInt8) (fs : List (List UInt8)) : List UInt8 =
  match fs {
    Nil ↦ Nil UInt8;
    Cons f rest ↦
      match rest {
        Nil ↦ f;
        Cons _ _ ↦ list_append UInt8 f (Cons UInt8 d (join_fields d rest))
      }
  }

pub fn fields (d : UInt8) (sel : Nat → Bool) (r : List UInt8) : List (List UInt8) =
  select_from sel Zero (split_fields d r)

fn keep_field (keep : Bool) (f : List UInt8) (later : List (List UInt8)) : List (List UInt8) =
  match keep {
    True ↦ Cons (List UInt8) f later;
    False ↦ later
  }

fn select_from (sel : Nat → Bool) (i : Nat) (fs : List (List UInt8)) : List (List UInt8) =
  match fs {
    Nil ↦ Nil (List UInt8);
    Cons f rest ↦ keep_field (sel i) f (select_from sel (Suc i) rest)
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

A `tail` client carries one `TailState` across its reads and finishes once at
the end of input. One application of `tail_chunked` shows that a two-chunk
read gives `tail_list` of the whole input; the seed's `lines-tail-chunked`
case evaluates this for `b"a\nb"` and `b"\nc"`.

```ken example
theorem lines_example_tail_chunks
      (n : Nat) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (tail_finish n (tail_step n (tail_step n tail_start a) b))
        (tail_list n (list_append UInt8 a b)) =
  cong
    TailState
    (List UInt8)
    (tail_step n (tail_step n tail_start a) b)
    (tail_step n tail_start (list_append UInt8 a b))
    (tail_finish n)
    (tail_chunked n tail_start a b)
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
    : (rest : List UInt8)
      × (joins : Equal (List UInt8) (list_append UInt8 (head_list n xs) rest) xs)
      × (lf_count : Equal
          Nat
          (length UInt8 (filter UInt8 is_newline (head_list n xs)))
          (min n (length UInt8 (filter UInt8 is_newline xs))))
      × IsTrue (head_boundary n (head_list n xs) rest) =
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
      J
        (λhead _.Equal (List UInt8) (list_append UInt8 head (head_rest n xs)) xs)
        (emit_joins n xs)
        emitted_is_head,
      J
        (λhead
          _.Equal
          Nat
          (length UInt8 (filter UInt8 is_newline head))
          (min n (length UInt8 (filter UInt8 is_newline xs))))
        (emit_lf n xs)
        emitted_is_head,
      J
        (λhead _.IsTrue (head_boundary n head (head_rest n xs)))
        emitted_boundary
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

### Chunked tail

`tail_chunked` lets the reader choose its read boundaries freely: stepping
over `a` and then `b` gives the same state as stepping over their
concatenation, from any starting state. It holds by induction on `a`, because
`tail_step` is a left fold.

```ken
pub theorem tail_chunked
      (n : Nat) (s : TailState) (a : List UInt8) (b : List UInt8)
    : Equal TailState
        (tail_step n (tail_step n s a) b)
        (tail_step n s (list_append UInt8 a b)) =
  match a {
    Nil ↦ Refl;
    Cons x rest ↦ tail_chunked n (tail_byte n s x) rest b
  }
```

### Tail as an unbounded fold

The remaining tail laws compare the bounded reader with a fold that never
drops a record. `full_step` is `tail_step` without the `keep_last` call: it
keeps every completed record and the same pending bytes. `trim n` applies
`keep_last n` to the completed records of a state and leaves the pending
bytes alone.

```ken
fn full_step (s : TailState) (xs : List UInt8) : TailState =
  match xs {
    Nil ↦ s;
    Cons x rest ↦ full_step (full_byte s x) rest
  }

fn full_byte (s : TailState) (x : UInt8) : TailState =
  match s {
    MkTailState done pend ↦
      full_place (is_newline x) done (list_append UInt8 pend (Cons UInt8 x (Nil UInt8)))
  }

fn full_place (newline : Bool) (done : List (List UInt8)) (line : List UInt8) : TailState =
  match newline {
    True ↦
      MkTailState
        (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8))))
        (Nil UInt8);
    False ↦ MkTailState done line
  }

fn trim (n : Nat) (s : TailState) : TailState =
  match s {
    MkTailState done pend ↦ MkTailState (keep_last n done) pend
  }

fn tail_done (s : TailState) : List (List UInt8) =
  match s {
    MkTailState done _ ↦ done
  }
```

`tail_full` says that the bounded reader is the trimmed unbounded fold. Each
step commutes with trimming: a byte without an LF only extends the pending
bytes, and an LF appends a record, after which trimming the already trimmed
list gives what trimming the whole list gives (`keep_last_snoc`). That lemma
reverses the list, so the new record comes first, and uses the Derived
`prefix` law for `take` with `leq_nat_successor_bound`.

```ken
theorem tail_full
      (n : Nat) (xs : List UInt8)
    : Equal TailState (tail_step n tail_start xs) (trim n (full_step tail_start xs)) =
  trans
    TailState
    (tail_step n tail_start xs)
    (tail_step n (trim n tail_start) xs)
    (trim n (full_step tail_start xs))
    (cong
      (List (List UInt8))
      TailState
      (Nil (List UInt8))
      (keep_last n (Nil (List UInt8)))
      (λkept. tail_step n (MkTailState kept (Nil UInt8)) xs)
      (sym
        (List (List UInt8))
        (keep_last n (Nil (List UInt8)))
        (Nil (List UInt8))
        (keep_last_nil n)))
    (step_trim n tail_start xs)

theorem keep_last_nil
      (n : Nat)
    : Equal (List (List UInt8)) (keep_last n (Nil (List UInt8))) (Nil (List UInt8)) =
  match n {
    Zero ↦ Proved;
    Suc _ ↦ Proved
  }

theorem step_trim
      (n : Nat) (s : TailState) (xs : List UInt8)
    : Equal TailState (tail_step n (trim n s) xs) (trim n (full_step s xs)) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦
      trans
        TailState
        (tail_step n (tail_byte n (trim n s) x) rest)
        (tail_step n (trim n (full_byte s x)) rest)
        (trim n (full_step (full_byte s x) rest))
        (cong
          TailState
          TailState
          (tail_byte n (trim n s) x)
          (trim n (full_byte s x))
          (λnext. tail_step n next rest)
          (byte_trim n s x))
        (step_trim n (full_byte s x) rest)
  }

theorem byte_trim
      (n : Nat) (s : TailState) (x : UInt8)
    : Equal TailState (tail_byte n (trim n s) x) (trim n (full_byte s x)) =
  match s {
    MkTailState done pend ↦
      place_trim (is_newline x) n done (list_append UInt8 pend (Cons UInt8 x (Nil UInt8)))
  }

theorem place_trim
      (newline : Bool) (n : Nat) (done : List (List UInt8)) (line : List UInt8)
    : Equal TailState
        (tail_place newline n (keep_last n done) line)
        (trim n (full_place newline done line)) =
  match newline {
    True ↦
      cong
        (List (List UInt8))
        TailState
        (keep_last
          n
          (list_append
            (List UInt8)
            (keep_last n done)
            (Cons (List UInt8) line (Nil (List UInt8)))))
        (keep_last
          n
          (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8)))))
        (λkept. MkTailState kept (Nil UInt8))
        (keep_last_snoc n done line);
    False ↦ Refl
  }

theorem keep_last_snoc
      (n : Nat) (done : List (List UInt8)) (line : List UInt8)
    : Equal
        (List (List UInt8))
        (keep_last
          n
          (list_append
            (List UInt8)
            (keep_last n done)
            (Cons (List UInt8) line (Nil (List UInt8)))))
        (keep_last
          n
          (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8))))) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      cong
        (List (List UInt8))
        (List (List UInt8))
        (take
          (List UInt8)
          (Suc m)
          (reverse
            (List UInt8)
            (list_append
              (List UInt8)
              (keep_last (Suc m) done)
              (Cons (List UInt8) line (Nil (List UInt8))))))
        (take
          (List UInt8)
          (Suc m)
          (reverse
            (List UInt8)
            (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8))))))
        (reverse (List UInt8))
        (trans
          (List (List UInt8))
          (take
            (List UInt8)
            (Suc m)
            (reverse
              (List UInt8)
              (list_append
                (List UInt8)
                (keep_last (Suc m) done)
                (Cons (List UInt8) line (Nil (List UInt8))))))
          (Cons (List UInt8) line (take (List UInt8) m (reverse (List UInt8) done)))
          (take
            (List UInt8)
            (Suc m)
            (reverse
              (List UInt8)
              (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8))))))
          (trans
            (List (List UInt8))
            (take
              (List UInt8)
              (Suc m)
              (reverse
                (List UInt8)
                (list_append
                  (List UInt8)
                  (keep_last (Suc m) done)
                  (Cons (List UInt8) line (Nil (List UInt8))))))
            (Cons
              (List UInt8)
              line
              (take (List UInt8) m (take (List UInt8) (Suc m) (reverse (List UInt8) done))))
            (Cons (List UInt8) line (take (List UInt8) m (reverse (List UInt8) done)))
            (trans
              (List (List UInt8))
              (take
                (List UInt8)
                (Suc m)
                (reverse
                  (List UInt8)
                  (list_append
                    (List UInt8)
                    (keep_last (Suc m) done)
                    (Cons (List UInt8) line (Nil (List UInt8))))))
              (Cons
                (List UInt8)
                line
                (take (List UInt8) m (reverse (List UInt8) (keep_last (Suc m) done))))
              (Cons
                (List UInt8)
                line
                (take (List UInt8) m (take (List UInt8) (Suc m) (reverse (List UInt8) done))))
              (cong
                (List (List UInt8))
                (List (List UInt8))
                (reverse
                  (List UInt8)
                  (list_append
                    (List UInt8)
                    (keep_last (Suc m) done)
                    (Cons (List UInt8) line (Nil (List UInt8)))))
                (Cons (List UInt8) line (reverse (List UInt8) (keep_last (Suc m) done)))
                (take (List UInt8) (Suc m))
                (reverse_snoc (List UInt8) (keep_last (Suc m) done) line))
              (cong
                (List (List UInt8))
                (List (List UInt8))
                (reverse (List UInt8) (keep_last (Suc m) done))
                (take (List UInt8) (Suc m) (reverse (List UInt8) done))
                (λkept. Cons (List UInt8) line (take (List UInt8) m kept))
                ((proof involutive for reverse)
                  (List UInt8)
                  (take (List UInt8) (Suc m) (reverse (List UInt8) done)))))
            (cong
              (List (List UInt8))
              (List (List UInt8))
              (take (List UInt8) m (take (List UInt8) (Suc m) (reverse (List UInt8) done)))
              (take (List UInt8) m (reverse (List UInt8) done))
              (Cons (List UInt8) line)
              ((proof prefix for take)
                (List UInt8)
                m
                (Suc m)
                (reverse (List UInt8) done)
                (leq_nat_successor_bound m))))
          (sym
            (List (List UInt8))
            (take
              (List UInt8)
              (Suc m)
              (reverse
                (List UInt8)
                (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8))))))
            (Cons (List UInt8) line (take (List UInt8) m (reverse (List UInt8) done)))
            (cong
              (List (List UInt8))
              (List (List UInt8))
              (reverse
                (List UInt8)
                (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8)))))
              (Cons (List UInt8) line (reverse (List UInt8) done))
              (take (List UInt8) (Suc m))
              (reverse_snoc (List UInt8) done line))))
  }
```

The list lemmas below are small. `keep_last_twice` trims with a smaller
bound after a larger one. `reverse_snoc` and `reverse_append` move `reverse`
across an append; the Derived package keeps its own copy of `reverse_snoc`
private, so this package carries one. The length lemmas give
`length (keep_last k rs) = min k (length rs)`.

```ken
theorem keep_last_twice
      (m : Nat) (k : Nat) (rs : List (List UInt8))
    : Equal Bool (leq_nat m k) True
      → Equal (List (List UInt8)) (keep_last m (keep_last k rs)) (keep_last m rs) =
  λwithin.
    trans
      (List (List UInt8))
      (keep_last m (keep_last k rs))
      (reverse
        (List UInt8)
        (take (List UInt8) m (take (List UInt8) k (reverse (List UInt8) rs))))
      (keep_last m rs)
      (cong
        (List (List UInt8))
        (List (List UInt8))
        (reverse (List UInt8) (keep_last k rs))
        (take (List UInt8) k (reverse (List UInt8) rs))
        (λkept. reverse (List UInt8) (take (List UInt8) m kept))
        ((proof involutive for reverse)
          (List UInt8)
          (take (List UInt8) k (reverse (List UInt8) rs))))
      (cong
        (List (List UInt8))
        (List (List UInt8))
        (take (List UInt8) m (take (List UInt8) k (reverse (List UInt8) rs)))
        (take (List UInt8) m (reverse (List UInt8) rs))
        (reverse (List UInt8))
        ((proof prefix for take) (List UInt8) m k (reverse (List UInt8) rs) within))

theorem reverse_snoc
      (a : Type) (xs : List a) (y : a)
    : Equal
        (List a)
        (reverse a (list_append a xs (Cons a y (Nil a))))
        (Cons a y (reverse a xs)) =
  match xs {
    Nil ↦ cong (List a) (List a) (Nil a) (Nil a) (Cons a y) Proved;
    Cons h t ↦
      cong
        (List a)
        (List a)
        (reverse a (list_append a t (Cons a y (Nil a))))
        (Cons a y (reverse a t))
        (λreversed. list_append a reversed (Cons a h (Nil a)))
        (reverse_snoc a t y)
  }

theorem reverse_append
      (a : Type) (xs : List a) (ys : List a)
    : Equal
        (List a)
        (reverse a (list_append a xs ys))
        (list_append a (reverse a ys) (reverse a xs)) =
  match xs {
    Nil ↦
      sym
        (List a)
        (list_append a (reverse a ys) (Nil a))
        (reverse a ys)
        ((proof right_unit for list_append) a (reverse a ys));
    Cons h t ↦
      trans
        (List a)
        (list_append a (reverse a (list_append a t ys)) (Cons a h (Nil a)))
        (list_append a (list_append a (reverse a ys) (reverse a t)) (Cons a h (Nil a)))
        (list_append a (reverse a ys) (list_append a (reverse a t) (Cons a h (Nil a))))
        (cong
          (List a)
          (List a)
          (reverse a (list_append a t ys))
          (list_append a (reverse a ys) (reverse a t))
          (λreversed. list_append a reversed (Cons a h (Nil a)))
          (reverse_append a t ys))
        ((proof assoc for list_append) a (reverse a ys) (reverse a t) (Cons a h (Nil a)))
  }

theorem length_snoc
      (a : Type) (xs : List a) (y : a)
    : Equal Nat (length a (list_append a xs (Cons a y (Nil a)))) (Suc (length a xs)) =
  match xs {
    Nil ↦ Proved;
    Cons _ t ↦
      cong
        Nat
        Nat
        (length a (list_append a t (Cons a y (Nil a))))
        (Suc (length a t))
        Suc
        (length_snoc a t y)
  }

theorem length_reverse
      (a : Type) (xs : List a)
    : Equal Nat (length a (reverse a xs)) (length a xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      trans
        Nat
        (length a (list_append a (reverse a t) (Cons a h (Nil a))))
        (Suc (length a (reverse a t)))
        (Suc (length a t))
        (length_snoc a (reverse a t) h)
        (cong Nat Nat (length a (reverse a t)) (length a t) Suc (length_reverse a t))
  }

theorem length_keep_last
      (n : Nat) (rs : List (List UInt8))
    : Equal Nat (length (List UInt8) (keep_last n rs)) (min n (length (List UInt8) rs)) =
  trans
    Nat
    (length (List UInt8) (keep_last n rs))
    (length (List UInt8) (take (List UInt8) n (reverse (List UInt8) rs)))
    (min n (length (List UInt8) rs))
    (length_reverse (List UInt8) (take (List UInt8) n (reverse (List UInt8) rs)))
    (trans
      Nat
      (length (List UInt8) (take (List UInt8) n (reverse (List UInt8) rs)))
      (min n (length (List UInt8) (reverse (List UInt8) rs)))
      (min n (length (List UInt8) rs))
      ((proof length for take) (List UInt8) n (reverse (List UInt8) rs))
      (cong
        Nat
        Nat
        (length (List UInt8) (reverse (List UInt8) rs))
        (length (List UInt8) rs)
        (min n)
        (length_reverse (List UInt8) rs)))
```

### Bounded state

`tail_bounded` states the reader's state bound: at most `n` completed
records and a pending part with no LF. Trimming leaves at most `n` records,
by `length_keep_last` and the `leq_left` law for `min`. The pending part
starts empty and gains only bytes that are not LF, since an LF moves it into
the completed records (`full_clean`). `tail_held` and `tail_pending` read the
two fields of a state.

```ken
fn tail_held (s : TailState) : Nat =
  match s {
    MkTailState done _ ↦ length (List UInt8) done
  }

fn tail_pending (s : TailState) : List UInt8 =
  match s {
    MkTailState _ pend ↦ pend
  }

fn bounded_at (n : Nat) (s : TailState) : Omega =
  (held : IsTrue (leq_nat (tail_held s) n))
    × Equal (List UInt8) (filter UInt8 is_newline (tail_pending s)) (Nil UInt8)

pub theorem tail_bounded
      (n : Nat) (xs : List UInt8)
    : (held : IsTrue (leq_nat (tail_held (tail_step n tail_start xs)) n))
      × Equal
        (List UInt8)
        (filter UInt8 is_newline (tail_pending (tail_step n tail_start xs)))
        (Nil UInt8) =
  J
    (λstate _. bounded_at n state)
    (bounded_trim n (full_step tail_start xs) (full_clean xs tail_start Proved))
    (sym
      TailState
      (tail_step n tail_start xs)
      (trim n (full_step tail_start xs))
      (tail_full n xs))

theorem bounded_trim
      (n : Nat) (s : TailState)
    : Equal (List UInt8) (filter UInt8 is_newline (tail_pending s)) (Nil UInt8)
      → bounded_at n (trim n s) =
  match s {
    MkTailState done _ ↦ λclean. (keep_last_bound n done, clean)
  }

theorem keep_last_bound
      (n : Nat) (rs : List (List UInt8))
    : IsTrue (leq_nat (length (List UInt8) (keep_last n rs)) n) =
  J
    (λcount _. IsTrue (leq_nat count n))
    ((proof leq_left for min) n (length (List UInt8) rs))
    (sym
      Nat
      (length (List UInt8) (keep_last n rs))
      (min n (length (List UInt8) rs))
      (length_keep_last n rs))
```

```ken
theorem full_clean
      (xs : List UInt8)
    : (s : TailState)
      → Equal (List UInt8) (filter UInt8 is_newline (tail_pending s)) (Nil UInt8)
      → Equal
        (List UInt8)
        (filter UInt8 is_newline (tail_pending (full_step s xs)))
        (Nil UInt8) =
  match xs {
    Nil ↦ λs. λclean. clean;
    Cons x rest ↦ λs. λclean. full_clean rest (full_byte s x) (byte_clean s x clean)
  }

theorem byte_clean
      (s : TailState) (x : UInt8)
    : Equal (List UInt8) (filter UInt8 is_newline (tail_pending s)) (Nil UInt8)
      → Equal
        (List UInt8)
        (filter UInt8 is_newline (tail_pending (full_byte s x)))
        (Nil UInt8) =
  match s {
    MkTailState done pend ↦ λclean. place_clean (is_newline x) done pend x Refl clean
  }

theorem place_clean
      (newline : Bool) (done : List (List UInt8)) (pend : List UInt8) (x : UInt8)
    : Equal Bool (is_newline x) newline
      → Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)
      → Equal
        (List UInt8)
        (filter
          UInt8
          is_newline
          (tail_pending
            (full_place newline done (list_append UInt8 pend (Cons UInt8 x (Nil UInt8))))))
        (Nil UInt8) =
  match newline {
    True ↦ λ_. λ_. Proved;
    False ↦ λplain. λclean. snoc_clean pend x plain clean
  }

theorem snoc_clean
      (pend : List UInt8) (x : UInt8)
    : Equal Bool (is_newline x) False
      → Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)
      → Equal
        (List UInt8)
        (filter UInt8 is_newline (list_append UInt8 pend (Cons UInt8 x (Nil UInt8))))
        (Nil UInt8) =
  λplain.
    λclean.
      trans
        (List UInt8)
        (filter UInt8 is_newline (list_append UInt8 pend (Cons UInt8 x (Nil UInt8))))
        (list_append
          UInt8
          (filter UInt8 is_newline pend)
          (filter UInt8 is_newline (Cons UInt8 x (Nil UInt8))))
        (Nil UInt8)
        ((proof append for filter) UInt8 is_newline pend (Cons UInt8 x (Nil UInt8)))
        (trans
          (List UInt8)
          (list_append
            UInt8
            (filter UInt8 is_newline pend)
            (filter UInt8 is_newline (Cons UInt8 x (Nil UInt8))))
          (keep_if (is_newline x) x (Nil UInt8))
          (Nil UInt8)
          (cong
            (List UInt8)
            (List UInt8)
            (filter UInt8 is_newline pend)
            (Nil UInt8)
            (λkept. list_append UInt8 kept (filter UInt8 is_newline (Cons UInt8 x (Nil UInt8))))
            clean)
          (cong
            Bool
            (List UInt8)
            (is_newline x)
            False
            (λnewline. keep_if newline x (Nil UInt8))
            plain))
```

### Records of the unbounded fold

`full_records` relates the unbounded fold to `split_lines`. From a state
whose pending part has no LF, the completed records followed by the records
of the final pending part are the starting records followed by the records
of the pending part and the remaining input. At an LF, `split_closing` shows
that a pending part without an LF and the LF form one record. At the end,
`split_open` shows that a nonempty pending part without an LF is one record.

```ken
theorem full_records
      (ys : List UInt8)
    : (done : List (List UInt8))
      → (pend : List UInt8)
      → Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)
      → Equal
        (List (List UInt8))
        (list_append
          (List UInt8)
          (tail_done (full_step (MkTailState done pend) ys))
          (split_lines (tail_pending (full_step (MkTailState done pend) ys))))
        (list_append (List UInt8) done (split_lines (list_append UInt8 pend ys))) =
  match ys {
    Nil ↦
      λdone.
        λpend.
          λ_.
            cong
              (List UInt8)
              (List (List UInt8))
              pend
              (list_append UInt8 pend (Nil UInt8))
              (λline. list_append (List UInt8) done (split_lines line))
              (sym
                (List UInt8)
                (list_append UInt8 pend (Nil UInt8))
                pend
                ((proof right_unit for list_append) UInt8 pend));
    Cons y rest ↦
      λdone.
        λpend.
          λclean. records_step (is_newline y) done pend y rest Refl clean (full_records rest)
  }

theorem records_step
      (newline : Bool)
      (done : List (List UInt8))
      (pend : List UInt8)
      (y : UInt8)
      (rest : List UInt8)
    : Equal Bool (is_newline y) newline
      → Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)
      → ((done2 : List (List UInt8))
          → (pend2 : List UInt8)
          → Equal
          (List UInt8)
          (filter UInt8 is_newline pend2)
          (Nil UInt8)
          → Equal
          (List (List UInt8))
          (list_append
            (List UInt8)
            (tail_done (full_step (MkTailState done2 pend2) rest))
            (split_lines (tail_pending (full_step (MkTailState done2 pend2) rest))))
          (list_append (List UInt8) done2 (split_lines (list_append UInt8 pend2 rest))))
      → Equal
        (List (List UInt8))
        (list_append
          (List UInt8)
          (tail_done
            (full_step
              (full_place newline done (list_append UInt8 pend (Cons UInt8 y (Nil UInt8))))
              rest))
          (split_lines
            (tail_pending
              (full_step
                (full_place newline done (list_append UInt8 pend (Cons UInt8 y (Nil UInt8))))
                rest))))
        (list_append
          (List UInt8)
          done
          (split_lines (list_append UInt8 pend (Cons UInt8 y rest)))) =
  match newline {
    True ↦
      λends.
        λclean.
          λlater.
            trans
              (List (List UInt8))
              (list_append
                (List UInt8)
                (tail_done
                  (full_step
                    (MkTailState
                      (list_append
                        (List UInt8)
                        done
                        (Cons
                          (List UInt8)
                          (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                          (Nil (List UInt8))))
                      (Nil UInt8))
                    rest))
                (split_lines
                  (tail_pending
                    (full_step
                      (MkTailState
                        (list_append
                          (List UInt8)
                          done
                          (Cons
                            (List UInt8)
                            (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                            (Nil (List UInt8))))
                        (Nil UInt8))
                      rest))))
              (list_append
                (List UInt8)
                (list_append
                  (List UInt8)
                  done
                  (Cons
                    (List UInt8)
                    (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                    (Nil (List UInt8))))
                (split_lines rest))
              (list_append
                (List UInt8)
                done
                (split_lines (list_append UInt8 pend (Cons UInt8 y rest))))
              (later
                (list_append
                  (List UInt8)
                  done
                  (Cons
                    (List UInt8)
                    (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                    (Nil (List UInt8))))
                (Nil UInt8)
                Proved)
              (trans
                (List (List UInt8))
                (list_append
                  (List UInt8)
                  (list_append
                    (List UInt8)
                    done
                    (Cons
                      (List UInt8)
                      (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                      (Nil (List UInt8))))
                  (split_lines rest))
                (list_append
                  (List UInt8)
                  done
                  (Cons
                    (List UInt8)
                    (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                    (split_lines rest)))
                (list_append
                  (List UInt8)
                  done
                  (split_lines (list_append UInt8 pend (Cons UInt8 y rest))))
                ((proof assoc for list_append)
                  (List UInt8)
                  done
                  (Cons
                    (List UInt8)
                    (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                    (Nil (List UInt8)))
                  (split_lines rest))
                (cong
                  (List (List UInt8))
                  (List (List UInt8))
                  (Cons
                    (List UInt8)
                    (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                    (split_lines rest))
                  (split_lines (list_append UInt8 pend (Cons UInt8 y rest)))
                  (list_append (List UInt8) done)
                  (sym
                    (List (List UInt8))
                    (split_lines (list_append UInt8 pend (Cons UInt8 y rest)))
                    (Cons
                      (List UInt8)
                      (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                      (split_lines rest))
                    (split_closing pend y rest clean ends))));
    False ↦
      λplain.
        λclean.
          λlater.
            trans
              (List (List UInt8))
              (list_append
                (List UInt8)
                (tail_done
                  (full_step
                    (MkTailState done (list_append UInt8 pend (Cons UInt8 y (Nil UInt8))))
                    rest))
                (split_lines
                  (tail_pending
                    (full_step
                      (MkTailState done (list_append UInt8 pend (Cons UInt8 y (Nil UInt8))))
                      rest))))
              (list_append
                (List UInt8)
                done
                (split_lines
                  (list_append UInt8 (list_append UInt8 pend (Cons UInt8 y (Nil UInt8))) rest)))
              (list_append
                (List UInt8)
                done
                (split_lines (list_append UInt8 pend (Cons UInt8 y rest))))
              (later
                done
                (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
                (snoc_clean pend y plain clean))
              (cong
                (List UInt8)
                (List (List UInt8))
                (list_append UInt8 (list_append UInt8 pend (Cons UInt8 y (Nil UInt8))) rest)
                (list_append UInt8 pend (Cons UInt8 y rest))
                (λline. list_append (List UInt8) done (split_lines line))
                ((proof assoc for list_append) UInt8 pend (Cons UInt8 y (Nil UInt8)) rest))
  }

theorem split_closing
      (pend : List UInt8) (y : UInt8) (rest : List UInt8)
    : Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)
      → Equal Bool (is_newline y) True
      → Equal
        (List (List UInt8))
        (split_lines (list_append UInt8 pend (Cons UInt8 y rest)))
        (Cons
          (List UInt8)
          (list_append UInt8 pend (Cons UInt8 y (Nil UInt8)))
          (split_lines rest)) =
  match pend {
    Nil ↦
      λ_.
        λends.
          cong
            Bool
            (List (List UInt8))
            (is_newline y)
            True
            (λnewline. split_cons newline y (split_lines rest))
            ends;
    Cons q later ↦
      λclean.
        λends.
          trans
            (List (List UInt8))
            (split_cons
              (is_newline q)
              q
              (split_lines (list_append UInt8 later (Cons UInt8 y rest))))
            (split_cons
              (is_newline q)
              q
              (Cons
                (List UInt8)
                (list_append UInt8 later (Cons UInt8 y (Nil UInt8)))
                (split_lines rest)))
            (Cons
              (List UInt8)
              (Cons UInt8 q (list_append UInt8 later (Cons UInt8 y (Nil UInt8))))
              (split_lines rest))
            (cong
              (List (List UInt8))
              (List (List UInt8))
              (split_lines (list_append UInt8 later (Cons UInt8 y rest)))
              (Cons
                (List UInt8)
                (list_append UInt8 later (Cons UInt8 y (Nil UInt8)))
                (split_lines rest))
              (split_cons (is_newline q) q)
              (split_closing
                later
                y
                rest
                (clean_cons (is_newline q) q (filter UInt8 is_newline later) clean).2
                ends))
            (cong
              Bool
              (List (List UInt8))
              (is_newline q)
              False
              (λnewline.
                split_cons
                  newline
                  q
                  (Cons
                    (List UInt8)
                    (list_append UInt8 later (Cons UInt8 y (Nil UInt8)))
                    (split_lines rest)))
              (clean_cons (is_newline q) q (filter UInt8 is_newline later) clean).1)
  }

theorem clean_cons
      (newline : Bool) (q : UInt8) (kept : List UInt8)
    : Equal (List UInt8) (keep_if newline q kept) (Nil UInt8)
      → (no_newline : Equal Bool newline False)
      × Equal (List UInt8) kept (Nil UInt8) =
  match newline {
    True ↦ λnone. absurd none;
    False ↦ λnone. (Proved, none)
  }

theorem split_open
      (pend : List UInt8)
    : (q : UInt8)
      → Equal (List UInt8) (filter UInt8 is_newline (Cons UInt8 q pend)) (Nil UInt8)
      → Equal
        (List (List UInt8))
        (split_lines (Cons UInt8 q pend))
        (Cons (List UInt8) (Cons UInt8 q pend) (Nil (List UInt8))) =
  match pend {
    Nil ↦
      λq.
        λclean.
          cong
            Bool
            (List (List UInt8))
            (is_newline q)
            False
            (λnewline. split_cons newline q (Nil (List UInt8)))
            (clean_cons (is_newline q) q (Nil UInt8) clean).1;
    Cons q2 later ↦
      λq.
        λclean.
          trans
            (List (List UInt8))
            (split_cons (is_newline q) q (split_lines (Cons UInt8 q2 later)))
            (split_cons
              (is_newline q)
              q
              (Cons (List UInt8) (Cons UInt8 q2 later) (Nil (List UInt8))))
            (Cons (List UInt8) (Cons UInt8 q (Cons UInt8 q2 later)) (Nil (List UInt8)))
            (cong
              (List (List UInt8))
              (List (List UInt8))
              (split_lines (Cons UInt8 q2 later))
              (Cons (List UInt8) (Cons UInt8 q2 later) (Nil (List UInt8)))
              (split_cons (is_newline q) q)
              (split_open
                later
                q2
                (clean_cons
                  (is_newline q)
                  q
                  (filter UInt8 is_newline (Cons UInt8 q2 later))
                  clean).2))
            (cong
              Bool
              (List (List UInt8))
              (is_newline q)
              False
              (λnewline.
                split_cons
                  newline
                  q
                  (Cons (List UInt8) (Cons UInt8 q2 later) (Nil (List UInt8))))
              (clean_cons
                (is_newline q)
                q
                (filter UInt8 is_newline (Cons UInt8 q2 later))
                clean).1)
  }
```

### Tail as a suffix

`tail_suffix` states that the tail is a suffix of the input made of whole
records. Its proof first rewrites the tail as the concatenation of the last
`n` records of the input (`tail_records`), and then cuts the record list of
the input into a front part and the kept part (`front_split`).
`tail_boundary` is the boundary condition of §77.4: an empty tail, an empty
front, or a front that ends with an LF.

```ken
fn tail_boundary (front : List UInt8) (kept : List UInt8) : Bool =
  match kept {
    Nil ↦ True;
    Cons _ _ ↦
      match reverse UInt8 front {
        Nil ↦ True;
        Cons last _ ↦ is_newline last
      }
  }

fn suffix_witness (n : Nat) (xs : List UInt8) (kept : List UInt8) : Type =
  (front : List UInt8)
    × (joins : Equal (List UInt8) (list_append UInt8 front kept) xs)
    × (records : Equal
        Nat
        (length (List UInt8) (split_lines kept))
        (min n (length (List UInt8) (split_lines xs))))
    × IsTrue (tail_boundary front kept)

pub fn tail_suffix
      (n : Nat) (xs : List UInt8)
    : (front : List UInt8)
      × (joins : Equal (List UInt8) (list_append UInt8 front (tail_list n xs)) xs)
      × (records : Equal
          Nat
          (length (List UInt8) (split_lines (tail_list n xs)))
          (min n (length (List UInt8) (split_lines xs))))
      × IsTrue (tail_boundary front (tail_list n xs)) =
  J
    (λkept _. suffix_witness n xs kept)
    (suffix_split
      n
      xs
      (front_records n (split_lines xs))
      (keep_last n (split_lines xs))
      (sym
        (List (List UInt8))
        (list_append
          (List UInt8)
          (front_records n (split_lines xs))
          (keep_last n (split_lines xs)))
        (split_lines xs)
        (front_split n (split_lines xs)))
      (length_keep_last n (split_lines xs)))
    (tail_records n xs)
```

`tail_records` goes through `tail_full` and then through the two shapes of
the final state. When nothing is pending, the completed records are all of
the input's records. When a partial record is pending, `tail_finish` keeps
`n - 1` completed records and the partial record, and that list is the last
`n` records of the input (`keep_last_open`).

```ken
theorem tail_records
      (n : Nat) (xs : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (keep_last n (split_lines xs))) (tail_list n xs) =
  sym
    (List UInt8)
    (tail_list n xs)
    (list_concat UInt8 (keep_last n (split_lines xs)))
    (trans
      (List UInt8)
      (tail_finish n (tail_step n tail_start xs))
      (tail_finish n (trim n (full_step tail_start xs)))
      (list_concat UInt8 (keep_last n (split_lines xs)))
      (cong
        TailState
        (List UInt8)
        (tail_step n tail_start xs)
        (trim n (full_step tail_start xs))
        (tail_finish n)
        (tail_full n xs))
      (finish_trim
        n
        (full_step tail_start xs)
        (split_lines xs)
        (full_clean xs tail_start Proved)
        (full_records xs (Nil (List UInt8)) (Nil UInt8) Proved)))

theorem finish_trim
      (n : Nat) (s : TailState) (records : List (List UInt8))
    : Equal (List UInt8) (filter UInt8 is_newline (tail_pending s)) (Nil UInt8)
      → Equal
        (List (List UInt8))
        (list_append (List UInt8) (tail_done s) (split_lines (tail_pending s)))
        records
      → Equal
        (List UInt8)
        (tail_finish n (trim n s))
        (list_concat UInt8 (keep_last n records)) =
  match s {
    MkTailState done pend ↦ finish_parts n done pend records
  }

theorem finish_parts
      (n : Nat) (done : List (List UInt8)) (pend : List UInt8) (records : List (List UInt8))
    : Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)
      → Equal (List (List UInt8)) (list_append (List UInt8) done (split_lines pend)) records
      → Equal
        (List UInt8)
        (tail_finish n (MkTailState (keep_last n done) pend))
        (list_concat UInt8 (keep_last n records)) =
  match pend {
    Nil ↦
      λ_.
        λjoined.
          cong
            (List (List UInt8))
            (List UInt8)
            (keep_last n (keep_last n done))
            (keep_last n records)
            (list_concat UInt8)
            (trans
              (List (List UInt8))
              (keep_last n (keep_last n done))
              (keep_last n done)
              (keep_last n records)
              (keep_last_twice n n done ((proof refl for leq_nat) n))
              (cong
                (List (List UInt8))
                (List (List UInt8))
                done
                records
                (keep_last n)
                (trans
                  (List (List UInt8))
                  done
                  (list_append (List UInt8) done (Nil (List UInt8)))
                  records
                  (sym
                    (List (List UInt8))
                    (list_append (List UInt8) done (Nil (List UInt8)))
                    done
                    ((proof right_unit for list_append) (List UInt8) done))
                  joined)));
    Cons q later ↦ λclean. λjoined. finish_open n done q later records clean joined
  }

theorem finish_open
      (n : Nat)
      (done : List (List UInt8))
      (q : UInt8)
      (later : List UInt8)
      (records : List (List UInt8))
    : Equal (List UInt8) (filter UInt8 is_newline (Cons UInt8 q later)) (Nil UInt8)
      → Equal
        (List (List UInt8))
        (list_append (List UInt8) done (split_lines (Cons UInt8 q later)))
        records
      → Equal
        (List UInt8)
        (tail_finish n (MkTailState (keep_last n done) (Cons UInt8 q later)))
        (list_concat UInt8 (keep_last n records)) =
  match n {
    Zero ↦ λ_. λ_. Proved;
    Suc m ↦
      λclean.
        λjoined.
          trans
            (List UInt8)
            (list_append
              UInt8
              (list_concat UInt8 (keep_last m (keep_last (Suc m) done)))
              (Cons UInt8 q later))
            (list_append UInt8 (list_concat UInt8 (keep_last m done)) (Cons UInt8 q later))
            (list_concat UInt8 (keep_last (Suc m) records))
            (cong
              (List (List UInt8))
              (List UInt8)
              (keep_last m (keep_last (Suc m) done))
              (keep_last m done)
              (λkept. list_append UInt8 (list_concat UInt8 kept) (Cons UInt8 q later))
              (keep_last_twice m (Suc m) done (leq_nat_successor_bound m)))
            (trans
              (List UInt8)
              (list_append UInt8 (list_concat UInt8 (keep_last m done)) (Cons UInt8 q later))
              (list_concat
                UInt8
                (keep_last
                  (Suc m)
                  (list_append
                    (List UInt8)
                    done
                    (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8))))))
              (list_concat UInt8 (keep_last (Suc m) records))
              (trans
                (List UInt8)
                (list_append UInt8 (list_concat UInt8 (keep_last m done)) (Cons UInt8 q later))
                (list_concat
                  UInt8
                  (list_append
                    (List UInt8)
                    (keep_last m done)
                    (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8)))))
                (list_concat
                  UInt8
                  (keep_last
                    (Suc m)
                    (list_append
                      (List UInt8)
                      done
                      (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8))))))
                (sym
                  (List UInt8)
                  (list_concat
                    UInt8
                    (list_append
                      (List UInt8)
                      (keep_last m done)
                      (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8)))))
                  (list_append
                    UInt8
                    (list_concat UInt8 (keep_last m done))
                    (Cons UInt8 q later))
                  (concat_snoc (keep_last m done) (Cons UInt8 q later)))
                (cong
                  (List (List UInt8))
                  (List UInt8)
                  (list_append
                    (List UInt8)
                    (keep_last m done)
                    (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8))))
                  (keep_last
                    (Suc m)
                    (list_append
                      (List UInt8)
                      done
                      (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8)))))
                  (list_concat UInt8)
                  (sym
                    (List (List UInt8))
                    (keep_last
                      (Suc m)
                      (list_append
                        (List UInt8)
                        done
                        (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8)))))
                    (list_append
                      (List UInt8)
                      (keep_last m done)
                      (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8))))
                    (keep_last_open m done (Cons UInt8 q later)))))
              (cong
                (List (List UInt8))
                (List UInt8)
                (list_append
                  (List UInt8)
                  done
                  (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8))))
                records
                (λrs. list_concat UInt8 (keep_last (Suc m) rs))
                (trans
                  (List (List UInt8))
                  (list_append
                    (List UInt8)
                    done
                    (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8))))
                  (list_append (List UInt8) done (split_lines (Cons UInt8 q later)))
                  records
                  (cong
                    (List (List UInt8))
                    (List (List UInt8))
                    (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8)))
                    (split_lines (Cons UInt8 q later))
                    (list_append (List UInt8) done)
                    (sym
                      (List (List UInt8))
                      (split_lines (Cons UInt8 q later))
                      (Cons (List UInt8) (Cons UInt8 q later) (Nil (List UInt8)))
                      (split_open later q clean)))
                  joined)))
  }

theorem keep_last_open
      (m : Nat) (done : List (List UInt8)) (line : List UInt8)
    : Equal
        (List (List UInt8))
        (keep_last
          (Suc m)
          (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8)))))
        (list_append
          (List UInt8)
          (keep_last m done)
          (Cons (List UInt8) line (Nil (List UInt8)))) =
  cong
    (List (List UInt8))
    (List (List UInt8))
    (reverse
      (List UInt8)
      (list_append (List UInt8) done (Cons (List UInt8) line (Nil (List UInt8)))))
    (Cons (List UInt8) line (reverse (List UInt8) done))
    (λreversed. reverse (List UInt8) (take (List UInt8) (Suc m) reversed))
    (reverse_snoc (List UInt8) done line)

theorem concat_append
      (front : List (List UInt8)) (back : List (List UInt8))
    : Equal
        (List UInt8)
        (list_concat UInt8 (list_append (List UInt8) front back))
        (list_append UInt8 (list_concat UInt8 front) (list_concat UInt8 back)) =
  match front {
    Nil ↦ Refl;
    Cons r rest ↦
      trans
        (List UInt8)
        (list_append UInt8 r (list_concat UInt8 (list_append (List UInt8) rest back)))
        (list_append
          UInt8
          r
          (list_append UInt8 (list_concat UInt8 rest) (list_concat UInt8 back)))
        (list_append
          UInt8
          (list_append UInt8 r (list_concat UInt8 rest))
          (list_concat UInt8 back))
        (cong
          (List UInt8)
          (List UInt8)
          (list_concat UInt8 (list_append (List UInt8) rest back))
          (list_append UInt8 (list_concat UInt8 rest) (list_concat UInt8 back))
          (list_append UInt8 r)
          (concat_append rest back))
        (sym
          (List UInt8)
          (list_append
            UInt8
            (list_append UInt8 r (list_concat UInt8 rest))
            (list_concat UInt8 back))
          (list_append
            UInt8
            r
            (list_append UInt8 (list_concat UInt8 rest) (list_concat UInt8 back)))
          ((proof assoc for list_append)
            UInt8
            r
            (list_concat UInt8 rest)
            (list_concat UInt8 back)))
  }

theorem concat_snoc
      (rs : List (List UInt8)) (line : List UInt8)
    : Equal
        (List UInt8)
        (list_concat
          UInt8
          (list_append (List UInt8) rs (Cons (List UInt8) line (Nil (List UInt8)))))
        (list_append UInt8 (list_concat UInt8 rs) line) =
  trans
    (List UInt8)
    (list_concat
      UInt8
      (list_append (List UInt8) rs (Cons (List UInt8) line (Nil (List UInt8)))))
    (list_append UInt8 (list_concat UInt8 rs) (list_append UInt8 line (Nil UInt8)))
    (list_append UInt8 (list_concat UInt8 rs) line)
    (concat_append rs (Cons (List UInt8) line (Nil (List UInt8))))
    (cong
      (List UInt8)
      (List UInt8)
      (list_append UInt8 line (Nil UInt8))
      line
      (list_append UInt8 (list_concat UInt8 rs))
      ((proof right_unit for list_append) UInt8 line))
```

`front_records n rs` is the part of `rs` before `keep_last n rs`. The
`take_skip` lemma cuts the reversed list, and `reverse_append` puts the two
parts back in order.

```ken
fn skip (k : Nat) (rs : List (List UInt8)) : List (List UInt8) =
  match k {
    Zero ↦ rs;
    Suc j ↦
      match rs {
        Nil ↦ Nil (List UInt8);
        Cons _ later ↦ skip j later
      }
  }

fn front_records (n : Nat) (rs : List (List UInt8)) : List (List UInt8) =
  reverse (List UInt8) (skip n (reverse (List UInt8) rs))

theorem take_skip
      (k : Nat) (rs : List (List UInt8))
    : Equal
        (List (List UInt8))
        (list_append (List UInt8) (take (List UInt8) k rs) (skip k rs))
        rs =
  match k {
    Zero ↦ Refl;
    Suc j ↦
      match rs {
        Nil ↦ Proved;
        Cons r later ↦
          cong
            (List (List UInt8))
            (List (List UInt8))
            (list_append (List UInt8) (take (List UInt8) j later) (skip j later))
            later
            (Cons (List UInt8) r)
            (take_skip j later)
      }
  }

theorem front_split
      (n : Nat) (rs : List (List UInt8))
    : Equal
        (List (List UInt8))
        (list_append (List UInt8) (front_records n rs) (keep_last n rs))
        rs =
  trans
    (List (List UInt8))
    (list_append (List UInt8) (front_records n rs) (keep_last n rs))
    (reverse
      (List UInt8)
      (list_append
        (List UInt8)
        (take (List UInt8) n (reverse (List UInt8) rs))
        (skip n (reverse (List UInt8) rs))))
    rs
    (sym
      (List (List UInt8))
      (reverse
        (List UInt8)
        (list_append
          (List UInt8)
          (take (List UInt8) n (reverse (List UInt8) rs))
          (skip n (reverse (List UInt8) rs))))
      (list_append (List UInt8) (front_records n rs) (keep_last n rs))
      (reverse_append
        (List UInt8)
        (take (List UInt8) n (reverse (List UInt8) rs))
        (skip n (reverse (List UInt8) rs))))
    (trans
      (List (List UInt8))
      (reverse
        (List UInt8)
        (list_append
          (List UInt8)
          (take (List UInt8) n (reverse (List UInt8) rs))
          (skip n (reverse (List UInt8) rs))))
      (reverse (List UInt8) (reverse (List UInt8) rs))
      rs
      (cong
        (List (List UInt8))
        (List (List UInt8))
        (list_append
          (List UInt8)
          (take (List UInt8) n (reverse (List UInt8) rs))
          (skip n (reverse (List UInt8) rs)))
        (reverse (List UInt8) rs)
        (reverse (List UInt8))
        (take_skip n (reverse (List UInt8) rs)))
      ((proof involutive for reverse) (List UInt8) rs))
```

`suffix_split` builds the witness from any cut of the input's records into a
front and a kept part. The kept bytes rejoin with the front bytes by
`lines_concat`. They split back into the kept records by `suffix_records`,
so their count is the length of the kept part. When the kept part is not
empty, the front ends with an LF by `closed_front`, and `boundary_closed`
turns that into the boundary condition through `first_last`.

```ken
fn suffix_split
      (n : Nat) (xs : List UInt8) (front : List (List UInt8)) (kept : List (List UInt8))
    : Equal (List (List UInt8)) (split_lines xs) (list_append (List UInt8) front kept)
      → Equal Nat (length (List UInt8) kept) (min n (length (List UInt8) (split_lines xs)))
      → suffix_witness n xs (list_concat UInt8 kept) =
  match kept {
    Nil ↦ λ_. λcounted. (xs, (proof right_unit for list_append) UInt8 xs, counted, Proved);
    Cons r others ↦
      λsplit.
        λcounted.
          let
            joins : Equal
              (List UInt8)
              (list_append
                UInt8
                (list_concat UInt8 front)
                (list_concat UInt8 (Cons (List UInt8) r others)))
              xs =
              trans
                (List UInt8)
                (list_append
                  UInt8
                  (list_concat UInt8 front)
                  (list_concat UInt8 (Cons (List UInt8) r others)))
                (list_concat
                  UInt8
                  (list_append (List UInt8) front (Cons (List UInt8) r others)))
                xs
                (sym
                  (List UInt8)
                  (list_concat
                    UInt8
                    (list_append (List UInt8) front (Cons (List UInt8) r others)))
                  (list_append
                    UInt8
                    (list_concat UInt8 front)
                    (list_concat UInt8 (Cons (List UInt8) r others)))
                  (concat_append front (Cons (List UInt8) r others)))
                (trans
                  (List UInt8)
                  (list_concat
                    UInt8
                    (list_append (List UInt8) front (Cons (List UInt8) r others)))
                  (list_concat UInt8 (split_lines xs))
                  xs
                  (cong
                    (List (List UInt8))
                    (List UInt8)
                    (list_append (List UInt8) front (Cons (List UInt8) r others))
                    (split_lines xs)
                    (list_concat UInt8)
                    (sym
                      (List (List UInt8))
                      (split_lines xs)
                      (list_append (List UInt8) front (Cons (List UInt8) r others))
                      split))
                  (lines_concat xs));
            counts : Equal Nat
              (length
                (List UInt8)
                (split_lines (list_concat UInt8 (Cons (List UInt8) r others))))
              (min n (length (List UInt8) (split_lines xs))) =
              trans
                Nat
                (length
                  (List UInt8)
                  (split_lines (list_concat UInt8 (Cons (List UInt8) r others))))
                (length (List UInt8) (Cons (List UInt8) r others))
                (min n (length (List UInt8) (split_lines xs)))
                (cong
                  (List (List UInt8))
                  Nat
                  (split_lines (list_concat UInt8 (Cons (List UInt8) r others)))
                  (Cons (List UInt8) r others)
                  (length (List UInt8))
                  (suffix_records front xs (Cons (List UInt8) r others) split))
                counted;
            ends : IsTrue
              (tail_boundary
                (list_concat UInt8 front)
                (list_concat UInt8 (Cons (List UInt8) r others))) =
              boundary_closed
                (list_concat UInt8 front)
                (list_concat UInt8 (Cons (List UInt8) r others))
                (closed_front front xs r others split)
          in
            (list_concat UInt8 front, joins, counts, ends)
  }

theorem boundary_closed
      (front : List UInt8) (kept : List UInt8)
    : IsTrue (last_newline True front) → IsTrue (tail_boundary front kept) =
  match kept {
    Nil ↦ λ_. Proved;
    Cons _ _ ↦
      λclosed.
        trans
          Bool
          (first_newline True (reverse UInt8 front))
          (last_newline True front)
          True
          (first_last True front)
          closed
  }
```

The record lemmas walk the front one record at a time. `after_first` drops
the input up to and including its first LF, and its records are the records
after the first (`after_first_records`). A record followed by another record
ends with an LF (`closed_head`), since `split_lines` starts a new record only
after an LF. `last_newline_append` reads the last byte of an append from its
two parts.

```ken
theorem closed_front
      (front : List (List UInt8))
    : (xs : List UInt8)
      → (r : List UInt8)
      → (others : List (List UInt8))
      → Equal
        (List (List UInt8))
        (split_lines xs)
        (list_append (List UInt8) front (Cons (List UInt8) r others))
      → IsTrue (last_newline True (list_concat UInt8 front)) =
  match front {
    Nil ↦ λ_. λ_. λ_. λ_. Proved;
    Cons f later ↦
      λxs.
        λr.
          λothers.
            λsplit.
              trans
                Bool
                (last_newline True (list_append UInt8 f (list_concat UInt8 later)))
                (last_newline (last_newline True f) (list_concat UInt8 later))
                True
                (last_newline_append f (list_concat UInt8 later) True)
                (trans
                  Bool
                  (last_newline (last_newline True f) (list_concat UInt8 later))
                  (last_newline True (list_concat UInt8 later))
                  True
                  (cong
                    Bool
                    Bool
                    (last_newline True f)
                    True
                    (λstart. last_newline start (list_concat UInt8 later))
                    (closed_head
                      xs
                      f
                      (list_append (List UInt8) later (Cons (List UInt8) r others))
                      split
                      (append_has later r others)
                      True))
                  (closed_front
                    later
                    (after_first xs)
                    r
                    others
                    (after_first_records
                      xs
                      f
                      (list_append (List UInt8) later (Cons (List UInt8) r others))
                      split)))
  }

theorem suffix_records
      (front : List (List UInt8))
    : (xs : List UInt8)
      → (kept : List (List UInt8))
      → Equal (List (List UInt8)) (split_lines xs) (list_append (List UInt8) front kept)
      → Equal (List (List UInt8)) (split_lines (list_concat UInt8 kept)) kept =
  match front {
    Nil ↦
      λxs.
        λkept.
          λsplit.
            trans
              (List (List UInt8))
              (split_lines (list_concat UInt8 kept))
              (split_lines xs)
              kept
              (cong
                (List UInt8)
                (List (List UInt8))
                (list_concat UInt8 kept)
                xs
                split_lines
                (trans
                  (List UInt8)
                  (list_concat UInt8 kept)
                  (list_concat UInt8 (split_lines xs))
                  xs
                  (cong
                    (List (List UInt8))
                    (List UInt8)
                    kept
                    (split_lines xs)
                    (list_concat UInt8)
                    (sym (List (List UInt8)) (split_lines xs) kept split))
                  (lines_concat xs)))
              split;
    Cons f later ↦
      λxs.
        λkept.
          λsplit.
            suffix_records
              later
              (after_first xs)
              kept
              (after_first_records xs f (list_append (List UInt8) later kept) split)
  }

fn after_first (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons x rest ↦ after_cons (is_newline x) rest
  }

fn after_cons (newline : Bool) (rest : List UInt8) : List UInt8 =
  match newline {
    True ↦ rest;
    False ↦ after_first rest
  }

theorem after_first_records
      (xs : List UInt8)
    : (f : List UInt8)
      → (later : List (List UInt8))
      → Equal (List (List UInt8)) (split_lines xs) (Cons (List UInt8) f later)
      → Equal (List (List UInt8)) (split_lines (after_first xs)) later =
  match xs {
    Nil ↦ λf. λlater. λnone. absurd none;
    Cons x rest ↦
      λf.
        λlater.
          λsplit.
            after_cons_records
              (is_newline x)
              x
              rest
              (split_lines rest)
              Refl
              Refl
              (after_first_records rest)
              f
              later
              split
  }

theorem after_cons_records
      (newline : Bool) (x : UInt8) (rest : List UInt8) (rs : List (List UInt8))
    : Equal Bool (is_newline x) newline
      → Equal (List (List UInt8)) (split_lines rest) rs
      → ((f : List UInt8)
          → (later : List (List UInt8))
          → Equal
          (List (List UInt8))
          (split_lines rest)
          (Cons (List UInt8) f later)
          → Equal
          (List (List UInt8))
          (split_lines (after_first rest))
          later)
      → (f : List UInt8)
      → (later : List (List UInt8))
      → Equal (List (List UInt8)) (split_cons newline x rs) (Cons (List UInt8) f later)
      → Equal (List (List UInt8)) (split_lines (after_cons newline rest)) later =
  match newline {
    True ↦
      λ_.
        λsplit.
          λ_.
            λf.
              λlater. λsame. trans (List (List UInt8)) (split_lines rest) rs later split same.2;
    False ↦
      match rs {
        Nil ↦
          λ_.
            λsplit.
              λ_.
                λf.
                  λlater.
                    λsame.
                      trans
                        (List (List UInt8))
                        (split_lines (after_first rest))
                        (Nil (List UInt8))
                        later
                        (cong
                          (List UInt8)
                          (List (List UInt8))
                          rest
                          (Nil UInt8)
                          (λleft. split_lines (after_first left))
                          (lines_empty rest split))
                        same.2;
        Cons first others ↦
          λ_.
            λsplit.
              λearlier.
                λf.
                  λlater.
                    λsame.
                      trans
                        (List (List UInt8))
                        (split_lines (after_first rest))
                        others
                        later
                        (earlier first others split)
                        same.2
      }
  }

theorem lines_empty
      (xs : List UInt8)
    : Equal (List (List UInt8)) (split_lines xs) (Nil (List UInt8))
      → Equal (List UInt8) xs (Nil UInt8) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons x rest ↦ λnone. absurd (split_cons_nonempty (is_newline x) x (split_lines rest) none)
  }

theorem split_cons_nonempty
      (newline : Bool) (x : UInt8) (rs : List (List UInt8))
    : Equal (List (List UInt8)) (split_cons newline x rs) (Nil (List UInt8))
      → Equal Bool True False =
  match newline {
    True ↦ λnone. absurd none;
    False ↦
      match rs {
        Nil ↦ λnone. absurd none;
        Cons _ _ ↦ λnone. absurd none
      }
  }
```

```ken
theorem closed_head
      (xs : List UInt8)
    : (f : List UInt8)
      → (later : List (List UInt8))
      → Equal (List (List UInt8)) (split_lines xs) (Cons (List UInt8) f later)
      → IsTrue (has_field later)
      → (start : Bool)
      → Equal Bool (last_newline start f) True =
  match xs {
    Nil ↦ λf. λlater. λnone. absurd none;
    Cons x rest ↦
      λf.
        λlater.
          λsplit.
            closed_cons
              (is_newline x)
              x
              rest
              (split_lines rest)
              Refl
              Refl
              (closed_head rest)
              f
              later
              split
  }

theorem closed_cons
      (newline : Bool) (x : UInt8) (rest : List UInt8) (rs : List (List UInt8))
    : Equal Bool (is_newline x) newline
      → Equal (List (List UInt8)) (split_lines rest) rs
      → ((f : List UInt8)
          → (later : List (List UInt8))
          → Equal
          (List (List UInt8))
          (split_lines rest)
          (Cons (List UInt8) f later)
          → IsTrue
          (has_field later)
          → (start : Bool)
          → Equal
          Bool
          (last_newline start f)
          True)
      → (f : List UInt8)
      → (later : List (List UInt8))
      → Equal (List (List UInt8)) (split_cons newline x rs) (Cons (List UInt8) f later)
      → IsTrue (has_field later)
      → (start : Bool)
      → Equal Bool (last_newline start f) True =
  match newline {
    True ↦
      λends.
        λ_.
          λ_.
            λf.
              λlater.
                λsame.
                  λ_.
                    λstart.
                      trans
                        Bool
                        (last_newline start f)
                        (last_newline start (Cons UInt8 x (Nil UInt8)))
                        True
                        (cong
                          (List UInt8)
                          Bool
                          f
                          (Cons UInt8 x (Nil UInt8))
                          (last_newline start)
                          (sym (List UInt8) (Cons UInt8 x (Nil UInt8)) f same.1))
                        ends;
    False ↦
      match rs {
        Nil ↦
          λ_.
            λ_.
              λ_.
                λf.
                  λlater.
                    λsame.
                      λmore.
                        λ_.
                          absurd
                            (trans
                              Bool
                              False
                              (has_field later)
                              True
                              (cong
                                (List (List UInt8))
                                Bool
                                (Nil (List UInt8))
                                later
                                has_field
                                same.2)
                              more);
        Cons first others ↦
          λplain.
            λsplit.
              λearlier.
                λf.
                  λlater.
                    λsame.
                      λmore.
                        λstart.
                          trans
                            Bool
                            (last_newline start f)
                            (last_newline (is_newline x) first)
                            True
                            (cong
                              (List UInt8)
                              Bool
                              f
                              (Cons UInt8 x first)
                              (last_newline start)
                              (sym (List UInt8) (Cons UInt8 x first) f same.1))
                            (trans
                              Bool
                              (last_newline (is_newline x) first)
                              (last_newline False first)
                              True
                              (cong
                                Bool
                                Bool
                                (is_newline x)
                                False
                                (λbefore. last_newline before first)
                                plain)
                              (earlier
                                first
                                others
                                split
                                (trans
                                  Bool
                                  (has_field others)
                                  (has_field later)
                                  True
                                  (cong (List (List UInt8)) Bool others later has_field same.2)
                                  more)
                                False))
      }
  }

theorem append_has
      (front : List (List UInt8)) (r : List UInt8) (others : List (List UInt8))
    : IsTrue (has_field (list_append (List UInt8) front (Cons (List UInt8) r others))) =
  match front {
    Nil ↦ Proved;
    Cons _ _ ↦ Proved
  }

theorem last_newline_append
      (ys : List UInt8) (zs : List UInt8)
    : (start : Bool)
      → Equal Bool
        (last_newline start (list_append UInt8 ys zs))
        (last_newline (last_newline start ys) zs) =
  match ys {
    Nil ↦ λ_. Refl;
    Cons y rest ↦ λ_. last_newline_append rest zs (is_newline y)
  }
```

### Fields rejoin

`fields_join` rebuilds a record from its fields. A byte in front of the fields
of the rest either starts a new empty field or joins the first field, and
`join_fields` puts back a `d` or that byte respectively. The rejoined byte is
`d` exactly where `is_delim x d` held, and `uint8_deceq_sound` turns that test
into `Equal UInt8 x d`. `split_nonempty` gives the fields of the rest a first
field, which `join_field_cons` needs.

```ken
pub theorem fields_join
      (d : UInt8) (r : List UInt8)
    : Equal (List UInt8) (join_fields d (split_fields d r)) r =
  match r {
    Nil ↦ Proved;
    Cons x rest ↦
      trans
        (List UInt8)
        (join_fields d (field_cons (is_delim x d) x (split_fields d rest)))
        (Cons UInt8 (rejoined (is_delim x d) d x) (join_fields d (split_fields d rest)))
        (Cons UInt8 x rest)
        (join_field_cons (is_delim x d) d x (split_fields d rest) (split_nonempty d rest))
        (trans
          (List UInt8)
          (Cons UInt8 (rejoined (is_delim x d) d x) (join_fields d (split_fields d rest)))
          (Cons UInt8 x (join_fields d (split_fields d rest)))
          (Cons UInt8 x rest)
          (cong
            UInt8
            (List UInt8)
            (rejoined (is_delim x d) d x)
            x
            (λbyte. Cons UInt8 byte (join_fields d (split_fields d rest)))
            (rejoined_byte (is_delim x d) d x Refl))
          (cong
            (List UInt8)
            (List UInt8)
            (join_fields d (split_fields d rest))
            rest
            (Cons UInt8 x)
            (fields_join d rest)))
  }

theorem join_field_cons
      (delim : Bool) (d : UInt8) (x : UInt8) (fs : List (List UInt8))
    : IsTrue (has_field fs)
      → Equal
        (List UInt8)
        (join_fields d (field_cons delim x fs))
        (Cons UInt8 (rejoined delim d x) (join_fields d fs)) =
  match fs {
    Nil ↦ λnone. absurd none;
    Cons first later ↦
      match delim {
        True ↦ λ_. Refl;
        False ↦
          match later {
            Nil ↦ λ_. Refl;
            Cons _ _ ↦ λ_. Refl
          }
      }
  }

theorem rejoined_byte
      (delim : Bool) (d : UInt8) (x : UInt8)
    : Equal Bool (is_delim x d) delim → Equal UInt8 (rejoined delim d x) x =
  match delim {
    True ↦ λmatched. sym UInt8 x d (uint8_deceq_sound x d matched);
    False ↦ λ_. Refl
  }

fn rejoined (delim : Bool) (d : UInt8) (x : UInt8) : UInt8 =
  match delim {
    True ↦ d;
    False ↦ x
  }

fn has_field (fs : List (List UInt8)) : Bool =
  match fs {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

theorem split_nonempty (d : UInt8) (r : List UInt8) : IsTrue (has_field (split_fields d r)) =
  match r {
    Nil ↦ Proved;
    Cons x rest ↦ field_cons_nonempty (is_delim x d) x (split_fields d rest)
  }

theorem field_cons_nonempty
      (delim : Bool) (x : UInt8) (fs : List (List UInt8))
    : IsTrue (has_field (field_cons delim x fs)) =
  match delim {
    True ↦ Proved;
    False ↦
      match fs {
        Nil ↦ Proved;
        Cons _ _ ↦ Proved
      }
  }
```

### Field selection

`fields_select` states that `fields` is the ordered traversal `select_from`
from index `Zero`. `fields` is defined as that traversal, so the law holds by
reflexivity.

```ken
pub theorem fields_select
      (d : UInt8) (sel : Nat → Bool) (r : List UInt8)
    : Equal (List (List UInt8)) (fields d sel r) (select_from sel Zero (split_fields d r)) =
  Refl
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

**The tail state is the bound.** A `TailState` is the last `n` complete
records and one pending part with no LF, which is all `tail_finish` needs:
the pending part is the input's last record exactly when it is nonempty.
Keeping the last `n` records through `reverse` and `take` costs a pass over
at most `n + 1` records per LF. The proofs do not reason about that bounded
state directly. They compare it with `full_step`, which keeps every record,
show that the bounded state is the trimmed unbounded one (`tail_full`), and
prove the suffix law about the unbounded fold, whose records are those of
`split_lines`.

**Fields keep their empty members.** `split_fields` always returns at least
one field, and an empty field between two delimiters stays in the list. That
is what makes `join_fields` its inverse: dropping empty fields would lose the
delimiters around them, and `fields_join` refuses that change. The proof of
`fields_join` turns a passing `is_delim x d` test into `Equal UInt8 x d`
through `uint8_deceq_sound`, so the kernel never computes `uint8_to_int` on
an unknown byte here either.

**Local helpers.** `Derived` keeps its `drop` private, and §77 gives this
package no public `drop`, so `head_prefix` returns the remainder computed by
the private `head_rest`, and the tail proofs cut a record list with the
private `skip`. `Derived` also keeps its `reverse_snoc` private, so this
package carries a copy. `head_boundary`, `head_emissions` and `tail_boundary`
name the `match` expressions in the public signatures; a client names its
own convertible copy, as the second example does.

## References

- POSIX `wc` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/wc.html> — lines
  as newline characters, and words as runs of non-whitespace.
- POSIX `head` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/head.html> — the
  first `n` lines of the input.
- POSIX `tail` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/tail.html> — the
  last `n` lines of the input.
- POSIX `cut` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/cut.html> —
  fields separated by a delimiter character, with empty fields kept.
- POSIX `isspace` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/functions/isspace.html> —
  the six whitespace characters of the POSIX locale.

## Trust & derivation

1. **Spec and WP.** Spec §77,
   [Byte lines and words](../../../../spec/50-stdlib/77-text-lines.md); built
   by `CAT-DATA-TEXT-LINES` and extended by `CAT-DATA-TEXT-TAIL-FIELDS`. The
   conformance seed is
   [`seed-text-lines.md`](../../../../conformance/stdlib/text/seed-text-lines.md).
2. **Public API.** `Counts` and `MkCounts`, `counts_zero`, `counts_lines`,
   `counts_words`, `counts_bytes_seen`, `count_step`, `count_list`,
   `count_bytes`, `split_lines`, `lines`, `head_list`, `head_bytes`,
   `HeadStep` and `MkHeadStep`, `head_step`, `tail_list`, `tail_bytes`,
   `TailState` and `MkTailState`, `tail_start`, `tail_step`, `tail_finish`,
   `split_fields`, `join_fields`, `fields`, `is_newline`, `is_ascii_space`,
   and the laws `lines_concat`, `line_count_newlines`, `count_chunked`,
   `head_prefix`, `head_chunked`, `tail_suffix`, `tail_chunked`,
   `tail_bounded`, `fields_join` and `fields_select`. Every other declaration
   is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Count lines, words and bytes | [Counting](#counting) |
   | Split records or take a head | [Records and head](#records-and-head) |
   | Stream a head over chunks | [Chunked head](#chunked-head) |
   | Take the last records | [Last records](#last-records) |
   | Stream a tail over chunks | [Chunked tail](#chunked-tail) |
   | Split or select fields | [Fields of a record](#fields-of-a-record) |
   | Check the byte classes | [Byte classifiers](#byte-classifiers) |
   | Chain the chunk laws in a client | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or a case analysis on its constructors. The classifiers use
   the primitives `uint8_to_int` and `eq_int`, and `bool_or` from
   `Core.Classes.LawfulClasses`. `head_list` uses `list_concat` and `take`
   from `Data.Collections.Derived`; the tail operations use `list_append`,
   `list_concat`, `reverse` and `take` from there. The `Bytes` operations use
   the primitives `bytes_to_list` and `list_to_bytes`. The proofs use
   `filter`, `list_append`, `reverse` and `take` and their Derived laws
   (`append` for `filter`, `right_unit` and `assoc` for `list_append`,
   `involutive` for `reverse`, `length` and `prefix` for `take`), `length`
   from `Data.Collections.List`, `add` and its `zero_l` and `suc_l` proofs
   from `Data.Numeric.Nat.Arithmetic`, `min`, its `leq_left` proof and
   `leq_nat_successor_bound` from `Data.Numeric.Nat.Order`, `IsTrue`,
   `leq_nat`, its `refl` proof and `uint8_deceq_sound` from
   `Core.Classes.LawfulClasses`, and `cong`, `sym` and `trans` from
   `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. `count_chunked` uses the existing
   view law `bytes_concat_list_view` from
   `Data.Binary.BytesPrimitiveContracts`, which stays in that package's trust
   ledger. `fields_join` uses the existing `uint8_deceq_sound`, which rests on
   the prelude's `int_eq_sound` and `uint8_int_retract`; both are already in
   the identity set.
6. **Proof families.** `lines_concat` rests on `concat_split_cons`.
   `line_count_newlines` rests on `count_lines_from` and `bump_keep`.
   `count_chunked` rests on `count_list_append`. `head_prefix` rests on
   `head_list_emit` and on `emit_joins`, `emit_lf` with `lf_step`, and
   `emit_boundary` with `boundary_step`, `first_last` and `first_snoc`.
   `head_chunked` rests on `emit_chunked` and `head_list_emit`, which rests
   on `take_split_cons`. `tail_chunked` is a direct induction.
   `tail_bounded` rests on `tail_full` (with `step_trim` and
   `keep_last_snoc`), `keep_last_bound` and `full_clean`. `tail_suffix` rests
   on `tail_records` (with `finish_trim`, `full_records` and `split_open`),
   `front_split`, and `suffix_split` with `suffix_records`, `closed_front`,
   `closed_head` and `boundary_closed`. `fields_join` rests on
   `join_field_cons`, `rejoined_byte` and `split_nonempty`. `fields_select`
   holds by reflexivity.
7. **Consumers.** The coreutils `wc`, `head`, `tail` and `cut` clients, and
   record splitting for `sort` and `uniq`.
8. **Validation.** `crates/ken-elaborator/tests/cat_data_text_lines.rs`
   checks the trust identity set and runs the seed's cases: the evaluated
   rows, including the reset-flag control, the classifier sweep over all 256
   bytes, the open law clients citing the owned laws, and the chunked-tail
   case with its dropped-pending control.
