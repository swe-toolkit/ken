# Fold the lines of a file at a byte width

Run from the filesystem grant root:

```sh
ken run examples/fold/fold.ken -- -b FILE
ken run examples/fold/fold.ken -- -b -s -w N FILE
```

`FILE` is relative to that root. The output is what `LC_ALL=C fold -b`
prints for the same options. The tool breaks each line of the file by
inserting LF so that no output line holds more than `N` bytes, 80 by
default.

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

The file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk goes through `fold_step`, and its emissions are
written to stdout before the next read. The `FoldState`, the pending bytes of
the current output line, is the read's accumulator, so a line that crosses a
read boundary is folded as one line. At end of file `fold_finish` of the last
state is written once.

- **0:** The output was written.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation, with the usage line, or an `N` above 100000.
- **3:** A console write failed.

Options may come in any order and may repeat; the last `-w` wins, and `N`
may be attached, as in `-w8`. `N` is one or more decimal digits with a value
of at least 1. Exactly one `FILE` is required.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim.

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
- GNU refuses only widths beyond its size type, such as
  `-w 99999999999999999999`, and accepts `-w 100001`. The tool refuses
  every `N` above 100000; see the ceiling below.
- Standard input, `-` as a name, `--`, several files, combined flags such as
  `-bs`, the obsolete `-N` spelling and the long options are not supported.
  Each is a usage error.

**Ceiling on N (GAP).** The width is a unary `Nat`, one cell per byte of
width, built before the first read. So `N` is capped at 100000, as head
caps its count. The cap lifts when the runtime gives `Nat` a binary
representation (RT-NAT-EVAL-BINARY for the interpreter); neither this tool
nor the package changes then.

**Throughput (GAP).** A 64 KiB file finishes, slowly. The file held 45
lines of 1440 bytes, each 60 words of 24 bytes ending in SP, and then 691
bytes with no LF. In the unoptimized build the tests use, `-b` took 1183 s
and `-b -s` 1247 s, both with a peak RSS near 105 MB and both byte-equal to
GNU, at a load near 2. The time was not attributed to a stage. In the
package, each byte takes the `length` of the pending bytes and appends at
their end, so the work per byte grows with the pending length, which is at
most `N`. The fix belongs to the package or the runtime's speed, and this
tool does not change when either improves. A file of 2^53 octets or more is
refused as exceeding the requested range.
