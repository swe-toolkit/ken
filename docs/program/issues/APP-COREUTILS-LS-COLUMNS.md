---
id: APP-COREUTILS-LS-COLUMNS
title: "ls prints columns and colours, and does what GNU does on a terminal"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-LS-LONG-AND-ORDER]
blocks: [APP-COREUTILS-DIRCOLORS, APP-COREUTILS-INSTALL, APP-COREUTILS-LS-NAMES-THAT-LOOK-MARKED]
github: null
origin: "Operator 2026-12-18 and 2026-12-22: coreutils cycle, one landed tool to parity. Second part of ls. Steward measured GNU ls 9.7 here, LC_ALL=C, 2026-12-29. Steward-framed 2026-12-29. L3b."
---

# ls: columns, colours, terminal

## Objective

`ls` takes the options that part 1 refuses by name, and it behaves on a terminal as
GNU's does: columns, and names quoted as a shell reads them. Then the tool stands at
parity.

## The options of this part

`-C -x -m --format`, `-w` and `-T` with their effect, `COLUMNS`, `TABSIZE`,
`--color` with `LS_COLORS`, `--hyperlink`, `-D`, `-Z`.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

19 commands with output and exit code are in
`/workspaces/ken/tmp/stw-lsgnu.LmHp/out2.txt`; the folder they ran in is `w` beside
it. What shapes the tool:

- **Columns** are filled downwards with `-C` and across with `-x`, each as wide as
  its widest name. The gaps are tabs where a tab reaches further than one space, and
  spaces with `-T 0`. `-w 0` means one line without an end.
- `COLUMNS=abc` gives a message and goes on with exit 0; `-w abc` ends with exit 2.
- **Colours:** the default table, the first `ESC[0m` before the first colour, a name
  with a set-user bit, a sticky folder that all may write. An unknown word in
  `LS_COLORS` gives two messages and no colour, exit 0.
- **On a terminal:** columns, `'a b'` in quotes, and the other names of the same list
  moved by one column; `--color=auto` colours.
- **What exists.** `is_terminal` in `Capability.Console.Text`. The host has no
  operation for the width of a terminal. GNU asks the terminal if `COLUMNS` is not
  set. Shells do not export `COLUMNS`, so without the operation the tool takes 80.
  State that on the page. The operation is a package of its own if a second tool
  needs it.
- The standing list of divergences for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Recorded rows for every option above, for `-C` and `-x` with each of 1, 2
  and 40 names at widths 1, 20, 40 and 80, and together with `-i`, `-s`, `-F` and
  `-Q`. The terminal rows run on a pseudo-terminal made by the test. No row runs or
  relies on a system tool.
- **AC-2.** The number of columns is GNU's. A number is allowed if it is at most a
  third of the width, rounded up, and either every column counts 3 or the counted sum
  is less than the width; every column counts at least 3. A law states it for `-C`:
  the number chosen is allowed or is 1, and no greater one is allowed
  (`evt_75p5hkrt21qf3`).
- **AC-3.** 1,100 names in `-C` take less than twice the processor time of the same
  names with `-1`, under `ken run`.
- **AC-4.** The page of part 1 no longer refuses an option of GNU `ls`.
- **AC-5.** One native build is tried. The handoff gives the first refusal, or that
  it builds, or that it did not finish and the time.
- **AC-6.** Mutations, each red on a named row: `-x` filled downwards; the tab taken
  for one space; the quoted names not moved. CI is green.

## Stop

- A row needs the width of a real terminal.

Checks: 4 fired: `crates/ken-host` was searched for the width of a terminal; there is
no such operation. 6 fired: 19 commands and two on a pseudo-terminal were run.
