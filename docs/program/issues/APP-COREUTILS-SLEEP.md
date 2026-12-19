---
id: APP-COREUTILS-SLEEP
title: "The coreutils sleep tool does not exist. Build examples/sleep as a literate program over parse_duration and sleep_until so sleep NUMBER[SUFFIX]... matches GNU sleep for the operands §86 accepts"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TIME-DURATION-TEXT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 2 runs sha256sum, mkdir, then sleep after CAT-DATA-TIME-DURATION-TEXT lands (landed 133a23de5). Process slot of cycle 2. Steward-framed 2026-12-19."
---

# The sleep client

## Objective

A new tool, `examples/sleep/sleep.ken.md`, written as a literate program in
the catalog's style (operator 2026-12-18), with no separate README. With
`LC_ALL=C`, `sleep [--] NUMBER[SUFFIX]...` sleeps for the sum of its
operands. It writes the stderr and exit status that GNU `sleep` 9.7 writes
for every operand in the §86 grammar, and for every refusal below.

Record each authoring obstacle in the literate file as an authoring
finding. Name the `crates/` or catalog cause where one is known. The cycle
is a practical program, a demo, and a search for weaknesses in the
language or compiler.

## Fixed inputs (main `e679c635f`)

- **Parser.** `parse_duration : List UInt8 → Option DecimalSeconds` in
  `Data.Time.DurationText` (`spec/50-stdlib/86-duration-text.md`).
  `MkDecimalSeconds c k` is exactly `c / 10^k` seconds. Add no second
  duration parser.
- **Clock.** `monotonic_now` and `sleep_until` come from
  `Capability.Time.Monotonic` (`spec/30-surface/38-ffi-io.md` §1.15). Build
  the deadline as now + the total in nanoseconds, rounded up to the next
  whole nanosecond. `sleep_until` admits `0 ≤ d < 2^64`. Fixture
  `crates/ken-cli/tests/fixtures/px12_clock_sleep_in_counter_bracket.ken`
  is a landed caller.
- **Quoting.** `quote_operand_list` in `Data.Text.OperandQuote`
  (`spec/50-stdlib/86-operand-quoting.md`, landed `e679c635f`). Use it
  directly. Add no local quoting function.
- **Literate entry.** `main` sits in a plain `ken` fence. See
  `examples/seq/seq.ken.md`.
- **Measured GNU 9.7** (`LC_ALL=C`):
  - `sleep 0`, `sleep 0d`, `sleep 0.000000000001` and `sleep -- 0` exit 0
    silently. Operands are summed, and `sleep 0 0.1` sleeps 0.1 s.
  - `sleep x` prints `sleep: invalid time interval 'x'`, then
    `Try 'sleep --help' for more information.`, and exits 1. The same holds
    for `1x`, `.` and `1S`. `sleep 0 x y` reports `'x'`, then `'y'`, then
    prints one `Try` line, and exits 1 without sleeping.
  - The quoting matches `quote_operand_list`: `'it\'s'`, `'a\\b'`,
    `'n\nl'`.
  - With no operand, it prints `sleep: missing operand` and the `Try` line,
    and exits 1. `sleep -x`, `sleep -1` and `sleep -0` print
    `sleep: invalid option -- 'x'` (or `'1'` or `'0'`) and the `Try` line,
    and exit 1.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Divergences (list each in the literate file)

GNU uses `strtod`, so it also accepts `1e-9`, `0x0p0`, `inf` and a leading
space (`' 0'`). §86 refuses these, and the tool reports each as an invalid
time interval. A total that would put the deadline at or past `2^64` ns
exits 1 with a diagnostic of the tool's own wording; GNU clamps and sleeps
for a very long time. `--help`, `--version` and long options exit 1, as GNU
does for an unknown option.

## Scope

`examples/sleep/sleep.ken.md`, one CLI test file in `crates/ken-cli/tests/`
and its `scripts/ci-read-sets.d/<test-stem>.tsv` rows. No `catalog/`,
`crates/*/src` or `spec/` change.

## Acceptance

1. **Byte parity.** For each measured case above, the test asserts the
   stdout, stderr and exit status. Sleeping cases use totals at or below
   0.2 s.
2. **Duration.** `sleep 0.15` and `sleep 0.05 0.1` each take at least
   150 ms of wall time and less than 2 s.
3. **Divergence rows.** `1e-9` and `inf` print the invalid-interval pair
   and exit 1 immediately.

## Stop condition

Stop and hand back if `sleep_until` or `monotonic_now` cannot be reached from
a literate example under the current capability floor, or if converting a
`DecimalSeconds` to nanoseconds needs a catalog function that does not
exist.
