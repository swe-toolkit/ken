---
id: APP-COREUTILS-SHUF
title: "The shuf client: write the lines of a file, the arguments or a range of numbers in random order, as GNU shuf 9.7 does, with a proof that nothing is lost or added"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Cycle 9, text slot (operator 2026-12-18). First client of Capability.System.Entropy among the tools. Steward-framed 2026-12-24; GNU 9.7 measured the same day."
---

# The shuf client

## Objective

A new tool, `examples/shuf/shuf.ken.md`, literate as `examples/sort/sort.ken.md`
is. With `LC_ALL=C`, `shuf [-n COUNT] [-r] [-z] [-o FILE] [FILE]`,
`shuf -e [ARG]...` and `shuf -i LO-HI` write what GNU `shuf` 9.7 can write, with
its messages and exit codes. The order is random; everything else is not.

## Fixed inputs

- **GNU's answers.** `/workspaces/ken/tmp/stw-shuf-gnu/measure.sh DIR` prints 60
  cases, with the output sorted; `out.txt` beside it holds them. It works only
  in a new folder under `DIR`. Among them:

| Command | Exit | Output, sorted, or message |
|---|---|---|
| `shuf g`, whose last line has no newline | 0 | `a`, `b`, each with a newline |
| `shuf -n 1 -n 0 f` | 0 | nothing: the smallest count wins |
| `shuf -n 99999999999999999999999 f` | 0 | every line |
| `shuf -i 2-1` | 0 | nothing |
| `shuf -i 3-1` | 1 | `shuf: invalid input range: '3-1'` |
| `shuf -r e`, an empty file | 1 | `shuf: no lines to repeat` |
| `shuf -r -n 0 e` | 0 | nothing |
| `shuf -i 1-3 -e` | 1 | `shuf: cannot combine -e and -i options` |
| `shuf h -o h` | 0 | `h` holds its own lines, reordered |

- **Randomness.** `random_bytes` in `Capability.System.Entropy` gives at most
  1024 octets a call, or `Err Unsupported`; `host_entropy` lifts it.
- **Sorting.** `Algorithm.Sorting.MergeSort` has the sort that `sort` uses, with
  its proofs. `Perm` is in `Data.Collections.Derived`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The tool, with the random draws separate from a pure step that takes them as an
argument. How the pure step works is the ring's choice; two demands bind it:

- **Every order is equally likely,** given uniform octets. No `mod` of a draw. If
  the method has a bias too small to remove, the text gives its size.
- **`-i LO-HI -n K` does not build the range.** `-i 1-1000000000000 -n 3`
  answers in the time `-i 1-1000 -n 3` takes, and gives three different numbers.

## Accepted divergences, each with its own row

- `--random-source` and the long options are refused as unknown options are.
- If the host has no entropy, the tool says so and exits 1.

## Acceptance

- **AC-1.** Rows for every case the script prints, in the interpreter: sorted
  stdout, stderr and exit, and the file for `-o`.
- **AC-2, proved in the tool's text.** For any list of draws, the pure step
  without `-n` and `-r` gives a permutation (`Perm`) of its input.
- **AC-3, the order is random.** With fixed draws, a row shows that each of the 6
  orders of three lines is reached. Mutation: ignore the draws; the row reddens.
- **AC-4.** 10,000 lines finish; the handoff gives the time beside `sort`'s on
  the same file. The handoff also gives the first native refusal, or that it
  builds. CI is green.

## Stop

- `random_bytes` cannot be used by a program that also reads files and writes to
  the console.

Checks: 4 fired: `shuf` needs entropy, console and files in one program; no landed
example uses the first with the other two, so it is the stop condition. 8 fired:
AC-1 alone would pass a tool that never reorders, so AC-3 has its own mutation.
