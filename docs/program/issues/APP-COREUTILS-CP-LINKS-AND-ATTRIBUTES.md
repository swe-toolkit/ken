---
id: APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES
title: "cp for parity, part 1: copy links as links, make links in the place of copies, and keep modes and times (-a, -d, -p, -P, -L, -H, -l, -s, --preserve)"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-FS-SET-TIMES]
blocks: [APP-COREUTILS-CP-REPLACING]
github: null
origin: "Operator 2026-12-18 and 2026-12-22: one landed tool brought to feature parity with the original. cp is the ninth; file times and links were missing for it until now. Steward measured GNU cp 9.7 here, 2026-12-29. Steward-framed 2026-12-29."
---

# cp: links and attributes

## Objective

`examples/cp/cp.ken.md` copies a tree as GNU `cp -a`, `-d`, `-p`, `-l` and `-s` do.
Together with `APP-COREUTILS-CP-REPLACING` it makes `cp` a drop-in for the original.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`, `TZ=UTC0`, umask 022)

- **Today** the tool knows `-r`, `-n` and `-v`. A symbolic link under `-r` is
  reported and not copied, with exit 1; every other option is refused.
- **All 185 measured cases** for both parts are in
  `/workspaces/ken/tmp/stw-cp-gnu.kSbo/`: `t.sh` makes the fixture and records what
  changed, `cases.txt` lists the commands, `out.txt` holds the answers.
- **The host operations are there:** `create_symbolic_link`, `create_hard_link`,
  `read_link`, `set_times`, `set_entry_times`, `change_mode`.

| command | result |
|---|---|
| `cp -r d n` | links are copied as links, also dangling ones; hard links become files of their own |
| `cp -r ld n`, `ld` a link to a folder | a link |
| `cp -a`, `cp -dr --preserve=all` | links with their own times; two names of one file stay one file; the times of a folder are set after its entries |
| `cp -p a ha e` | two files; `cp -d a ha e` and `--preserve=links` give one file with two names |
| `cp la n`; `-P`, `-d`; `-L` | the file; the link; the file |
| `cp -rL d n` | what the links lead to; the dangling one is an error, exit 1, and the rest is copied |
| `cp -rH ld n` | the folder behind the operand; links in it stay links |
| `cp -p su n` | mode 4751 is kept; without `-p` it becomes 751 |
| `cp -p --no-preserve=timestamps`, `--preserve=mode,timestamps` | the options work from left to right |
| `cp -l a n`, `-lP la n`, `-lr d n` | a hard link; one to the link itself; folders are made and files linked |
| `cp -s a n`; `cp -s a e` | a symbolic link; `e/a: can make relative symbolic links only in current directory` |
| `cp a dang` | `not writing through dangling symlink 'dang'` |

**Divergences to state**, each with its own row where a test can have one:
- A named pipe, a socket and a device are still reported by name: no host operation
  makes one.
- No host operation changes the owner or the group. A user's own file that belongs to
  another of the user's groups gets the user's first group; with files of another
  user the mode is kept without its set-user and set-group bits, as GNU does when it
  may not change the owner. (Corrected 2026-12-29, `evt_4j90t4ktbyftp`.)
- Extended attributes and access lists are lost without a message
  (`evt_4j90t4ktbyftp`).
- `cp -a d/. .` ends with an error and exit 1, because the mode of the working
  directory cannot be set (`evt_1s2y46dkwmkjp`; `RT-FS-CHANGE-MODE-OF-THE-ROOT`).
- In one case with links, a source folder gets a newer access time than under GNU
  (`evt_1s2y46dkwmkjp`).
- `--preserve=context` and `-Z` as GNU on a system without SELinux.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every case of the table for these options, with exit, stderr, `-v` lines,
  and for each entry its kind, mode, size, times to the nanosecond, number of names
  and link text. Answers are recorded constants; no test runs a system tool.
- **AC-2.** Two names of one file in different folders of the tree, and in two
  operands, stay one file under `-a`.
- **AC-3.** A folder without write permission (`ro_d`) is copied with its entries and
  gets its mode at the end. If the copy fails between, no entry is left with more
  rights than its source has.
- **AC-4.** Random trees and options against GNU at review time, each operand inside
  the test's own folder (`COORDINATION.md` §12): no difference beyond the stated
  ones.
- **AC-5.** The time to copy a folder of 2,000 small files with `-a` is stated,
  beside that of `-r`; it is not more than twice that.
- **Mutations**, each red on a named row: times of a folder set before its entries;
  a link followed under `-a`; the second name copied as a file. CI is green.

## Stop

- A row needs a host operation that is not there.

Checks: 4 fired: each host operation named above was found in spec 38; `set_times`
is in `RT-FS-SET-TIMES`, which is in review. 3 fired: the page of `cp` was read for
its present options and divergences.
