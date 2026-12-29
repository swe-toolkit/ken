---
id: APP-COREUTILS-CP-REPLACING
title: "cp for parity, part 2: what happens to the file that is there, and the rest of the options (-f, -i, -u, -b, -S, --remove-destination, -t, -T, --parents)"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES]
blocks: [APP-COREUTILS-CP-PIPE-AND-PASSED-DIRECTORIES]
github: null
origin: "Operator 2026-12-18 and 2026-12-22: one landed tool brought to feature parity with the original. Steward measured GNU cp 9.7 here, 2026-12-29. Steward-framed 2026-12-29."
---

# cp: the target that exists

## Objective

`examples/cp/cp.ken.md` takes every option of GNU `cp`, so that it is a drop-in for
the original apart from the divergences that its page states.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`, `TZ=UTC0`)

The cases are in the same folder as those of part 1,
`/workspaces/ken/tmp/stw-cp-gnu.kSbo/`.

| command | result |
|---|---|
| `cp -f b ro` | the file that cannot be opened is removed and made again |
| `cp --remove-destination b la` | the link goes, a file takes its place |
| `cp -i b a` | `cp: overwrite 'a'? ` on standard error; anything but yes: exit 1 |
| `-i` and `-n` | the last one counts; `-f` changes neither |
| `cp -u`, `--update=older`, `=all`, `=none`, `=none-fail` | by the modification time; `none-fail` says `not replacing 'old'`, exit 1 |
| `cp -b b a` | the old file is renamed to `a~`, so its other names keep the old text |
| `-S .bak`, `--backup=numbered`, `VERSION_CONTROL`, `SIMPLE_BACKUP_SUFFIX` | the name of the old file; `-S` alone turns backup on |
| `cp -bn b a`; `cp -ls a n`; `cp -t e -T a` | GNU's text for options that exclude each other |
| `cp -bf a a`; `cp -b a ha` | a backup, although both are the same file |
| `cp -t DIR`, `-T`, `--parents` | as in the table of cases |
| `cp --parents -v d/s/y e` | also the folders that are made: `d -> e/d` |
| `--sparse`, `--reflink`, `--attributes-only`, `-x`, `--debug` | see the cases; what cannot be done is stated as a divergence |

- Short beginnings of long options work as in GNU, with its text for an ambiguous
  one.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every case of the folder that part 1 does not hold, compared as there.
- **AC-2.** Without a stated reason, no file that existed is lost: after every
  failing command of the rows, each old text is still under its name or its backup
  name. A row interrupts a copy that replaces a file by `-b` and by
  `--remove-destination`.
- **AC-3.** Random commands against GNU at review time, with two names of one file,
  links to files and to folders, and every pair of the options above, inside the
  test's own folder (`COORDINATION.md` §12): no difference beyond the stated ones.
- **AC-4.** The page lists every option of `cp --help` as done or as a divergence.
- **Mutations**, each red on a named row: the backup is made after the copy; `-u`
  compares the wrong way; `-f` removes a file that can be opened. CI is green.

## Stop

- A row needs a host operation that is not there.

Checks: 4 fired: `rename_file` and `remove_file` exist for the backup and for `-f`.
