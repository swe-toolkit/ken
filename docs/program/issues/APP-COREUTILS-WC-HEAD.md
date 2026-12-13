---
id: APP-COREUTILS-WC-HEAD
title: "The coreutils wc and head tools do not exist, and Data.Text.Lines proves that chunked counting and chunked head equal their whole-input forms with no client that reads in chunks. Build examples/wc and examples/head over readRange and the package, so each tool's output is the package's whole-input result at any read boundary"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-LINES, APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application, starting with wc, head, sort, uniq. Client half of CAT-DATA-TEXT-LINES (Foundation builds the package, Ergo the clients). L3b successor to APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL. Steward-framed, 2026-12-12."
---

# The wc and head clients

## Objective

Two new tools, `examples/wc/wc.ken` and `examples/head/head.ken`, each
with a README in the shape of `examples/tree_verify/README.md`.

- `wc FILE...` prints `lines words bytes FILE` for each operand, in that
  order, and a `total` line when there is more than one operand. The
  counts are `counts_lines`, `counts_words` and `counts_bytes_seen` of
  `count_bytes` over the whole file.
- `head [-n N] FILE` prints the first `N` lines of one file (default
  10), byte-exact, as `head_bytes N` of the whole file.

Both read the file in chunks through `readRange` with a fixed client
buffer, folding the package's step (`count_bytes` with carried `Counts`;
`head_step` with carried allowance). The package laws `count_chunked`
and `head_chunked` are the argument that chunked output equals the
whole-input form. Stdin, `wc -l/-w/-c` selectors and multi-file `head`
headers are out of scope.

## Settled inputs (main `5feee3ab8`)

- **The package.** `Data.Text.Lines` (spec §77,
  `spec/50-stdlib/77-text-lines.md`). Its candidate is held at
  `c5e519bf6` until LANG-KENFMT-SIGMA-CHAIN-BREAK lands, and its respin
  is a `ken fmt` reflow of `Lines.ken.md`. Build stacked on `c5e519bf6`,
  rebase onto the landed package, and route only after it lands. §77.2.1
  states the client starts no read at zero allowance.
- **Chunked reads.** `Capability/System/IO.ken.md` `readRange` (`:422`),
  bounded by BOUNDED-FUEL (`5feee3ab8`). `step` must consume its span
  before it returns.
- **The program shape.** `examples/tree_verify/tree_verify.ken`: argv
  through `MkProcessInput`, `host_*` binds from `Capability.Process.Exit`,
  console output from `Capability.Console.Text`, decimal rendering from
  `Capability.Parsing.Numeric.render_decimal`, and `program capabilities
  FS APartial`. Its test is
  `crates/ken-cli/tests/cat_linux_abi_exit_tree_verify.rs`, with rows in
  `scripts/ci-read-sets.tsv`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## AC-0 (Architect, before code)

`readRange` has no early exit except a step failure. Rule how `head`
stops reading once its allowance reaches zero, which §77.2.1 requires.
The options are a step-failure sentinel the client maps to success, a
`readRange` variant with a stop result, or a client loop over `readAt`.
Also rule whether unary-`Nat` `Counts` is acceptable for this slice (see
Stop).

## Deliverable

The two tools, their READMEs, one test file per tool under
`crates/ken-cli/tests/`, and their `ci-read-sets.tsv` rows. No change to
`Data.Text.Lines`, the kernel, the surface or the host.

## Acceptance

- **AC-1 (wc boundary).** A fixture whose file is larger than the
  client buffer has a word and an LF that straddle a buffer boundary.
  `wc` prints the counts `count_bytes` gives for the whole file. A
  mutation that restarts `Counts` at each chunk and sums the results
  prints a different word count on the same fixture.
- **AC-2 (head boundary).** On a fixture where the `N`th LF falls inside
  a chunk after the first, `head -n N` prints exactly the bytes through
  that LF. `head -n 0` prints nothing. A mutation that drops the carried
  allowance at a chunk boundary prints a different result. If AC-0
  rules a stop, show that no read happens after the allowance reaches
  zero.
- **AC-3.** Exit codes and stderr follow the `tree_verify` scheme for
  an invalid invocation and an unreadable file. CI green.

## Stop

Hand back with a measurement if the AC-0 design needs a change to
`readRange` beyond the Architect's ruling, or if a 1 MiB fixture runs
out of memory or time because `Counts` holds unary `Nat` (the
BOUNDED-FUEL defect class). Representation of `Counts` is the package's
and the Architect's call, not the client's.
