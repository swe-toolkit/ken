# Merge the lines of files side by side

Run from the filesystem grant root:

```sh
ken run examples/paste/paste.ken -- FILE...
```

Each `FILE` is relative to that root. `paste` prints record i of every file
on output line i, the fields separated by TAB, as GNU `paste` does with its
default delimiter and without `-s`. The records are `Data.Text.Lines.lines`
of each whole file, each with its LF removed, so a nonempty unterminated
tail is the last record like any other. Every output line ends with exactly
one LF: `x`, LF, `y` prints `x`, LF, `y`, LF.

The files need not have the same number of records. Output stops after the
longest file's last record, and a file that has ended contributes an empty
field there, with its TAB still written: a file of the records `a`, `b` and
`c` beside one of `1` and `2` prints `a`, TAB, `1`, LF, `b`, TAB, `2`, LF,
`c`, TAB, LF. With three files a row past the end of two of them carries two
TABs. Files that are all empty print nothing.

Two columns are paired with `Data.Collections.Derived.zip`, and its laws are
the tool's proved properties: `zip_length` says the pairs are as many as
the shorter column, `zip_fst` says their first fields are that many of
the left column's in order, and `zip_snd` says the same of the right
column. The padding that brings both columns to the longer length before
`zip` is the tool's own definition and carries no proof. Once both columns
have that length, `zip_fst` and `zip_snd` say the pairs give back each padded
column whole and in order, so no record is dropped or moved to another row.

Each file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk is appended to the octets read before it, and
the records are cut once the whole file is read, so a record that spans two
reads is one field. Every file is read before anything is written.

- **0:** Every file was read and the rows printed.
- **1:** A file could not be opened or read. Stderr names it as given, and
  nothing is printed.
- **2:** Invalid invocation: no file, or an option.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial FollowWithinScope`, so
it can read with the supplied capability but cannot write files, and it follows
a symbolic link that stays under the working directory. A link that leaves it is
refused. `RootExecution Allow` lets root run it. It uses the interpreter and
makes no native parity claim. Standard input is not supported: with no file GNU
`paste` reads it, and this tool exits 2. The `-d`, `-s` and `-z` options are not
supported. An argument that starts with a dash and has more after it is an
option; a lone dash is a file name.

**Memory and time grow with the files (GAP).** On a 64 KiB file of 1930
records (65537 octets) beside a file of 1173 records (40000 octets, the last
unterminated), run locally with the debug build of `ken` on a shared machine,
`paste` took 107 s with a peak RSS of 958 MiB, and its output equalled GNU
`paste`. This is an end-to-end figure: reading, cutting records, the pairing
and the writes were not timed separately, so no share of it is attributed to
one stage. The fix belongs to the package or the runtime, not to this tool. A
file of 2^53 octets or more is refused as exceeding the requested range.
