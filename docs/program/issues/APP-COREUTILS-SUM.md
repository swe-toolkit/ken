---
id: APP-COREUTILS-SUM
title: "The coreutils sum tool does not exist. Build examples/sum over the proved chunked BSD and System V checksums so `sum -r` and `sum -s` output matches GNU byte for byte"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Ergo client of the landed Data.Binary.Sum (SPEC-DATA-BINARY-SUM, main 90aefb8ea). Steward-framed, 2026-12-15."
---

# The sum client

## Objective

A new tool, `examples/sum/sum.ken`, with a README in the shape of
`examples/cksum/README.md`. `sum [-r|-s] FILE...` prints one line per
FILE, in order. The checksum comes from `bsd_sum_from` (BSD, the default
and `-r`) or `sysv_total_from` then `sysv_finish` once (System V, `-s` and
`--sysv`), fed chunk by chunk. The block count comes from `sum_blocks`
with 1024 for BSD and 512 for System V. All are from `Data.Binary.Sum`.

## Settled inputs (main `90aefb8ea`)

- **Model.** `examples/cksum/cksum.ken` and its harness are the model for
  reading each FILE in chunks with `System.IO.readRange` and for reporting
  a missing file and continuing. There is no standard input; at least one
  FILE is required.
- **Proved properties.** The README names `bsd_sum_chunked` and
  `sysv_sum_chunked`: carrying the state across a chunk boundary equals
  summing the joined bytes, so the read size never changes the result. No
  new catalog law.
- **GNU behaviour (measured, coreutils 9.7).**
  - BSD prints the checksum zero-padded to five digits, a space, the
    block count right-aligned in five columns, a space and the name:
    `08288     1 a.txt` for `abc` LF, `00000     0 e.txt` for an empty
    file, and `00049     2 q.bin` for 1025 bytes of `q`.
  - System V prints the checksum, the block count and the name, separated
    by single spaces: `304 1 a.txt` and `50290 3 q.bin`.
  - The name is printed even for a single FILE.
  - `seq 1 20000` (108894 bytes) prints `01918   107` under BSD and
    `52859 213` under System V.
  - A missing file prints `sum: missing: No such file or directory` to
    standard error, the later files are still summed, and the exit is 1.
- **Divergences.** The README records each:
  - No standard input, and `-` is not a file name.
  - An unknown option exits 2 with usage; GNU exits 1. The tool keeps the
    cksum scheme.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `sum -r` and `sum -s` on the
  same files for each of these: `abc` LF, an empty file, 1025 bytes of
  `q`, the `seq 1 20000` file read in more than one chunk, and all of them
  in one invocation. Record the constants from GNU.
- **AC-2.** Exit codes: 0 when every file was summed, 1 when a file could
  not be opened or read (named on standard error, later files still
  summed), 2 for usage, 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - restart the System V running total at 0 for each chunk, red on a row
    whose input spans more than one read chunk (amended, Steward
    `evt_251fmkjesp3p6`: applying `sysv_finish` after every chunk is
    observationally equivalent below 2^32 total octets, `evt_12cy32c22tn92`);
  - restart the BSD state at 0 for each chunk;
  - count 1024-byte blocks under System V.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Data.Binary.Sum`.
- The 108894-byte file does not finish or runs out of memory. Record it as
  a GAP with its size and time, and keep that row at the largest size that
  finishes.
