---
id: APP-COREUTILS-CAT-DROP-IN
title: "examples/cat is not a drop-in cat. Add -n, -b, -s, their long options, standard input and -, GNU error lines and GNU exit codes so cat matches GNU cat byte for byte on its whole option surface"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CAT]
blocks: []
github: null
origin: "Operator 2026-12-18: interleave coreutils across text, filesystem and process breadth plus one existing tool for depth; cycle 1 depth slot is cat. Steward-framed 2026-12-18."
---

# cat as a drop-in

## Objective

Close the divergences recorded in `examples/cat/README.md` so that `cat`
accepts GNU `cat`'s whole option surface and produces the same bytes,
stderr lines and exit codes, with `LC_ALL=C`. Remove each closed divergence from the
README. Convert `examples/cat/cat.ken` and its README into one literate
`examples/cat/cat.ken.md` in the catalog's style (operator 2026-12-18),
and move the tests' path with it.

The cycle has three purposes (operator 2026-12-18): a practical program, a
demo, and a search for weaknesses in the language or compiler. Record each
authoring obstacle in the literate file as an authoring finding, and name the
`crates/` or catalog cause where one is known.

## Settled inputs

- **Literate entry.** `ken run`, `ken check` and the native build accept
  a `.ken.md` whose `main` sits in a plain `ken` fence. A `main` in a
  `ken example` fence is refused as an entrypoint
  (`crates/ken-cli/tests/verify_example_main_not_entrypoint.rs`). The
  catalog's `.ken.md` packages are the style model.
- **Base.** Start after `APP-COREUTILS-CAT` lands. That WP finishes the
  `ReadRangeFailed` state migration. Do not start before it lands.
- **Surface:**
  - `-n`, `-b`, `-s`;
  - the long forms of every short option: `--number`, `--number-nonblank`,
    `--squeeze-blank`, `--show-all`, `--show-ends`, `--show-tabs`,
    `--show-nonprinting`;
  - `--help`, `--version` and `--`;
  - standard input when there is no operand, and for each `-` operand.

  Read standard input with the Console `read` (`spec/30-surface/38-ffi-io.md`
  near line 1571).
- **Measured GNU 9.7 behaviour:**
  - `-n` numbering continues across files rather than restarting.
  - `-b` overrides `-n`.
  - The number is right-aligned in 6 columns and followed by a TAB.
  - An unreadable file prints `cat: FILE: REASON`, the run continues, and
    the exit is 1.
  - An unknown option exits 1.
  - A failed write exits 1.
- **The `--help` and `--version` text** is the tool's own. The literate file
  records this as the one remaining divergence.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** For `-n`, `-b`, `-s`, `-bs`, `-ns -A` and the matching long
  forms, over two files of which one has blank runs, the output is
  byte-equal to GNU `cat`. This includes numbering carried across the
  file boundary and across a chunk boundary.
- **AC-2.** `printf 'x\n' | cat -b - FILE` and a bare piped `cat` are
  byte-equal to GNU. An unreadable middle operand prints the GNU stderr
  line, the remaining files are still written, and the exit is 1.
- **AC-3.** Mutations: restart numbering per file; number blank lines
  under `-b`; squeeze single blank lines. Each must fail a named row and
  pass again once restored. CI is green.

## Stop conditions

- Console `read` cannot be reached from an interpreted example program.
- The tool needs a new catalog component or law.
