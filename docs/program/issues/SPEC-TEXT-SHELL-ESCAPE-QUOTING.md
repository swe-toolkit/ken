---
id: SPEC-TEXT-SHELL-ESCAPE-QUOTING
title: "ls and sha256sum each hand-write GNU's shell-escape quoting of file names in diagnostics, and both copies choose double quotes too often, print a lone brace bare, and add an extra '' after a control run. Contract the C-locale shell-escape quoting as one checked package both tools can call"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle; 2026-12-06: every package driven by a client. Adversary evt_24bzznjqcxzgk measured three divergences from GNU 9.7 in examples/sha256sum (357190022) and examples/ls; Steward re-measured them 2026-12-19. Spec lane runway after SPEC-TEXT-DIAGNOSTIC-OPERAND-QUOTING. Steward-framed 2026-12-19."
---

# Shell-escape operand quoting

## Objective

Contract GNU's `shell-escape` quoting of an operand in the C locale as a
total function from the operand's bytes to the bytes printed in a
diagnostic, with a `Completion laws` list, in one checked package. The
clients are `examples/sha256sum` and `examples/ls` (`ls: cannot access
NAME`). Each now carries its own copy of the rule
(`examples/sha256sum/sha256sum.ken.md` `quoted` and `is_shell_special`;
`examples/ls/ls.ken.md` `is_shell_special`), and both copies are wrong on
the rows below. Moving the two tools onto the package is the Ergo depth
turn that follows; it is not in this WP.

Locale quoting (`'it\'s'`, used by `mkdir` and `env`) is
`Data.Text.OperandQuote` and is a different function. Do not extend it.

## Fixed inputs (main `357190022`, GNU coreutils 9.7, `LC_ALL=C`)

Measured as `sha256sum -- NAME` in a directory where NAME does not exist;
the quoted text is what appears between `sha256sum: ` and `: No such`.

- **Bare or quoted.** The empty name is `''`. A name with no byte that
  needs quoting prints bare. In the middle of a name these printable bytes
  need quoting: ``! " $ & ( ) * : ; < = > ? [ \ ^ ` |``, plus space and
  `'`. These stay bare: ``# % + , - . / @ ] _ { } ~``, digits and letters.
  `#` and `~` need quoting only as the first byte (`'#a'`, `a#`, `'~a'`,
  `a~`). `{` and `}` need quoting only as the whole name (`'{'`, `'}'`,
  `a{`, `{}`).
- **Double quotes.** A name holding `'` prints in double quotes only when
  every other byte is in this set: ``% + , - . / : @ ] _``, space, digits
  and letters. So `"it's"`, `"a' b"`, `"a'@b"`, `"a':b"`.
- **Single quotes otherwise.** Each `'` is written `'\''`: `'a'\''(b'`,
  `'a'\''#b'`, `'a'\''"b'`, `'a'\''$b'`.
- **Control and high bytes.** A run of them closes the single quotes, is
  written `$'...'` with C escapes (`\t`) or three octal digits (`\001`,
  `\200`), and single quotes reopen after it: `'a'$'\t''b'`.
  A `'` directly after a run closes the run and writes `\'`:
  `''$'\001\002'\''b'`, and `'a'\'''$'\200'` for `a'` then 0x80.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

- The package and its spec chapter. The Architect rules the home and
  names at AC-0; `Data.Text`, beside `OperandQuote`, is the default.
- A build-side test for facts that are not laws, with its read-set rows
  in its own `scripts/ci-read-sets.d/<test-stem>.tsv` fragment, not in
  the shared `scripts/ci-read-sets.tsv`.
- Do not change `examples/`, `Data.Text.OperandQuote`, or
  `Data.Text.Visible`.

## Acceptance

- **AC-0 (Architect).** Rules the home, prefix and law list.
- **AC-1.** The chapter states the function and every law by public
  type, and the package proves the laws. CV and Architect review, then a
  Decision.
- **AC-2.** A seed with every measured row above, by value. These rows
  must hold: `a'(b` gives `'a'\''(b'` (the two clients give `"a'(b"`);
  `{` gives `'{'` (the clients print it bare); `\x01\x02'b` gives
  `''$'\001\002'\''b'` (the clients give `''$'\001\002'''\''b'`); `it's`
  gives `"it's"` (locale quoting gives `'it\'s'`).

## Stop

Hand back if a law needs a new primitive, a kernel change or a new class,
or if the Architect rules that the function belongs inside an existing
package whose contract would change.

Checks: 7 fired: re-ran the Adversary's three counterexamples on GNU 9.7
here; all three reproduce. Then swept every printable byte in the middle
of `aXb` and `a'Xb`, which gave the bare, quoted and double-quote sets
above; `:` is quoted but double-quote safe, and `=` is quoted. 3 fired:
grepped `examples/` for `is_shell_special` and the double-quote prose;
only `ls` and `sha256sum` hit. `env` (7fbc10dd0) uses locale quoting, not
this style. 8 fired: each AC-2 row separates the package from both
current copies, and `it's` separates shell-escape from locale quoting.
