---
id: APP-COREUTILS-SORT-DROP-IN
title: "The rest of GNU sort 9.7: floating numbers, random order, --debug and --files0-from. With it the sort tool is a drop-in replacement"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-SORT-KEYS-AND-MODES]
blocks: [APP-COREUTILS-SORT-OLD-FORMS]
github: null
origin: "Second part of the parity slot for sort (operator 2026-12-18, 2026-12-22). Steward-framed 2026-12-28; GNU 9.7 measured the same day."
---

# sort as a drop-in replacement

## Objective

`examples/sort/sort.ken.md` has every option of `sort --help`, and with `LC_ALL=C` it
writes what GNU `sort` 9.7 writes, with its messages and exit codes.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-sort-gnu.vguy/out.txt`, made by `m.sh`
  beside it. What is easy to miss:

| Command | Exit | Output or message |
|---|---|---|
| `sort -g g` | 0 | lines without a number, then `nan`, then `-inf` and the numbers; `0x10` and `1e3` are numbers |
| `sort -R --random-source=f s1` | 0 | the same file gives the same order; equal lines stay together |
| `sort -R --random-source=z -u s1` | 2 | `sort: 'z': end of file`: the source must hold enough octets |
| `sort --files0-from=names0` | 2 | `sort: names0:2: invalid zero-length file name` |
| `sort --files0-from=e` | 2 | `sort: no input from 'e'` |
| `sort --files0-from=names -c` | 2 | the second name is an extra operand |
| `sort --debug -k2n f` | 0 | a line of `_` under each key, and warnings on stderr |
| `sort --debug -c f`, `--debug -o O f` | 2 | incompatible |

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- `-g`, `-R`, `--random-source`, `--debug`, `--files0-from` and
  `--sort=general-numeric` and `--sort=random`, each with its unique beginnings.
- `-g` compares the numbers exactly as written, without rounding. A number that GNU
  takes as infinite or as zero is so here too.
- `-R` orders by a function of the key and of random octets, so that lines with equal
  keys stay together. Without `--random-source` the octets come from `random_bytes`.
- The proof of the first part covers these orders too. No new axiom.

## Accepted divergences, each with its own row

- Those of the first part.
- `-g`: GNU rounds to its `long double`, so two numbers that differ only beyond it
  are equal there and not here. A number too large for it is infinite there.
- `-R`: the order for a given source is the tool's own.

## Acceptance

- **AC-1.** Rows for every remaining command of `cases`, in the interpreter. For `-R`
  the rows state that the lines are those of the input, that equal keys stay
  together, that one source gives one order, and that two sources give two.
- **AC-2.** Mutations, each red on a named row: `nan` is placed last; `-R` compares
  the lines after an equal hash of different keys as equal; `--debug` marks the key
  without the leading blanks that count.
- **AC-3.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- `-g` needs a new host operation or a new primitive.

Checks: 4 fired: `Capability.System.Entropy` exports `random_bytes`, which
`shuf` uses.
