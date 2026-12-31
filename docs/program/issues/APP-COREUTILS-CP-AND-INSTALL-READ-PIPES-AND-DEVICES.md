---
id: APP-COREUTILS-CP-AND-INSTALL-READ-PIPES-AND-DEVICES
title: "cp and install refuse a pipe, a terminal or a device as an operand, so cp /dev/stdin f and cp f /dev/stdout do not work"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-ABSOLUTE-PATHS]
blocks: []
github: null
origin: "ergo-implementer evt_543k3q01erdd8, in APP-COREUTILS-ABSOLUTE-PATHS. GNU measured and Steward-framed 2026-12-31. L3b."
---

# cp and install copy what a pipe or a device gives

## Objective

`cp` and `install` read a SOURCE that is a named pipe, a terminal or a device from
front to back, and `cp` writes into such a DEST, as GNU 9.7 does. So
`cp /dev/stdin f`, `cp f /dev/stdout` and `install /dev/null f` work.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`, umask 022)

Recorded by `t.sh` and `u.sh` in `/workspaces/ken/tmp/stw-cppipe.fzEB/`. `p` is a
named pipe with a writer or a reader at its other end, `e` an old file.

| Command | GNU |
|---|---|
| `cp p n`, `cp p e`, `cp LINK-TO-p n`, `cp -p p n`, `cp -u p n` | copies the octets, exit 0 |
| `cp -b p e`, `cp --remove-destination p e` | copies; `-b` keeps `e~` |
| `cp -n p e` | does nothing, does not open the pipe, exit 0 |
| `cp -r p n`, `cp -a p n` | makes a new named pipe |
| `cp -r --copy-contents p n` | copies the octets |
| `printf hey \| cp /dev/stdin n` | `n` has the octets and the mode of the pipe, 600 |
| `cp /dev/null n`, `install /dev/null n` | an empty file |
| `install p n`, `… \| install -m 600 /dev/stdin n` | copies the octets; mode as stated |
| `cp f p`, also with `-f`, `-p`, `-r`, `-v` | writes into the pipe, which stays |
| `cp -n f p`, `cp -u f p` with `p` newer | does nothing, does not open the pipe |
| `cp -b f p`, `cp --remove-destination f p` | the pipe is replaced by a file; `-b` keeps `p~` |
| `cp f /dev/stdout`, `cp f /dev/null` | writes there, exit 0 |
| `cp p p` | `'p' and 'p' are the same file`, exit 1, nothing opened |
| `install f p`, `install -C f p` | the pipe is replaced by a file |

- **Ken today:** `not copying special file` and `not writing to special file`
  (`examples/cp/cp.ken.md`, `examples/install/install.ken.md`), before anything is
  opened. Both pages state it.
- **What exists:** `readNextChunk` and `writeNext` (`RT-FS-TRANSFERS-IN-ORDER`).
  Ken has no operation that makes a named pipe, a socket or a device, so
  `cp -r p n`, `cp -a p n` stay refused, with their message and their statement.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Each command of the table that Ken can do gives GNU's octets, modes,
  messages and exit, as recorded rows. No row uses the machine's own tools.
- **AC-2.** The check after opening stays: the file that is opened is the one that
  was looked at. A row swaps the pipe for a link between the two steps, for SOURCE
  and for DEST, as the landed rows do for a regular file.
- **AC-3.** A copy from a pipe of 1 MiB uses the memory of a copy of 64 KiB, and does
  not wait for the end of the input before it writes.
- **AC-4.** A copy that fails in the middle of a pipe ends with 1 and names the
  operand; what GNU leaves behind, Ken leaves behind.
- **AC-5.** The entries on both pages shrink to the kinds of file that Ken cannot
  make.
- **Mutation.** Reading by position again: AC-1 is red for a pipe. The check after
  opening left out: AC-2 is red. CI is green.
- **Native clause:** the handoff gives the first native refusal, or that it builds,
  or that the build did not finish with the time.

## Stop

- The repair needs a new host operation.

Checks: 4 fired: the two operations are in the candidate of RT-FS-TRANSFERS-IN-ORDER.
6 fired: 34 commands recorded; sockets and block devices were not, since a test may
not make them.
