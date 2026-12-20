# 88 · Signal operand

## 1. Interface

`Capability.Process.Signal` reads one raw operand as a Linux signal
number. Its result is `Some Nat n` for a recognized number in `0..64`,
or `None Nat` for refusal. The parser is total over finite byte lists.
It does not send signals, select a target, parse command options or
produce a diagnostic. A client separately maps the result into its
available operations, such as the cases of `ChildSignal`.

```ken
pub fn parse_signal (operand : List UInt8) : Option Nat
pub const signal_name_table : List (Prod (List UInt8) Nat)
```

## 2. Dispatch and byte classes

The grammar reads ASCII bytes, not Unicode characters. Fold `a`–`z` to
`A`–`Z`, leaving every other byte unchanged. Strip at most one leading
`SIG` after folding. If another `SIG` follows, refuse. After the optional
prefix, dispatch on the remainder:

- A first byte in `0`–`9` selects the decimal reader of §3.
- The prefixes `RTMIN` and `RTMAX` select the real-time reader of §4.
- Any other letter-led remainder must exactly match one table entry.
- Empty and all other remainders are refused.

No space is ignored except at the start of a nonempty real-time offset.
Any operand containing a byte `80`–`ff` (hex) is refused. An embedded
`00` is also refused, including in the middle of a name or after the
last digit. That NUL rule is Ken-defined: an argv operand cannot contain
that byte.

## 3. Decimal operands

A decimal remainder must consist of one or more ASCII digits, with
mathematical value `v` in base ten. Leading zeroes do not change `v`.
Neither a sign nor a radix prefix nor trailing space is accepted.

With `SIG`, return `Some v` only if `v ≤ 64`. Without `SIG`, use these
rules in order:

1. Refuse if `v > 2147483647`.
2. Write `r = v mod 256`, with `0 ≤ r < 256`. If `r ≤ 64`, return `Some r`.
3. Otherwise, if `128 ≤ v ≤ 192`, return `Some (v − 128)`.
4. Otherwise refuse.

The second and third rules reflect the observed bare exit-status
interpretation. `129` and `0129` give 1, but `SIG129` is refused.
`257` gives 1 while `385` is refused: the `128..192` interval is a
condition on `v`, not on its low byte. The upper bound is on the value,
not on the count of written digits. A program need not construct `v` as a
unary natural to test that bound or compute the low byte.

## 4. Real-time operands

`RTMIN` and `RTMAX` have bases 34 and 64 respectively on this Linux
contract. An empty offset gives the base. A nonempty offset is:

```text
C-space* sign? digit+
C-space = HT | LF | VT | FF | CR | SP   (09–0d or 20, hex)
sign    = "+" | "-"
digit   = "0" through "9"
```

Add the magnitude for a missing or plus sign, subtract it for a minus
sign, and accept only results in `34..64`. The digit run must end the
operand. In particular, `RTMIN1`, `RTMIN  +1` and `RTMIN+01` give 35;
`RTMAX-30` gives 34. `RTMIN-0` gives 34, but `RTMIN-1`, `RTMIN ` and
`RTMIN+ 1` are refused. The optional `SIG` prefix does not change this
reader. The bounds are fixed by the contract, not measured anew at a
call site.

## 5. Name table

Each row below is the exact uppercase spelling without `SIG`, paired
with its number. Order is by number, with an alias immediately after
its canonical spelling. The space-separated rows denote separate
entries in `signal_name_table`, not a grammar for multiword operands.

```text
EXIT 0
HUP 1
INT 2
QUIT 3
ILL 4
TRAP 5
ABRT 6
IOT 6
BUS 7
FPE 8
KILL 9
USR1 10
SEGV 11
USR2 12
PIPE 13
ALRM 14
TERM 15
STKFLT 16
CHLD 17
CLD 17
CONT 18
STOP 19
TSTP 20
TTIN 21
TTOU 22
URG 23
XCPU 24
XFSZ 25
VTALRM 26
PROF 27
WINCH 28
IO 29
POLL 29
PWR 30
SYS 31
```

There are no entries for `UNUSED` or `ZERO`. `EXIT` represents number
zero, not an action to perform.

## 6. Completion laws

These signatures use private notation defined by value:

- `num34` and `num64` are the two real-time bases; `num65` is the exclusive
  upper bound on a result. `zero_byte` is ASCII `0`. `sig_prefix`,
  `rt_min_prefix`, and `rt_max_prefix` are the three listed ASCII prefixes.
- `ascii_upper xs` applies the byte fold in §2. On folded input, `lead`
  classifies a `SIG`-led operand (with the remaining bytes), an `RTMIN`-
  or `RTMAX`-led operand (with its offset), a digit-led operand, an
  ordinary letter-led name, or an empty or otherwise led operand.
  `digit_led`, `name_led`, and `other_led` test those last three classes.
- `status_decimal xs` is the bare decimal result of §3, and
  `small_decimal xs` is its `SIG`-prefixed decimal result on the bytes
  *after* the prefix. Non-digit strings are refused by both.
- `prefix_expected ys (lead ys)` gives `None Nat` for a `SIG`-led `ys`,
  the small decimal result for digit-led `ys`, and otherwise the bare
  parse result on `ys`. Here `ys` is already folded. This gives the
  three conclusions of the prefix law on the same remainder: double
  prefixes refuse, decimals use the small reader, and other inputs
  retain the unprefixed result.
- `rt_signal base off` is §4's offset result. `lookup_name` is exact
  lookup in the table: the stored number on a match, `None Nat` on a miss.
- `SignalEntry` abbreviates `Prod (List UInt8) Nat`. `named_proposition`
  for `(name, n)` conjoins `parse_signal name = Some Nat n` and
  `parse_signal (list_append UInt8 sig_prefix name) = Some Nat n`.

### Result bound

Lets a client bound the input to its number-to-effect mapping.

```ken
pub theorem parse_signal_bounded
      (xs : List UInt8) (n : Nat)
    : Equal (Option Nat) (parse_signal xs) (Some Nat n) → IsTrue (lt_nat n num65)
```

### ASCII case

Lets an operand reader retain the user's case without changing the result.

```ken
pub theorem parse_signal_ascii_case
      (xs : List UInt8)
    : Equal (Option Nat) (parse_signal (ascii_upper xs)) (parse_signal xs)
```

### Optional prefix

Lets a client accept one optional prefix without changing which decimal
reader is used or accidentally admitting two prefixes.

```ken
pub theorem parse_signal_sig_prefix
      (xs : List UInt8)
    : Equal
        (Option Nat)
        (parse_signal (list_append UInt8 sig_prefix xs))
        (prefix_expected (ascii_upper xs) (lead (ascii_upper xs)))
```

### Bare decimal

Gives the result for numeric operands, including bare exit statuses.

```ken
pub theorem parse_signal_decimal
      (xs : List UInt8)
    : IsTrue (digit_led (ascii_upper xs))
      → Equal (Option Nat) (parse_signal xs) (status_decimal xs)
```

### Decimal overlap

Lets a client use either spelling for a decimal signal number in `0..64`.

```ken
pub theorem parse_signal_sig_decimal_agrees
      (xs : List UInt8) (n : Nat)
    : Equal (Option Nat) (small_decimal xs) (Some Nat n)
      → And
        (Equal (Option Nat) (parse_signal (list_append UInt8 sig_prefix xs)) (Some Nat n))
        (Equal (Option Nat) (parse_signal xs) (Some Nat n))
```

### Leading zero

Lets a client preserve a zero-padded numeric argument without treating
it as octal or forgetting that a later non-digit still refuses.

```ken
pub theorem parse_signal_leading_zero
      (xs : List UInt8)
    : IsTrue (digit_led (ascii_upper xs))
      → Equal (Option Nat) (parse_signal (Cons UInt8 zero_byte xs)) (parse_signal xs)
```

### Every table row

Lets clients list the recognized names and know that every listed entry
can be read both with and without `SIG`.

```ken
pub theorem parse_signal_name_table : list_all SignalEntry named_proposition signal_name_table
```

### Real-time offsets

Lets clients use an offset relative to either real-time boundary.

```ken
pub theorem parse_signal_rt
      (off : List UInt8)
    : And
        (Equal
          (Option Nat)
          (parse_signal (list_append UInt8 rt_min_prefix off))
          (rt_signal num34 off))
        (Equal
          (Option Nat)
          (parse_signal (list_append UInt8 rt_max_prefix off))
          (rt_signal num64 off))
```

### Exact names

Lets clients reject an unknown ordinary name rather than guess its number.

```ken
pub theorem parse_signal_names_exact
      (xs : List UInt8)
    : IsTrue (name_led (ascii_upper xs))
      → Equal (Option Nat) (parse_signal xs) (lookup_name (ascii_upper xs) signal_name_table)
```

### Other operands

Lets clients reliably diagnose empty or non-alphanumeric-led operands.

```ken
pub theorem parse_signal_refuses_other
      (xs : List UInt8)
    : IsTrue (other_led (ascii_upper xs)) → Equal (Option Nat) (parse_signal xs) (None Nat)
```

## 7. Evidence boundary

The compatibility anchor is GNU coreutils 9.7 `timeout`, C locale,
on the measured x86-64 Linux host. The table and grammar pins are recorded
as values in the [seed](../../conformance/stdlib/process/seed-signal-operand.md).
The machine-range and residue rules constitute the Ken contract; the GNU
checks are finite samples, not a proof over arbitrary operands. The
Completion laws are checked of the Ken parser, not of the GNU executable
or an eventual Ken `timeout` or `kill` client.
