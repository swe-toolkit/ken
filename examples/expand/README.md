# Expand the tabs of files to spaces

Run:

```sh
ken run examples/expand/expand.ken.md -- [OPTION]... [FILE]...
```

`FILE` is any path, and `-` is standard input, which is also read if there is no
FILE. The output is what `LC_ALL=C expand` prints for the same arguments. The tool
copies the files to stdout, one after the other, with each tab (HT) converted to
spaces up to the next tab stop. The stops are `N` columns apart, 8 by default.

| Option | Meaning |
|---|---|
| `-t N`, `--tabs=N`, `-N` | tab stops every N columns |
| `-i`, `--initial` | convert only the tabs among the blanks at the start of a line |
| `--help`, `--version` | print this tool's text and exit |

- An HT emits one to `N` spaces and lands on the next stop. An HT already
  at a stop emits `N` spaces.
- With `-i`, only an HT in a line's leading run of SP and HT is converted.
  Once the line holds any other byte, its HTs are copied.
- LF ends a line and resets the column to 0. BS steps the column back one,
  but not below 0, and ends a leading run of blanks. Every other byte, CR
  included, advances the column by one.
- An unterminated last line gets no LF, and the next file goes on at its column. An
  empty file prints nothing.

The output follows from the laws of `Data.Text.Expand` (spec §80):

- `expand_chunked`: chunk boundaries do not change the output. Feeding two
  pieces in turn, carrying the state from the first into the second, gives
  the same emissions and the same final state as feeding them joined.
- `expand_stops`: a converted HT emits between one and `N` spaces, and the
  column it leaves is a multiple of `N`.
- `expand_no_tab`: without `-i`, every byte the tool emits is SP or a byte
  that is not HT.
- `expand_newline` and `expand_backspace`: LF resets the column and the
  leading-blank flag; BS steps the column back one, clamped at 0.

The reading of the options is the catalog's `Capability.Process.Options`, that of `N`
its `Data.Text.TabStops`, and that of the files its `Capability.System.Operand`. A
file is read in order, at most 4096 octets at a time, so it may also be a pipe. Each
piece goes through `expand_step` with the same `-i` and the same tab size, one
spacing for the whole input, and its emissions are written to stdout before the next
read. The `ExpandState` is carried from piece to piece and from file to file, so a
line that crosses a read boundary is expanded as one line, and by `expand_chunked`
the boundary cannot be seen in the output.

**Exit codes**

- **0:** The output was written, or the text of `--help` or `--version`.
- **1:** An argument was refused, and nothing was converted. Or a file could not be
  opened, read or closed, and stderr says `expand: NAME: REASON`, as GNU does; the
  others were converted. `NAME` is quoted as GNU quotes it, by `shell_escape_bytes`
  from `Data.Text.ShellEscape`: bare when it needs no quotes, as `a.txt`, and
  otherwise quoted, as `'a:b'` and `"it's"`. Or the output could not be written, and
  stderr says `expand: write error: REASON`. If the reader of a pipe has gone, only
  the exit code says so.

The entrypoint declares `program capabilities FS ReadOnly "/"
FollowWithinScope`, so it can read any file that its user can read and cannot
write one, and it follows every symbolic link. `RootExecution Allow` lets root
run it.

**Divergences from GNU expand.** Measured against coreutils 9.7 under `LC_ALL=C`:

- **Lists of tab stops.** GNU accepts a list, such as `-t 2,5` or `-t 2 -t 5`; on
  `a` HT `b` HT `c` LF, `-t 2,5` prints `a b  c` LF. The tool takes a single spacing,
  and refuses a list with `expand: a list of tab stops is not supported` and exit 1.
- **`--help` and `--version`** print this tool's own text.
- **Large sizes.** The size is a unary `Nat`, built once for the whole input, so a
  size below 2^63 that is too large to build does not finish, on any input.
- **A stop that is too large, with a `/` or `+` in it or at once after it,** makes GNU
  repeat its messages, for some texts without end. The tool gives each once.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Closed standard streams.** A closed standard input reads as empty, and a closed
  standard output takes every write, with exit 0. GNU prints `Bad file descriptor`
  for either and exits 1.
- **Throughput.** Each converted HT costs time linear in its column in the
  package, so a line with many tabs is slow. The fix belongs to the package, and
  this tool does not change when it lands.
- **An input that does not end.** After almost 2^55 reads it is refused with `File
  too large`. A read takes at least a microsecond, so that is more than 1,000 years
  away, and it was not measured.
