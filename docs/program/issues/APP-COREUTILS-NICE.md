---
id: APP-COREUTILS-NICE
title: "No coreutils tool of Ken runs a command with a lower priority. Build examples/nice"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-HOST-NICENESS, APP-COREUTILS-TIMEOUT]
blocks: [APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND, APP-COREUTILS-RUN-AS-ROOT]
github: null
origin: "Operator 2026-12-18: coreutils cycle, process slot. Steward measured GNU nice 9.7 and framed it 2026-12-30. L3b."
---

# nice

## Objective

`examples/nice/nice.ken.md` (literate) runs `nice [OPTION] [COMMAND [ARG]...]` with
GNU 9.7's exit codes, output and messages in the C locale.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

58 commands and their answers: `/workspaces/ken/tmp/stw-nice.rBib/gnu1.txt` and
`gnu2.txt`. The ones that are easy to miss:

| Command | Answer |
|---|---|
| `nice` | its own value, exit 0 |
| `nice CMD` | adds 10 |
| `nice -5 CMD`, `-+3`, `-n5`, `--adjustment=5`, `--adj 5` | adds the number |
| `nice -3 -4 CMD`, `-n 2 -5`, `-n x -n 3` | the last one counts, and only it is checked |
| `nice -n 5` without a command | `a command must be given with an adjustment`, exit 125 |
| `nice -n 0x5`, `1.5`, `4x`, an empty one | `invalid adjustment '0x5'`, exit 125 |
| `nice -n 99999999999999999999 CMD` | 19 |
| `nice -n -1 CMD` without privilege | `cannot set niceness: Permission denied`, and the command runs |
| `nice nosuch`, `nice /tmp` | 127, 126 |
| a command that a signal ends | 128 and the signal's number |

- **What to take:** `examples/env` and `examples/timeout` find a command by `PATH`,
  start it, hand on its standard streams and give its exit code. The option reader
  and the messages come from the catalog as in those two.
- **One difference by design:** GNU becomes the command. Ken starts a child and
  waits. `env` states this already; state it in the same words.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The commands of the record match GNU in exit and both streams, from any
  niceness that the test itself has. Differences on the standing list may be stated.
- **AC-2.** The command sees the new value: a row reads it from the child.
- **AC-3.** Mutations, each red in its row: the first number counts; a refusal of the
  system ends the tool; the exit code of the command is lost.
- **AC-4.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish, with the time. CI is green.

## Stop

- The tool needs another host operation than `RT-HOST-NICENESS` gives.

Checks: 4 fired: `env` and `timeout` are on main and start a child found by `PATH`.
6 fired: the 58 commands were run here with GNU 9.7 as a user without privilege.
