# Print selected fields of each line

Run from the filesystem grant root:

```sh
ken run examples/cut/cut.ken -- [-d C] -f LIST FILE
```

`FILE` is relative to that root. For each line of the file, `cut` prints the
fields that `LIST` selects, joined by the delimiter, and one LF, as
`LC_ALL=C cut -d C -f LIST` does. The delimiter `C` is one byte, TAB by default.
An LF delimiter is refused with exit 2, where GNU instead treats the whole
input as one record whose fields are its lines.
`-d` and `-f` may come in either order, each once, before `FILE`.

`LIST` is comma-separated items: `N` selects field `N`, `N-M` fields `N` through
`M`, `N-` field `N` and every later one, and `-M` fields 1 through `M`. Fields
are numbered from 1. A field is printed once, in its place in the line, however
many items select it, and a number past the last field selects nothing. Empty
fields count and are kept: with `-d ,`, the line `,x,,y` has the fields ``, `x`,
`` and `y`, and `-f 1,3-` prints `,,y`. A line with no delimiter is printed
unchanged, which is GNU's default without `-s`. An unterminated last line is
printed with an LF.

The file is read whole with `System.IO.readRange` from offset 0, through a
4096-octet buffer, and split into lines with `Data.Text.Lines.lines`. Each line,
without its LF, goes through `fields C sel`, where `sel` is the predicate that
is true at index `N - 1` for each selected field number `N`. The selected fields
are joined with `join_fields C`, and the tool writes them and an LF, one line
per write. `fields_select` states that `fields` is the traversal of
`split_fields C` of the line from index 0, which visits each field once, in
order, and keeps it when `sel` accepts its index.

- **0:** The fields were printed.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation, a delimiter that is not one byte or is LF, an invalid
  `LIST`, or a field number above 100000. `LIST` is invalid if it is empty or
  has an empty item, a field number 0, an item with no number, such as `-`, or a
  decreasing range.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial FollowWithinScope`, so
it can read with the supplied capability but cannot write files, and it follows
a symbolic link that stays under the working directory. A link that leaves it is
refused. It uses the interpreter and makes no native parity claim. Standard
input, `-b`, `-c`, `-s`, `--complement`, `--output-delimiter`, the attached
`-d,` and `-f1` spellings and several files are not supported.

**Ceiling on field numbers (GAP).** Field indices are unary `Nat`s, as `head`'s
`N` is, so a field number is capped at 100000. A file of 2^53 octets or more is
refused as exceeding the requested range.

**Memory and time grow with the file (GAP).** On a 64 KiB file of 1990 lines,
the last unterminated, run locally with the debug build of `ken` on a shared
machine, `cut -f 2-` took 119 s with a peak RSS of 960 MiB, and its output
equalled `LC_ALL=C cut -f 2-`. Two attribution probes on the same file, run for
SORT-UNIQ as copies of the `uniq` of that time with the output step replaced,
bound where that goes. One that read the file whole and wrote it back took 10 s
and 73 MiB. One that instead split the file with `Data.Text.Lines.lines`,
converted each line to `Bytes` with `list_to_bytes` and wrote it took 79 s and
954 MiB. So that line pipeline, not the field selection, accounts for most of
the cost, about 13 KiB of memory and 1 ms per input byte; the probes do not
separate `lines` from the conversion and the writes. At that rate a 1 MiB file
would need about 14 GiB, an extrapolation that was not run. The fix belongs to
the package or the runtime, not to this tool.
