---
id: APP-COREUTILS-SEQ
title: "The coreutils seq tool does not exist. Build examples/seq so seq [-s SEP] [-w] [FIRST [INCREMENT]] LAST over integers matches GNU seq byte for byte"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: interleave coreutils across text, filesystem and process breadth plus one existing tool for depth; cycle 1 is seq, ls, env, then cat depth. Text slot of cycle 1. Steward-framed 2026-12-18."
---

# The seq client

## Objective

A new tool, `examples/seq/seq.ken.md`: a literate program in the
catalog's style (operator 2026-12-18), prose interleaved with `ken`
fences. The prose explains the program and carries the usage,
divergences and authoring findings; there is no separate README.
`seq [-s SEP] [-w] [FIRST [INCREMENT]] LAST` prints the integer sequence as
GNU `seq` does with `LC_ALL=C`. FIRST and INCREMENT default to 1.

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
- **Base.** `origin/main` `cc33ebd67`.
- **Measured GNU 9.7 behaviour** (`LC_ALL=C`):
  - `-w` width is the widest of the FIRST and LAST operand texts, not of
    the printed values. INCREMENT does not count, a leading `+` is dropped,
    a `-` counts, and zeros pad after the sign. Measured: `seq -w 1 4 10`
    prints `01 05 09`; `seq -w -3 3` prints `-3 -2 -1 00 01 02 03`;
    `seq -w 007 9` prints `007 008 009`; `seq -w -05 0` ends `-01 000`;
    `seq -w 1 100 5` prints `1`.
  - `seq -w -0 1` prints `-0 01`: GNU keeps a negative zero. `Int` has none,
    so this is a documented divergence.
  - `seq -s, 3` prints `1,2,3` followed by a newline. SEP goes between
    values, not after the last one.
  - `seq 5 -2 0` prints `5 3 1`.
  - `seq 1 0` prints nothing and exits 0.
  - A zero increment exits 1 with `seq: invalid Zero increment value: '0'`.
  - Values past 2^64 stay exact, as in `seq 18446744073709551615
    18446744073709551617`. Use `Int`, and pin that row.
- **Integers only.** A fractional or exponent operand exits 2 with the usage
  line. This is a documented divergence, because GNU accepts floating point.
  Parse with the landed numeric parsing package. If none takes a sign,
  parsing is local to the tool.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** The rows above, plus a negative descending sequence with `-w`,
  are byte-equal to GNU `seq` output recorded in the test.
- **AC-2.** Mutations: emit SEP after the last value; compute the `-w`
  width from printed values instead of operand text; reduce `Int` to a
  64-bit value. Each must fail a named row and pass again once restored.
- **AC-3.** CI is green.

## Stop conditions

- The tool needs a new catalog component or law.
- Printing 10000 values does not finish within 10 minutes in the debug
  interpreter. Record it as a GAP with its count and time, as COMM did.
