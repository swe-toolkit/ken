---
id: SPEC-TEXT-DIAGNOSTIC-OPERAND-QUOTING
title: "Coreutils clients quote file names in their diagnostics the way GNU's quote() does, and each tool writes its own quoting by hand. Contract the C-locale operand quoting as a total byte function with injectivity and printable-output laws"
status: ready
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle across text, filesystem and process; 2026-12-06: every package driven by a client. Spec lane runway after SPEC-DATA-TIME-DURATION-TEXT; client APP-COREUTILS-MKDIR, the filesystem slot of cycle 2. Steward-framed 2026-12-19."
---

# Diagnostic operand quoting

## Objective

Contract the function behind GNU's `quote (name)` in the C locale: a
total function from the bytes of an operand to the bytes printed between
`cannot create directory ` and `:` in a diagnostic, with a `Completion
laws` list. Clients: `examples/mkdir` (APP-COREUTILS-MKDIR), and `ls`,
whose `cannot access NAME` uses the same style. Shell-escape quoting,
used by `sha256sum` (`'a'$'\n''b'`), is a different style and is out of
scope.

## Settled inputs (main `6e91925e3`)

- **Measured GNU 9.7** (`LC_ALL=C`, from `mkdir NAME/q` in an empty
  directory; the quoted text is `NAME/q` as printed):
  - Output is always wrapped in `'`, including the empty name (`''`).
  - `'` prints as `\'` and `\` as `\\`.
  - BEL, BS, TAB, LF, VT, FF and CR print as `\a`, `\b`, `\t`, `\n`, `\v`,
    `\f` and `\r`.
  - Other bytes below 0x20, 0x7f, and every byte from 0x80 print as `\`
    plus three octal digits: `\001`, `\177`, `\303\251` for UTF-8 `é`.
  - Every other printable ASCII byte prints as itself, including space,
    `"`, `$`, `?` and the trigraph `??(`.
- **Neighbours.** `spec/50-stdlib/85-visible-bytes.md` (`cat -v`
  notation) and `Data.Text.Visible` are a different mapping. Do not
  extend them; cite them only where a law is shared.
- **Clients write the prefix.** The program name, message words and
  `strerror` text belong to the client.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `quote_wrapped`: every result begins and ends with `'`.
2. `quote_printable`: every byte of a result lies in 0x20 to 0x7e.
3. `quote_identity_plain`: for a printable byte other than `'` and `\`,
   quoting the one-byte operand gives `'`, that byte, `'`.
4. `quote_injective`: distinct operands quote to distinct results,
   proved through an unquote that inverts quoting.

## Acceptance

- **AC-0 (Architect).** Rules the home (`Data.Text`, beside `Visible`)
  and the final law list.
- **AC-1.** The section states the function and every law by public
  type. The package proves the laws. The CV and the Architect review it,
  with a Decision.
- **AC-2.** A seed with every measured row above, by value. The row for
  `it's` must give `'it\'s'`; shell-escape quoting gives `"it's"`. The
  row for `é` must give `'\303\251'`; a UTF-8-aware quoter passes the
  bytes through.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new
class, or if the Architect rules that the function belongs inside an
existing package whose contract would change.

Checks: 8 fired: the `it's` row separates locale quoting from
shell-escape quoting, and the `é` row separates a C-locale byte quoter
from a UTF-8 pass-through. 3 fired: grepped `spec/`, `catalog/` and
`examples/` for `quotearg`, `shell-escape` and `quote_operand`; no
existing contract or package defines this quoting.
