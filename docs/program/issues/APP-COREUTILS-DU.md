---
id: APP-COREUTILS-DU
title: "The coreutils du tool does not exist. Build examples/du over Data.Filesystem.ApparentUsage so du -b and du -h --apparent-size match GNU byte for byte"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-FILESYSTEM-APPARENT-USAGE, RT-FS-AUTHORITY-ROOT-OPEN, RT-FS-METADATA-WITHOUT-READ-OPEN, APP-COREUTILS-NUMFMT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 4 filesystem slot; client of SPEC-DATA-FILESYSTEM-APPARENT-USAGE and second client of SPEC-DATA-HUMAN-SIZE-SCALE. Steward measured GNU du 9.7 here, LC_ALL=C, 2026-12-21 and 2026-12-22. Steward-framed 2026-12-22."
---

# The du client

## Objective

A new literate tool, `examples/du/du.ken.md`: it walks its operands and
prints apparent sizes through `first_visits`, `walk_lines` and
`walk_total` from `Data.Filesystem.ApparentUsage`. The tool holds no
aggregation of its own.

## Settled inputs

- **Options.** `-b` (`--bytes`), `--apparent-size`, `-h`, `-a`, `-s`, `-c`
  and `-l`, clustered or apart, before or after operands; `--` ends them.
  `-b` sets bytes and `-h` sets human sizes, and the later one wins:
  `-bh` prints `1.5K`, `-hb` prints `1500`. Human sizes are
  `human_size HumanIec`. The mode must be apparent (`-b` or
  `--apparent-size`) with a unit (`-b` or `-h`); every other use exits 1
  with usage.
- **The walk.** `ls` is the model for operands, batches and messages.
  Children keep the order `readDirectoryBatch` returns; do not sort. A
  child's label is its parent's label, `/`, and its name, without doubling
  a slash: `du -b t/` prints `t/a` and `t/`, and `du -b t/e//` prints
  `t/e/`. With no operand the operand is `.`, with labels `./b` and `.`.
- **Identity.** Device major, device minor and inode from
  `MkFileMetadata`; a missing inode gives `None`. A final symlink reports
  itself as `KSymlink` with its own length (`evt_3m3h328pzy6h6`). The key type needs a
  `DecEq` instance built from landed ones.
- **Numbers.** Sizes are `Int` and totals are `BinNat`. The adapters are
  private to the tool: `Int` to `BinNat` through decimal digits and
  `bin_of_digits`, and `BinNat` to decimal text. `render_decimal` is
  exact only below `10^16`, so a larger value is rendered in two parts.
  Nothing converts a size to a unary `Nat`.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`).** Beyond the rows
  in the APPARENT-USAGE frame:
  - a missing operand prints `du: cannot access 'nope': No such file or
    directory`; the others are still reported, exit 1;
  - an unreadable directory prints `du: cannot read directory 't/p':
    Permission denied`, still gets its line with `0`, and exits 1;
  - `-a` with `-s` prints `du: cannot both summarize and show all entries`
    and `Try 'du --help' for more information.`, exit 1;
  - an empty operand prints `du: invalid zero-length file name`, exit 1;
  - a FIFO counts `0`, an unreadable file counts its size, a symlink its
    own length (`du -b t/dang`, a link to `nowhere`, prints `7`);
  - `du -hc --apparent-size` on files of 3 and 2000 bytes prints `3`,
    `2.0K` and `2.0K total`;
  - `du -b` on a sparse file of 10000000000000005 bytes prints that number.
- **Divergences.** Recorded in the literate file: disk-block sizes (no
  block count in `MkFileMetadata`), `--apparent-size` without `-b` or
  `-h`, every other option, and paths outside the working directory.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every measured row here and the APPARENT-USAGE rows (hard
  link, `-l`, `-c`, `a/b a`, symlink) match GNU's bytes, stderr and exit.
  Sizes are recorded constants; sibling order comes from
  `std::fs::read_dir` on the fixture, never from running `du`. One
  directory needs a second `readDirectoryBatch`.
- **AC-2.** Mutations, each red on a named row and green on restore: walk
  without `first_visits`; add a directory's own size; render through
  `render_decimal` alone, which must redden a `100000000000000005` row. It
  still prints the `10000000000000005` row correctly; keep both.
- **AC-3.** The tool is a literate program with usage, divergences and
  authoring findings, and records the time and entry count of the largest
  tested tree. Each new test file has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop conditions

- The tool needs a new catalog component, or a change to
  `Data.Filesystem.ApparentUsage`.

Checks: 4 fired: `Walk`, `first_visits`, `walk_lines`, `walk_total` are in
spec section 91 at `fde606ac7`; `human_size` and `bin_of_digits` are on main;
`file_metadata` returned the exact size of a 10000000000000005-byte file.
8 fired: an own-size total prints more than 1510 on the hard-link tree,
and `render_decimal`'s contract stops at `10^16`.
