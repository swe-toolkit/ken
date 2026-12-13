# 78. Byte translation, deletion and squeezing

> **Status: DRAFT v0 (SPEC-DATA-TEXT-TRANSLATE).** This chapter contracts
> `Data.Text.Translate`; the catalog implementation and its checked Completion
> laws are a separate delivery.

`Data.Text.Translate` belongs in `catalog/packages/Data/Text/Translate.ken.md`.
It provides the pure byte operations for `LC_ALL=C tr`. The inputs called sets
are already-expanded byte lists; ranges, escapes and classes are client syntax.
Translation uses their order and multiplicity, not just membership. The
operations do not decode text or use the record boundaries of §77. In
particular, LF is an ordinary byte.

## 1. Membership, translation and deletion

```ken
pub fn byte_member (set : List UInt8) (b : UInt8) : Bool
pub fn translate_byte (set1 : List UInt8) (set2 : List UInt8) (b : UInt8) : UInt8
pub fn translate_list (set1 : List UInt8) (set2 : List UInt8) (xs : List UInt8) : List UInt8 =
  map UInt8 UInt8 (translate_byte set1 set2) xs
pub fn translate_bytes (set1 : List UInt8) (set2 : List UInt8) (b : Bytes) : Bytes

pub fn delete_list (set : List UInt8) (xs : List UInt8) : List UInt8 =
  filter UInt8 (λb. bool_not (byte_member set b)) xs
pub fn delete_bytes (set : List UInt8) (b : Bytes) : Bytes
```

Byte comparisons throughout this package use
`eq_int (uint8_to_int x) (uint8_to_int y)`, not `uint8_deceq_eq`.
`byte_member set b` is true exactly when some element `x` of `set`
compares equal to `b` by this test.

`translate_byte set1 set2 b` returns `b` if it is absent from `set1` or
if `set2` is empty. Otherwise, let `i` be the zero-based position of the
last occurrence of `b` in `set1`. Return `set2` at `i` if that position
exists; if not, return the last byte of `set2`. This extends a short,
nonempty `set2` with its final byte. Positions in `set2` beyond the end
of `set1` do not participate in translation. The empty-`set2` result
keeps the operation total; rejecting that invocation belongs to the
`tr` client before it calls the package.

`translate_list` maps each input byte once, in order. `delete_list`
retains exactly the bytes not in `set`, in input order.

## 2. Squeezing

```ken
pub data SqueezeState = MkSqueezeState (Option UInt8)
export MkSqueezeState
pub const squeeze_start : SqueezeState = MkSqueezeState (None UInt8)

pub data SqueezeStep = MkSqueezeStep (List UInt8) SqueezeState
export MkSqueezeStep
pub fn squeeze_step (set : List UInt8) (s : SqueezeState) (xs : List UInt8) : SqueezeStep
pub fn squeeze_list (set : List UInt8) (xs : List UInt8) : List UInt8
pub fn squeeze_bytes (set : List UInt8) (b : Bytes) : Bytes
pub fn squeeze_clean (set : List UInt8) (xs : List UInt8) : Bool
```

`MkSqueezeState` holds the last byte emitted so far, or `None` before
any byte has been emitted. The state carried from chunk to chunk holds
at most one byte. `MkSqueezeStep` holds this chunk's emitted bytes in
order, then the final state.

`squeeze_step set s xs` is a left fold over `xs`, starting at `s` with
empty emissions. On each byte `x`, if the state contains `Some y`, `y`
compares equal to `x`, and `byte_member set x` is true, emit nothing and
leave the state unchanged. Otherwise emit `x` and record `Some x`. An
empty chunk emits nothing and returns the starting state. Neither chunk
boundaries nor EOF emit bytes or clear the carried byte.

`squeeze_list set xs` returns the emissions of
`squeeze_step set squeeze_start xs`. This reduces each run of a repeated
byte in the squeeze set to its first byte. Repetitions outside the set
are kept. `squeeze_clean set xs` is true exactly when `xs` has no two
adjacent bytes that compare equal and are in `set`.

## 3. Byte views and client composition

The `_bytes` forms use the structural view in
[§37.2.6](../30-surface/37-strings-collections.md).
They return `list_to_bytes` of the corresponding list operation on
`bytes_to_list b`, with the same sets.

Composition is client policy. For each read chunk:

- With `-s SET1 SET2`, apply `translate_list set1 set2`, then feed the
  resulting bytes to `squeeze_step set2`.
- With `-ds`, apply `delete_list set1`, then feed the resulting bytes to
  `squeeze_step set2`.
- With `-s SET1` alone, feed the bytes to `squeeze_step set1`.

A squeezing client starts with `squeeze_start`, emits the returned bytes,
and passes the returned state to the next chunk. In particular, deletion
can bring matching bytes together, and translation can produce matching
bytes from different inputs; squeezing acts on the resulting stream. The
package neither reads nor writes the stream and does not handle I/O errors.

## 4. Completion laws

The four obligations below require five checked theorems: the last
obligation has two parts. The helper `squeeze_join_steps` is private;
it names the full result of composing two steps.

```ken
pub theorem translate_append
      (s1 : List UInt8) (s2 : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8)
        (translate_list s1 s2 (list_append UInt8 a b))
        (list_append UInt8 (translate_list s1 s2 a) (translate_list s1 s2 b))

pub theorem delete_append (set : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8)
        (delete_list set (list_append UInt8 a b))
        (list_append UInt8 (delete_list set a) (delete_list set b))

fn squeeze_join_steps (set : List UInt8) (s : SqueezeState)
    (a : List UInt8) (b : List UInt8) : SqueezeStep =
  match squeeze_step set s a {
    MkSqueezeStep e1 s1 ↦ match squeeze_step set s1 b {
      MkSqueezeStep e2 s2 ↦ MkSqueezeStep (list_append UInt8 e1 e2) s2
    }
  }

pub theorem squeeze_chunked
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : Equal SqueezeStep
        (squeeze_step set s (list_append UInt8 a b))
        (squeeze_join_steps set s a b)

pub theorem squeeze_no_repeat (set : List UInt8) (xs : List UInt8)
    : IsTrue (squeeze_clean set (squeeze_list set xs))

pub theorem squeeze_fixed (set : List UInt8) (xs : List UInt8)
      (clean : IsTrue (squeeze_clean set xs))
    : Equal (List UInt8) (squeeze_list set xs) xs
```

1. `translate_append` permits translating chunks independently and
   reassembling the output. Reuse `proof append for map`.
2. `delete_append` gives the same guarantee for deletion. Reuse
   `proof append for filter`.
3. `squeeze_chunked` equates a step over the concatenation with two
   composed steps, from any starting state. It compares both the emissions
   and the final state; matching bytes alone would not guarantee that the
   next chunk is handled correctly.
4. `squeeze_no_repeat` says the result is clean; `squeeze_fixed` says a
   clean input is unchanged. Applying `squeeze_fixed` to the output with
   `squeeze_no_repeat` as its premise gives idempotence. Idempotence is a
   corollary, not an additional Completion law.

## 5. Reuse and trust

Reuse `map`, `filter`, `list_append` and the append proofs from
`Data.Collections.Derived`, and `bool_not` and `IsTrue` from
`Core.Classes.LawfulClasses`. Do not introduce local substitutes for
`map`, `filter` or `bool_not`. The package uses the existing byte
comparison and view operations; it needs no primitive, kernel, surface or
host change and must add no identity to `trusted_base()`.
