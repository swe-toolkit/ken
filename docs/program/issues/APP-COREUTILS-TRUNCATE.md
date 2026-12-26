---
id: APP-COREUTILS-TRUNCATE
title: "The truncate client: set, grow or shrink the length of files, by number, by a relative size or by the size of another file, as GNU truncate 9.7 does"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CP, APP-COREUTILS-FOLLOW-LINKS]
blocks: []
github: null
origin: "Cycle 11, filesystem slot (operator 2026-12-18). Steward-framed 2026-12-25; GNU 9.7 measured the same day."
---

# The truncate client

## Objective

A new tool, `examples/truncate/truncate.ken.md`, literate as `examples/cp/cp.ken.md`
is. With `LC_ALL=C`, `truncate [-c] [-s SIZE] [-r RFILE] [--] FILE...` writes what
GNU `truncate` 9.7 writes, exits as it does, and leaves the same files.

## Fixed inputs

- **Operations.** Open with `ResourceWriteCreate CreateOrKeep`, which creates a
  missing file and keeps an existing one's contents, then `setLength`
  (`38-ffi-io.md`; `examples/tree_mirror` calls it). `-c` must not create.
- **GNU's answers.** 79 commands with output, exit and the files afterwards are in
  `/workspaces/ken/tmp/stw-truncate2.Mv0h/out.txt`; `run.sh` beside it makes them.
  They ran with umask 0, so the modes of new files there are 666. Among them, from
  `f` of 10 octets and `g` of 3:

| Command | Result |
|---|---|
| `-s +5`, `-s -3`, `-s -30` | 15, 7 and 0 octets |
| `-s '<4' f g`, `-s '>4' f g` | `f` 4 and `g` 3; `f` 10 and `g` 4 |
| `-s /4 f g`, `-s %4 f g` | `f` 8 and `g` 0; `f` 12 and `g` 4 |
| `-s +4 -s 5 f` | 15: the sign of the first stays, the number of the last counts |
| `-r g -s +2 f` | 5; `-r g -s 4` is refused, exit 1 |
| `-s 1b`, `1B`, `0x4`, `4K+1` | `Invalid number`, exit 1, nothing changes |
| `-s 8E f` | `Invalid number: '8E': Value too large for defined data type` |
| `-s 4 f d g`, `d` a directory | changes `f` and `g`, reports `d`, exit 1 |
| `-c -s 4 new` | creates nothing, exit 0 and no message |

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- `-o` and long options are refused as unknown options are.
- An absolute operand, and a link that leads out of the directory, are refused.
- **A relative size reads the present length by name**, before the file is opened,
  until `RT-FS-METADATA-OF-AN-OPEN-FILE` lands. The text says what another process
  can change in between. It needs no row.
- The standing list of divergences (`evt_3bjbtwcp2k4n4`) applies.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for each command in that file that is
  not a stated divergence: stdout, stderr, exit, and length and contents afterwards.
- **AC-2.** The reader of SIZE and the function from the present length to the new one
  have no effects. A row compares them with GNU for every sign, with 0, 1, 4 and
  2^63 - 1, and for every suffix that GNU takes.
- **AC-3, the safety row.** A refused SIZE, a missing operand and an unknown option
  each leave every named file as it was and create none.
- **AC-4.** Mutations, each red in a named row: open with `CreateOrTruncate`; round
  `/4` up; let `-c` create the file. CI is green.

## Stop

- A file loses octets that GNU keeps, in any case not stated above.

Checks: 4 fired: `CreateOrKeep` is a constructor of `CreatePolicy` in the prelude, and
a landed program calls `setLength`. 3 fired: no other node or example names
`truncate`. 8 fired: opening with `CreateOrTruncate` gives the right length but zeros
for contents, so AC-1 compares the contents.
