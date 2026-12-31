---
id: CAT-SYSTEM-IO-WHOLE-FILE-READ
title: "Eleven coreutils examples hand-write the same hundred-line bracketed whole-file read, and twenty-three hand-write the same stderr-line-then-exit `complain`. Deliver both once in the catalog and move two witness tools onto them"
status: closed
owner: foundation
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06: Foundation components with Ergo reuse findings; 2026-12-11: verified coreutils. Steward measured on main f6a57456b 2026-12-20: read_chunk in 11 examples, read_whole in 9, proc complain in 23 (wc and tac copies byte-identical). Foundation runway after CAT-DATA-BINARY-BASE64. Steward-framed 2026-12-20."
---

**Closed 2026-12-31, overtaken.** `foldFile` in `Capability.System.IO` and
`Capability.Process.Report` do its two jobs. What is still missing in the second
is in `CAT-PROCESS-REPORT-FOR-EVERY-TOOL`. The exit code 3 that this
frame asks for is not GNU's.

# One whole-file read for the coreutils tools

## Objective

A catalog component gives the coreutils tools one call that opens a named
file under a capability, reads it to end of file through `withResource`,
`withBuffer` and `readRange`, and returns `Whole contents`, `Unreadable`
or `Exceeded`. A second call writes one line to stderr and returns the
given exit code, or `Failure 3` when the write fails. `examples/tac` and
`examples/wc` move onto both and lose their private copies.

## Settled inputs (main `f6a57456b`)

- The reader as written today: `examples/tac/tac.ken` `read_file`,
  `read_open`, `read_whole`, `read_chunk`, `ended_outcome`,
  `bracket_outcome`, with `range_length` 2^53 and the fail-closed mapping
  (only `ReadRangeEof` is success; `Complete` and `Short` are `Exceeded`;
  every error and every bracket error is `Unreadable`).
- `complain` as written in `examples/tac/tac.ken` and
  `examples/wc/wc.ken` (identical).
- Consumers: `grep -lE '^proc read_chunk' examples/*/*.ken*` (11) and
  `grep -lE '^ *proc complain' examples/*/*.ken*` (23).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

- The component. The Architect rules home, names, the result type and the
  Completion laws at AC-0. Default: the reader beside `readRange` in
  `System.IO`, `complain` beside the console procs; at least one checked
  law that `Whole` arises only from `ReadRangeEof`.
- `examples/tac` and `examples/wc` call it and keep no private reader or
  `complain`. The other consumers are not migrated here; each moves when
  its tool is next touched.
- Read-set rows for any new test go in its own
  `scripts/ci-read-sets.d/<test-stem>.tsv` fragment, not the shared TSV.

## Acceptance

- **AC-0.** Architect ruling on home, names, result type and laws.
- **AC-1.** The existing `tac` and `wc` tests pass unmodified, and their
  output is byte-identical on every existing row.
- **AC-2.** A build-side test reads a missing path and a directory as
  `Unreadable` and a small file as `Whole` with its exact bytes. Reverting
  the component's `Eof` arm to `Exceeded` reddens it.

## Stops

- If the consumers' readers differ in semantics (standard input for `-`,
  a different bound, a different error mapping), keep to the common
  named-file read and name the variants in the handoff.
- If `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` or `READ-RANGE` changes the
  `ReadRangeError` or `ReadRangeEnd` constructors on main first, rebase
  onto it; do not build against the old shape.
