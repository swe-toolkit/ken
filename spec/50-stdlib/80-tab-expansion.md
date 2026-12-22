# 80. Expanding tabs to fixed stops

> **Status: DRAFT v0 (SPEC-DATA-TEXT-EXPAND).** This chapter contracts
> `Data.Text.Expand`; the catalog implementation and checked Completion laws
> are a separate delivery.

`Data.Text.Expand` belongs in `catalog/packages/Data/Text/Expand.ken.md`.
It specifies the pure byte operation behind `LC_ALL=C expand [-i] [-t N]`.
`initial` selects `-i` (expand only leading tabs); `tab_size` is the spacing
between fixed stops. The client supplies eight when `-t` is absent. This is
not display-width measurement for Unicode text.

## 1. State and byte transitions

```ken
pub data ExpandState = MkExpandState Nat Nat Bool
export MkExpandState
pub const expand_start : ExpandState = MkExpandState Zero Zero True

pub fn expand_column (s : ExpandState) : Nat
pub fn expand_leading (s : ExpandState) : Bool
pub fn expand_on_stop (s : ExpandState) : Bool

pub data ExpandStep = MkExpandStep (List UInt8) ExpandState
export MkExpandStep

pub const expand_sp : UInt8 = (32 : UInt8)
pub fn is_tab (b : UInt8) : Bool
pub fn is_backspace (b : UInt8) : Bool

pub fn expand_byte (initial : Bool) (tab_size : Nat) (s : ExpandState) (b : UInt8) : ExpandStep
```

`expand_sp` is ASCII SP, `0x20`; every space that tab conversion emits is
`expand_sp`.

`is_tab` tests for HT (`09`), and `is_backspace` tests for BS (`08`). Both
compare `uint8_to_int b` with the corresponding `Int` using `eq_int`.
Reuse [§77](77-text-lines.md) `Data.Text.Lines.is_newline` for LF (`0A`)
and [§79](79-byte-folding.md) `Data.Text.Fold.is_blank` for SP (`20`) or
HT. Do not use `is_ascii_space` or define another blank classifier.

`MkExpandState column to_stop leading` carries the true column, a cached
countdown, and a flag, but no input or output bytes. `to_stop` is zero
at a stop and otherwise counts the remaining columns to the next stop.
`expand_column` and `expand_leading` return their corresponding fields;
`expand_on_stop` is true exactly when the cached field is `Zero`. From
`expand_start`, `leading` is true exactly when all input bytes since the
last LF (or start of input) are SP or HT. Maintain the flag in both modes.
`MkExpandStep emitted state` holds this call's emissions in order and the
state to carry to the next call.

Let `m = last_offset tab_size` and `n = expand_width tab_size`. The
public `expand_width` returns the effective width: one at `tab_size = Zero`
and `tab_size` otherwise. The private `countdown` computes the intended
`to_stop` from the column. A state is coherent for `tab_size` when its
cache equals that value. The public `coherent` constrains only the cache,
not the leading flag.

```ken
fn last_offset (tab_size : Nat) : Nat =
  match tab_size {
    Zero ↦ Zero;
    Suc m ↦ m
  }

pub fn expand_width (tab_size : Nat) : Nat = Suc (last_offset tab_size)

fn forward_one (m : Nat) (t : Nat) : Nat =
  match t {
    Zero ↦ m;
    Suc u ↦ u
  }

fn back_one (m : Nat) (t : Nat) : Nat =
  match leq_nat m t {
    True ↦ Zero;
    False ↦ Suc t
  }

fn back_stop (m : Nat) (c : Nat) (t : Nat) : Nat =
  match c {
    Zero ↦ t;
    Suc c2 ↦ back_one m t
  }

fn tab_gap (m : Nat) (t : Nat) : Nat =
  match t {
    Zero ↦ Suc m;
    Suc u ↦ t
  }

fn countdown (m : Nat) (c : Nat) : Nat =
  match c {
    Zero ↦ Zero;
    Suc c2 ↦ forward_one m (countdown m c2)
  }

pub fn coherent (tab_size : Nat) (s : ExpandState) : Omega =
  match s {
    MkExpandState c t l ↦ Equal Nat t (countdown (last_offset tab_size) c)
  }
```

`expand_start` is coherent for every spacing. `countdown` and `coherent`
are proof-side definitions: byte transitions do not recompute the cache
from the column. The constructor remains public, so a caller supplying
its own state must establish coherence before relying on the column-based
behavior. The functions are total even for an incoherent state; its cache
is used as given until a transition sets it anew.

For `expand_byte initial tab_size (MkExpandState c t l) b`, a tab is
eligible for conversion when `converts initial l` is true, meaning either
`initial` is false or `l` is true. Apply the first matching rule:

1. **LF:** Emit `[b]` and return `expand_start`.
2. **Eligible HT:** Emit `k = tab_gap m t` SPs and return
   `MkExpandState (add c k) Zero l`. For a coherent state, `k` is the
   unique length with `1 ≤ k ≤ n` and `n` dividing `c + k`. On a stop
   this advances by `n`, not zero.
3. **BS:** Emit `[b]` and return
   `MkExpandState (sub c (Suc Zero)) (back_stop m c t) False`.
   At column zero the column and cache stay as they were. From a positive
   column the column decreases by one, and the cache increases by one
   if it is below `m`; otherwise it wraps to zero. BS neither deletes
   output nor reopens the leading-blank prefix.
4. **Otherwise:** Emit `[b]` and return
   `MkExpandState (Suc c) (forward_one m t) (bool_and l (is_blank b))`.
   This includes a copied HT under `-i`, CR, FF, VT, NUL, and bytes
   above 127. In particular, CR advances by one and does not reset the
   column.

Every byte arm preserves coherence at the given spacing. On coherent
states the emitted bytes do not change from the column-based rules: the
cache supplies the same gap for a converted HT, and the other arms emit
exactly the input byte and keep the same column and flag updates.

For coherent inputs, LF, the otherwise arm, and BS at column zero take
O(1) work. BS at a positive column takes O(`n`) in the worst case: the
unary comparison of `m` and `t` may descend both. A converted HT takes
O(`n`) work for the spaces and `add c k`, which recurses on the gap `k`,
not the column `c`. These bounds do not grow with the column. Here O(`n`)
is O(`tab_size`) for positive spacing and O(1) for zero spacing.

The column cannot be stored only modulo the stop spacing: at width four,
columns zero and four have the same residue. BS followed by HT emits
four spaces from zero but one space from four, since BS clamps at zero
in the former case and steps back to three in the latter. The bound is
zero bytes held, not a bound on the size of the column count.

Under `-i`, after the first nonblank, tabs are copied until LF resets the
state. GNU stops tracking the column for expansion after that nonblank.
Here the column still advances under rule 4. It does not affect the
emitted bytes before LF in this mode, but its value is fixed so that
clients can compare the full state across chunkings.

## 2. Chunks, whole input, and client boundary

The recursive decomposition of `expand_step` is normative: each byte has
its own emission segment, and that segment precedes the emissions from
the remaining input.

```ken
pub fn expand_step (initial : Bool) (tab_size : Nat) (s : ExpandState) (xs : List UInt8) : ExpandStep =
  match xs {
    Nil ↦ MkExpandStep (Nil UInt8) s;
    Cons b rest ↦ match expand_byte initial tab_size s b {
      MkExpandStep e1 s1 ↦ match expand_step initial tab_size s1 rest {
        MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
      }
    }
  }

pub fn expand_list (initial : Bool) (tab_size : Nat) (xs : List UInt8) : List UInt8
pub fn expand_bytes (initial : Bool) (tab_size : Nat) (b : Bytes) : Bytes
```

`expand_list` returns the emissions of
`expand_step initial tab_size expand_start xs`. `expand_bytes` returns
`list_to_bytes (expand_list initial tab_size (bytes_to_list b))`, using
the structural byte views of [§37.2.6](../30-surface/37-strings-collections.md).
A streaming client keeps `initial` and `tab_size` fixed, emits each step's
bytes in order, and passes the returned state unchanged to the next
chunk. Reusing a state at a different spacing is total but is outside the
column-based guarantees unless the state is coherent at the new spacing.
An empty chunk emits nothing and leaves the state unchanged.
EOF emits nothing, even on an unterminated line: there are no held bytes
and no `expand_finish` operation.

At zero spacing the package behaves as at spacing one, so every converted
HT emits one SP. The client rejects `-t 0`, matching GNU's "tab size
cannot be 0". The package imposes no maximum on `tab_size`; bounds on
numeric arguments belong to the client's parser. GNU fails with "input
line is too long" when its tracked column exceeds `uintmax`. The package's
unbounded `Nat` column does not overflow.

The client must reject a `-t` argument other than a single positive
integer. Comma-separated or blank-separated lists, `-t /N`, and `-t +N`
are excluded, as is `unexpand`. The countdown invariant here is for fixed
spacing only. This package neither parses options nor performs I/O.

## 3. Completion laws

The ten laws below are required. The eight `pub theorem` results are
propositions. `expand_stops` and `expand_on_stop_divides` are `pub fn`
declarations because their results carry an `Algorithm.Numeric.Gcd.Divides`
witness in `Type`, as do `gcd_divides_left` and `gcd_divides_right`.
A function returning that witness is still a Completion obligation. The
catalog must supply a total checked term, not a postulate or a new
trusted identity.

The following helpers are private. `is_expand_sp` requires equality to the
named SP. `sp_or_not_tab` permits that same equality or a proof that the
byte is not HT. The projections give a step's two fields.
`expand_join_steps` feeds both chunks in order, carrying the first state
into the second call, then joins their emissions and keeps the final state.

```ken
fn converts (initial : Bool) (leading : Bool) : Bool =
  bool_or (bool_not initial) leading

fn is_expand_sp (b : UInt8) : Omega = Equal UInt8 b expand_sp

fn sp_or_not_tab (b : UInt8) : Omega =
  ‖ Or (Equal UInt8 b expand_sp) (IsTrue (bool_not (is_tab b))) ‖

fn emissions (step : ExpandStep) : List UInt8 =
  match step {
    MkExpandStep emitted s ↦ emitted
  }

fn next (step : ExpandStep) : ExpandState =
  match step {
    MkExpandStep emitted s ↦ s
  }

fn expand_join_steps (initial : Bool) (tab_size : Nat) (s : ExpandState)
      (a : List UInt8) (b : List UInt8) : ExpandStep =
  match expand_step initial tab_size s a {
    MkExpandStep e1 s1 ↦ match expand_step initial tab_size s1 b {
      MkExpandStep e2 s2 ↦ MkExpandStep (list_append UInt8 e1 e2) s2
    }
  }
```

```ken
pub theorem expand_newline (initial : Bool) (tab_size : Nat) (s : ExpandState) (b : UInt8)
      (newline : IsTrue (is_newline b))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep (expand_byte initial tab_size s b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start)

pub theorem expand_backspace
      (initial : Bool) (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool) (b : UInt8)
      (backspace : IsTrue (is_backspace b))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep (expand_byte initial tab_size (MkExpandState c t l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8))
          (MkExpandState (sub c (Suc Zero)) (back_stop (last_offset tab_size) c t) False))

pub theorem expand_other
      (initial : Bool) (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool) (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_converted : IsTrue (bool_not (bool_and (is_tab b) (converts initial l))))
    : Equal ExpandStep (expand_byte initial tab_size (MkExpandState c t l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8))
          (MkExpandState (Suc c) (forward_one (last_offset tab_size) t)
            (bool_and l (is_blank b))))

pub fn expand_stops
      (initial : Bool) (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool) (b : UInt8)
      (valid : coherent tab_size (MkExpandState c t l))
      (positive : IsTrue (lt_nat Zero tab_size))
      (tab : IsTrue (is_tab b))
      (converted : IsTrue (converts initial l))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
    : (spaces : list_all UInt8 is_expand_sp
        (emissions (expand_byte initial tab_size (MkExpandState c t l) b))) ×
      (at_least_one : IsTrue (lt_nat Zero
        (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))) ×
      (at_most_n : IsTrue (leq_nat
        (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))) tab_size)) ×
      (on_stop : Divides tab_size
        (add c (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))) ×
      Equal ExpandState (next (expand_byte initial tab_size (MkExpandState c t l) b))
        (MkExpandState
          (add c (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))
          Zero l)

pub theorem expand_no_tab (tab_size : Nat) (s : ExpandState) (xs : List UInt8)
    : list_all UInt8 sp_or_not_tab (emissions (expand_step False tab_size s xs))

pub theorem expand_chunked (initial : Bool) (tab_size : Nat) (s : ExpandState)
      (a : List UInt8) (b : List UInt8)
    : Equal ExpandStep
        (expand_step initial tab_size s (list_append UInt8 a b))
        (expand_join_steps initial tab_size s a b)

pub theorem expand_start_coherent (tab_size : Nat)
    : coherent tab_size expand_start

pub theorem expand_preserves_coherence
      (initial : Bool) (tab_size : Nat) (s : ExpandState) (b : UInt8)
      (valid : coherent tab_size s)
    : coherent tab_size (next (expand_byte initial tab_size s b))

pub fn expand_on_stop_divides (tab_size : Nat) (s : ExpandState)
      (valid : coherent tab_size s) (stop : IsTrue (expand_on_stop s))
    : Divides (expand_width tab_size) (expand_column s)

pub theorem expand_divides_on_stop (tab_size : Nat) (s : ExpandState)
      (valid : coherent tab_size s)
      (divides : Divides (expand_width tab_size) (expand_column s))
    : IsTrue (expand_on_stop s)
```

- `expand_newline` lets a client begin each line from the same state.
- `expand_backspace` preserves BS while accounting for its clamped column
  step before later tabs.
- `expand_other` preserves ordinary bytes while fixing their effect on
  subsequent tab stops and leading-tab eligibility.
- `expand_stops` gives the exact space count and next state without
  depending on a gap helper. Two distinct lengths in `[1, N]` differ by
  less than `N`, so both cannot land on a multiple of positive `N` from
  the same column. Together the first four laws determine the byte step
  on coherent states at positive spacing.
- `expand_no_tab` gives clients in non-initial-only mode a per-byte
  guarantee, including at zero spacing: each emission is `expand_sp` or
  is not HT. This is formally weaker than the absence of HT: that
  conclusion needs the unproved fact `is_tab expand_sp = False`.
- `expand_chunked` compares the full step, from any starting state. The
  equality of returned states, not just emissions, lets a client apply
  the law again when further chunks arrive.
- `expand_start_coherent` and `expand_preserves_coherence` justify carrying
  a state across bytes and chunks without rechecking its column or cache.
- `expand_on_stop_divides` and `expand_divides_on_stop` connect the Boolean
  stop test to column divisibility for coherent states. [§81](81-tab-unexpansion.md)
  uses this bridge in proofs, never to decide a byte transition. Unlike
  `expand_stops`, both directions also apply at `tab_size = Zero`:
  `expand_width Zero = Suc Zero`; the coherent cache is always zero,
  and one divides every column.

To establish these obligations, the countdown stays in `[0, m]` by
induction on the column. On that interval `back_one m (forward_one m t)`
returns `t`: for `t = Zero`, the forward update gives `m` and wraps back;
for `t = Suc u`, it gives `u < m` and increments back. This proves the
positive-column BS case, while at zero the coherent state keeps its
zero cache. For an ordinary advance, preservation is the successor case
of `countdown`. For a converted HT, taking `k = tab_gap m t` successive
forward updates reaches `Zero`: from positive `t` they count down by one
per step, and from zero the first update yields `m` with `m` steps left.
Iteration agrees with `countdown m (add c k)` by induction on `k`. Thus
the tab arm sets the correct cache, and LF uses the coherent start.

Induction on the column identifies `tab_gap m (countdown m c)`
with the column-based gap `stop_gap (Suc m) c`: the gap starts at `Suc m`,
decreases by one until it is one, and then resets to `Suc m`. This leaves
the existing `GapSpec` and `gap_spec` derivation of gap bounds and
column divisibility available for `expand_stops`, without evaluating
`stop_gap` in a byte transition. For the bridge, `countdown m c` is zero
at zero and after each whole period of `Suc m` advances. At a nonzero
offset within a period, it is the remaining distance to the end of that
period, which is positive. Thus a coherent zero cache gives a witness
that the column is a whole number of effective widths, and a column
with such a witness has a zero cache.

The extra premises of `expand_newline`, `expand_backspace`, and
`expand_stops` make branch disjointness explicit: LF, BS, and HT are
three distinct bytes. They do not change which inputs take each branch.

Erasure for coherent inputs follows from the per-byte segments in
`expand_step` and the byte laws. The first three laws leave every byte
other than a converted HT in its own singleton segment. A converted HT
gives a segment of SPs by `expand_stops` for positive spacing and rule 2
for zero spacing. Replace
exactly the segments of converted HTs with their input HTs and concatenate:
the input is recovered, including each original SP. This does not claim
that the flattened output alone distinguishes inserted from original SPs,
and there is no separate `expand_erase` law.

## 4. Reuse and trust

Use `list_append` and `list_all` from `Data.Collections.Derived`, `Or`,
`Inl`, and `Inr` from `Core.Logic.Or`, `length` from `Data.Collections.List`,
`add` from `Data.Numeric.Nat.Arithmetic`, and `sub` and `lt_nat` from
`Data.Numeric.Nat.Order`. Reuse `IsTrue`,
`leq_nat`, `bool_or`, `bool_not`, and `bool_and` from
`Core.Classes.LawfulClasses`. The catalog package depends on the §79
`is_blank` provider as well as §77 `is_newline`. No change to a primitive,
the kernel, the surface language, the host, or `trusted_base()` is needed.

## 5. Future conformance seed scope

At width four, with `.` denoting SP, the framed input `a` BS `b` HT `c`
produces `a` BS `b...c` both in one feed and split after `b`. At the split
its column is one and its cache is three. For the refused twin, reset
both column and cache to zero, keeping the leading flag. The HT then
gives four spaces instead of three. The CR row is `ab` CR `c` HT `d`
producing `ab` CR `c....d`; the refused CR-reset twin copies CR but
resets both column and cache there, producing `ab` CR `c...d`. Under `-i`,
the row HT `a` HT `b` produces `....a` HT `b`. These are future seed
requirements, not execution results or proof claims.
