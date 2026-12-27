---
id: APP-COREUTILS-DD-APPEND-KEEPS-OTHER-WRITES
title: "dd oflag=append overwrites what another program appends to the file while dd runs, and reports success"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-DD]
blocks: []
github: null
origin: "Adversary evt_4e7gsfmy4tgc5 on UNION-25 (806f68478). Steward-framed 2026-12-27."
---

# `dd oflag=append` keeps what others append

Merged as `4107e6c0f03fc5348e5acd5443f413345087cc1f` (PR #6510).

## Objective

With `oflag=append`, every octet that another program appends while `dd` runs is
still in the file afterwards, as with GNU.

## Fixed inputs

- **The loss:** `(echo 'dd one'; ...; echo 'dd two') | dd of=log oflag=append
  conv=notrunc bs=64`. While the pipe waits, another program appends
  `other program`. GNU 9.7 keeps the line. Ken's `dd` writes `dd two` over it and
  exits 0. Script:
  `/workspaces/ken/tmp/adversary-scratch/dd-append-overwrites/run.sh`.
- **Where:** `write_block` in `examples/dd/dd.ken.md` writes at an offset that it
  counts itself, from the size of the file before the copy. The page says "every
  write goes to the end of the file, as the system does it".
- **`append_file`** (`Capability.Filesystem.Authority`) appends one piece by name;
  `tee -a` uses it for this reason. No `ResourceOpenMode` opens for appending.
- **A small one:** `dd bs=5 skip=2 iflag=skip_bytes count=2 < f` on a file warns
  "partial read (2 bytes); suggest iflag=fullblock". GNU warns only when the input
  is a pipe.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A row runs the script above beside GNU: `log` is the same. A second row
  has two `dd oflag=append` that write to one file at once: no line of either is
  lost.
- **AC-2.** `append_file` finds the file by its name at each write. If the name is
  given to another file meanwhile, GNU goes on with the old file. Measure what Ken's
  `dd` does then, state it on the page, and give it a row. It must lose no octet
  that it reported as written. Accepted, each stated with a row: `dd` goes on in
  the file that has the name; it makes a removed file again; and a file that may no
  longer be written ends in a plain message and exit 1.
- **AC-3.** `oflag=append` with `seek=`, with and without `conv=notrunc`, and on a
  file that does not exist equals GNU.
- **AC-4.** `dd` never gives the warning above where GNU does not. The tool cannot
  tell a file from a pipe on standard input
  (`RT-CONSOLE-STANDARD-INPUT-METADATA`), so from a pipe the warning for a block
  that the tool itself shortened may be missing, stated with a row.
- **Mutation.** Writing at the counted offset again turns AC-1 red. CI is green.

## Stop

- It needs a host operation that opens for appending. Then say what `append_file`
  cannot do, to the Steward and the Architect.

Checks: 4 fired: `append_file` exists and `tee` uses it. 9 fired: the same script
runs GNU and Ken, and only Ken loses the line.
