---
id: APP-COREUTILS-TOUCH
title: "Add touch: set the times of files, and make those that are missing"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-FS-SET-TIMES, APP-COREUTILS-MKTEMP]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle, filesystem slot. Steward measured GNU touch 9.7 here, LC_ALL=C, TZ=UTC0, 2026-12-29. Steward-framed 2026-12-29."
---

# touch

## Objective

A new literate tool, `examples/touch/touch.ken.md`, that sets the times of files and
makes missing ones as GNU `touch` does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`, `TZ=UTC0`)

**All 171 measured cases** are in `/workspaces/ken/tmp/stw-touch-gnu.MWzF/`:
`table.txt` has one line for each (command, exit, stderr, what changed), `t.sh` makes
the fixture, `cases.txt` lists the commands. In `out.txt` the access time of `d` and
of the links moves because the listing reads them; `table.txt` leaves that out. Take
the rows from there. The ones that shape the tool:

**Command line.**
`touch [-acfhm] [-r FILE] [-t STAMP] [-d DATE] [--time=WORD] FILE...`
with the long names of these options.

| command | result |
|---|---|
| `touch new` | an empty file, mode 666 less the umask, both times now |
| `touch dang`, a link to a missing name | makes that name |
| `touch -a -d @5 new` | access time 5, modification time now |
| `touch -c new`, `-c none/new` | nothing, exit 0; `-c f/new` is an error |
| `touch -h new` | an error, makes nothing |
| `touch -h lf` | the times of the link itself |
| `touch -r lf`, `touch -h -r lf` | the times of the file; of the link |
| `touch zero`, a file of mode 0 that the user owns | exit 0 |
| `touch none/a f` | an error for the first, `f` is done, exit 1 |

**A date.**

| form | rule |
|---|---|
| `-t [[CC]YY]MMDDhhmm[.ss]` | `69` to `99` mean 19xx, `00` to `68` mean 20xx; no year: this one; second 60 counts as the next minute, 61 is refused |
| `-d @N`, `-d @N.F` | sign allowed, `,` for `.`; digits after the ninth are cut |
| `-d YYYY-MM-DD[(T or space)hh:mm[:ss[.F]]][zone]` | zone `Z`, `UTC`, `+hh`, `+hh:mm`, `+hhmm`, also after a space; second 60 is refused |
| `-d` twice, `-t` twice | the last one |
| `-t` with `-r` or with `-d` | `cannot specify times from more than one source`, and the `Try` line |

**Errors**, each `touch: ` and exit 1:

| command | text |
|---|---|
| `touch none/new`, `nx/i`, `f/new` | `cannot touch 'none/new': ` and the reason |
| `touch f/`, `new/`, `-h new` | `setting times of 'f/': ` and the reason |
| `touch -r none f` | `failed to get attributes of 'none': ` and the reason |
| `touch -t 202002300304 f` | `invalid date format '202002300304'` |

**An existing file is never emptied**, also not when another process makes it between
the look and the creation. The tool uses `CreatePolicy.CreateOrKeep`, which also
makes the target of a dangling link, and goes on to set the times when the name is a
folder.

**Divergences to state**, each with its own row:
- `touch -` sets the times of standard output. No host operation does that; it is
  refused and makes no file named `-`.
- Other spellings of a date (`now`, `yesterday`, an empty one, `20200102`, `-d` with
  `-r`) are refused with GNU's text for a date that it cannot read.
- Without a zone in the date only UTC is known, as the page of `date` says: another
  `TZ` is an error for such a date, and none for `-d @N` or one with a zone.
- `MMDDhhmm` as the first operand is always a file name; GNU reads it as a date if
  `_POSIX2_VERSION` is old enough.
- The standing list for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every row matches GNU's exit, stderr, new entries and their mode and
  size, and both times to the nanosecond in `ken run`. For "now" the row checks that
  the time lies between a reading of the coarse clock before the run and one of the
  ordinary clock after it. Expected answers are recorded constants; no test runs a
  system tool.
- **AC-2.** A law covers the way from a stamp to an `Instant`: the date that
  `Data.Time.CivilDate` gives for that `Instant` is the date that was written.
- **AC-3.** "Now" reaches the host as `FileTime.Now`, not as a time that the tool has
  read, so that a user who may write a file of another owner can touch it. A row
  looks at the request.
- **AC-4.** One native build is tried with `touch new`. The handoff gives the first
  refusal, or that it builds, or that it did not finish and the time.
- **AC-5.** Mutations, each red on a named row and green on restore: `-a` and `-m`
  are swapped; an existing file is emptied; `-h` follows the link; year `69` means
  2069. CI is green.

## Stop

- A row needs a host operation that is not there.

Checks: 4 fired: `set_times`, `set_entry_times`, `CreateNew` and `file_metadata`
cover every row but `touch -`, by the text of spec 38 in `RT-FS-SET-TIMES`; that
package has not landed.
