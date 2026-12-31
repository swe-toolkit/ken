# Fold the lines of a file at a byte width

Run:

```sh
ken run examples/fold/fold.ken -- -b FILE
ken run examples/fold/fold.ken -- -b -s -w N FILE
```

`FILE` is any path. The output is what `LC_ALL=C fold -b` prints for the same
options. The tool breaks each line of the file by inserting LF so that no output
line holds more than `N` bytes, 80 by default.

- Without `-s`, a line longer than `N` bytes is cut every `N` bytes.
- With `-s`, it is cut after the last blank among its first `N` bytes, and
  at `N` bytes when there is no blank there. The blanks are HT and SP.
- Every byte counts as one, HT, BS and CR included. LF ends an input line.
  A line of exactly `N` bytes gets no inserted LF, and an unterminated last
  line gets no LF at the end.
- An empty file prints nothing.

The output follows from the six laws of `Data.Text.Fold`:

- `fold_chunked` and `fold_stream`: chunk boundaries do not change the
  output, and the emissions of `fold_step` from `fold_start` plus one
  `fold_finish` at the end equal `fold_list`.
- `fold_bounded`: the carried state never exceeds `N` bytes and holds no LF,
  so memory does not grow with the length of a line.
- `fold_erase`: no byte is lost; the pieces of a line concatenate back to
  it.
- `fold_fits`: a line of at most `N` bytes is not broken.
- `fold_maximal`: a longer line is cut at the last blank in its first `N`
  bytes with `-s`, or at `N`.

The file is read once, in order with `System.IO.foldFile`, at most 4096 octets
at a time, so it may also be a pipe. The chunks are kept, for the length of the
longest line has to be known first, so nothing is written until the input ends.
GNU writes as it reads. Then the tool folds at `N`, or at one more than that
length when it is smaller. Every line then has at most that many bytes and at
most `N`, so by `fold_fits` no line is broken at either width, and an empty line
has no segments at either; the output is the same. The width is a unary `Nat`,
one cell per byte, so this keeps a large `N` from being built.

Each chunk goes through `fold_step`, and its emissions are written to stdout
before the next chunk's turn. The `FoldState`, the pending bytes of the current
output line, is carried from chunk to chunk, so a line that crosses a read
boundary is folded as one line. At the end `fold_finish` of the last state is
written once.

- **0:** The output was written.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation, with the usage line.
- **3:** A console write failed.

Options may come in any order and may repeat; the last `-w` wins, and `N`
may be attached, as in `-w8`. `N` is one or more decimal digits with a value
of at least 1, of any size. Exactly one `FILE` is required.

The entrypoint declares `program capabilities FS APartial "/"
FollowWithinScope`, so it can read any file that its user can read and cannot
write one, and it follows every symbolic link. `RootExecution Allow` lets root
run it. It uses the interpreter and makes no native parity claim.

**Divergences from GNU fold.** Measured against coreutils 9.7 under
`LC_ALL=C`:

- Without `-b`, GNU counts display columns: HT advances to the next
  multiple of 8, BS moves back one column and CR returns to column 0. The
  tool has no column mode, so a missing `-b` exits 2 with the usage line.
- GNU exits 1 for `-w 0`, a width that is not a number, and any unknown
  option. The tool exits 2 with the usage line, keeping head's scheme.
- GNU exits 1 when stdout fails, and 1 for a missing file or a directory,
  with its own messages. The tool exits 3 for a failed write and prints
  `cannot read file: FILE` for an unreadable one.
- GNU refuses widths beyond its size type, such as
  `-w 99999999999999999999`, with exit 1. The tool accepts any positive
  decimal; such a width prints every line whole.
- Standard input, `-` as a name, `--`, several files, combined flags such as
  `-bs`, the obsolete `-N` spelling and the long options are not supported.
  Each is a usage error.

**Throughput (GAP).** A 64 KiB file finishes, slowly. The file held 45 lines of
1440 bytes, each 60 words of 24 bytes ending in SP, and then 691 bytes with no
LF. In the unoptimized build the tests use, `-b` took 1253 s and `-b -s` 1374 s,
run side by side at a load of 3 to 6, both with a peak RSS near 107 MB and both
byte-equal to GNU. The time was not attributed to a stage. In the package, each
byte takes the `length` of the pending bytes and appends at their end, so the
work per byte grows with the pending length, which is at most `N`. The fix
belongs to the package or the runtime's speed, and this tool does not change
when either improves. A file that has not ended after 2^54 reads is refused as
exceeding the requested range. A read takes at least a microsecond, so that is
more than 500 years away.
