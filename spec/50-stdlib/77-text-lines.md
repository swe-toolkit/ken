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

### 2.2. Last records

```ken
pub fn tail_list (n : Nat) (xs : List UInt8) : List UInt8 =
  tail_finish n (tail_step n tail_start xs)

pub fn tail_bytes (n : Nat) (b : Bytes) : Bytes =
  list_to_bytes (tail_list n (bytes_to_list b))
```

`tail_list` returns the concatenation of the last `n` records of `xs` in
input order, using the same record boundaries as `split_lines`. It returns
empty at zero allowance or on empty input, and returns the whole input
when `n` is at least the record count. A nonempty unterminated final record
counts toward `n`; a final LF does not create an extra empty record. The
result neither strips nor inserts any byte.

### 2.3. Chunked tail

```ken
pub data TailState = MkTailState (List (List UInt8)) (List UInt8)

export MkTailState

pub const tail_start : TailState = MkTailState (Nil (List UInt8)) (Nil UInt8)

pub fn tail_step (n : Nat) (s : TailState) (xs : List UInt8) : TailState
pub fn tail_finish (n : Nat) (s : TailState) : List UInt8

fn keep_last (n : Nat) (rs : List (List UInt8)) : List (List UInt8) =
  reverse (List UInt8) (take (List UInt8) n (reverse (List UInt8) rs))
```

In a state reached from `tail_start`, the first field holds the retained
complete records, oldest first, each ending in LF. The second holds the
pending bytes after the most recent LF, in input order. A reader uses the
same allowance `n` throughout, feeds each chunk to `tail_step`, and calls
`tail_finish` on the final state at EOF. The pure operations neither read
from the stream nor handle I/O errors.

Like `count_list`, `tail_step` is a left fold: return `s` for an empty
chunk; otherwise step on the first byte and fold the remaining bytes with
the updated state. For `MkTailState done pend` and byte `b`, let `record`
be `list_append UInt8 pend (Cons UInt8 b (Nil UInt8))`. Branch on
`is_newline b` through a helper that takes its Bool result as a parameter:

- If true, append `record` to `done`, retain only `keep_last n` of the
  resulting list, and clear the pending field to `Nil UInt8`.
- If false, leave `done` unchanged and set the pending field to `record`.

A chunk boundary does not close a record or drop or insert bytes.
`tail_finish n (MkTailState done pend)` has these cases:

- If `pend` is empty, return `list_concat UInt8 (keep_last n done)`.
- If `pend` is nonempty and `n = Zero`, return `Nil UInt8`.
- If `pend` is nonempty and `n = Suc m`, return
  `list_append UInt8 (list_concat UInt8 (keep_last m done)) pend`.

The nonempty pending field occupies one slot in the suffix because it is
itself the last record. The state bound is on the number of records, not
on their byte lengths. Appending a byte to the pending list takes time
proportional to its length; the list core makes no performance guarantee.

### 2.4. Fields of a record

```ken
pub fn split_fields (d : UInt8) (r : List UInt8) : List (List UInt8)
pub fn join_fields (d : UInt8) (fs : List (List UInt8)) : List UInt8
pub fn fields (d : UInt8) (sel : Nat → Bool) (r : List UInt8) : List (List UInt8)
```

`split_fields` cuts at every byte `x` for which the private delimiter test
`is_delim` computes `eq_int (uint8_to_int x) (uint8_to_int d)` as true. It
removes the matching byte and retains all other bytes in order. Do not
substitute `uint8_deceq_eq` for this comparison. There are `k + 1` fields
for `k` delimiters, including empty fields. With comma as delimiter,
`b"a,,b"` gives `b"a"`, `b""`, `b"b"`; `b"a,"` gives `b"a"`, `b""`; and
an empty record gives one empty field. The examples denote byte lists.

`join_fields` returns `Nil UInt8` for no fields and the field itself for a
singleton. For a first field followed by at least one more, it emits the
first field, one `d`, and the join of the remaining fields.

`fields d sel r` visits the fields of `split_fields d r` in order, from
index `Zero`, and retains a field exactly when `sel` at its index is true.
Each position is visited once, so a selected index does not repeat an
output field and out-of-range indices produce nothing. There is no sorting
or deduplication of field contents. The `cut` client parses its selector
into the predicate: field number `N` maps to index `N - 1`, and it rejects
field number zero when parsing.

These operations take `r` exactly as supplied. LF is ordinary field
content unless it is itself the chosen delimiter; there is no implicit
stripping or record splitting. A `cut` client strips the terminating LF
before selecting, joins with `join_fields`, and restores the LF. Printing
an undelimited line unchanged unless `-s` is given is client policy, not
a rule of `fields`.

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

These ten types require checked implementations before the package is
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

```ken
fn tail_boundary (front : List UInt8) (kept : List UInt8) : Bool =
  match kept {
    Nil ↦ True;
    Cons _ _ ↦ match reverse UInt8 front {
      Nil ↦ True;
      Cons last _ ↦ is_newline last
    }
  }

pub fn tail_suffix (n : Nat) (xs : List UInt8)
    : (front : List UInt8) ×
      (joins : Equal (List UInt8) (list_append UInt8 front (tail_list n xs)) xs) ×
      (records : Equal Nat
        (length (List UInt8) (split_lines (tail_list n xs)))
        (min n (length (List UInt8) (split_lines xs)))) ×
      IsTrue (tail_boundary front (tail_list n xs))

pub theorem tail_chunked (n : Nat) (s : TailState) (a : List UInt8) (b : List UInt8)
    : Equal TailState (tail_step n (tail_step n s a) b) (tail_step n s (list_append UInt8 a b))

fn tail_held (s : TailState) : Nat = match s { MkTailState done _ ↦ length (List UInt8) done }

fn tail_pending (s : TailState) : List UInt8 = match s { MkTailState _ pend ↦ pend }

pub theorem tail_bounded (n : Nat) (xs : List UInt8)
    : (held : IsTrue (leq_nat (tail_held (tail_step n tail_start xs)) n)) ×
      Equal (List UInt8) (filter UInt8 is_newline (tail_pending (tail_step n tail_start xs))) (Nil UInt8)

pub theorem fields_join (d : UInt8) (r : List UInt8)
    : Equal (List UInt8) (join_fields d (split_fields d r)) r

fn keep_field (keep : Bool) (f : List UInt8) (later : List (List UInt8)) : List (List UInt8) =
  match keep { True ↦ Cons (List UInt8) f later; False ↦ later }

fn select_from (sel : Nat → Bool) (i : Nat) (fs : List (List UInt8)) : List (List UInt8) =
  match fs {
    Nil ↦ Nil (List UInt8);
    Cons f rest ↦ keep_field (sel i) f (select_from sel (Suc i) rest)
  }

pub theorem fields_select (d : UInt8) (sel : Nat → Bool) (r : List UInt8)
    : Equal (List (List UInt8)) (fields d sel r) (select_from sel Zero (split_fields d r))
```

`tail_suffix` returns the discarded front and establishes how it joins
with the result, the result's record count, and its boundary. The kept
suffix starts at a record boundary: either the front or the suffix is
empty, or the front ends in LF. These conditions characterize exactly the
last `min n (record count)` records of the input.

`tail_chunked` compares full states from any starting `s` at fixed `n`.
Applying `tail_finish n` to the equality from `tail_start` gives the
whole-input result defined by `tail_list`. Induction on the chunks extends
this to any finite chunking. State equality alone does not impose a bound:
`tail_bounded` separately guarantees at most `n` retained complete records
and no LF in the pending field, for states reached from `tail_start`.

`fields_join` reconstructs the original record by joining all fields with
the same delimiter. `fields_select` equates selection to the ordered
zero-based traversal, including empty fields when their positions are
selected. The helpers in these statements are private as above.

## 5. Reuse and trust

Reuse `list_append`, `list_concat`, `take`, `filter`, `map` and `reverse`
from `Data.Collections.Derived`, `length` from `Data.Collections.List`,
`min` from `Data.Numeric.Nat.Order`, and `IsTrue` and `leq_nat` from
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
