# Shell-escape operand quoting

## 1. Diagnostic boundary

Shell-escape quoting renders an operand as bytes for a diagnostic. The
intended clients are the `ls` and `sha256sum` diagnostics. This style is
distinct from the locale quoting of [Operand quoting](86-operand-quoting.md):
an operand such as `it's` uses double quotes here. Quoting does not decode
the operand as text or depend on the process locale. This chapter specifies
the C-locale rendering, not a shell parser or an interface for running
commands.

```ken
pub fn shell_escape_bytes (b : Bytes) : Bytes
pub fn shell_escape_list (xs : List UInt8) : List UInt8
pub fn shell_escape_needs_quote (xs : List UInt8) : Bool
pub fn shell_escape_double (xs : List UInt8) : Bool
pub fn shell_escape_body (dollar : Bool) (xs : List UInt8) : List UInt8
pub fn shell_escape_control (b : UInt8) : Bool
```

The `Bytes` adapter uses `bytes_to_list` on input and `list_to_bytes` on
output. The client supplies the diagnostic prefix, punctuation, and error
text. The adapter and list operation are total, including on sequences that
cannot occur in an operating-system argument. For `printf` operands, use
[the separate `%q` operation below](#6-printf-operand-quoting).

## 2. Whole-operand choice

A printable byte is one in the inclusive ASCII interval `0x20`–`0x7E`.
`shell_escape_control` is the complement of that test. The two guards
inspect the whole list:

- `shell_escape_needs_quote` holds for an empty operand, any occurrence of
  an always-quote byte, a leading `#` or `~`, or a lone `{` or `}`. The
  always-quote bytes are all nonprintable bytes, space, apostrophe, and
  ``! " $ & ( ) * : ; < = > ? [ \ ^ ` |``.
- `shell_escape_double` holds when the operand contains an apostrophe and
  every byte is an ASCII letter, an ASCII digit, a space, an apostrophe,
  or one of `% + , - . / : @ ] _`, except that the first byte may also be
  `#` or `~`. A later `#` or `~` prevents double quoting even if the first
  byte is one of those markers. In particular, `:` prevents bare rendering
  but does not prevent double quotes.

The list renderer uses the first applicable case:

1. **Bare.** If `shell_escape_needs_quote` is false, return the operand
   unchanged.
2. **Double-quoted.** Otherwise, if `shell_escape_double` is true, surround
   the original bytes with ASCII double quotes. Copy the interior without
   substitution.
3. **Single-quoted with escapes.** Otherwise, emit an ASCII apostrophe and
   call the body in ordinary single-quote state. This includes the empty
   operand, which renders as two apostrophes. An apostrophe that would be
   copied under double quotes instead needs escaping if a byte such as `(`
   occurs anywhere in the operand.

## 3. Single-quoted form and nonprintable runs

`shell_escape_body dollar xs` assumes that a quote is already open. `False`
means an ordinary single quote is open; `True` means a `$'…'` run is open.
An empty body closes the open quote with one apostrophe in either state.
While inside ordinary single quotes, copy printable bytes other than
apostrophes. For an apostrophe, close those quotes, emit backslash followed
by apostrophe, and open single quotes again. If the operand ends in
ordinary single quotes, close them, even when the last reopening left an
empty segment.

A maximal consecutive run of nonprintable bytes instead renders in one
`$'…'` segment, immediately after closing ordinary single quotes. In this
segment use `Data.Text.OperandQuote.quote_operand_byte` for each byte. The
result is a backslash followed by the corresponding letter in `abtnvfr`
for codes `0x07` through `0x0D`, in order. Every other nonprintable byte is
a backslash followed by exactly three octal digits, most significant first
and including leading zeroes. High bytes are handled one at a time, not as
Unicode characters. Close the run with an apostrophe, then:

- At the end of the operand, stop, without reopening ordinary quotes.
- If the next byte is an apostrophe, emit backslash followed by apostrophe,
  consume that input byte, and then open ordinary single quotes. Do not open
  an empty quoted segment before emitting this escaped apostrophe.
- Otherwise, open ordinary single quotes and continue with the next byte.

For example, the following outputs are literal byte spellings; each `\` is
an output backslash and not markup.

```text
operand octets      output
61 27 28 62        'a'\''(b'
7b                 '{'
61 09 62           'a'$'\t''b'
01 02 27 62        ''$'\001\002'\''b'
61 27 80           'a'\'''$'\200'
69 74 27 73        "it's"
```

The adjacent apostrophes in `61 09 62` close the run and open the ordinary
suffix. They are not interchangeable with the apostrophes at the boundary in
`01 02 27 62`: there, the escaped apostrophe comes immediately after the end
of the run and before the ordinary suffix opens.

## 4. Embedded NUL

A NUL byte is nonprintable, so it uses the same run rule and spells as
`\000`. The single byte `00` renders as `''$'\000'`; the bytes `00 31`
render as `''$'\000''1'`. Use exactly three digits even when the next input
byte is a digit. This is Ken's total extension, not a measured GNU behavior:
NUL cannot occur inside an argv operand or an operating-system path name.

## 5. Completion laws

`Equal Bytes` and `Equal (List UInt8)` state equality of the output values.
Use `IsTrue`, `bool_and` and `bool_not` from `Core.Classes.LawfulClasses`,
`list_append` from `Data.Collections.Derived`, and `quote_operand_byte`
from `Data.Text.OperandQuote`. In the types below, the package's private
notation is:

- `singleton b` is the one-element byte list.
- `tick_byte` is byte 39, `double_byte` is byte 34, and `tick_code` is the
  integer 39.
- `tick_escape` is `[39, 92, 39, 39]` and `dollar_open` is `[39, 36, 39]`.
- `in_interval lo hi n` is `bool_and (leq_int lo n) (leq_int n hi)`;
  `printable_low` and `printable_high` are the integers 32 and 126.

```ken
pub theorem shell_escape_bytes_list
      (b : Bytes)
    : Equal Bytes (shell_escape_bytes b) (list_to_bytes (shell_escape_list (bytes_to_list b)))
```

The adapter keeps a `Bytes` operand on the same rendering contract as the
list interface.

```ken
pub theorem shell_escape_bare
      (xs : List UInt8) (bare : IsTrue (bool_not (shell_escape_needs_quote xs)))
    : Equal (List UInt8) (shell_escape_list xs) xs
```

An already safe operand reaches either diagnostic unchanged.

```ken
pub theorem shell_escape_double_quoted
      (xs : List UInt8)
      (needs : IsTrue (shell_escape_needs_quote xs))
      (double : IsTrue (shell_escape_double xs))
    : Equal
        (List UInt8)
        (shell_escape_list xs)
        (Cons UInt8 double_byte (list_append UInt8 xs (singleton double_byte)))
```

An eligible apostrophe-bearing operand gets only the double-quote wrapper.

```ken
pub theorem shell_escape_single_quoted
      (xs : List UInt8)
      (needs : IsTrue (shell_escape_needs_quote xs))
      (no_double : IsTrue (bool_not (shell_escape_double xs)))
    : Equal
        (List UInt8)
        (shell_escape_list xs)
        (Cons UInt8 tick_byte (shell_escape_body False xs))
```

An operand rejected by the double-quote guard enters ordinary single
quoting.

```ken
pub theorem shell_escape_body_nil
      (dollar : Bool)
    : Equal (List UInt8) (shell_escape_body dollar (Nil UInt8)) (singleton tick_byte)
```

The diagnostic ends with a closed quote even for an empty body or a run
at the end.

```ken
pub theorem shell_escape_body_tick
      (dollar : Bool) (rest : List UInt8)
    : Equal
        (List UInt8)
        (shell_escape_body dollar (Cons UInt8 tick_byte rest))
        (list_append UInt8 tick_escape (shell_escape_body False rest))
```

An apostrophe gets the same escaped spelling in either state.

```ken
pub theorem shell_escape_body_plain
      (b : UInt8)
      (rest : List UInt8)
      (fits : IsTrue (bool_not (shell_escape_control b)))
      (not_tick : IsTrue (bool_not (eq_int (uint8_to_int b) tick_code)))
    : Equal
        (List UInt8)
        (shell_escape_body False (Cons UInt8 b rest))
        (Cons UInt8 b (shell_escape_body False rest))
```

Ordinary printable bytes keep their spelling inside single quotes.

```ken
pub theorem shell_escape_body_reopen
      (b : UInt8)
      (rest : List UInt8)
      (fits : IsTrue (bool_not (shell_escape_control b)))
      (not_tick : IsTrue (bool_not (eq_int (uint8_to_int b) tick_code)))
    : Equal
        (List UInt8)
        (shell_escape_body True (Cons UInt8 b rest))
        (Cons UInt8 tick_byte
        (Cons UInt8 tick_byte
        (Cons UInt8 b
        (shell_escape_body False rest))))
```

A printable byte following a run closes the run and reopens ordinary
single quotes.

```ken
pub theorem shell_escape_body_enter
      (b : UInt8) (rest : List UInt8) (control : IsTrue (shell_escape_control b))
    : Equal
        (List UInt8)
        (shell_escape_body False (Cons UInt8 b rest))
        (list_append
          UInt8
          dollar_open
          (list_append UInt8 (quote_operand_byte b) (shell_escape_body True rest)))
```

The first nonprintable byte opens a run with the imported byte spelling.

```ken
pub theorem shell_escape_body_run
      (b : UInt8) (rest : List UInt8) (control : IsTrue (shell_escape_control b))
    : Equal
        (List UInt8)
        (shell_escape_body True (Cons UInt8 b rest))
        (list_append UInt8 (quote_operand_byte b) (shell_escape_body True rest))
```

The next nonprintable byte in the same run needs no second opening.

```ken
pub theorem shell_escape_control_def
      (b : UInt8)
    : Equal Bool
        (shell_escape_control b)
        (bool_not (in_interval printable_low printable_high (uint8_to_int b)))
```

The control test gives both diagnostics the same exact ASCII boundary.

The package is complete when all eleven named laws have checked proofs
without new trust. The guard tables and concrete output vectors are checked
by value, including positional distinctions within the printable range.
A printable-output check over tested inputs is not an additional theorem.

## 6. Printf operand quoting

[`printf`'s `%q`](97-printf-format.md) uses the C-locale operand spelling
from the same package, `Data.Text.ShellEscape`:

```ken
pub fn shell_escape_operand_bytes (b : Bytes) : Bytes
pub fn shell_escape_operand_needs_quote (xs : List UInt8) : Bool
```

The operand guard uses §2's needs-quote rule with one change: `:` is not an
always-quote byte. It still quotes empty operands, leading `#` or `~`, lone
braces, and operands containing any other always-quote byte. If the guard
is false, return the original `Bytes` unchanged. If true, use
`shell_escape_list` on the operand's byte list and convert the result back
to `Bytes`. Colons stay eligible for double quotes; the rendering modes and
nonprintable runs are unchanged, including the Ken extension for NUL (§4).

For example, `%q` renders `a:b` as `a:b`, `it's:x` as `"it's:x"`, and
`a:b c` as `'a:b c'`. The diagnostic function `shell_escape_bytes` still
renders `a:b` as `'a:b'`.

### Completion laws for `%q`

```ken
pub proof bare for shell_escape_operand_bytes
      (b : Bytes) (bare : IsTrue (bool_not (shell_escape_operand_needs_quote (bytes_to_list b))))
    : Equal Bytes (shell_escape_operand_bytes b) b
```

`bare` lets the client retain the original bytes when no quoting trigger
is present.

```ken
pub proof quoted for shell_escape_operand_bytes
      (b : Bytes) (needs : IsTrue (shell_escape_operand_needs_quote (bytes_to_list b)))
    : Equal Bytes (shell_escape_operand_bytes b) (list_to_bytes (shell_escape_list (bytes_to_list b)))
```

`quoted` lets the client use the existing list rendering contract when a
trigger is present. Both laws must check without new trust; the eleven
diagnostic laws in §5 still apply unchanged.

## 7. Diagnostic names that are always quoted

Use `shell_escape_always_bytes` for a message that quotes every name;
`shell_escape_bytes` quotes a name only when §2's guard requires it.
For example, `file` renders as `'file'` with the always-quoted operation
and remains `file` with `shell_escape_bytes`.

```ken
pub fn shell_escape_always_bytes (b : Bytes) : Bytes
```

The operation skips the bare case of §2. If `shell_escape_double` holds
for the input bytes, surround them with ASCII double quotes and copy the
interior unchanged. Otherwise emit an ASCII apostrophe and run
`shell_escape_body` in ordinary single-quote state (`False`). The escape
and run rules of §§3–4 are unchanged, including the extension for NUL.

### Completion laws for always-quoted names

The law types use the private notation from §5.

```ken
pub proof double_quoted for shell_escape_always_bytes
      (b : Bytes) (double : IsTrue (shell_escape_double (bytes_to_list b)))
    : Equal Bytes
        (shell_escape_always_bytes b)
        (list_to_bytes
          (Cons UInt8 double_byte
            (list_append UInt8 (bytes_to_list b) (singleton double_byte))))
```

`double_quoted` gives the byte-preserving wrapper when double quoting is
eligible.

```ken
pub proof single_quoted for shell_escape_always_bytes
      (b : Bytes) (no_double : IsTrue (bool_not (shell_escape_double (bytes_to_list b))))
    : Equal Bytes
        (shell_escape_always_bytes b)
        (list_to_bytes (Cons UInt8 tick_byte (shell_escape_body False (bytes_to_list b))))
```

`single_quoted` gives the shared escaping rules otherwise, even for a
name that `shell_escape_bytes` would leave bare.

```ken
pub proof agrees for shell_escape_always_bytes
      (b : Bytes) (needs : IsTrue (shell_escape_needs_quote (bytes_to_list b)))
    : Equal Bytes (shell_escape_always_bytes b) (shell_escape_bytes b)
```

`agrees` lets a client reuse the diagnostic spelling when the name already
requires quoting. All three laws must check without new trust, in addition
to the unchanged laws of §§5–6.
