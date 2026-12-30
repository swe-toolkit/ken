---
id: APP-COREUTILS-DIRCOLORS
title: "Add dircolors: write the colours of ls from a database, and give the catalog the patterns of the shell"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-LS-COLUMNS]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle, text slot. Steward measured GNU dircolors 9.7 here, LC_ALL=C, 2026-12-29. Steward-framed 2026-12-29. L3b."
---

# dircolors

## Objective

A new literate tool, `examples/dircolors/dircolors.ken.md`. It reads a database of
colours and writes the command that sets `LS_COLORS`, which `ls --color` reads.

`ls` already holds the two hard parts: the patterns of the shell (section
"Patterns") and the list of terminals (`coloured_terminals`). This tool is their
second user, so the patterns move into the catalog and `ls` imports them.

## Deliverables

1. **A catalog package for the patterns of the shell**, moved out of
   `examples/ls/ls.ken.md`, in a commit of its own. `ls` imports it and behaves as
   before. The rule about a dot at the start of a name is a choice of the caller:
   `ls` has it, the names of terminals do not. The package proves two laws: a
   pattern without `*`, `?`, `[` and `\` fits the name that is written the same and
   no other; and `*` fits every name.
2. **The tool**, with `-b`, `--sh`, `--bourne-shell`, `-c`, `--csh`, `--c-shell`,
   `-p`, `--print-database`, `--print-ls-colors`, one file operand, and `-` for
   standard input.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**All 87 measured commands** are in
`/workspaces/ken/tmp/stw-dircolors.r09x/out.txt`, made by `m.sh` beside it: the
files, each command, both streams and the exit. Take the rows from there. What
shapes the tool:

- **The shell.** Without an option the last part of `SHELL` decides: `csh` and
  `tcsh` give `setenv LS_COLORS '...'`, all others `LS_COLORS='...';` and
  `export LS_COLORS`. Unset or empty is an error. The last option wins.
- **A line** is a keyword and the rest, without the space at both ends. A `#` begins
  a comment at the start of the line and anywhere in the text after the keyword, with
  or without a space before it. Inside the keyword it belongs to the keyword: the
  line `.h#x 3` is for the ending `.h#x`. A keyword counts in any letters.
- **`TERM` and `COLORTERM`** open a group with a pattern. Lines before the first
  group always count. Lines after it count if a pattern of the group fits; several
  such lines after each other are one group.
- **A line with one word is an error,** in every group. **An unknown keyword is an
  error only in a group that fits.** Before the first group it is passed over
  without a word (`bad1`). All errors are reported, then the exit is 1 and nothing
  is written to standard output.
- **The text for the shell:** `'` becomes `'\''`; a `:` or `=` gets a `\` in front,
  unless there is one already.

**The database of the tool itself.** Without a file, the output is GNU's, octet for
octet (`dircolors -b` with `TERM=xterm`: 1,937 octets; `TERM=foo` without
`COLORTERM`: 31). `-p` prints a database with the same settings and terminals in the
same order. **Its comments are Ken's own words**, and that is a divergence to state.
Take the settings from the output of the program, never from its source.

The standing list for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every command of the record outside the divergences matches GNU's exit
  and both streams in `ken run`. Expected answers are recorded constants; no test
  runs a system tool.
- **AC-2.** The database that `-p` prints, read back as a file, gives what the tool
  writes without a file, for a terminal that fits and for one that does not.
- **AC-3.** The rows of `ls` for `-I`, `--hide` and `--color` pass unchanged on the
  moved patterns, and no second copy of them is left in `examples/`.
- **AC-4.** One native build is tried. The handoff gives the first refusal, or that
  it builds, or that it did not finish and the time.
- **AC-5.** Mutations, each red on a named row: an unknown keyword before the first
  group is an error; the group of two `TERM` lines takes only the second; `:` in an
  ending is written without `\`. CI is green.

## Stop

- The patterns of `ls` give another answer than GNU for a `TERM` line of the record
  (`glob`, 15 commands). Report the row; do not change `ls` on the way.

Checks: 3 fired: `ls` is the only holder of shell patterns in `catalog/` and
`examples/`; `du` has no `--exclude`. 4 fired: reading a file, standard input and the
environment are all used by landed tools. 6 fired: 87 commands were run.
