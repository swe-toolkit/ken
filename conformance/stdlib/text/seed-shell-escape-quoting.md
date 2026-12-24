# Data.Text.ShellEscape conformance seed

Spec: `spec/50-stdlib/87-shell-escape-quoting.md`.
Frames: `SPEC-TEXT-SHELL-ESCAPE-QUOTING`, AC-2;
`CAT-TEXT-SHELL-ESCAPE-LEADING-HASH-TILDE`, AC-1;
`SPEC-DATA-TEXT-SHELL-ESCAPE-OPERAND`, AC-3; and
`APP-COREUTILS-SHELL-QUOTE-ADOPTION`, AC-1.
Original chapter and package checkpoint: `2a7edbc156ecdf4fad03b8a2df2e97b37c967517`.

This structured seed specifies library values, not complete diagnostic
lines or client behavior. In the tables, input columns are hexadecimal
byte sequences and `[]` is the empty sequence. Every character in an
output column denotes its ASCII byte, including spaces, quote delimiters
and backslashes. A backslash in an output column is literal, not a second
layer of escaping. The columns are separated by `→`, which is not output.

## stdlib/text/shell-escape-quoting/positional-guards

- spec: §2 and §5 (bare and single-quoted laws).
- promise class: normative compatibility vector.
- given: these inputs to `shell_escape_list`.
- expect: the exact output octets in the right column.

```text
[]       → ''
23 61    → '#a'
61 23    → a#
7e 61    → '~a'
61 7e    → a~
7b       → '{'
7d       → '}'
61 7b    → a{
7b 7d    → {}
```

- measured: GNU coreutils 9.7 under `LC_ALL=C` returned these byte strings
  for the listed operands.
- claimed: the empty operand is quoted, `#` and `~` have a leading-byte
  rule, and braces have a whole-operand rule.
- gap: these rows do not classify all interior bytes.
- why: quoted and bare companions expose a misplaced position test.

## stdlib/text/shell-escape-quoting/printable-sweeps

- spec: §2 and §5 (bare, double-quoted and single-quoted laws).
- promise class: normative compatibility vector.
- given: for every byte `X` in `20`–`7e`, as hexadecimal, test the two
  sequences `[61, X, 62]` and `[61, 27, X, 62]` separately.
- expect: exact values defined by the following two partitions. Each `X`
  in a result is the unchanged input byte; other elements are hex bytes.
  - For `[61, X, 62]` with `X = 27`, output `[22, 61, 27, 62, 22]`.
    For `X` equal to space or one of ``! " $ & ( ) * : ; < = > ? [ \ ^ ` |``,
    output `[27, 61, X, 62, 27]`. Otherwise output `[61, X, 62]`.
  - For `[61, 27, X, 62]`, if `X` is a digit, ASCII letter, space,
    apostrophe, or one of `% + , - . / : @ ] _`, output
    `[22, 61, 27, X, 62, 22]`. Otherwise output
    `[27, 61, 27, 5c, 27, 27, X, 62, 27]`.
- measured: GNU 9.7 returned those values in both 95-code sweeps.
- claimed: the two sets discriminate quote need and double-quote eligibility
  in these positions. In particular `:` needs quoting but allows double
  quoting, `=` needs quoting and excludes double quoting, and an interior
  `#` does not need quotes but excludes double quoting.
- gap: the sweeps are over two positions and one inserted byte at a time,
  not all printable sequences.
- why: the sweeps expose a classifier that conflates the two sets.

## stdlib/text/shell-escape-quoting/apostrophe-mode-choice

- spec: §2–3 and §5 (double-quoted, single-quoted and body-tick laws).
- promise class: normative compatibility vector.
- given: these inputs to `shell_escape_list`.
- expect: the exact output octets below.

```text
69 74 27 73    → "it's"
61 27 20 62    → "a' b"
61 27 40 62    → "a'@b"
61 27 3a 62    → "a':b"
61 27 28 62    → 'a'\''(b'
61 27 23 62    → 'a'\''#b'
61 27 22 62    → 'a'\''"b'
61 27 24 62    → 'a'\''$b'
61 27 62 27 63 → "a'b'c"
27 27          → "''"
```

- measured: GNU 9.7 returned these spellings in the author and AC-0 probes.
- claimed: the choice is made over the whole operand, not at the first
  apostrophe. In double quotes the input apostrophes are copied.
- gap: the absence of nonprintable bytes here leaves the run state untested.
- why: `it's` and `a'(b` distinguish the two respective quoting modes.

## stdlib/text/shell-escape-quoting/leading-hash-tilde

- spec: §2 and §5 (double-quoted and single-quoted laws).
- promise class: normative compatibility vector.
- given: these inputs to `shell_escape_needs_quote`, `shell_escape_double`
  and `shell_escape_list`.
- expect: needs-quote is true for each; double-quote eligibility and exact
  output bytes are as follows.

```text
operand octets     double  output
23 61 27           true    "#a'"
7e 27 62           true    "~'b"
7e 2f 69 74 27 73  true    "~/it's"
61 27 23 62        false   'a'\''#b'
23 27 61 23        false   '#'\''a#'
```

- measured: GNU 9.7 `ls` and `sha256sum` returned the five output spellings
  with `LC_ALL=C` and `QUOTING_STYLE=shell-escape`. The Boolean columns are
  Ken guard expectations, not fields in the GNU diagnostics.
- claimed: only the first position admits `#` or `~` for double quoting.
- gap: the rows do not classify every input with multiple special bytes.
- why: treating no position specially misquotes `#a'` and `~/it's`;
  treating every position specially misquotes `a'#b` and `#'a#`.

## stdlib/text/shell-escape-quoting/run-boundaries

- spec: §3 and §5 (body-nil, tick, plain, reopen, enter and run laws).
- promise class: normative compatibility vector.
- given: these inputs to `shell_escape_list`.
- expect: exactly these values.

```text
61 09 62             → 'a'$'\t''b'
01 02 27 62          → ''$'\001\002'\''b'
61 27 80             → 'a'\'''$'\200'
61 01 27             → 'a'$'\001'\'''
01 27 61             → ''$'\001'\''a'
01 27 02             → ''$'\001'\'''$'\002'
01 27 27             → ''$'\001'\'''\'''
01 5c                → ''$'\001''\'
61 01                → 'a'$'\001'
07 08 09 0a 0b 0c 0d → ''$'\a\b\t\n\v\f\r'
1b                   → ''$'\033'
7f                   → ''$'\177'
80                   → ''$'\200'
```

- measured: GNU 9.7 returned these spellings in the author and AC-0 probes.
- claimed: consecutive controls share a run; a run closes at EOF without
  reopening. An apostrophe immediately after a run is escaped without
  first inserting an empty ordinary quoted segment.
- gap: these runs do not exhaust nonprintable sequences.
- why: compare `61 09 62` and `01 02 27 62`. The latter has no reopen
  before the escaped apostrophe; its exact output detects extra quotes.

## stdlib/text/shell-escape-quoting/bytes-adapter

- spec: §1 and §5 (`shell_escape_bytes_list`).
- promise class: normative compatibility vector.
- given: `shell_escape_bytes (list_to_bytes [01, 02, 27, 62])`, where
  the list uses hex bytes.
- expect: `list_to_bytes [27, 27, 24, 27, 5c, 30, 30, 31, 5c, 30, 30,
  32, 27, 5c, 27, 27, 62, 27]` in hex, the same value as the run-boundary
  vector `''$'\001\002'\''b'`.
- measured: the GNU vector gives the expected bytes, not an adapter run.
- claimed: the adapter preserves the specified byte mapping.
- gap: one adapter observation does not prove the universal law.
- why: the input crosses the adapter as raw bytes, not as a `String`.

## stdlib/text/shell-escape-quoting/embedded-nul

- spec: §4 and §5 (control definition and run entry).
- promise class: normative compatibility vector, Ken-defined.
- given: these inputs to `shell_escape_list`.
- expect: exactly these values.

```text
00       → ''$'\000'
00 31    → ''$'\000''1'
```

- measured: not measured against GNU; argv and operating-system path names
  cannot carry NUL. These are Ken-defined values ruled at AC-0.
- claimed: NUL uses the same three-digit octal form as other unnamed
  nonprintable bytes, even before a digit.
- gap: this extension makes no GNU compatibility claim for NUL.
- why: the digit companion distinguishes fixed-width octal from a shortened
  escape or truncation at NUL.

## stdlib/text/shell-escape-quoting/sampled-printable-output

- spec: §2–4 and §5's test/proof boundary.
- promise class: durable invariant on the named fixture population.
- given: the list operands in the preceding cases, including the two
  printable sweeps and the Ken-defined NUL rows.
- expect: every output byte belongs to the closed interval `20`–`7e` (hex).
- measured: the preceding values give the sample population to check.
- claimed: this population yields no raw control or high byte in output.
- gap: the test does not establish a universal printable-output theorem.
- why: bare, double-quoted and single-quoted outputs all participate.

## stdlib/text/shell-escape-quoting/printf-operand

- spec: §6 (bare and quoted laws), and `97-printf-format.md` §1 (`%q`).
- promise class: normative compatibility vector.
- given: these raw byte inputs to `shell_escape_operand_bytes`.
- expect: the exact output octets below, without a line terminator.

```text
61 3a 62          → a:b
61 62 63          → abc
3a                → :
69 74 27 73 3a 78  → "it's:x"
61 3a 62 20 63    → 'a:b c'
[]                → ''
23 61             → '#a'
7b                → '{'
61 09 62          → 'a'$'\t''b'
```

- measured: GNU coreutils 9.7 `/usr/bin/printf '%q' OPERAND` under
  `LC_ALL=C` returned these nine values with status 0 and no stderr.
- claimed: a colon alone does not require quoting, but another trigger
  selects the same spelling as the diagnostic list renderer.
- gap: these rows do not establish agreement for all operands.
- why: both counting `:` as a trigger and substituting `quote_operand_bytes`
  produce `'a:b'` on the `interior colon stays bare` row rather than `a:b`.
  The apostrophe, space and tab rows require three distinct spellings even
  though the colon alone requires none.
- test: `printf_operand_quoting_matches_c_locale_vectors` in
  `cat_data_text_shell_escape`.

## Always-quoted diagnostic names

**RED-UNTIL-APP-COREUTILS-SHELL-QUOTE-ADOPTION**

- spec: §7 and §§2–4.
- promise class: normative compatibility vector.
- given: call `shell_escape_always_bytes` and `shell_escape_bytes` on
  these byte sequences.
- expect: the exact guards and output bytes are:

| Input bytes | needs quote | double | always-quoted bytes | selective bytes |
| --- | --- | --- | --- | --- |
| `[66 69 6c 65]` | false | false | `[27 66 69 6c 65 27]` | `[66 69 6c 65]` |
| `[69 74 27 73]` | true | true | `[22 69 74 27 73 22]` | `[22 69 74 27 73 22]` |
| `[61 27 28 62]` | true | false | `[27 61 27 5c 27 27 28 62 27]` | `[27 61 27 5c 27 27 28 62 27]` |
| `[]` | true | false | `[27 27]` | `[27 27]` |
| `[00]` | true | false | `[27 27 24 27 5c 30 30 30 27]` | `[27 27 24 27 5c 30 30 30 27]` |

- measured: none; the expected values are derived from §7 and the
  existing §2–4 contract, not from execution.
- claimed: the always-quoted operation wraps even an operand the selective
  operation leaves bare, uses double quotes when eligible, and otherwise
  reuses the single-quote body. It agrees with `shell_escape_bytes` for
  each listed operand whose needs-quote guard holds.
- gap: these finite vectors do not prove the three universal laws or
  unbounded behavior.
- why: `file` distinguishes the always-quoted wrapper from the bare case;
  `it's` and `a'(b` distinguish the double and escaped-single branches;
  the empty and NUL inputs check the shared body boundaries.

The `double_quoted`, `single_quoted`, and `agrees` proof obligations still
require checked package proofs without new trust, as §7 states. This seed
makes no proof-execution claim.

## Clean-room provenance

The author verified the frame's 20 explicit GNU values and both printable
sweeps by running GNU coreutils 9.7 `sha256sum -- NAME` with `LC_ALL=C` in
an empty temporary directory. The operand spelling was taken from the
bytes between the diagnostic prefix and the missing-file suffix. AC-0
records the additional transition and escape observations. For the five
leading-hash-tilde rows, the author also ran GNU 9.7 `ls -- NAME` and
`sha256sum -- NAME` in an empty directory and compared the operand bytes
between each prefix and missing-file suffix. The `%q` rows were measured
by passing each operand directly to GNU 9.7 `printf` as one argv field,
not through shell expansion. This was binary I/O only;
no GNU, Yon, or other reference implementation source was consulted, and
no material under `local/refs/` was accessed. This is author provenance,
not a CV contact statement. The seed is a structured corpus artifact; it
is not itself an executed seed runner. The added §7 rows are contract-derived;
no GNU measurement or test execution is claimed for them.
