# Dump the bytes of a file in hexadecimal

Run from the filesystem grant root:

```sh
ken run examples/od/od.ken -- -t x1 [-A o|x|n] [-v] FILE
```

`FILE` is relative to that root. `od` prints the file's bytes as GNU
`od -t x1` does with `LC_ALL=C`. Each row holds sixteen bytes, the last row
fewer, and each byte is a space and two lower-case hexadecimal digits. The
row starts with its address, the offset of its first byte. After the rows
comes the end address, the file's length, on a line of its own. `-A o`, the
default, writes addresses in octal with at least seven digits, `-A x` in
hexadecimal with at least six, and `-A n` writes no addresses and no end
line. Without `-v`, a row equal to the row just before it is not printed,
and a run of such rows becomes one `*` line; a row equal only to an earlier,
non-adjacent row is printed. `-v` prints every row. An empty file prints
`0000000` alone, or nothing under `-A n`.

The output is `byte_dump address verbose` from `Data.Text.ByteDump` on the
whole file, in one call, and its laws are the tool's proved properties:

- `dump_rows_concat`: the rows hold every byte of the file once, in order,
  sixteen to a row except the last.
- `dump_verbose_shape`: the rows start at offset 0 and sit sixteen bytes
  apart, `-v` prints every row, and the end address is the file's length.
- `squeeze_expand`: expanding each `*` into the rows it stands for gives
  back every row.
- `squeeze_canonical`: no `*` comes first or right after another, and no
  printed full row equals the row before it, so a run of equal adjacent
  full rows gets exactly one `*`.
- `address_roundtrip`: each address reads back as its offset, in either
  radix.

The package states no law for dumping a file in pieces, so the tool reads
the whole file before it dumps. It reads as `tac` does: `System.IO.readRange`
from offset 0, through a 4096-octet buffer, each chunk appended to the octets
read before it. Option parsing and the read are the tool's own.

`-t x1` is required, exactly once, and may be written `-tx1`. `-A` takes
`o`, `x` or `n`, and may be written `-Ax`; a later `-A` replaces an earlier
one. Options may be grouped, as in `-vtx1`, and may come before or after
`FILE`, until `--`.

- **0:** The file was dumped.
- **1:** The file could not be opened or read. Stderr names it as given, for
  example `cannot read file: missing`, and stdout is empty.
- **2:** Invalid invocation. Stderr is the usage line,
  `usage: od -t x1 [-A o|x|n] [-v] FILE`.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial FollowWithinScope`, so
it can read with the supplied capability but cannot write files, and it follows
a symbolic link that stays under the working directory. A link that leaves it is
refused. `RootExecution Allow` lets root run it. It uses the interpreter and
makes no native parity claim.

**Divergences from GNU `od`.**

- GNU defaults to `-t o2` and accepts other `-t` formats, a second `-t`
  (which prints a second line per row), `-A d`, `-j`, `-N`, `-w`, the long
  options, standard input (no `FILE`, or `-`) and several files. The tool
  exits 2 with its usage line for each.
- GNU exits 1 for a bad radix such as `-A q` and for `-A` with no value. The
  tool exits 2, keeping the `tac` scheme.
- For a missing file GNU prints `od: NAME: No such file or directory`; the
  tool prints `cannot read file: NAME`. For a directory GNU also prints the
  end address `0000000` on stdout; the tool prints nothing there.

**Memory and time grow with the file (GAP).** On files of the octets 0
through 255 repeated, so that no row is squeezed, run locally with the debug
build of `ken` on a shared machine: 16 KiB took 59 s with a peak RSS of
114 MiB, and 64 KiB took 178 s with a peak RSS of 241 MiB. Both outputs
equalled GNU `od -t x1`. These are end-to-end figures: reading, the dump and
the write were not timed separately, so no share of them is attributed to
one stage. The fix belongs to the package or the runtime, not to this tool.
A file of 2^53 octets or more is refused as exceeding the requested range.
