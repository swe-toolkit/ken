# `Data.Filesystem.ModeText` conformance seed

These structured vectors pin the exact `Bytes` results in
[§93](../../../spec/50-stdlib/93-file-mode-text.md). No final newline,
kind suffix, or separating space is part of either result.

## stdlib/filesystem/file-mode-text-vectors

- spec: §93.1–3.
- promise: normative compatibility vectors.
- given: For each row pass the numeric value in the Mode column (written
  here in octal) as an `Int` to `mode_bits_from_int`.
- expect: The adapter returns `Some mode`. `mode_symbolic kind mode` and
  `mode_octal mode` return exactly the two byte strings shown.
- why: These rows distinguish kind, permission positions, all three
  special flags with and without execute, and omission of octal padding.

| Kind | Mode | `mode_symbolic` | `mode_octal` |
| --- | --- | --- | --- |
| `KFile` | `0000` | `b"----------"` | `b"0"` |
| `KFile` | `0001` | `b"---------x"` | `b"1"` |
| `KFile` | `0010` | `b"------x---"` | `b"10"` |
| `KFile` | `0644` | `b"-rw-r--r--"` | `b"644"` |
| `KFile` | `0755` | `b"-rwxr-xr-x"` | `b"755"` |
| `KFile` | `1000` | `b"---------T"` | `b"1000"` |
| `KFile` | `1755` | `b"-rwxr-xr-t"` | `b"1755"` |
| `KFile` | `2000` | `b"------S---"` | `b"2000"` |
| `KFile` | `2755` | `b"-rwxr-sr-x"` | `b"2755"` |
| `KFile` | `4000` | `b"---S------"` | `b"4000"` |
| `KFile` | `4755` | `b"-rwsr-xr-x"` | `b"4755"` |
| `KFile` | `6711` | `b"-rws--s--x"` | `b"6711"` |
| `KFile` | `7000` | `b"---S--S--T"` | `b"7000"` |
| `KFile` | `7777` | `b"-rwsrwsrwt"` | `b"7777"` |
| `KDirectory` | `0755` | `b"drwxr-xr-x"` | `b"755"` |
| `KSymlink` | `0755` | `b"lrwxr-xr-x"` | `b"755"` |
| `KFifo` | `0644` | `b"prw-r--r--"` | `b"644"` |
| `KSocket` | `0755` | `b"srwxr-xr-x"` | `b"755"` |
| `KBlockDevice` | `0660` | `b"brw-rw----"` | `b"660"` |
| `KCharDevice` | `0666` | `b"crw-rw-rw-"` | `b"666"` |
| `KOther` | `0755` | `b"?rwxr-xr-x"` | `b"755"` |

In `4000`, set-user-ID is set and owner execute is clear, so the fourth
byte is `S`, not `s`. In `1755` the final byte is `t`, not `x`: sticky is
set and set-group-ID is clear. Group execute is set in `1755`, so that
row alone cannot distinguish sticky from group execute. `1000` and
`0755` do: reading group execute instead of sticky would give `-`
instead of `T` and `t` instead of `x`, respectively.

## stdlib/filesystem/file-mode-text-int-boundary

- spec: §93.1.
- promise: durable range invariant with fixed boundary witnesses.
- given: Call `mode_bits_from_int` with each `Int` below, in decimal.
- expect: The result is as shown. Neither refusal supplies renderable
  bits; the successful endpoints also have exact vectors above.

| Input | Result |
| --- | --- |
| `-1` | `None ModeBits` |
| `0` | `Some` with all twelve bits clear |
| `4095` | `Some` with all twelve bits set |
| `4096` | `None ModeBits` |

[The Rust test][mode-text-test] also compares both renderers through the
adapter on each input from 0 through 4095 for `KFile`, against a separate
mask-and-position renderer and octal formatter. That execution checks
the `Int` boundary; the laws in §93.4 concern the inductive carrier.

[mode-text-test]:
  ../../../crates/ken-elaborator/tests/cat_data_filesystem_mode_text.rs

## Provenance

The fourteen `KFile` rows were measured with GNU coreutils 9.7 and
`LC_ALL=C`. After `chmod MODE` on a temporary regular file, both fields
of `stat -c '%A %a'` and the first ten bytes of `ls -ld` matched the table.
The four rows for a FIFO, a socket and the two device kinds match
`stat -c '%A %a'` of the same GNU binary on an entry of that kind and mode.
Only binary I/O was observed, not reference source. The `KDirectory`,
`KSymlink` and `KOther` rows are derived from §93.2, not GNU mode
measurements; `KOther` yields `?`, since the host names no type for it.
