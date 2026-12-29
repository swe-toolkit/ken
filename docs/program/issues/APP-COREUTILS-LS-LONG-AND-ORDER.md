---
id: APP-COREUTILS-LS-LONG-AND-ORDER
title: "ls takes the options that choose, order and describe entries"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WHOAMI-GROUPS]
blocks: [APP-COREUTILS-LS-COLUMNS]
github: null
origin: "Operator 2026-12-18 and 2026-12-22: coreutils cycle, one landed tool to parity. ls is the tenth. Steward measured GNU ls 9.7 here, LC_ALL=C, 2026-12-29. Steward-framed 2026-12-29. L3b."
---

# ls: choose, order, describe

## Objective

`examples/ls/ls.ken.md` takes no option today. After this package it takes every
option of GNU `ls` 9.7 whose output is one entry on a line, and answers as GNU does
with `LC_ALL=C` and standard output not a terminal. The second part
(`APP-COREUTILS-LS-COLUMNS`) adds columns, colours and what a terminal changes. Each
part lands by itself.

## The options of this part

- **Which entries:** `-a -A -B -d -I --hide -H -L -R
  --dereference-command-line-symlink-to-dir`.
- **Order:** `-t -S -U -f -v -X -r -c -u --sort --time --group-directories-first`.
- **Description:** `-l -g -o -G -n -i -s -F -p --file-type --indicator-style -h --si
  -k --block-size --author --full-time --time-style`, `-1`, and `-w`, `-T` read and
  checked.
- **Names:** `-b -N -q -Q --quoting-style --show-control-chars`, `--zero`.
- `--help`, `--version`, every unambiguous start of a long option, options after
  operands, and with `POSIXLY_CORRECT` none after the first operand.
- **Refused by name until part 2,** exit 2: `-C -x -m --format` with those words,
  `--color`, `--hyperlink`, `-D`, `-Z`.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`, `TZ=UTC`)

62 commands with their output and exit code are in
`/workspaces/ken/tmp/stw-lsgnu.LmHp/out.txt`; the folder they ran in is `w` beside
it. What shapes the tool:

| command | result |
|---|---|
| `ls -l` | `total N` first, in 1,024-octet units of the blocks; columns as wide as their widest value |
| a time within the last six months | `Dec 28 10:11`; older or in the future: `Feb  3  2001` |
| `ls -l ld`, `ls -l ld/`, `ls -lH ld` with `ld` a link to a folder | the link itself; the folder's entries; the folder's entries |
| `ls -v`, `ls -X` | `f1.9` before `f1.10`; by extension, names without one first |
| `ls nope -l a` | the message, then `a`, exit 2 |
| `ls -z`, `ls --bogus` | message and `Try 'ls --help' for more information.`, exit 2 |
| `ls --sort=foo` | the list of valid words, exit **1** |
| `ls -l --time-style=foo` | another list, exit **2** |

- **What exists.** `Data.Filesystem.Metadata` (one reader for each field, with
  blocks, numbers of links, device and inode, four times),
  `Capability.System.Accounts` and `Capability.Process.Options` and
  `Capability.Process.Report` (from `APP-COREUTILS-WHOAMI-GROUPS`),
  `Data.Text.VersionOrder`, `Data.Text.ShellEscape`, `Data.Time.CivilDate`,
  `Algorithm.Sorting.MergeSort`, the mode text and the block sizes of `examples/stat`
  and `examples/du`, the time formats of `examples/date`.
- **Zone:** the rule of `date`. A `TZ` other than UTC is an error when a time is to
  be printed.
- The standing list of divergences for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Recorded rows for every option above, for each pair of options that act
  on the same thing (which entries, order, size, time, names: the last one wins, or
  both hold), and for each message. They hold in any order in which the file system
  lists a folder. No row runs or relies on a system tool.
- **AC-2.** The measured table above, a folder of 1,100 entries with `-l`, an entry
  that disappears between the listing and its description, a folder that may not be
  read inside `-R`, and a user number without a name.
- **AC-3.** The order is a law, not only rows: the printed entries are the chosen
  ones, none lost and none twice, for every key and with `-r`. Use the laws of
  `MergeSort`.
- **AC-4.** `ls -l` of 1,100 entries reads the account database once for each
  different user and group, not once for each entry. A row counts the requests.
- **AC-5.** What this page and another example both need goes into a catalog package
  with its laws, if the other page is touched for no other reason than to import it.
  Otherwise name it in the handoff.
- **AC-6.** One native build is tried. The handoff gives the first refusal, or that
  it builds, or that it did not finish and the time.
- **AC-7.** Mutations, each red on a named row: `-c` sorts by the time of the last
  write; `-H` follows a link inside a folder; the six months are counted from the
  wrong side; `total` counts entries of size instead of blocks. CI is green.

## Stop

- A field that `-l` needs is not in `FileMetadata`.
- An option of this part needs a new host operation, or a wider authority than `ls`
  has today. Reading the account names is not one.

Checks: 4 fired: the record's fields were read in spec 38 (blocks, links, inode and
times are there), and the named packages exist on the stack of UNION-51. 6 fired: 62
commands were run; pairs of options were not, and AC-1 asks for them.
