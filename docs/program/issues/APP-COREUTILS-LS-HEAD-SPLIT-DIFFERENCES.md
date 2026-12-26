---
id: APP-COREUTILS-LS-HEAD-SPLIT-DIFFERENCES
title: "ls lists a link that leads through a file and exits 0, head and split refuse the size suffix D, and head reads its input for a count that GNU does not read for"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-FOLLOW-LINKS, APP-COREUTILS-HEAD-DROP-IN]
blocks: []
github: null
origin: "Adversary evt_1rg3ne2wxy3x7 on landings 3eb3b53eb and c824d2a05; GNU's side measured again by the Steward. Framed 2026-12-25."
---

# Three differences from GNU in ls, head and split

## Objective

The commands below give GNU's output, messages and exit status. `head` is the
tool chosen for full parity, so its two differences may not stay as stated
ones.

## Fixed inputs (main `3eb3b53eb`, coreutils 9.7)

1. **`ls lk lx`, with `f` a file, `lk -> f/` and `lx -> f/x`.** GNU prints
   `ls: cannot access 'lk': Not a directory`, the same for `lx`, and exits 2.
   The tool lists both names and exits 0. `ls.ken.md:313` sends
   `NotDirectory` to `file_or_missing`, where `file_metadata` describes the
   link itself and succeeds. For a dangling link and a link to itself GNU does
   list the name.
2. **`head -c 1KD f` and `split -b 1KD f z`.** GNU reads `1KD`, `1kD` and
   `1MD` as `1KB`, `1kB` and `1MB`; `1D`, `1bD` and `1KiD` are invalid. The
   tools refuse all six. `in_units` (`head.ken.md:611`, `split.ken.md:583`)
   takes only `iB` and `B`.
3. **`head -n -18446744073709551615 d`, with `d` a folder.** GNU reads nothing
   and exits 0. The tool reads, reports `Is a directory` and exits 1. With
   9223372036854775808 both report the error. The same holds for `-c`.

Script: `/workspaces/ken/tmp/adversary-scratch/ls-link-through-file/run.sh`. If
a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The three repairs. The text of `ls` names the third kind of link beside the
two that it describes. First compare the neighbours of case 3 with GNU: the
exact count at which it stops reading, for `-n` and `-c`, with one and with
several operands.

`tail` in `examples/` is not in scope unless it takes size suffixes today.

## Acceptance

- **AC-1.** Each case is a row against recorded GNU output: streams and exit
  status, and for `split` the files left. Case 1 also has a dangling link, a
  link to itself and a link to a link that leads through a file.
- **AC-2.** Case 2 has the three accepted and the three refused forms, for
  both tools.
- **AC-3.** One mutation for each case reddens its row. CI is green.

## Stop

- Case 1 needs a change to a host operation.

Checks: 3 fired: `truncate`, not landed, has the same two arms as case 2 and
is repaired in its own package. 7 fired: GNU's side of every command above was
run again.
