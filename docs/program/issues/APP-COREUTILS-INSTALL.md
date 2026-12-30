---
id: APP-COREUTILS-INSTALL
title: "Add install: copy files into place with a given mode, and make directories"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-LS-COLUMNS]
blocks: [APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS]
github: null
origin: "Operator 2026-12-18: coreutils cycle, filesystem slot. Steward measured GNU install 9.7 here, LC_ALL=C, 2026-12-29. Steward-framed 2026-12-29. L3b."
---

# install

## Objective

A new literate tool, `examples/install/install.ken.md`, that puts files and
directories in place as GNU `install` does. It uses what `cp`, `mkdir` and `chmod`
have in the catalog.

## The options

`-d`, `-D`, `-m`, `-t`, `-T`, `-v`, `-p`, `-C`, `-b`, `--backup`, `-S`, `-c`, with
their long names.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**All 87 measured commands** are in
`/workspaces/ken/tmp/stw-install-gnu.OWYX/out.txt`, made by `m.sh` beside it:
command, both streams, exit, and what was made. Take the rows from there. What shapes
the tool:

- **The mode** is 755 without `-m`, whatever the source has. `umask` does not count,
  neither for files nor for directories. A symbolic mode starts from 0: `-m a+x`
  gives 111.
- **`-d -m 700 q/r`** gives `r` mode 700, and `q`, made on the way, 755. `-D` makes
  the parents with 755.
- **The old destination is removed first,** never written through: a hard link of the
  source is replaced, and a symbolic link in its place becomes a file while its
  target stays. A link to a directory is entered.
- **`-C`** leaves a destination that has the same octets and mode. With a mode of
  more than permission bits it says so and copies.
- **`install f1 f1 same`** copies the first and refuses the second: `will not
  overwrite just-created`.
- `install -v -d a/b` writes `/usr/bin/install: creating directory 'a'`, with the
  name as it was called; the other lines of `-v` have no such beginning.

**Divergences to state,** each with a row:

- `-o` and `-g` are refused by name until `RT-FS-CHANGE-OWNER` has landed, and `-s`,
  which runs the program `strip`, is refused by name. No file is touched.
- A source that is a named pipe is refused; GNU waits for a writer.
- The standing list for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every command of the record outside the divergences matches GNU's exit,
  both streams, names, kinds and modes in `ken run`. Expected answers are recorded
  constants; no test runs a system tool.
- **AC-2.** A law: without `-m`, the mode asked of the host is 755, for every source
  and every mask.
- **AC-3.** The file at the destination never has more rights than asked: a row
  watches the operations in order for `-m 600`.
- **AC-4.** One native build is tried. The handoff gives the first refusal, or that
  it builds, or that it did not finish and the time.
- **AC-5.** Mutations, each red on a named row: the source's mode is kept; the copy
  is written through a symbolic link; a second file overwrites a just-created one.
  CI is green.

## Stop

- `cp`'s copying cannot be used without moving it into the catalog and changing it.

Checks: 4 fired: every option but `-o`, `-g` and `-s` has its host operation in a
landed tool (`cp`, `mkdir`, `chmod`, `touch`). 6 fired: 87 commands were run.
