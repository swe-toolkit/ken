---
id: APP-COREUTILS-TAIL-CUT
title: "The coreutils tail and cut tools do not exist, while Data.Text.Lines proves chunked tail and field selection with no client. Build examples/tail and examples/cut over tail_step, tail_finish and fields so each tool's output is the package result on the file, matching LC_ALL=C tail -n and cut -d -f"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-SORT-UNIQ, CAT-DATA-TEXT-TAIL-FIELDS]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils, starting with wc, head, sort, uniq. Third client pair, L3b successor to APP-COREUTILS-SORT-UNIQ; the clients CAT-DATA-TEXT-TAIL-FIELDS names. Steward-framed, 2026-12-13."
---

# The tail and cut clients

## Objective

Two new tools, `examples/tail/tail.ken` and `examples/cut/cut.ken`,
each with a README in the shape of `examples/head/README.md`.

- `tail [-n N] FILE` prints the last `N` records of the file, 10 by
  default, byte for byte, as `LC_ALL=C tail -n N` does. The file goes
  through the chunked `readRange` loop of `head`. Each chunk goes to
  `tail_step N`, from `tail_start`, and `tail_finish N` of the final state
  is written at EOF. That output is `tail_bytes N` of the whole file by
  `tail_chunked`.
- `cut [-d C] -f LIST FILE` prints, for each record, the fields that
  `LIST` selects, as `LC_ALL=C cut -d C -f LIST` does. The delimiter is
  one byte, TAB by default. `LIST` is comma-separated items `N`, `N-M`,
  `N-` and `-M`, parsed into the predicate `sel` with field number `N`
  at index `N - 1`. Field number zero is rejected. Per record, the
  client strips the terminating LF, takes `fields d sel`, joins them
  with `join_fields d`, and writes one LF (§77.2.4). A record with no
  delimiter prints unchanged, which is GNU's default without `-s`.

Stdin, several files, `-c`, `-b`, `-s`, `--complement`, `+N` and the
`-nN` spelling are out of scope. `cut` may read the whole file and use
`lines`; `tail` must step chunk by chunk, since that is what
`tail_chunked` proves.

## Settled inputs (main `b5fa83b91` plus routed TAIL-FIELDS and SORT-UNIQ)

- **The package.** `catalog/packages/Data/Text/Lines.ken.md` at
  TAIL-FIELDS `08f5f11c4` (routed, PR #6022): `tail_bytes` `:237`,
  `TailState` `:254`, `tail_start` `:258`, `tail_step` `:260`,
  `tail_finish` `:294`, `split_fields` `:323`, `join_fields` `:341`,
  `fields` `:351`, `tail_chunked` `:999`, `fields_select` `:3026`.
  Release on its landing; build on the landed file.
- **The contract.** `spec/50-stdlib/77-text-lines.md` §2.2-2.4,
  including the client rules at the end of §2.4.
- **The program shape.** `examples/head/head.ken` and
  `crates/ken-cli/tests/cat_coreutils_head.rs` for the read loop,
  `-n` parsing, the 100000 cap and exit codes. `examples/sort` and
  `examples/uniq` (SORT-UNIQ `1892826a9`, routed) for the
  whole-file record clients. Do not move the read loop into a package.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The two tools, their READMEs, one test file per tool under
`crates/ken-cli/tests/`, their `ci-read-sets.tsv` rows, and the one `head`
test row in AC-4. No change to any catalog package, the kernel, the
surface or the host.

## Acceptance

- **AC-1 (tail across chunks).** On a fixture that spans more than one
  client buffer, with a record that straddles a buffer boundary and an
  unterminated final record, `tail -n 3` output equals `LC_ALL=C tail -n
  3`, held as an expected-output constant. The same holds for a file
  ending in LF. `-n 0` prints nothing, and an `N` above the record count
  prints the whole file. A mutation that resets the state at each chunk
  (`tail_start` per read) prints a different result on that fixture.
- **AC-2 (cut selection).** On a fixture with an empty field, a record
  with no delimiter and an unterminated final record, `cut -d , -f
  1,3-` equals `LC_ALL=C cut -d , -f 1,3-`, as a constant. A second row
  uses the TAB default and `-f -2`. `-f 0` and an empty `LIST` exit 2. A
  mutation that drops empty fields prints a different result.
- **AC-3.** An empty file prints nothing for both tools. Exit codes and
  stderr follow the `head` scheme for an invalid invocation, an `N` or
  field number above 100000, and an unreadable file. CI green.
- **AC-4 (head rider, Adversary `evt_5tqgey18r2xwc`).** Add one row to
  `cat_coreutils_head.rs`: `head -n 0` on a directory operand exits 0
  with empty stderr. It pins §77.2.1 "no read at zero allowance". Show
  that putting the Suc arm's body in `head_open`'s Zero arm reddens the
  row, then restore it.

## Stop

Hand back with a measurement if a 64 KiB fixture runs out of memory or
time in the evaluator. That is the fold-throughput and `Lines` memory
class (`evt_4szjvht7r9822` item 2, `evt_46w5s8e2v7cq1`). Its fix belongs
to the package or the runtime, not the client. Also hand back if a
settled package declaration differs on the landed base.

Checks: 4 fired: every package declaration the clients call is named at
its line on `08f5f11c4`, and `tail_chunked` and `fields_select` are
`pub theorem` there. 3 fired: `cat_coreutils_head.rs` is the only
existing test of the `head` row AC-4 adds to. On `b5fa83b91` there is no
`examples/tail` or `examples/cut`.
