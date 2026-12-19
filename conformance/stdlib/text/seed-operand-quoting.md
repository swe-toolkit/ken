# Data.Text.OperandQuote conformance seed

Spec: `spec/50-stdlib/86-operand-quoting.md`.
Frame: `SPEC-TEXT-DIAGNOSTIC-OPERAND-QUOTING`, AC-2.
Author candidate: `40b64f2261f0673c258b4bad9f2293830db8b4c5`.

This is a structured black-box seed, not an executed conformance run. Each
bracketed hexadecimal list denotes the exact ordered octets of a `List UInt8`;
it is not Unicode text. The `Bytes` case uses `list_to_bytes` explicitly. The
only client is `examples/mkdir`; these cases test library outputs, not
client diagnostics or shell-escape quoting.

## stdlib/text/operand-quoting/empty-body-and-wrapper

- spec: §1 and §3 (`quote_operand_wrapped`, `quote_operand_body_nil`).
- promise class: normative compatibility vector.
- given: the empty `List UInt8`.
- expect:
  - `quote_operand_body []` → `[]`.
  - `quote_operand_list []` → `[0x27, 0x27]`.
- measured: the frame reports that the empty operand is quoted as `''`.
- claimed: the empty body has no terminator, and the list-level result adds
  exactly one apostrophe at each end.
- gap: this empty case does not prove wrapping for every input list.
- why: the empty operand distinguishes an empty body from an empty quoted
  operand.

## stdlib/text/operand-quoting/apostrophe-and-backslash

- spec: §1–3 (`quote_operand_tick`, `quote_operand_backslash`, and
  `quote_operand_wrapped`).
- promise class: normative compatibility vector.
- given: each single byte and the four-byte ASCII input `it's` below.
- expect:
  - `quote_operand_byte 0x27` → `[0x5c, 0x27]`.
  - `quote_operand_list [0x27]` → `[0x27, 0x5c, 0x27, 0x27]`.
  - `quote_operand_byte 0x5c` → `[0x5c, 0x5c]`.
  - `quote_operand_list [0x5c]` → `[0x27, 0x5c, 0x5c, 0x27]`.
  - `quote_operand_list [0x69, 0x74, 0x27, 0x73]` →
    `[0x27, 0x69, 0x74, 0x5c, 0x27, 0x73, 0x27]`, displayed as `'it\'s'`.
- measured: the frame reports the apostrophe and backslash byte spellings;
  AC-2 requires the `it's` result.
- claimed: an input apostrophe or backslash is escaped inside the enclosing
  apostrophes; the client does not use shell-escape quoting.
- gap: these values do not classify every possible byte sequence.
- why: the `it's` result differs from shell-escape output, which is `"it's"`.

## stdlib/text/operand-quoting/named-control-bytes

- spec: §2–3 (`quote_operand_named`).
- promise class: normative compatibility vector.
- given: each of the seven named control bytes below.
- expect: each byte spelling and its wrapped one-byte operand are:
  - `0x07` → `[0x5c, 0x61]`; list result `[0x27, 0x5c, 0x61, 0x27]`.
  - `0x08` → `[0x5c, 0x62]`; list result `[0x27, 0x5c, 0x62, 0x27]`.
  - `0x09` → `[0x5c, 0x74]`; list result `[0x27, 0x5c, 0x74, 0x27]`.
  - `0x0a` → `[0x5c, 0x6e]`; list result `[0x27, 0x5c, 0x6e, 0x27]`.
  - `0x0b` → `[0x5c, 0x76]`; list result `[0x27, 0x5c, 0x76, 0x27]`.
  - `0x0c` → `[0x5c, 0x66]`; list result `[0x27, 0x5c, 0x66, 0x27]`.
  - `0x0d` → `[0x5c, 0x72]`; list result `[0x27, 0x5c, 0x72, 0x27]`.
- measured: these are the frame's BEL, BS, TAB, LF, VT, FF and CR rows.
- claimed: the seven control bytes use the specified short escapes, in the
  specified order.
- gap: these cases do not cover the other control-byte values.
- why: direct byte outputs expose each named mapping; wrapping is checked in
  the same cases.

## stdlib/text/operand-quoting/octal-byte-spellings

- spec: §2–3 (`quote_operand_octal`).
- promise class: normative compatibility vector.
- given: byte `0x01`, byte `0x7f`, NUL `0x00`, and first high byte `0x80`.
- expect:
  - `quote_operand_list [0x01]` →
    `[0x27, 0x5c, 0x30, 0x30, 0x31, 0x27]` (`'\001'`).
  - `quote_operand_list [0x7f]` →
    `[0x27, 0x5c, 0x31, 0x37, 0x37, 0x27]` (`'\177'`).
  - `quote_operand_list [0x00]` →
    `[0x27, 0x5c, 0x30, 0x30, 0x30, 0x27]` (`'\000'`).
  - `quote_operand_list [0x80]` →
    `[0x27, 0x5c, 0x32, 0x30, 0x30, 0x27]` (`'\200'`).
- measured: the frame gives `0x01` as `\001`, DEL as `\177`, and high
  bytes as octal. NUL is the explicit §2 example; `0x80` is the first high
  byte, derived from that rule.
- claimed: every remaining-byte spelling has exactly three octal digits,
  including leading zeros.
- gap: these finite examples do not establish the spelling for all byte
  values; §4's 256-byte census is separate.
- why: `0x01` and NUL distinguish three-digit octal from a shortened escape.

## stdlib/text/operand-quoting/plain-printables-and-trigraph

- spec: §1–3 (`quote_operand_plain`, `quote_operand_body_cons`).
- promise class: normative compatibility vector.
- given: the bytes for space, double quote, dollar, question mark, and `??(`.
- expect:
  - `quote_operand_list [0x20, 0x22, 0x24, 0x3f]` →
    `[0x27, 0x20, 0x22, 0x24, 0x3f, 0x27]`.
  - For `xs = [0x3f, 0x3f, 0x28]`,
    `quote_operand_body xs` → `[0x3f, 0x3f, 0x28]` and
    `quote_operand_list xs` → `[0x27, 0x3f, 0x3f, 0x28, 0x27]`.
- measured: the frame names space, double quote, dollar, question mark, and
  the three-byte `??(` sequence as unchanged printable output.
- claimed: these printable bytes pass through unchanged, including adjacent
  bytes that could otherwise be treated as a context-sensitive sequence.
- gap: the examples do not enumerate every printable ASCII byte.
- why: the exact `??(` result distinguishes the byte-local mapping from a
  context-dependent trigraph escape.

## stdlib/text/operand-quoting/utf8-is-quoted-as-bytes

- spec: §1–3 (`quote_operand_octal`).
- promise class: normative compatibility vector.
- given: the UTF-8 byte sequence for `é`, `[0xc3, 0xa9]`.
- expect: `quote_operand_list [0xc3, 0xa9]` →
  `[0x27, 0x5c, 0x33, 0x30, 0x33, 0x5c, 0x32, 0x35, 0x31, 0x27]`,
  displayed as `'\303\251'`.
- measured: the frame and AC-2 identify UTF-8 `é` as the two bytes
  `0xc3 0xa9` and require the displayed octal result.
- claimed: the quoter handles raw bytes without UTF-8 decoding.
- gap: one two-byte sequence does not classify all high-byte inputs.
- why: a UTF-8-aware pass-through would return
  `[0x27, 0xc3, 0xa9, 0x27]`, not the two octal escapes.

## stdlib/text/operand-quoting/bytes-adapter

- spec: §1 and §3 (`quote_operand_bytes_list`).
- promise class: normative compatibility vector.
- given: `b = list_to_bytes [0xc3, 0xa9]`.
- expect: `quote_operand_bytes b` →
  `list_to_bytes [0x27, 0x5c, 0x33, 0x30, 0x33, 0x5c, 0x32, 0x35, 0x31, 0x27]`.
- measured: the adapter's expected value is the byte mapping specified by
  §1 and exercised by the preceding `é` vector; no adapter execution is
  claimed.
- claimed: the `Bytes` adapter preserves the exact list-level quoting.
- gap: one finite byte value does not prove the universal adapter law.
- why: the same high-byte discriminator checks the `Bytes` entry point
  without treating its input as text.

## stdlib/text/operand-quoting/sampled-output-is-printable

- spec: §3 (`quote_operand_printable`).
- promise class: durable invariant.
- given: `[]`, `[0x00]`, `[0x01]`, `[0x07]`, `[0x27]`, `[0x5c]`,
  `[0x7f]`, `[0x80]`, `[0xc3, 0xa9]`, `[0x20, 0x22, 0x24, 0x3f]`, and
  `[0x3f, 0x3f, 0x28]`.
- expect: every octet in each `quote_operand_list` result is in the ASCII
  printable range `0x20`–`0x7e`.
- measured: exact outputs are listed in the preceding vectors; this adds a
  separate expected predicate, not a runtime measurement.
- claimed: selected quoted outputs contain no raw control or non-ASCII byte.
- gap: this finite set does not prove the universal `quote_operand_printable`
  law.
- why: it checks the range property across plain, named, and octal spellings.

## Coverage boundary

The cases include every named frame input and the AC-2 `it's` and `é`
discriminators, with exact output octets. They provide finite vectors for the
ten Completion-law areas; they do not prove the universal laws. The tested
injectivity census is separate under §4 and is not a Completion law. No
parser, seed runner, catalog test, or CI execution is claimed.

## Clean-room provenance

CV provenance for the assembled candidate rooted at
`40b64f2261f0673c258b4bad9f2293830db8b4c5`:
`no-reference-contact`: no external reference material or reference
implementation (permissive or copyleft) was consulted while preparing or
reviewing this seed. The expected octets were derived from §86 and
first-principles arithmetic. Internal sources were the issue frame (including
its previously recorded GNU 9.7 observations), the conformance README,
`seed-visible-bytes.md` as format precedent, and settled in-space rulings. No
material under `local/refs/` was consulted; the frame's GNU observations were
used only as the assigned input inventory. No GNU source or utility was
consulted or run. No copyleft reference was consulted, so an originality scan
is not applicable. This record covers CV activity only, not other seats'
reference contact.
