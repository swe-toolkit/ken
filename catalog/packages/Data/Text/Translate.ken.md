# Byte translation, deletion and squeezing

`Data.Text.Translate` maps each byte of an input through two byte lists,
deletes the bytes of a set, and squeezes each run of a repeated byte from a
set to its first byte. Squeezing works on chunks, and its law proves that
any chunking gives the result of the whole input.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `tr` tool in the C locale translates, deletes and squeezes raw
bytes. It does not decode text, and LF is an ordinary byte to it, so this
package works on `List UInt8` and reaches `Bytes` through the structural view
`bytes_to_list`. The sets it takes are already-expanded byte lists: ranges,
escapes and classes are the client's syntax.

A tool reads a large file in bounded chunks. Translation and deletion act on
each byte alone, so `translate_append` and `delete_append` let a client
process each chunk independently. Squeezing looks at the previous emitted
byte, which may sit in the previous chunk. `squeeze_step` carries that one
byte between chunks, and `squeeze_chunked` proves that two steps give the
emissions and the final state of one step over the concatenation.

The contract is spec §78,
[Byte translation, deletion and squeezing](../../../../spec/50-stdlib/78-byte-translation.md).

## Definition

### Membership, translation and deletion

`byte_member set b` is true exactly when some byte of `set` compares equal to
`b`: it is `contains` of `Data.Collections.Derived` with the set first. Every
other byte comparison in this package is written at its site as
`eq_int (uint8_to_int x) (uint8_to_int y)`.

`translate_byte set1 set2 b` returns `b` when `b` is absent from `set1` or
`set2` is empty. Otherwise it takes the position of the last occurrence of
`b` in `set1`, and returns the byte of `set2` at that position, or the last
byte of `set2` when `set2` is shorter. Positions of `set2` past the end of
`set1` are never used.

`translate_scan` walks `set1` and `set2` together. `found` starts at `b`, and
each byte of `set1` equal to `b` overwrites it with the byte of `set2` at the
same position, so the last occurrence wins. Once `set2` runs out, the target
is `fill`, the last byte of `set2`.

```ken
import Core.Classes.LawfulClasses (DecEq_instance_UInt8, IsTrue, bool_and, bool_not, bool_or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (contains, filter, list_append, map)

pub fn byte_member (set : List UInt8) (b : UInt8) : Bool =
  contains UInt8 DecEq_instance_UInt8 b set

pub fn translate_byte (set1 : List UInt8) (set2 : List UInt8) (b : UInt8) : UInt8 =
  match set2 {
    Nil ↦ b;
    Cons first more ↦ translate_scan set1 (Cons UInt8 first more) (last_byte first more) b b
  }

pub fn translate_list (set1 : List UInt8) (set2 : List UInt8) (xs : List UInt8) : List UInt8 =
  map UInt8 UInt8 (translate_byte set1 set2) xs

pub fn translate_bytes (set1 : List UInt8) (set2 : List UInt8) (b : Bytes) : Bytes =
  list_to_bytes (translate_list set1 set2 (bytes_to_list b))

pub fn delete_list (set : List UInt8) (xs : List UInt8) : List UInt8 =
  filter UInt8 (λb. bool_not (byte_member set b)) xs

pub fn delete_bytes (set : List UInt8) (b : Bytes) : Bytes =
  list_to_bytes (delete_list set (bytes_to_list b))
```

### Squeezing

`MkSqueezeState` holds the last byte emitted so far, or `None` before any
byte. `MkSqueezeStep` holds one chunk's emissions in order, then the final
state. `squeeze_step set s xs` folds over `xs` from `s`. A byte `x` is dropped
when the state holds `Some y`, `y` equals `x`, and `x` is in `set`; the state
then stays as it was. Any other byte is emitted and recorded as `Some x`. An
empty chunk emits nothing and returns its starting state, and no chunk
boundary clears the carried byte.

`squeeze_list set xs` is the emissions of one step from `squeeze_start`, and
`squeeze_clean set xs` is true exactly when no two adjacent bytes of `xs`
compare equal and are in `set`.

```ken
pub data SqueezeState = MkSqueezeState (Option UInt8)

export MkSqueezeState

pub const squeeze_start : SqueezeState = MkSqueezeState (None UInt8)

pub data SqueezeStep = MkSqueezeStep (List UInt8) SqueezeState

export MkSqueezeStep

pub fn squeeze_step (set : List UInt8) (s : SqueezeState) (xs : List UInt8) : SqueezeStep =
  MkSqueezeStep (squeeze_emit set s xs) (squeeze_final set s xs)

pub fn squeeze_list (set : List UInt8) (xs : List UInt8) : List UInt8 =
  squeeze_emit set squeeze_start xs

pub fn squeeze_bytes (set : List UInt8) (b : Bytes) : Bytes =
  list_to_bytes (squeeze_list set (bytes_to_list b))

pub fn squeeze_clean (set : List UInt8) (xs : List UInt8) : Bool =
  clean_from set squeeze_start xs
```

### Step helpers

`translate_pick hit target found` is the scan's update: `target` on a hit,
`found` otherwise. `last_byte first more` is the last byte of the nonempty
list `Cons first more`.

`squeeze_drops` is the drop test of one byte against the state.
`squeeze_emit` and `squeeze_final` are the two fields of the step, and they
walk the chunk in the same way. Each passes the drop test's result to
`squeeze_keep`, which emits the byte or not, and to `squeeze_next`, which
keeps the state or records the byte. `clean_from` tests each byte against its
predecessor with the same drop test; `None` never drops, so the first byte
always passes.

```ken
fn translate_scan
      (set1 : List UInt8) (set2 : List UInt8) (fill : UInt8) (b : UInt8) (found : UInt8)
    : UInt8 =
  match set1 {
    Nil ↦ found;
    Cons x rest1 ↦
      match set2 {
        Nil ↦
          translate_scan
            rest1
            (Nil UInt8)
            fill
            b
            (translate_pick (eq_int (uint8_to_int x) (uint8_to_int b)) fill found);
        Cons y rest2 ↦
          translate_scan
            rest1
            rest2
            fill
            b
            (translate_pick (eq_int (uint8_to_int x) (uint8_to_int b)) y found)
      }
  }

fn translate_pick (hit : Bool) (target : UInt8) (found : UInt8) : UInt8 =
  match hit {
    True ↦ target;
    False ↦ found
  }

fn last_byte (first : UInt8) (more : List UInt8) : UInt8 =
  match more {
    Nil ↦ first;
    Cons next rest ↦ last_byte next rest
  }

fn squeeze_drops (set : List UInt8) (s : SqueezeState) (x : UInt8) : Bool =
  match s {
    MkSqueezeState last ↦
      match last {
        None ↦ False;
        Some y ↦ bool_and (eq_int (uint8_to_int y) (uint8_to_int x)) (byte_member set x)
      }
  }

fn squeeze_keep (drop : Bool) (x : UInt8) (later : List UInt8) : List UInt8 =
  match drop {
    True ↦ later;
    False ↦ Cons UInt8 x later
  }

fn squeeze_next (drop : Bool) (s : SqueezeState) (x : UInt8) : SqueezeState =
  match drop {
    True ↦ s;
    False ↦ MkSqueezeState (Some UInt8 x)
  }

fn squeeze_emit (set : List UInt8) (s : SqueezeState) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons x rest ↦
      squeeze_keep
        (squeeze_drops set s x)
        x
        (squeeze_emit set (squeeze_next (squeeze_drops set s x) s x) rest)
  }

fn squeeze_final (set : List UInt8) (s : SqueezeState) (xs : List UInt8) : SqueezeState =
  match xs {
    Nil ↦ s;
    Cons x rest ↦ squeeze_final set (squeeze_next (squeeze_drops set s x) s x) rest
  }

fn clean_from (set : List UInt8) (s : SqueezeState) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons x rest ↦
      bool_and
        (bool_not (squeeze_drops set s x))
        (clean_from set (MkSqueezeState (Some UInt8 x)) rest)
  }
```

## Using it

A `tr -s` client carries one `SqueezeState` across its reads. Taking the
emissions of both sides of `squeeze_chunked` shows that the bytes a client
writes for two chunks, carrying the state, are the bytes of one step over
their concatenation.

```ken example
fn translate_example_emissions
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : List UInt8 =
  match squeeze_step set s a {
    MkSqueezeStep first next ↦
      match squeeze_step set next b {
        MkSqueezeStep second _ ↦ list_append UInt8 first second
      }
  }

fn translate_example_bytes_of (step : SqueezeStep) : List UInt8 =
  match step {
    MkSqueezeStep emitted _ ↦ emitted
  }

theorem translate_example_two_reads
      (set : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (squeeze_list set (list_append UInt8 a b))
        (translate_example_emissions set squeeze_start a b) =
  cong
    SqueezeStep
    (List UInt8)
    (squeeze_step set squeeze_start (list_append UInt8 a b))
    (squeeze_join_steps set squeeze_start a b)
    translate_example_bytes_of
    (squeeze_chunked set squeeze_start a b)
```

The seed's `squeeze-chunked` case evaluates this for the set `b"b"` and the
chunks `b"ab"` and `b"bb"`: both sides give `b"ab"`, and a client that passed
`squeeze_start` to the second chunk would write `b"abb"`.

## Laws & proofs

The package proves the five theorems of §78.4, in the spec's order. No proof
case-splits on a byte comparison or on `squeeze_drops`. Each passes the
classifier result to a lemma about a step helper, and that lemma splits on
its `Bool` argument (see [Design notes](#design-notes)).

### Translation and deletion append

Both operations act on each byte alone, so their append laws are the Derived
append proofs for `map` and `filter`.

```ken
pub theorem translate_append
      (s1 : List UInt8) (s2 : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (translate_list s1 s2 (list_append UInt8 a b))
        (list_append UInt8 (translate_list s1 s2 a) (translate_list s1 s2 b)) =
  (proof append for map) UInt8 UInt8 (translate_byte s1 s2) a b

pub theorem delete_append
      (set : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (delete_list set (list_append UInt8 a b))
        (list_append UInt8 (delete_list set a) (delete_list set b)) =
  (proof append for filter) UInt8 (λb. bool_not (byte_member set b)) a b
```

### Chunked squeezing

`squeeze_join_steps` names the composition of two steps for the signature.
Both sides reduce to the two fields of the step, so `squeeze_chunked` is
`squeeze_emit_append` for the emissions and `squeeze_final_append` for the
state, each carried into `MkSqueezeStep` with `cong`.

```ken
fn squeeze_join_steps
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : SqueezeStep =
  match squeeze_step set s a {
    MkSqueezeStep e1 s1 ↦
      match squeeze_step set s1 b {
        MkSqueezeStep e2 s2 ↦ MkSqueezeStep (list_append UInt8 e1 e2) s2
      }
  }

pub theorem squeeze_chunked
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : Equal SqueezeStep
        (squeeze_step set s (list_append UInt8 a b))
        (squeeze_join_steps set s a b) =
  trans
    SqueezeStep
    (squeeze_step set s (list_append UInt8 a b))
    (MkSqueezeStep
      (list_append UInt8 (squeeze_emit set s a) (squeeze_emit set (squeeze_final set s a) b))
      (squeeze_final set s (list_append UInt8 a b)))
    (squeeze_join_steps set s a b)
    (cong
      (List UInt8)
      SqueezeStep
      (squeeze_emit set s (list_append UInt8 a b))
      (list_append UInt8 (squeeze_emit set s a) (squeeze_emit set (squeeze_final set s a) b))
      (λe. MkSqueezeStep e (squeeze_final set s (list_append UInt8 a b)))
      (sym
        (List UInt8)
        (list_append UInt8 (squeeze_emit set s a) (squeeze_emit set (squeeze_final set s a) b))
        (squeeze_emit set s (list_append UInt8 a b))
        (squeeze_emit_append set s a b)))
    (cong
      SqueezeState
      SqueezeStep
      (squeeze_final set s (list_append UInt8 a b))
      (squeeze_final set (squeeze_final set s a) b)
      (λt.
        MkSqueezeStep
          (list_append
            UInt8
            (squeeze_emit set s a)
            (squeeze_emit set (squeeze_final set s a) b))
          t)
      (squeeze_final_append set s a b))

theorem squeeze_final_append
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : Equal SqueezeState
        (squeeze_final set s (list_append UInt8 a b))
        (squeeze_final set (squeeze_final set s a) b) =
  match a {
    Nil ↦ Refl;
    Cons x rest ↦ squeeze_final_append set (squeeze_next (squeeze_drops set s x) s x) rest b
  }

theorem squeeze_emit_append
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (squeeze_emit set s a) (squeeze_emit set (squeeze_final set s a) b))
        (squeeze_emit set s (list_append UInt8 a b)) =
  match a {
    Nil ↦ Refl;
    Cons x rest ↦
      trans
        (List UInt8)
        (list_append
          UInt8
          (squeeze_keep
            (squeeze_drops set s x)
            x
            (squeeze_emit set (squeeze_next (squeeze_drops set s x) s x) rest))
          (squeeze_emit
            set
            (squeeze_final set (squeeze_next (squeeze_drops set s x) s x) rest)
            b))
        (squeeze_keep
          (squeeze_drops set s x)
          x
          (list_append
            UInt8
            (squeeze_emit set (squeeze_next (squeeze_drops set s x) s x) rest)
            (squeeze_emit
              set
              (squeeze_final set (squeeze_next (squeeze_drops set s x) s x) rest)
              b)))
        (squeeze_keep
          (squeeze_drops set s x)
          x
          (squeeze_emit
            set
            (squeeze_next (squeeze_drops set s x) s x)
            (list_append UInt8 rest b)))
        (keep_append
          (squeeze_drops set s x)
          x
          (squeeze_emit set (squeeze_next (squeeze_drops set s x) s x) rest)
          (squeeze_emit
            set
            (squeeze_final set (squeeze_next (squeeze_drops set s x) s x) rest)
            b))
        (cong
          (List UInt8)
          (List UInt8)
          (list_append
            UInt8
            (squeeze_emit set (squeeze_next (squeeze_drops set s x) s x) rest)
            (squeeze_emit
              set
              (squeeze_final set (squeeze_next (squeeze_drops set s x) s x) rest)
              b))
          (squeeze_emit
            set
            (squeeze_next (squeeze_drops set s x) s x)
            (list_append UInt8 rest b))
          (squeeze_keep (squeeze_drops set s x) x)
          (squeeze_emit_append set (squeeze_next (squeeze_drops set s x) s x) rest b))
  }

theorem keep_append
      (drop : Bool) (x : UInt8) (later : List UInt8) (tail : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (squeeze_keep drop x later) tail)
        (squeeze_keep drop x (list_append UInt8 later tail)) =
  match drop {
    True ↦ Refl;
    False ↦ Refl
  }
```

### Squeezed output is clean

`squeeze_emit_clean` proves that the emissions from any state are clean from
that state. A kept byte is tested twice: once by `squeeze_emit` and again by
`clean_from` on the emitted list. `keep_clean` therefore takes the equation
between the drop test and its `Bool` argument as a premise after the `match`,
so the second test reads the same value as the first.

```ken
pub theorem squeeze_no_repeat
      (set : List UInt8) (xs : List UInt8)
    : IsTrue (squeeze_clean set (squeeze_list set xs)) =
  squeeze_emit_clean set squeeze_start xs

theorem squeeze_emit_clean
      (set : List UInt8) (s : SqueezeState) (xs : List UInt8)
    : IsTrue (clean_from set s (squeeze_emit set s xs)) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      keep_clean
        set
        s
        x
        rest
        (squeeze_drops set s x)
        (squeeze_emit_clean set s rest)
        (squeeze_emit_clean set (MkSqueezeState (Some UInt8 x)) rest)
        Refl
  }

theorem keep_clean
      (set : List UInt8)
      (s : SqueezeState)
      (x : UInt8)
      (rest : List UInt8)
      (drop : Bool)
      (same : IsTrue (clean_from set s (squeeze_emit set s rest)))
      (moved : IsTrue
        (clean_from
          set
          (MkSqueezeState (Some UInt8 x))
          (squeeze_emit set (MkSqueezeState (Some UInt8 x)) rest)))
    : Equal Bool (squeeze_drops set s x) drop
      → IsTrue
        (clean_from
          set
          s
          (squeeze_keep drop x (squeeze_emit set (squeeze_next drop s x) rest))) =
  match drop {
    True ↦ λh. same;
    False ↦
      λh.
        kept_clean
          (squeeze_drops set s x)
          (clean_from
            set
            (MkSqueezeState (Some UInt8 x))
            (squeeze_emit set (MkSqueezeState (Some UInt8 x)) rest))
          h
          moved
  }

theorem kept_clean
      (d : Bool) (later : Bool)
    : Equal Bool d False → IsTrue later → IsTrue (bool_and (bool_not d) later) =
  match d {
    True ↦ λh. absurd h;
    False ↦ λh. λp. p
  }
```

### Clean input is unchanged

`squeeze_emit_fixed` proves that emissions from any state reproduce an input
that is clean from that state. A clean byte has a false drop test, so
`keep_fixed` keeps it, and a true drop test contradicts the premise.

```ken
pub theorem squeeze_fixed
      (set : List UInt8) (xs : List UInt8) (clean : IsTrue (squeeze_clean set xs))
    : Equal (List UInt8) (squeeze_list set xs) xs =
  squeeze_emit_fixed set squeeze_start xs clean

theorem squeeze_emit_fixed
      (set : List UInt8) (s : SqueezeState) (xs : List UInt8)
    : IsTrue (clean_from set s xs) → Equal (List UInt8) (squeeze_emit set s xs) xs =
  match xs {
    Nil ↦ λh. Proved;
    Cons x rest ↦
      keep_fixed
        set
        s
        x
        rest
        (squeeze_drops set s x)
        (squeeze_emit_fixed set (MkSqueezeState (Some UInt8 x)) rest)
  }

theorem keep_fixed
      (set : List UInt8)
      (s : SqueezeState)
      (x : UInt8)
      (rest : List UInt8)
      (drop : Bool)
      (moved : IsTrue
        (clean_from set (MkSqueezeState (Some UInt8 x)) rest)
        → Equal
        (List UInt8)
        (squeeze_emit set (MkSqueezeState (Some UInt8 x)) rest)
        rest)
    : IsTrue (bool_and (bool_not drop) (clean_from set (MkSqueezeState (Some UInt8 x)) rest))
      → Equal
        (List UInt8)
        (squeeze_keep drop x (squeeze_emit set (squeeze_next drop s x) rest))
        (Cons UInt8 x rest) =
  match drop {
    True ↦ λh. absurd h;
    False ↦
      λh.
        cong
          (List UInt8)
          (List UInt8)
          (squeeze_emit set (MkSqueezeState (Some UInt8 x)) rest)
          rest
          (Cons UInt8 x)
          (moved h)
  }
```

## Design notes

**Classifier results as arguments.** A dependent `match` on a byte comparison
refines only the occurrences written as that comparison. Inside
`squeeze_emit` or `clean_from`, the drop test is reached by unfolding, and
the `match` does not refine it there. Each definition therefore passes the
test's result to a small helper (`translate_pick`, `squeeze_keep`,
`squeeze_next`), and the proofs pass the same `squeeze_drops set s x` to
lemmas that case-split on a `Bool` variable (`keep_append`, `keep_clean`,
`kept_clean`, `keep_fixed`). The kernel never needs to compute
`uint8_to_int` on an unknown byte.

**The step as two fields.** `squeeze_step` builds its result from
`squeeze_emit` and `squeeze_final`, which walk the chunk in the same way. The
composition in `squeeze_join_steps` then reduces to those fields with no
lemma about the pair. A single walk that returns the pair would avoid the
second pass over a chunk, but each field's proof would then first have to
rewrite the pair.

**The carried byte is the whole state.** The state holds one
`Option UInt8`, the last emitted byte, and the drop test needs nothing more.
A step that reset the state at the end of each chunk would make
`squeeze_chunked` false: its empty-chunk case would then compare the
emissions from `squeeze_start` with those from the carried state. The seed's
reset twin evaluates that case.

**Translation is pinned by rows, not by its law.** `translate_append` is the
`map` append proof, which holds for any per-byte function, so it cannot
distinguish the last occurrence in `set1` from the first. The test file pins
the rule with interpreter rows instead, including `translate_byte` of `a`
through `"aa"` and `"xy"`, which is `y`.

**No local byte equality.** The package writes
`eq_int (uint8_to_int x) (uint8_to_int y)` inline at each comparison, as §78.1
requires. `uint8_deceq_eq` is the named form of that test, and the spec does
not use it here, so a local copy would duplicate it.

## References

- POSIX `tr` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/tr.html> —
  translation with a short second set, deletion with `-d`, and squeezing of
  repeated characters with `-s`.

## Trust & derivation

1. **Spec and WP.** Spec §78,
   [Byte translation, deletion and squeezing](../../../../spec/50-stdlib/78-byte-translation.md);
   built by `CAT-DATA-TEXT-TRANSLATE`. The conformance seed is
   [`seed-byte-translation.md`](../../../../conformance/stdlib/text/seed-byte-translation.md).
2. **Public API.** `byte_member`, `translate_byte`, `translate_list`,
   `translate_bytes`, `delete_list`, `delete_bytes`, `SqueezeState` and
   `MkSqueezeState`, `squeeze_start`, `SqueezeStep` and `MkSqueezeStep`,
   `squeeze_step`, `squeeze_list`, `squeeze_bytes`, `squeeze_clean`, and the
   laws `translate_append`, `delete_append`, `squeeze_chunked`,
   `squeeze_no_repeat` and `squeeze_fixed`. Every other declaration is
   private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Translate or delete bytes | [Membership, translation and deletion](#membership-translation-and-deletion) |
   | Squeeze repeated bytes over chunks | [Squeezing](#squeezing) |
   | Read the step's helpers | [Step helpers](#step-helpers) |
   | Carry the squeeze state in a client | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or a case analysis on its constructors. Byte comparisons use
   the primitives `uint8_to_int` and `eq_int`. `translate_list` uses `map`
   and `delete_list` uses `filter` from `Data.Collections.Derived`. The
   `Bytes` operations use the primitives `bytes_to_list` and
   `list_to_bytes`. The proofs use `list_append` and the `append` proofs for
   `map` and `filter` from `Data.Collections.Derived`, `IsTrue`, `bool_and`,
   `bool_not` and `bool_or` from `Core.Classes.LawfulClasses`, and `cong`,
   `sym` and `trans` from `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. No law needs kernel conversion of
   `bytes_to_list` or `uint8_to_int`.
6. **Proof families.** `translate_append` and `delete_append` are the Derived
   append proofs. `squeeze_chunked` rests on `squeeze_emit_append`, with
   `keep_append`, and `squeeze_final_append`. `squeeze_no_repeat` rests on
   `squeeze_emit_clean`, with `keep_clean` and `kept_clean`. `squeeze_fixed`
   rests on `squeeze_emit_fixed`, with `keep_fixed`.
7. **Consumers.** The coreutils `tr` client.
8. **Validation.** `crates/ken-elaborator/tests/cat_data_text_translate.rs`
   checks the trust identity set, runs the seed's squeeze-chunked case with
   its reset twin, and evaluates the translation, squeeze and deletion rows.
