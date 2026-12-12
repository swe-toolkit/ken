# 77. Byte lines and words

> **Status: DRAFT v0 (SPEC-DATA-TEXT-LINES).** This chapter contracts
> `Data.Text.Lines`; the catalog implementation and its checked Completion
> laws are a separate delivery.

`Data.Text.Lines` belongs in `catalog/packages/Data/Text/Lines.ken.md`.
It splits records for `sort` and `uniq`, counts lines, words and bytes for
`wc`, and selects a record prefix for `head -n`. The operations treat the
input as bytes, with no decoding, Unicode classification or normalization.
Their core works on `List UInt8`; the `Bytes` operations use the structural
view in [§37.2.6](../30-surface/37-strings-collections.md).

## 1. Counting

The constructor fields are lines, words, bytes seen, and whether the last
byte is inside a word, in that order. The three accessors return the named
fields. `MkCounts` is exported for clients that inspect the state.

```ken
pub data Counts = MkCounts Nat Nat Nat Bool

export MkCounts

pub const counts_zero : Counts = MkCounts Zero Zero Zero False

pub fn counts_lines (c : Counts) : Nat
pub fn counts_words (c : Counts) : Nat
pub fn counts_bytes_seen (c : Counts) : Nat

pub fn count_step (c : Counts) (b : UInt8) : Counts
pub fn count_list (c : Counts) (xs : List UInt8) : Counts
pub fn count_bytes (c : Counts) (b : Bytes) : Counts
```

A word is a maximal run of bytes for which `is_ascii_space` is false.
`count_step` always increments bytes seen. It increments lines exactly when
`is_newline b` is true: an unterminated tail is a record (§2), but is not a
line in the `wc -l` count. A whitespace byte clears the flag and leaves the
word count unchanged. A non-whitespace byte sets the flag and increments the
word count only if the flag was false. A word is thus counted at its start;
EOF needs no finalizer.

`count_list` is a left fold: on empty input return `c`; otherwise step on
its first byte and fold the remaining bytes with the updated state.
`count_bytes c b` is `count_list c (bytes_to_list b)`. A streaming reader
carries one `Counts` starting with `counts_zero`. A `System.IO.readRange`
step can freeze the reported span and pass the resulting bytes to
`count_bytes`, returning the full next state on success. A boundary between
chunks is neither a byte nor a word boundary; in particular, it must not
clear the flag. The pure package does not perform the read or handle I/O
errors.

## 2. Records and head

```ken
pub fn split_lines (xs : List UInt8) : List (List UInt8)
pub fn lines (b : Bytes) : List (List UInt8)

pub fn head_list (n : Nat) (xs : List UInt8) : List UInt8
pub fn head_bytes (n : Nat) (b : Bytes) : Bytes
```

`split_lines` cuts immediately after each LF, retaining that byte at the
end of its record. It leaves a nonempty unterminated tail as the last
record. It returns no records for empty input, nor an extra empty record
after a final LF. Consequently `b"\n\n"` has two single-LF records, and
`b"a\nb"` has records `b"a\n"` and `b"b"` in that order. CR is not a record
delimiter and is not stripped. Clients that need to remove the terminating
LF do so themselves. `lines b` is `split_lines (bytes_to_list b)`; the
examples denote record contents, not `Bytes`-typed members of the result.

`head_list n xs` is
`list_concat UInt8 (take (List UInt8) n (split_lines xs))`.
`head_bytes n b` is `list_to_bytes (head_list n (bytes_to_list b))`.
The result for `n = 0` is empty. For positive `n` it ends just after the
`n`-th LF if present, and otherwise is the whole input. In particular, an
allowance at least the number of records includes an unterminated tail.

### 2.1. Chunked head

```ken
pub data HeadStep = MkHeadStep (List UInt8) Nat

export MkHeadStep

pub fn head_step (k : Nat) (xs : List UInt8) : HeadStep
```

The public constructor `MkHeadStep` holds emitted bytes and remaining
newlines owed. The starting allowance is `n`. At zero allowance the result
is an empty emission with zero remaining, even on a nonempty chunk. At
positive allowance an empty
chunk emits nothing and leaves the allowance unchanged. On a nonempty
chunk, emit each byte in order, decreasing the allowance on LF only.
If an LF brings it to zero, emit that LF but nothing after it in this chunk.
If the chunk ends first, emit it all and carry the residual allowance.
No pending record is buffered, and no LF is inserted at a chunk boundary
or at EOF.

The client starts no read at zero allowance. On reaching zero it needs no
further read; bytes beyond the selected prefix in a chunk already fetched
are not emitted. If EOF arrives before the allowance reaches zero, the
emissions already give the whole input. This is a rule for the pure step
and its client, not a guarantee of terminating on a stream that never
supplies the requested LF or EOF. A single `readRange` call does not stop
successfully on a state value of zero: its step's `Ok` returns a new state,
not a stop signal. The reader must control subsequent read requests outside
that step; this package does not change the I/O API.

## 3. Byte classifiers

```ken
pub fn is_newline (b : UInt8) : Bool = eq_int (uint8_to_int b) (10 : Int)
pub fn is_ascii_space (b : UInt8) : Bool
```

`is_ascii_space` uses comparisons of `uint8_to_int b` by `eq_int` and is true
exactly for the C-locale whitespace bytes HT (`09`), LF (`0A`), VT (`0B`),
FF (`0C`), CR (`0D`) and SP (`20`), in hexadecimal. All other bytes,
including NUL, DEL and bytes at or above `80`, are word bytes. Counting,
splitting and head share these classifiers; do not substitute another
newline test, such as `uint8_deceq_eq`, which is not kernel-convertible
with `is_newline`.

## 4. Completion laws

These five types require checked implementations before the package is
complete. The names describe client guarantees, not new primitives.

```ken
pub theorem lines_concat (xs : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (split_lines xs)) xs

pub theorem line_count_newlines (xs : List UInt8)
    : Equal Nat
        (counts_lines (count_list counts_zero xs))
        (length UInt8 (filter UInt8 is_newline xs))

pub theorem count_chunked (c : Counts) (a : Bytes) (b : Bytes)
    : Equal Counts (count_bytes (count_bytes c a) b)
        (count_bytes c (bytes_concat a b))
```

`lines_concat` lets record consumers reassemble the original bytes before
any client transformation. `line_count_newlines` gives `wc -l` its exact LF
meaning. `count_chunked` permits `wc` to vary the read boundaries from any
starting state, including one already inside a word. The list lemma
`count_list_append` has the same state equality for `count_list` and
`list_append`; it follows by induction on the first list. Induction on the
list of chunks then yields independence from any finite chunking. These
supporting statements are not additional public Completion laws.

```ken
fn head_boundary (n : Nat) (prefix : List UInt8) (rest : List UInt8) : Bool =
  match n {
    Zero ↦ True;
    Suc _ ↦ match rest {
      Nil ↦ True;
      Cons _ _ ↦ match reverse UInt8 prefix {
        Nil ↦ False;
        Cons last _ ↦ is_newline last
      }
    }
  }

pub fn head_prefix (n : Nat) (xs : List UInt8)
    : (rest : List UInt8) ×
      (joins : Equal (List UInt8) (list_append UInt8 (head_list n xs) rest) xs) ×
      (lf_count : Equal Nat
        (length UInt8 (filter UInt8 is_newline (head_list n xs)))
        (min n (length UInt8 (filter UInt8 is_newline xs)))) ×
      IsTrue (head_boundary n (head_list n xs) rest)
```

`head_prefix` gives a client the exact remainder and the LF count in the
prefix. For positive allowance, a proper prefix ends in LF. The boundary
condition is vacuous when the remainder is empty or the allowance is zero:
`head 0` can be a proper but empty prefix. The suffix is returned by the
witness; there is no public `drop` operation in this package.

```ken
fn head_emissions (n : Nat) (a : List UInt8) (b : List UInt8) : List UInt8 =
  match head_step n a {
    MkHeadStep emitted remaining ↦ match head_step remaining b {
      MkHeadStep next _ ↦ list_append UInt8 emitted next
    }
  }

pub theorem head_chunked (n : Nat) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8) (head_emissions n a b) (head_list n (list_append UInt8 a b))
```

The helpers are private: they name the `match` expressions that cannot
appear inline in a signature, and clients can name their own convertible
copies.

`head_chunked` lets the reader emit the prefix across a read boundary
without changing its bytes. Its `Bytes` form takes `a` and `b` through
`bytes_to_list`, composes the two steps, and applies `list_to_bytes` to the
combined emissions; that is equal to `head_bytes n (bytes_concat a b)`.
The `Bytes` form is a client consequence, not another required export.
The step's remaining allowance is specified in §2.1; the theorem's
conclusion compares emissions.

## 5. Reuse and trust

Reuse `list_append`, `list_concat`, `take`, `filter`, `map` and `reverse`
from `Data.Collections.Derived`, `length` from `Data.Collections.List`,
`min` from `Data.Numeric.Nat.Order`, and `IsTrue` from
`Core.Classes.LawfulClasses`. Package declarations are arranged top-down,
with public counting and head operations before the byte classifiers.

List proofs use structural induction and case splits on the classifier
results. Kernel conversion does not compute `bytes_to_list` or
`uint8_to_int`. The `Bytes` results use the existing `bytes_concat_list_view`
from `Data.Binary.BytesPrimitiveContracts` and the existing view laws,
including `list_bytes_roundtrip`; these assumptions remain in the trust
ledger. The package must add no identity to `trusted_base()` and needs
no primitive, kernel, surface or host change.

`JsonText.is_white` classifies `Octet` using the JSON whitespace set, not
this set. The dependency on newline classification in the higher-layer
`Capability.Net.LineService` may be migrated separately; this contract
does not change that package.
