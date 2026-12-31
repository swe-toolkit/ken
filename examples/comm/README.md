# Compare two sorted files line by line

Run:

```sh
ken run examples/comm/comm.ken -- [-123] FILE1 FILE2
```

Each file is any path. `comm` prints three columns, as `LC_ALL=C comm` does when
both files are sorted: records only in `FILE1`, records only in `FILE2`, and
records in both. A record in the second column is preceded by one tab, and a
record in the third by two. Each printed record is followed by one LF.

The records are those that `Data.Text.Lines.lines` cuts from the whole file,
each record compared without its LF, and a nonempty
unterminated tail is the last record. The rows are
`Algorithm.Sorting.SortedCompare.sorted_compare` with `bytes_ord_leq`, the
order `sort` prints in, and each row's constructor names its column:
`FirstOnly`, `SecondOnly` or `InBoth`. Two equal records pair once, so a record
that occurs twice in `FILE1` and once in `FILE2` prints once in each of the
first and third columns. Two empty files print nothing, and with one empty
file every record of the other prints in that file's column.

`-1`, `-2` and `-3` suppress the column with that number. They can be combined
in one argument (`-12`, `-23`, `-13`, `-123`) or given as separate arguments
before the files. A suppressed column prints nothing and takes its tab with it,
so with `-1` the records in both files are preceded by one tab, and with `-12`
by none.

Each file is read in order with `System.IO.foldFile`, at most 4096 octets at a
time, so it may also be a pipe. Each chunk is appended to the octets read before
it, and the records are cut once the whole file is read, so a record that spans
two reads is one record. `FILE1` is read before `FILE2`.

- **0:** The rows were printed.
- **1:** A file could not be opened or read. Stderr names the first such file
  as given.
- **2:** Invalid invocation: not exactly two files, or a flag other than the
  digits 1, 2 and 3 after a dash.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS ReadOnly "/"
FollowWithinScope`, so it can read any file that its user can read and cannot
write one, and it follows every symbolic link. `RootExecution Allow` lets root
run it. `ken native-build` builds it: in 9 calls the native program and `ken
run` gave the same output, messages and exit code. The rows of its test run it
under `ken run` only. Standard input as an operand, `--check-order`,
`--nocheck-order`, `--output-delimiter`, `-z`, `--total` and locale collation
are not supported. A lone `-` is read as a file of that name. Unsorted input is
not diagnosed; the output is whatever the merge walk gives.

**Memory and time grow with the files (GAP).** On a pair of 64 KiB files of 1927
records each, run locally with the debug build of `ken` on a shared machine,
`comm` took 200 s with a peak RSS of 960 MiB, and its output equalled `LC_ALL=C
comm`. The run overlapped other test runs, so the time is an upper bound for
that machine. This is an end-to-end figure: reading, cutting records, the walk
and the writes were not timed separately, so no share of it is attributed to one
stage. The fix belongs to the package or the runtime, not to this tool. A file
that has not ended after 2^54 reads is refused as exceeding the requested range.
A read takes at least a microsecond, so that is more than 500 years away.
