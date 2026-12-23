---
id: APP-COREUTILS-STAT
title: "Add stat: print a file's metadata under a format, as GNU stat -c and stat -t do. First client of the format scanner's stat dialect and of the owner, group, block and device fields"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-FS-METADATA-OWNER-BLOCKS-KIND, SPEC-DATA-TEXT-PERCENT-TEMPLATE, SPEC-SYSTEM-IO-ERROR-TEXT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 6, filesystem slot. Steward measured GNU stat 9.7 here, LC_ALL=C TZ=UTC, 2026-12-23. Steward-framed 2026-12-23."
---

# stat

## Objective

A new literate tool, `examples/stat/stat.ken.md`, that prints a file's
metadata under a FORMAT, byte for byte as GNU `stat -c` and `stat -t` do.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C TZ=UTC`)

**Packages.** `scan_percent_template stat_percent_dialect` reads the FORMAT.
`Data.Filesystem.Metadata` reads each field by name. `ModeText` gives `%a` and
`%A`, `CivilDate` the times, `OperandQuote` or `ShellEscape` the quoted
operand in an error, `Capability.System.ErrorText` the reason. The tool copies
none of them. It owns the options, number padding, messages and exit code.

**Command line.** `-c F`, `--format=F`, `-t`, `--terse`, before or after the
operands; `--` ends options, and the last `-c` wins. `-c` beats `-t`. Each
operand's text ends with a newline. `-t` is
`%n %s %b %f %u %g %D %i %h %t %T %X %Y %Z %W %o`.

**Directives.** The rows below use `f`: 3 bytes, mode 4751, modified
2024-02-29 12:34:56.000000789.

| directive | value | `f` |
|---|---|---|
| `%n` | the operand as typed | `f` |
| `%s %b %B %o %h %i` | size, blocks, `512`, block size, links, inode | `3 8 512 4096 1` and the inode |
| `%u %g` | owner, group | numbers |
| `%a %A %f` | octal mode, symbolic mode, kind and mode in hex | `4751 -rwsr-x--x 89e9` |
| `%F` | kind | `regular file` |
| `%d %D %Hd %Ld` | device number, in hex, major, minor | |
| `%t %T %r %R %Hr %Lr` | major and minor in hex, number, in hex, major, minor of a device node; `0` for other kinds | `0` each |
| `%x %y %z %w` | access, change of contents, change of status, birth | `2024-02-29 12:34:56.000000789 +0000` |
| `%X %Y %Z %W` | the same in seconds | `1709210096` |
| `%%` | a percent sign | `%` |

- **Kinds:** `regular empty file` at size 0, `directory`, `symbolic link`,
  `fifo`, `socket` (`%f` is `c1ff` at mode 777), `character special file`,
  `block special file`.
- **`/dev/null`** on this host: `%t %T %r %R` print `1 3 259 103`.
- **An unknown birth** prints `-` for `%w` and `0` for `%W`.

**Width, flags and precision**, on `f` unless a row says otherwise:

| format | output |
|---|---|
| `%5s\|%-5s\|%05s\|%.3s\|%8.3s\|%08.3s` | `    3\|3    \|00003\|003\|     003\|     003` |
| `%.0s` on an empty file | nothing |
| `%#a\|%.6a\|%#f\|%-#8fx` | `04751\|004751\|0x89e9\|0x89e9  x` |
| `%#t`, not a device | `0` |
| `%05n\|%.3F\|%.3A\|%.3x` | `    f\|reg\|-rw\|202` |
| `%+s\|%+Y` | `3\|+1709210096` |
| `%.Y\|%.3Y\|%.10Y` | `1709210096.000000789\|1709210096.000\|1709210096.0000007890` |
| `%16.3Y\|%016.3Y\|%-16.3Y\|` | `  1709210096.000\|001709210096.000\|1709210096.000  \|` |

- **Times before 1970.** Modified a quarter second before the epoch,
  `%Y %.0Y %.1Y %.2Y %06.2Y` print `-1 -1 -0.2 -0.25 -00.25`. Without a
  fraction the seconds round down; with one, the digits are cut.
- **Unknown directives.** `%q`, `%5q`, `%.q` and `%H` print `?`; `%Hs` prints
  `?s`; `%.-3Y` prints `?3Y`. A `%` that ends the FORMAT prints `%`.
- **Invalid directives.** `%5%`, and `%5` or `%-` at the end, print
  `stat: '%5%': invalid directive`, `'%5'` or `'%-'`, and exit 1 at once. What
  came before is still written: `x%5` writes `x`.

**Errors.** A missing file prints
`stat: cannot statx 'nope': No such file or directory`; the other operands
still print, and the exit is 1. The same line serves `f/` (`Not a directory`),
`''`, `"it's"` and `'a'$'\n''b'`. No operand prints `stat: missing operand`,
and `-z` prints `stat: invalid option -- 'z'`; each adds GNU's `Try` line and
exits 1. A failed write prints
`stat: write error: No space left on device` and exits 1.

**Divergences to state**, each with its own row:

- `stat FILE` without `-c` or `-t` is refused by name, exit 1, because the
  default output needs user and group names. So are `%U`, `%G`, `%N`, `%m` and
  `%C`, before any output, and `-L`, `-f`, `--printf` and `--cached`.
- The operand `-` is a file named `-`. GNU reads standard input.
- A width or precision above a limit the tool names is refused, exit 1.
  Compare it as a `BinNat` before any `Nat` is made.
- A width on a fractional time pads the whole text to that width, as every
  other directive does. GNU adds stray spaces after the text when the width is
  a little too small for it, or when the precision is a bare `.`: `%12.3Y`
  prints `1709210096.000` and two spaces.
- Times are always UTC. Paths stay inside the working directory, and a
  symbolic link in an earlier component is refused.

(`\|` stands for `|`.) Treat anchors as perishable. If a fixed input is false
on the landed base, stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every row matches GNU's stdout bytes, stderr and exit in
  `ken run`. Expected bytes are recorded constants, except inode, device,
  owner, group, block and change-of-status values, which the test reads with
  Rust's `std::fs`, never by running `stat`. Kinds covered: regular, empty,
  directory, link, FIFO, socket, `/dev/null`.
- **AC-2.** One native build is tried with `-c '%n %s %a'`. If it builds, its
  output is a row. If it is refused, the literate file records the diagnostic,
  and the refusal does not block this package.
- **AC-3.** Mutations, each red on a named row and green on restore: exchange
  owner and group (a file whose two numbers differ, or `/dev/null` against a
  unit row); round `%.1Y` down before 1970; print a non-device's `%t` as a
  missing field. The new test has its `scripts/ci-read-sets.d/<test-stem>.tsv`
  row. CI is green.

## Stop

- A row needs a change to one of the packages, or a new host operation.

Checks: 4 fired: `stat_percent_dialect`, the readers (at the approved
`ecd6ab19b`), `mode_symbolic`, `mode_octal`, `utc_from_unix` and
`io_error_text` were read. 8 fired: the row before 1970 separates rounding
down from cutting digits, which agree after it.
