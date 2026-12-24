---
id: APP-COREUTILS-CSPLIT
title: "Add csplit: cut a file at line numbers and at lines that match a pattern. First tool that searches text with the proved regular-expression matcher"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-BASIC-REGEX, APP-COREUTILS-SPLIT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 7, text slot. Steward measured GNU csplit 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# csplit

## Objective

A new literate tool, `examples/csplit/csplit.ken.md`, that cuts its input into
numbered files at the places its patterns name, as GNU `csplit` does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

The pattern reader and matcher are the packages this depends on; the tool
holds no matching code. `in` is `a\nb\nSEC 1\nc\nd\nSEC 2\ne\n`.

| command | files | stdout |
|---|---|---|
| `csplit in 3` | `a b`, `SEC 1 c d SEC 2 e` | `4`, `18` |
| `csplit in 3 5` | cut before lines 3 and 5 | `4`, `8`, `10` |
| `csplit in 2 '{2}'` | cut before lines 2, 4 and 6 | `2`, `8`, `4`, `8` |
| `csplit in /SEC/ '{*}'` | a file from each `SEC` | `4`, `10`, `8` |
| `csplit in /SEC/-1` | cut one line earlier | `2`, `20` |
| `csplit in %SEC%` | skips to the match, one file | `18` |
| `csplit in %SEC% /SEC/+1` | | `16`, `2` |
| `csplit in /a/` | an empty first file | `0`, `22` |
| `csplit -z in /a/` | no empty file, numbers with no gap | `22` |
| `csplit --suppress-matched in /SEC/ '{*}'` | without the `SEC` lines | `4`, `4`, `2` |
| `csplit -f p -n 3 in 3` | `p000`, `p001` | `4`, `18` |

Files are `xx00`, `xx01` and on. `-s` and `-q` print no sizes. `-` reads
standard input.

| command | stderr after `csplit: `, exit 1 |
|---|---|
| `csplit in 9` | `'9': line number out of range` |
| `csplit in /NOPE/` | `'/NOPE/': match not found` |
| `csplit in /SEC/ '{5}'` | `'/SEC/': match not found on repetition 2` |
| `csplit in 5 3` | `line number '3' is smaller than preceding line number, 5` |
| `csplit in 0` | `0: line number must be greater than zero` |
| `csplit in /SEC` | `/SEC: closing delimiter '/' missing` |
| `csplit in x`, `csplit in '{2}'` | `'x': invalid pattern` |
| `csplit nofile 3` | `cannot open 'nofile' for reading: No such file or directory` |
| `csplit in` | `missing operand after 'in'`, then the `Try` line |

- After an error the files already made are removed, unless `-k`. The sizes
  printed before it stay: `csplit in 9` prints `22`.
- `csplit in 3 3` warns `line number '3' is the same as preceding line number`,
  makes an empty file, and exits 0.
- An invalid expression prints `invalid regular expression: ` and the reader's
  own text.

**Divergences to state:** `-b` is refused by name; a back-reference, a repeat
count above 255 and more than 255 digits are refused; paths stay inside the
working directory. The four that every tool may state (`evt_3bjbtwcp2k4n4`,
`evt_3jp842vvmg5fn`). Accepted on 2026-12-24: `POSIXLY_CORRECT` is ignored; an
offset beyond 64 bits gives GNU's error with another size; help and version text
is the tool's own; a signal leaves the pieces, which needs no row.

If a fixed input is false on the landed base, stop and report the mismatch;
do not build around it.

## Acceptance

- **AC-1.** Every row matches GNU's files, stdout, stderr and exit in
  `ken run`. Expected bytes are recorded constants; no test runs `csplit`.
- **AC-2.** A 2000-line input cut with `/SEC/ '{*}'` finishes in `ken run`; the
  literate file records the time and what the tool holds in memory.
- **AC-3.** One native build is tried with `csplit in /SEC/`. A refusal is
  recorded and does not block this package.
- **AC-4.** Mutations, each red on a named row and green on restore: keep the
  files after an error; apply an offset from the wrong line. The new test has
  its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop

- A row needs a new host operation or a change to a package.

Checks: 4 fired: both packages are framed ahead of this and are its
dependencies. 8 fired: `/SEC/-1` separates an offset from a cut at the match.
