---
id: APP-COREUTILS-CP-KEEPS-A-FILE-NAMED-THROUGH-A-LINK
title: "cp --remove-destination destroys a file that is copied onto itself through a linked folder, and exits 0"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP-AND-INSTALL-SET-OWNERS]
blocks: [APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES, APP-COREUTILS-RUN-AS-ROOT]
github: null
origin: "Adversary evt_1ejpk45q879xe on UNION-65-B (10e8e51a0). Reproduced by the Steward with GNU 9.7 and Ken, and framed 2026-12-30. L3b."
---

# cp keeps a file that it was told to copy onto itself

## Objective

`cp` never destroys the only copy of a file because the source was named through a
link to a folder. Where GNU says that source and copy are the same file, Ken does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`; Ken's UNION-65-B build)

`f` is a file with text, `l` a link to `.`. `run.sh KEN [REPO]` and `out.txt` stand
in `/workspaces/ken/tmp/stw-cplose.6Kbr/`.

**`f` has one name.** GNU's message is `'l/f' and './f' are the same file`.

| Command | GNU | Ken |
|---|---|---|
| `cp -s --remove-destination l/f .` | the message, exit 1, `f` untouched | exit 0; `f` is a link to itself, **the text is gone** |
| `cp --attributes-only --remove-destination l/f .` | the same | exit 0; `f` is **empty** |
| `cp --remove-destination l/f .`, and with `-u` | the same | exit 0; the text stays (without `-u` in a new file) |
| `cp -r -s --remove-destination l/f l` | the same, with `'l/f' and 'l/f'` | exit 0; **the text is gone** |
| `cp -l --remove-destination l/f .` | exit 0, `f` untouched | the same |
| `cp -b --remove-destination l/f .` | `cannot open 'l/f' for reading`, exit 1, `f` put back | exit 0; the text stays |

**`f` has a second name `g`.** The text always survives in `g`.

| Command | GNU | Ken |
|---|---|---|
| `cp -s --remove-destination l/f .` | makes the link to itself, exit 0 | the same |
| `cp --remove-destination l/f .` | `cannot open 'l/f' for reading`, exit 1, **`f` is gone** | exit 0; `f` is a new file with the text |
| `cp --attributes-only --remove-destination l/f .` | the same, **`f` is gone** | exit 0; `f` is empty |

- **Cause.** `is_needed` in `examples/cp/cp.ken.md` asks `is_same_entry`, and that
  looks at the folder of the source with `holder`, which does not follow a link.
  With one name no look at folders is needed: the same file is the same entry.
- **`ln`, `mv` and `install`** refuse the same shapes and leave `f` alone
  (Adversary).
- **A smaller one:** `cp -r --copy-contents --keep-directory-symlink
  --remove-destination s/d t`, where `t/d` is a link to a folder. GNU says
  `cannot overwrite non-directory 't/d' with directory 's/d'`, Ken fills the folder
  behind the link (Adversary; I have not run it).

If a fixed input is false on the landed base, stop and report the mismatch.

## Decided

- **One name:** as GNU, but for `-b`, where GNU fails in its own backup. Ken's
  answer stays there, and the page says so.
- **A second name, without `-s`:** Ken does not copy GNU's loss of `f`. It says that
  the two are the same file, exits 1 and leaves `f` alone, with and without
  `--attributes-only`. One line on the page.

## Acceptance

- **AC-1.** Each command of the two tables has a row that compares exit code,
  message, and `f` afterwards: kind, mode, time and text. Rows also for a source
  `l/sub/f`, for a link to another folder that holds the target (`cur/f cur`), for
  `--parents`, and for a second source after the refused one.
- **AC-2.** What GNU allows still works: `--remove-destination` between two names of
  one file in different folders, and from a file onto a link to it. A row each.
- **AC-3.** The smaller one answers as GNU, and the page's table of options says it.
- **AC-4.** Mutations: `holder` in place of the number of names turns a row with one
  name red; the refusal left out for a second name turns one red.
- **AC-5.** Generated commands over `-s`, `-l`, `-b`, `-u`, `-n`, `-f`, `-r`,
  `--attributes-only`, `--parents` and `--remove-destination`, with sources and
  targets named through links, for files with one and with two names: no case in
  which GNU keeps the text and Ken does not. Commands stay in the test's own folder
  (`COORDINATION.md` §12). The handoff gives the number of commands.
- **AC-6.** The other rows of `cp` stay as they are. CI is green.

## Stop

- `cp` cannot learn the number of names from the look it already makes.

Checks: 7 fired: all commands of the tables were run with GNU and with Ken; the
tables are what they printed. 3 fired: the three sister tools were run by the
Adversary on the same shape.
