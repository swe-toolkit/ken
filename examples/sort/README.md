# Sort the lines of a file

Run from the filesystem grant root:

```sh
ken run examples/sort/sort.ken -- FILE
```

`FILE` is relative to that root. `sort` prints the file's records in byte
order, each followed by one LF, as `LC_ALL=C sort` does. The records are
`Data.Text.Lines.lines` of the whole file: each ends just after its LF, and a
nonempty unterminated tail is the last record. Each record is compared
without its LF, so `ab` precedes `ab` followed by a byte below LF, and an
unterminated last record compares like the same record with an LF. The order
is `Algorithm.Sorting.MergeSort.merge_sort` with `bytes_ord_leq`, the
`Ord Bytes` order: bytes compare as unsigned octets, and a prefix precedes
every longer record that starts with it. Equal records keep their file order.
An empty file prints nothing.

The file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk is appended to the octets read before it, and
the records are cut once the whole file is read, so a record that spans two
reads is one record.

- **0:** The records were printed.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation (no file, or more than one).
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim. Standard input, more than one file, the
`-r`, `-n` and `-u` flags and locale collation are not supported.

**Memory and time grow with the file (GAP).** On a 64 KiB file of 1989 records,
run locally with the debug build of `ken` on a shared machine, `sort` took 116 s
with a peak RSS of 955 MiB, and its output equalled `LC_ALL=C sort`. Most of
that is `Data.Text.Lines.lines` of the whole file in the interpreter. The same
program with only the read loop took 10 s and 73 MiB; with `lines` and nothing
after it, 79 s and 954 MiB. So `lines` costs about 13 KiB of memory and about 1
ms per input byte, and the memory grows in proportion to the file: `uniq` on the
first 32 KiB took 41 s and 511 MiB. At that rate a 1 MiB file would need about
14 GiB, an extrapolation that was not run. The sort itself added about 31 s to
the same program without it. The fix belongs to the package or the runtime, not
to this tool. A file of 2^53 octets or more is refused as exceeding the
requested range.
