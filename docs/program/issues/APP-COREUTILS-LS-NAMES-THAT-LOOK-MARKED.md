---
id: APP-COREUTILS-LS-NAMES-THAT-LOOK-MARKED
title: "ls prints a file named e@ and a marked link named e the same way, and three smaller differences from GNU"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-LS-COLUMNS]
blocks: []
github: null
origin: "Adversary evt_3ejz5ra72tyeb (hunt of UNION-55), 2026-12-29. GNU measured again by the Steward. Steward-framed 2026-12-29. L3b."
---

# Names that look marked

## Objective

`examples/ls/ls.ken.md` answers as GNU 9.7 does in four places where it differs and
the page does not say so. The first one matters on a terminal: once
`APP-COREUTILS-LS-COLUMNS` has landed, a plain `ls -F` there shows a file `e@` and a
link `e` the same way.

## Fixed inputs (GNU 9.7, `LC_ALL=C`, measured)

**1. The mark and the quoting of a name.** Which signs in a name count as special
depends on the option for the mark:

| option | signs |
|---|---|
| `-F` | `=` `>` `@` `\|` |
| `--file-type` | `*` `=` `>` `@` `\|` |
| `-p`, none | none |

- `escape`, `c` and `locale` put a `\` before such a sign: `ls -bF` prints `e\@`.
- `shell`, `shell-escape` and `c-maybe` put the name in quotes: `'e@'`, `"e@"`.
- `literal` and `shell-always` print what they print without the option.
- The target after `->` follows the same rule. With `-l` the quotes of one name also
  move the names without quotes by one space, as other quotes do.

**2. `-i` with `-U` or `-f`.** The inode numbers have no common width: `7 a`, not
`     7 a`. With `-s`, `-l` or `-R` they are aligned as before.

**3. A unit in the environment with something wrong after the number.** In
`LS_BLOCK_SIZE`, `BLOCK_SIZE` and `BLOCKSIZE`:

| value | unit |
|---|---|
| `10B`, `10x` | 10 |
| `1KBx` | 1,000 |
| `16E` | the largest unit |
| `foo`, `0`, `-5`, empty | the usual one, as today |

**4. `ls -R dir//`.** The headers are `dir//:` and then `dir/sub:`. `dir///` does the
same.

- Programs: `/workspaces/ken/tmp/adversary-scratch/ls-marks-look-like-names/`
  (`run.sh KEN`, `inodes.sh KEN`). Copy them, do not run them in that folder. GNU's
  answers for all eight quoting styles: `/workspaces/ken/tmp/stw-lsmarks.k7eX/q`.
- In the page of UNION-55, `in_style` does not get the mark, and `unit_or_usual`
  drops the number.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows for the eight quoting styles with `-F`, `--file-type` and `-p`, on a
  folder with one name for each sign, a link, and a link whose target holds a sign.
  The link `e` and the file `e@` have different lines in every style but `literal`.
- **AC-2.** The same for the usual style on a terminal, with a stated width.
- **AC-3.** Rows for 2, 3 and 4. For 2, measure GNU with `-1`, `-C`, `-x` and `-m`
  first; the frame did not.
- **AC-4.** At least 500 generated commands that combine the quoting style, the mark,
  `-i`, `-s`, `-l`, `-U` and the unit agree with GNU, or the page states the
  difference. All commands only read, inside the folder of the test.
- **Mutation.** Leaving out the mark in the style turns AC-1 red. CI is green.

## Stop

- A repair would change a line that agrees with GNU today.

Checks: 3 fired: GNU was run here for the eight styles, ten units and three paths,
and gives the report's answers. 7 fired: AC-1 covers all styles and all signs, not
the two in the report.
