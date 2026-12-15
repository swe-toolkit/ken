---
id: APP-COREUTILS-TR
title: "The coreutils tr tool does not exist. Build examples/tr over the catalog translation, deletion and chunked squeeze operations so its output is the package result on the file, matching LC_ALL=C tr"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-TRANSLATE, APP-COREUTILS-TAIL-CUT]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils, starting with wc, head, sort, uniq. L3b successor to APP-COREUTILS-TAIL-CUT; the client CAT-DATA-TEXT-TRANSLATE names. Steward-framed, 2026-12-13."
---

# The tr client

## Objective

A new tool, `examples/tr/tr.ken`, with a README in the shape of
`examples/head/README.md`.

- `tr SET1 SET2 FILE` translates, `tr -d SET1 FILE` deletes, and
  `tr -s SET1 FILE` and `tr -s SET1 SET2 FILE` squeeze, as
  `LC_ALL=C tr` does on that file as standard input.
- Sets are parsed by the client into byte lists: literal bytes, `a-z`
  ranges in ascending order, and the escapes `\n`, `\t` and `\\`. A
  descending range, a missing operand, and an empty SET2 when
  translating exit 2.
- The file goes through the chunked `readRange` loop of `head`. Each
  chunk is translated, deleted or squeezed by the package and written
  before the next read; squeeze carries its state across chunks.

Reading standard input is out of scope, as for the other coreutils
clients; the file is an operand. Also out of scope: `-c`, `-t`,
character classes, `[c*n]` and `[=c=]`.

## Settled inputs

- **The package.** The CAT-DATA-TEXT-TRANSLATE landing. Release on it;
  call the operations by their landed names and lines.
- **The program shape.** `examples/head/head.ken` and
  `crates/ken-cli/tests/cat_coreutils_head.rs` for the read loop, exit
  codes and stderr. `examples/tail` (APP-COREUTILS-TAIL-CUT) for a
  carried chunk state. Do not move the read loop or the set parser into
  a package.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The tool, its README, one test file `crates/ken-cli/tests/cat_coreutils_tr.rs`,
and its `ci-read-sets.tsv` rows. No change to any catalog package, the
kernel, the surface or the host.

## Acceptance

- **AC-1 (squeeze across chunks).** On a fixture spanning more than one
  client buffer, with a run of one squeezed byte straddling a buffer
  boundary, `tr -s` output equals `LC_ALL=C tr -s`, held as an
  expected-output constant. A mutation that resets the squeeze state at
  each read prints a different result on that fixture.
- **AC-2 (translate and delete).** `tr a-c xy`, with SET2 shorter than
  SET1 and a repeated byte in SET1, and `tr -d '\n'` each equal
  `LC_ALL=C tr` as constants.
- **AC-3.** An empty file prints nothing. Invalid invocations and an
  unreadable file follow the `head` exit-code and stderr scheme. CI
  green.

## Stop

Hand back with a measurement if a 64 KiB fixture runs out of memory or
time in the evaluator; that fix belongs to the package or runtime. Also
hand back if a settled package declaration differs on the landed base.
