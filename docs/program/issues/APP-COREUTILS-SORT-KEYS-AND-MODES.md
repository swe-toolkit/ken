---
id: APP-COREUTILS-SORT-KEYS-AND-MODES
title: "The sort tool knows -n, -r and -u, and 64 KiB take it minutes and a gigabyte. Give it keys, separators, the orders of GNU sort 9.7, check, merge and output files, with GNU's messages, and let time and memory grow as a sort should"
status: active
owner: ergo
size: L
tier: T1
gate: architect
depends_on: [APP-COREUTILS-TR-DROP-IN]
blocks: [APP-COREUTILS-SORT-DROP-IN]
github: null
origin: "Parity slot (operator 2026-12-18, 2026-12-22: one landed tool to feature parity), after ln. Steward-framed 2026-12-28; GNU 9.7 measured the same day. First of two parts; the second is APP-COREUTILS-SORT-DROP-IN."
---

# sort: keys, orders, check, merge and output files

## Objective

With `LC_ALL=C`, `examples/sort/sort.ken.md` writes what GNU `sort` 9.7 writes, with
its messages and exit codes, for every option except `-g`, `-R`, `--random-source`,
`--debug` and `--files0-from`. Those come in `APP-COREUTILS-SORT-DROP-IN` and are
refused plainly until then.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-sort-gnu.vguy/out.txt`, 300 commands,
  made by `m.sh` beside it from the list `cases`. The script works only in a new
  folder under its own. What is easy to miss:

| Command | Exit | Output or message |
|---|---|---|
| `sort -k2b,2 f` | 0 | `b` counts for the end of the key where it stands, not for both |
| `sort -k2nr -r f` | 0 | a key with letters of its own takes none of the global ones; `-r` then turns only the last comparison |
| `sort -k1,1r -u f` | 0 | the first line read of each group stays |
| `sort -k1.0 f` / `-k1,1.0 f` | 2 / 0 | a zero is refused at the start of a key and means the end of the field at its end |
| `sort -k99999999999999999999 f` | 0 | a number that is too large is a very large one |
| `sort -t '\0' f` | 0 | the NUL octet; `'\t'` is refused as two characters |
| `sort -di d` | 0 | allowed together; `-dn` is `options '-dn' are incompatible` |
| `sort -h h` | 0 | `10K` before `2M`: the letter counts before the digits |
| `sort -V v` | 0 | the empty line, `.`, `..`, names with a dot in front, `~`, then the rest |
| `sort --check=q f` | 1 | a unique beginning of a word is taken; `x` is exit 1 with the list of words |
| `sort -cu s1` | 1 | an equal neighbour is a disorder |
| `sort -o f f`, `sort -o f -m s1 f` | 0 | a file may be read and written |
| `sort -o O none` | 2 | `O` is not touched: inputs are looked at first |
| `sort -z z`, `sort nn` | 0 | the last line gets its end if it has none |
| `sort --batch-size=1 f` | 2 | a message of two lines |

- **What is there.** The page sorts with the catalog's `merge_sort` and proves its
  orders fit for it. `Data.Text.Translate`, `cut`, `tr` and `uniq` have option
  parsing, quoting, line reading in pieces and the record of lost output.
- **Time and memory.** The page states for its debug build 158 s and 965 MiB for
  64 KiB, 265 s with `-n`, and about 13 KiB for each octet of input, which it puts in
  `Data.Text.Lines.lines`. An optimized `ken` of 2026-12-28 needed 13.3 s of
  processor time for an empty file, and did not finish 64 KiB with `-n` in 100 s on a
  busy machine.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- **Options:** `-b -d -f -i -n -h -M -V -r -k -t -s -u -z -c -C -m -o`, `--sort`,
  `--check`, `--help`, `--version`, and every long name with its unique beginnings.
  `-S`, `-T`, `--parallel`, `--batch-size` and `--compress-program` are checked as
  GNU checks them and change nothing else.
- **One order, built from the options:** a list of keys, then the last comparison of
  whole lines unless `-s` or `-u`. Proved: it is total and transitive for every list
  of keys, so `merge_sort_agrees` holds for it, and equal lines keep their order.
  No new axiom.
- **`-m` merges** and gives GNU's result for inputs that are not sorted too.
- **The input is read in pieces, and a line is held as one value of `Bytes`,** not as
  a list of octets. A key is read once for each line, not at each comparison.
- **`-o` writes only after all input is read,** and an earlier error leaves the file
  as it was.
- What another tool can use, such as the order of versions, goes into a catalog
  module with its laws.

## Accepted divergences, each with its own row

- The standing list for coreutils tools, and `--help` and `--version` with the
  tool's own text.
- All input is in memory; nothing is written to a temporary directory.
- A path outside the working directory is refused, also for `-o`.

## Acceptance

- **AC-1.** Rows for every command of `cases` that names no option of the second
  part, in the interpreter: stdout, stderr, exit and the files that change.
- **AC-2.** Time and memory for 64 KiB and 128 KiB of lines of about 32 octets,
  without options, with `-n` and with `-k2,2n -k1,1`, as processor time and peak
  memory less those of an empty file. Doubling the input takes at most 2.5 times as
  long, and each octet of input costs at most 1 KiB. A row holds the second bound.
- **AC-3.** `sort -o f f` with a write that fails, and with an input that is missing:
  what `f` holds afterwards is what GNU leaves there.
- **AC-4.** Mutations, each red on a named row: the last comparison is left out; a
  key takes the global letters although it has its own; `-u` keeps the last line of a
  group; `-h` compares the digits before the letter; `-c` accepts equal lines under
  `-u`.
- **AC-5.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- The bounds of AC-2 need a change of the runtime. Then hand off the rest, with the
  measurement that shows where the time or the memory goes.

Checks: 3 fired: `examples/sort` is named by its test `cat_coreutils_sort`, the read
sets and the page; `Algorithm.Sorting.MergeSort` has other clients, which keep what
they import. 4 fired: files are created and renamed by operations that `cp` and `mv`
use; no new host operation is needed.
