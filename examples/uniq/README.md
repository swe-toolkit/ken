# Remove adjacent duplicate lines

Run from the filesystem grant root:

```sh
ken run examples/uniq/uniq.ken -- FILE
```

`FILE` is relative to that root. `uniq` prints the file's records with
adjacent duplicates removed, each followed by one LF, as `LC_ALL=C uniq` does.
The records are `Data.Text.Lines.lines` of the whole file: each ends just
after its LF, and a nonempty unterminated tail is the last record. Each record
is compared without its LF, so an unterminated last record that repeats the
record before it is removed. The result is `Algorithm.Sorting.Dedup.dedup`
with `bytes_deceq_eq`, byte equality: of each run of equal adjacent records
the first is kept, and a record equal to one earlier but not adjacent to it
is kept. An empty file prints nothing.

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
`-c`, `-d` and `-u` flags and locale collation are not supported.

**Memory and time grow with the file (GAP).** On a 64 KiB file of 1989
records, run locally with the debug build of `ken` on a shared machine, `uniq`
took 78 s with a peak RSS of 954 MiB, and its output equalled
`LC_ALL=C uniq`. Most of that is `Data.Text.Lines.lines` of the whole file in
the interpreter. The same program with only the read loop took 10 s and 73 MiB;
with `lines` and nothing after it, 79 s and 954 MiB. So `lines` costs about
13 KiB of memory and about 1 ms per input byte, and the memory grows in
proportion to the file: `uniq` on the first 32 KiB took 41 s and 511 MiB. At
that rate a 1 MiB file would need about 14 GiB, an extrapolation that was not
run. The fix belongs to the package or the runtime, not to this tool. A
file of 2^53 octets or more is refused as exceeding the requested range.
