---
id: APP-COREUTILS-DD
title: "The coreutils dd tool does not exist: copy in blocks of a chosen size, from and to a chosen place in a file, with conversions"
status: merged
owner: ergo
size: M
tier: T2
gate: qa
depends_on: [RT-CONSOLE-READ-TAKES-NO-MORE-THAN-IT-RETURNS]
blocks: []
github: null
origin: "Filesystem slot (operator 2026-12-18): cycle 13 if RT-FS-TEXT-OF-A-LINK holds up realpath, else cycle 14. Steward-framed 2026-12-27; GNU 9.7 measured the same day."
---

# The dd client

## Objective

A new tool, `examples/dd/dd.ken.md`, literate as `examples/truncate/truncate.ken.md`
is. With `LC_ALL=C`, `dd [OPERAND]...` writes what GNU `dd` 9.7 writes, exits as it
does and leaves the same files, for the operands below.

- `if`, `of`, `bs`, `ibs`, `obs`, `cbs`, `count`, `skip`, `iseek`, `seek`, `oseek`;
- `conv=` `block`, `unblock`, `lcase`, `ucase`, `swab`, `sync`, `notrunc`, `nocreat`,
  `excl`, `sparse`, `fsync`, `fdatasync`;
- `iflag=` `fullblock`, `count_bytes`, `skip_bytes`; `oflag=` `append`, `seek_bytes`;
- `status=` `none`, `noxfer`; `--help` and `--version` as the other tools have them.

## Fixed inputs

- **GNU's answers:** 152 commands with stdout, stderr, exit and the files afterwards
  in `/workspaces/ken/tmp/stw-dd-gnu.lL2D/out.txt`, made by `measure.sh` beside it;
  each ran in a new folder. NUL is printed as `@`, and the time and speed as
  `T s, R`. Real times and speeds are in `rate.txt`.
- **What the rows show, and is easy to miss:**
  - With `bs`, each read is written as it came: `ab` then `cd` from a pipe give
    `0+2` records out. With `ibs` and `obs` they are joined into blocks of `obs`.
  - `count` counts reads, also short ones, unless `fullblock` is given.
  - `seek=N` without `notrunc` cuts the output at `N` blocks and keeps what is
    before. With `count=0` this still happens.
  - `skip` past the end is a message and exit 0.
  - `swab` keeps an odd octet for the next block; `cbs` alone does nothing.
  - `bs=0x4` is a warning and an error; `count=0x2` is a warning and 0.
- **Operations that exist:** `readAt`, `writeAt`, `setLength`, `sync`, the open
  modes `ResourceWriteExisting` and `ResourceWriteCreate` with each `CreatePolicy`
  (`38-ffi-io.md`), and `monotonic_now` (`Capability.Time.Monotonic`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- **Refused with a message that names the operand, exit 1, no file touched:**
  `conv=` `ascii`, `ebcdic`, `ibm` and `noerror`, `status=progress`, and every other
  flag that GNU takes. What GNU refuses gets GNU's message.
- `seek` when the output is standard output is refused: a Ken program cannot move
  there. GNU does it if that is a file.
- **Standard input with `ibs` above 65,536 octets** (`evt_63v195nbvkx7y`), the most
  that the host reads at once. `iflag=fullblock` is exact. Without it, `count`,
  `skip` and `conv=sync` are refused with a message that names it, and in a plain
  copy of a pipe only the record counts can differ.
- `ibs` or `obs` above 1 GiB is refused, unless `count=0`.
- An operand outside the start directory, so `/dev/zero` too, and the standing list
  (`evt_3bjbtwcp2k4n4`, `evt_3jp842vvmg5fn`).

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for every command of `out.txt` that
  is not a stated divergence: stdout, stderr, exit and files. Time and speed are
  masked there. The function that writes them from octets and nanoseconds has no
  effects, and a row holds it to the lines of `rate.txt`.
- **AC-2.** The reader of operands and the function from blocks and conversions to
  octets have no effects. **Proved in the text:** without a conversion the octets
  that are written are the octets that were read, for every `ibs` and `obs`.
- **AC-3, the safety row.** A refused operand leaves every named file as it was and
  creates none.
- **AC-4.** Mutations, each red in a named row: `notrunc` is ignored; `seek` counts
  octets; a short read is filled without `fullblock`; `swab` drops the odd octet;
  `excl` opens a file that exists.
- **AC-5.** The native clause: the first refusal of `ken native-build`, or that it
  builds, or after how long it was stopped. CI is green.

## Stop

- A file loses octets that GNU keeps, or the tool writes other octets than GNU with
  exit 0, in any case not stated above.

Checks: 4 fired: the five operations were found in the spec, and a landed tool uses
the clock. 3 fired: no other node or example names `dd`. 8 fired: the commands with
`t` as output separate `seek` with and without `notrunc`; `f` to a new file does not.
