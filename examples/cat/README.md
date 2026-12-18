# Write files, showing hidden bytes on request

Run from the filesystem grant root:

```sh
ken run examples/cat/cat.ken -- [-AvTEetu] FILE...
```

Each `FILE` is relative to that root. `cat` writes the files in argument
order, as GNU `cat` does with `LC_ALL=C`. With no option the bytes are
written unchanged. The options select the notation of `Data.Text.Visible`
(spec §85), one `VisibleMode` for the whole output:

- `-v` shows each non-printing byte other than HT and LF in caret notation:
  `^@` to `^_` for the bytes below 0x20, `^?` for 0x7f, and `M-` before the
  low form of a byte of 0x80 or above.
- `-T` shows HT as `^I`.
- `-E` shows `$` before each LF. Without `-v`, a CR directly before an LF is
  shown as `^M`, so CRLF reads `^M$`; any other CR is written raw.
- `-A` is `-vTE`, `-e` is `-vE` and `-t` is `-vT`. Options combine, may be
  grouped (`-vE`) and may come before, between or after the files, until
  `--`. `-u` is accepted and ignored, as in GNU.

Each file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk goes through `visible_step`, starting from the
`VisibleState` the chunk before left, in the same file or in the previous
one, and what it emits is written before the next read. That state is one
held CR, kept back under `-E` without `-v` until the next byte shows whether
an LF follows it. `visible_finish` is applied once, after the last file,
and writes a CR still held then raw. So under `-E` a file ending in CR and
the next file starting with LF give `^M$`, as GNU gives.

The proved property behind the streaming is `visible_chunked`: one
`visible_step` over two chunks joined emits what two steps emit, the second
starting from the first one's state, and ends in the same state. So where
the 4096-octet reads, and the file boundaries, cut the input does not
change the output. The rendering of each byte is fixed by the laws
`caret_printable`, `caret_control`, `caret_delete`, `caret_high`,
`visible_tab`, `visible_newline`, `visible_other`, `visible_crlf` and
`visible_unpaired`.

- **0:** Every file was written.
- **1:** A file could not be opened, read or closed. Stderr names it as
  given (`cannot read file: FILE` or `cannot close file: FILE`), the files
  after it are still written, and the state it left passes on to them. A
  file closed only after all of it was written keeps that state. Exit 1 is
  also a failure to get or to release the one 4096-octet buffer that serves
  every file (`cannot allocate the read buffer`, `cannot release the read
  buffer`); it is released only after the final write. A resource failure
  that carries no state stops at once with exit 1 rather than guess one; the
  tool always closes each file itself, so this does not occur.
- **2:** Invalid invocation: no file, `-`, or an unsupported option. Stderr
  is the usage line.
- **3:** A console write failed. Nothing more is written.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim.

It differs from GNU `cat` in these ways:

- `-n`, `-b` and `-s` are not supported, nor are any long options, `--help`
  and `--version` included. They exit 2 with the usage line; GNU accepts
  them, and exits 1 for an unknown option.
- There is no standard input: at least one file is required, and `-` is not
  a file name. GNU reads standard input for both.
- A file that cannot be read is named as `cannot read file: FILE`, as in
  the other example tools, where GNU prints `cat: FILE:` and the system's
  reason.
- A failed write exits 3, where GNU exits 1.
- **Known defect, pending a catalog change.** If a read fails part way
  through a file, the next file starts from the state that file started
  with, not the state of its last chunk read, because `readRange`'s
  `ReadRangeFailed` carries no state. The two differ only under `-E`
  without `-v`, and only when a held CR was released inside the failed file
  or a CR ends its last chunk read. A failure on the first read, as for a
  directory, loses nothing. The fix waits on `readRange` returning the state
  reached with its failure.

**Time grows with the file (GAP).** On a 64 KiB file holding each of the 256
octets 256 times, run locally under `-A` with the debug build of `ken` on a
shared machine, `cat` took 74.7 s with a peak RSS of 92 MiB, and its 147968
octets of output equalled GNU `cat -A`. Each chunk is written before the
next is read, so the file is never held whole; only this one size was
measured. This is an end-to-end figure:
checking, reading, rendering and the writes were not timed separately, so
no share of it is attributed to one stage. The fix belongs to the package or
the runtime, not to this tool. A file of 2^53 octets or more is refused as
exceeding the requested range.
