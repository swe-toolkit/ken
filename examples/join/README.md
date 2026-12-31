# Join two sorted files on their first field

Run:

```sh
ken run examples/join/join.ken -- [-a N] [-v N] FILE1 FILE2
```

Each file is any path. `join` prints one line for each pair of records, one from
each file, whose keys are equal, as `LC_ALL=C join` does when both files are
sorted on their first field. Each printed line is the key, the rest of the
`FILE1` record's fields and the rest of the `FILE2` record's fields, one space
apart, followed by one LF.

The records are those that `Data.Text.Lines.lines` cuts from the whole file,
each record taken without its LF, and a nonempty unterminated
tail is the last record. A record's fields are its maximal runs of bytes other
than space and tab. Leading blanks, trailing blanks and runs of blanks make no
empty field, and CR, VT and FF are field bytes. The key is the first field, or
empty when the record has none, so two blank-only records pair and print an
empty line. Field splitting, the key and the output line are this tool's own
definitions, with `Data.Text.Lines.join_fields` putting the spaces back.

The rows are `Algorithm.Sorting.MergeJoin.merge_join` over the two record
lists, with one order: `bytes_ord_leq` on the keys. Three of its laws describe
the output:

- `merge_join_sound`: every paired row joins two records with equal keys.
- `merge_join_count`: a key that occurs `m` times in `FILE1` and `n` times in
  `FILE2` gives `m × n` paired rows, a full cross product.
- `merge_join_unpaired`: the unpaired rows of each file are exactly that file's
  records with no equal key in the other, in input order.

Equal keys are byte-equal keys, since `bytes_ord_leq` is antisymmetric. The
paired rows of one key are ordered by `FILE1` and then by `FILE2`, and the
unpaired rows interleave with them in key order.

The last two laws assume both inputs are sorted (`is_sorted`) and the order is
transitive. Transitivity is a catalog proof, the `trans` proof for
`bytes_ord_leq` in `Core.Classes.LawfulClasses`. Sortedness is checked at run
time: before the walk, the tool checks every adjacent pair of `FILE1`'s records,
then of `FILE2`'s, with the same order, and walks only if no record is ordered
before its predecessor. This decides the adjacent-pair property that `is_sorted`
states, but no proof connects the check to `is_sorted`.

`-a 1` and `-a 2` also print the unpaired records of that file; `-v 1` and
`-v 2` print them and stop the paired rows. The number can be attached (`-a1`)
or given as the next argument. Options repeat, apply in any order and may come
after the files, so `-v1 -a1` prints what `-v1` prints. An unpaired record
prints its fields one space apart, so a blank-only record prints as an empty
line.

Each file is read in order with `System.IO.foldFile`, at most 4096 octets at a
time, so it may also be a pipe. Each chunk is appended to the octets read before
it, and the records are cut once the whole file is read, so a record that spans
two reads is one record. `FILE1` is read before `FILE2`.

- **0:** The rows were printed.
- **1:** A file could not be opened or read, a file number other than `1` or
  `2` was given, or an input is not sorted. Stderr names the first unreadable
  file as given (`cannot read file: NAME`), or the bad number
  (`join: invalid file number: 'N'`). For unsorted input it prints
  `join: NAME:N: is not sorted: LINE`, with the line number of the first record
  out of order and its bytes, then `join: input is not in sorted order`, and no
  rows are printed.
- **2:** Invalid invocation: not exactly two files, an option other than `-a`
  or `-v`, a lone `-` or `-a` or `-v` with no number after it.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS ReadOnly "/"
FollowWithinScope`, so it can read any file that its user can read and cannot
write one, and it follows every symbolic link. `RootExecution Allow` lets root
run it. `ken native-build` builds it: in 12 calls the native program and `ken
run` gave the same output, messages and exit code. The rows of its test run it
under `ken run` only.

These behave differently from GNU `join`:

- `-t`, `-1`, `-2`, `-j`, `-o`, `-e`, `-i`, `--header`, `-z`,
  `--check-order`, `--nocheck-order` and locale collation are not supported;
  they exit 2 with usage. Standard input is not supported, and a lone `-` exits
  2 with usage.
- GNU checks order lazily. It reports an out-of-order line only when the line
  cannot be paired, after printing the rows before it, and it exits 1 at the
  end. This tool checks both files completely before the walk and prints no
  rows when either is unsorted. The two messages are GNU's, for the first
  out-of-order record of the first unsorted file.
- An unreadable file is reported as `cannot read file: NAME`, as the other
  tools here report it, not with the system's error text.

**Memory and time grow with the files (GAP).** On a pair of 64 KiB files of 4369
records each, sorted, each ending in an unterminated record, and joining to 2498
rows, run locally with the debug build of `ken` on a shared machine (load
average about 4.5), `join` took 340 s with a peak RSS of 989 MiB, and its output
equalled `LC_ALL=C join`. This is an end-to-end figure: reading, cutting
records, the order check, the walk and the writes were not timed separately, so
no share of it is attributed to one stage. The fix belongs to the package or the
runtime, not to this tool. A file that has not ended after 2^54 reads is refused
as exceeding the requested range. A read takes at least a microsecond, so that
is more than 500 years away.
