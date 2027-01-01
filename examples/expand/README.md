# Expand the tabs of a file to spaces

Run:

```sh
ken run examples/expand/expand.ken.md -- FILE
ken run examples/expand/expand.ken.md -- [-i] [-t N] FILE
```

`FILE` is any path. The output is what `LC_ALL=C expand` prints for the same
options. The tool copies the file to stdout with each tab (HT) converted to
spaces up to the next tab stop. The stops are `N` columns apart, 8 by default.

- An HT emits one to `N` spaces and lands on the next stop. An HT already
  at a stop emits `N` spaces.
- With `-i`, only an HT in a line's leading run of SP and HT is converted.
  Once the line holds any other byte, its HTs are copied.
- LF ends a line and resets the column to 0. BS steps the column back one,
  but not below 0, and ends a leading run of blanks. Every other byte, CR
  included, advances the column by one.
- An unterminated last line gets no LF, and an empty file prints nothing.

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

The option parsing and the read loop are the tool's own. The file is read in
order, at most 4096 octets at a time, so it may also be a pipe. Each chunk goes
through `expand_step` with the same `-i` and the same tab size, one spacing for
the whole file, and its emissions are written to stdout before the next read.
The `ExpandState` is carried from chunk to chunk, so a line that crosses a read
boundary is expanded as one line, and by `expand_chunked` the boundary cannot be
seen in the output.

- **0:** The output was written.
- **1:** The file could not be opened or read. Stderr says
  `expand: NAME: REASON`, as GNU does. `NAME` is quoted as GNU quotes it,
  by `shell_escape_bytes` from `Data.Text.ShellEscape`: bare when it needs
  no quotes, as `a.txt`, and otherwise quoted, as `'a:b'` and `"it's"`.
  Or the output could not be written, and stderr says
  `expand: write error: REASON`.
- **2:** Invalid invocation, with the line
  `usage: expand [-i] [-t N] FILE`.

The options may come in any order, before or after FILE. `-i` may repeat.
`N` may be attached, as in `-t4`. It is one or more decimal digits with a
value of at least 1 and below 2^63, and leading zeros are allowed. Exactly
one `FILE` is required.

The entrypoint declares `program capabilities FS ReadOnly "/"
FollowWithinScope`, so it can read any file that its user can read and cannot
write one, and it follows every symbolic link. `RootExecution Allow` lets root
run it. It uses the interpreter and makes no native parity claim.

**Divergences from GNU expand.** Measured against coreutils 9.7 under
`LC_ALL=C`, except three paths: a failed release of the read buffer, a resource
failure with no errno, and a file that does not end. Those bullets say so.

- GNU accepts a list of tab stops, such as `-t 2,5` or `-t 2 -t 5`; on
  `a` HT `b` HT `c` LF, `-t 2,5` prints `a b  c` LF. The tool takes a
  single spacing, and a list or a second `-t` exits 2 with the usage line.
- GNU accepts a tab size as an option of its own, `-N`: on `a` HT `b` LF,
  `-4` prints `a   b` LF and exits 0, as `-t 4` does. The tool refuses `-N`
  with the usage line and exit 2.
- The tool ignores `POSIXLY_CORRECT`. With it GNU ends the options at the first
  operand, so `expand FILE -t4` looks for a file `-t4`.
- GNU exits 1 for `-t 0`, a size that is not a number, a missing size and
  any unknown option. The tool exits 2 with the usage line, keeping head's
  scheme. GNU also accepts `-t +4` and an empty `-t ''`, which the tool
  refuses the same way.
- GNU refuses a size of 2^63 (9223372036854775808) or more, such as
  `-t 99999999999999999999`, with "tab stop is too large" and exit 1. The
  tool refuses the same sizes, leading zeros included, with exit 2 and the
  usage line. The size is a unary `Nat`, built once for the whole file, so
  a size below 2^63 that is too large to build does not finish, on any
  file.
- **After a failed write** the tool stops. GNU reads on until it has lost more
  than 4096 octets. So if FILE cannot be closed either, or cannot be read to its
  end, GNU prints `expand: NAME: REASON` and then `expand: write error`, and the
  tool prints only `expand: write error: REASON`. Both exit 1.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- An empty FILE names the working directory to the host, so the tool prints
  `expand: '': Is a directory`, where GNU prints `No such file or directory`.
- A resource failure with no errno prints `Unrecognized error`, and was not
  measured against GNU.
- **A failed release.** If `FILE` cannot be closed, the tool prints
  `expand: NAME: REASON` with the reason for the host's error and exits 1, as GNU
  does. Any output already written stays written. If the read buffer cannot be
  released, it does the same. GNU has no such buffer, and no test makes that
  release fail.
- Standard input, a FILE of `-`, several FILEs, `--`, combined flags such
  as `-it4` or `-ii`, and the long options `--initial`, `--tabs`, `--help`
  and `--version` are not supported. Each exits 2 with the usage line.
- **Throughput.** Each converted HT costs time linear in its column in the
  package, so a line with many tabs is slow. The fix belongs to the package, and
  this tool does not change when it lands. A file that has not ended after 2^54
  reads is refused with `File too large`. A read takes at least a microsecond,
  so that is more than 500 years away, and it was not measured.
