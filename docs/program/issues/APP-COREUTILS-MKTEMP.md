---
id: APP-COREUTILS-MKTEMP
title: "Add mktemp: make a new private file or directory under a random name and print the name"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-FS-CREATE-PRIVATE-ENTRY]
blocks: [APP-COREUTILS-TOUCH]
github: null
origin: "Operator 2026-12-18: coreutils cycle, filesystem slot. Steward measured GNU mktemp 9.7 here, LC_ALL=C, 2026-12-28. Steward-framed 2026-12-28."
---

# mktemp

## Objective

A new literate tool, `examples/mktemp/mktemp.ken.md`, that makes a temporary file or
directory as GNU `mktemp` does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**All 70 measured cases** are in `/workspaces/ken/tmp/stw-mktemp-gnu2.Vqqg/out.txt`,
made by `m.sh` beside it: command, exit, both streams, and mode and name of what was
made. The fixture has a file `f`, directories `d` and `t`, and `TMPDIR=t`. Take the
rows from there. The ones that shape the tool:

**Command line.**
`mktemp [-duqt] [-p DIR] [--tmpdir[=DIR]] [--suffix=TEXT] [TEMPLATE]` with the long
names of these options.

| command | result |
|---|---|
| `mktemp`, `mktemp -d` | `t/tmp.` and ten random characters; mode 600, 700 |
| `mktemp aXXXb` | the X's before the ending are replaced: `aMkyb` |
| `mktemp aXXXbXXXXc` | only the last run of X's: `aXXXbmPJOc` |
| `mktemp --suffix=.c aXXXX` | `ajVuo.c` |
| `mktemp -p d aXXXX`, `-t aXXXX` | in `d`; in `TMPDIR`, also with `-p d -t` |
| `mktemp -u none/aXXXX` | prints a name and makes nothing |
| `umask 277; mktemp -d aXXXX` | mode 500 |

**Errors**, each `mktemp: ` and exit 1:

| command | text |
|---|---|
| `mktemp aXX` | `too few X's in template 'aXX'`, also with `-q` |
| `mktemp aXXXb/c` | `invalid suffix 'b/c', contains directory separator` |
| `mktemp --suffix=.c aXXXXb` | `with --suffix, template 'aXXXXb' must end in X` |
| `mktemp -p d /aXXXX` | `invalid template, '/aXXXX'; with --tmpdir, it may not be absolute` |
| `mktemp -t x/aXXXX` | `invalid template, 'x/aXXXX', contains directory separator` |
| `mktemp none/aXXXX` | `failed to create file via template 'none/aXXXX': No such file or directory`; silent with `-q` |
| `mktemp aXXXX > /dev/full` | `write error: No space left on device`, and the file is gone |

**The random part** uses the 62 letters and digits of ASCII. A name that is taken is
not an error: the tool draws another one. The page states the bound on the draws.

**Divergence to state**, with its own row: a path outside the working directory is
refused, so `mktemp` without `TMPDIR`, which means `/tmp`, makes nothing and exits 1.
`-u` still prints such a name. The standing list for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every row matches GNU's exit, stderr, mode, directory, length and
  character set of the name in `ken run`. Expected answers are recorded constants; no
  test runs a system tool.
- **AC-2.** The octets of the random part are drawn so that each of the 62
  characters is equally likely; the page says how, and a law covers the step from
  octets to characters.
- **AC-3.** A row in which every name but one is taken ends with that one name, or
  with the stated error when the bound is reached.
- **AC-4.** One native build is tried with `mktemp aXXXX`. The handoff gives the
  first refusal, or that it builds, or that it did not finish and the time.
  Beside it, no page says that `readlink` or `realpath` is refused natively: both
  build once `RT-NATIVE-READLINK-LINK-TEXT` has landed. The "Authoring findings" of
  `examples/ln/ln.ken.md` still say so.
- **AC-5.** Mutations, each red on a named row and green on restore: a taken name
  is overwritten; the file is left behind after a write error; the first run of X's
  is replaced. CI is green.

## Stop

- A row needs a host operation that is not there.
