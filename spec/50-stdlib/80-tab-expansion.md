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
pub data ExpandState = MkExpandState Nat Bool
export MkExpandState
pub const expand_start : ExpandState = MkExpandState Zero True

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

`MkExpandState column leading` carries the true column and a flag, but
no input or output bytes. From `expand_start`, `leading` is true exactly
when all input bytes since the last LF (or the start of input) are SP or
HT. Maintain the flag in both modes. `MkExpandStep emitted state` holds
this call's emissions in order and the state to carry to the next call.

For `expand_byte initial tab_size (MkExpandState c l) b`, let `n` be one
if `tab_size` is `Zero`, and `tab_size` otherwise. A tab is eligible for
conversion when `converts initial l` is true, meaning either `initial`
is false or `l` is true. Apply the first matching rule:

1. **LF:** Emit `[b]` and return `expand_start`.
2. **Eligible HT:** Emit `k` SPs, where `k` is the unique natural number
   satisfying `1 ≤ k ≤ n` and `n` divides `c + k`. Return
   `MkExpandState (add c k) l`. This advances to the strictly next stop,
   so a tab already at a stop emits `n` spaces, not zero.
3. **BS:** Emit `[b]` and return `MkExpandState (sub c (Suc Zero)) False`.
   `sub` truncates at zero. BS neither deletes output nor reopens the
   leading-blank prefix.
4. **Otherwise:** Emit `[b]` and return
   `MkExpandState (Suc c) (bool_and l (is_blank b))`. This includes a
   copied HT under `-i`, CR, FF, VT, NUL, and bytes above 127. In
   particular, CR advances by one and does not reset the column.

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
chunk. An empty chunk emits nothing and leaves the state unchanged.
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
are excluded, as is `unexpand`. A later contract could support list stops
by generalizing the choice of `k` in rule 2 without changing `ExpandState`:
the choice of the next stop can depend on the true column alone. This
package neither parses options nor performs I/O.

## 3. Completion laws

The six laws below are required. The five `pub theorem` results are
propositions. `expand_stops` is a `pub fn` because the result carries an
`Algorithm.Numeric.Gcd.Divides` witness in `Type`, as do
`gcd_divides_left` and `gcd_divides_right`. A function returning that
witness is still a Completion obligation. The catalog must supply a
total checked term, not a postulate or a new trusted identity.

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

pub theorem expand_backspace (initial : Bool) (tab_size : Nat) (c : Nat) (l : Bool) (b : UInt8)
      (backspace : IsTrue (is_backspace b))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep (expand_byte initial tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (sub c (Suc Zero)) False))

pub theorem expand_other (initial : Bool) (tab_size : Nat) (c : Nat) (l : Bool) (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_converted : IsTrue (bool_not (bool_and (is_tab b) (converts initial l))))
    : Equal ExpandStep (expand_byte initial tab_size (MkExpandState c l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) (MkExpandState (Suc c) (bool_and l (is_blank b))))

pub fn expand_stops (initial : Bool) (tab_size : Nat) (c : Nat) (l : Bool) (b : UInt8)
      (positive : IsTrue (lt_nat Zero tab_size))
      (tab : IsTrue (is_tab b))
      (converted : IsTrue (converts initial l))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
    : (spaces : list_all UInt8 is_expand_sp
        (emissions (expand_byte initial tab_size (MkExpandState c l) b))) ×
      (at_least_one : IsTrue (lt_nat Zero
        (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b))))) ×
      (at_most_n : IsTrue (leq_nat
        (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b))) tab_size)) ×
      (on_stop : Divides tab_size
        (add c (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b))))) ×
      Equal ExpandState (next (expand_byte initial tab_size (MkExpandState c l) b))
        (MkExpandState
          (add c (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c l) b)))) l)

pub theorem expand_no_tab (tab_size : Nat) (s : ExpandState) (xs : List UInt8)
    : list_all UInt8 sp_or_not_tab (emissions (expand_step False tab_size s xs))

pub theorem expand_chunked (initial : Bool) (tab_size : Nat) (s : ExpandState)
      (a : List UInt8) (b : List UInt8)
    : Equal ExpandStep
        (expand_step initial tab_size s (list_append UInt8 a b))
        (expand_join_steps initial tab_size s a b)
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
  at positive spacing.
- `expand_no_tab` gives clients in non-initial-only mode a per-byte
  guarantee, including at zero spacing: each emission is `expand_sp` or
  is not HT. This is formally weaker than the absence of HT: that
  conclusion needs the unproved fact `is_tab expand_sp = False`.
- `expand_chunked` compares the full step, from any starting state. The
  equality of returned states, not just emissions, lets a client apply
  the law again when further chunks arrive.

The extra premises of `expand_newline`, `expand_backspace`, and
`expand_stops` make branch disjointness explicit: LF, BS, and HT are
three distinct bytes. They do not change which inputs take each branch.

Erasure follows from the per-byte segments in `expand_step` and the byte
laws. The first three laws leave every byte other than a converted HT in
its own singleton segment. A converted HT gives a segment of SPs by
`expand_stops` for positive spacing and rule 2 for zero spacing. Replace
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
its column is one. Reset only the column there for the refused twin:
the HT then gives four spaces instead of three. The CR row is `ab` CR
`c` HT `d` producing `ab` CR `c....d`; the refused CR-reset twin copies
CR but resets the column there, producing `ab` CR `c...d`. Under `-i`,
the row HT `a` HT `b` produces `....a` HT `b`. These are future seed
requirements, not execution results or proof claims.
