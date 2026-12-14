# Translate, delete or squeeze the bytes of a file

Run from the filesystem grant root:

```sh
ken run examples/tr/tr.ken -- SET1 SET2 FILE
ken run examples/tr/tr.ken -- -d SET1 FILE
ken run examples/tr/tr.ken -- -s SET1 FILE
ken run examples/tr/tr.ken -- -s SET1 SET2 FILE
```

`FILE` is relative to that root. The output is what `LC_ALL=C tr` prints
with the file as standard input. `tr` works on bytes, and LF is an ordinary
byte to it.

- `SET1 SET2` maps each byte of `SET1` to the byte of `SET2` at the same
  position, through `Data.Text.Translate.translate_list`. A `SET2` shorter
  than `SET1` is extended by its last byte, and a byte repeated in `SET1`
  takes the target of its last occurrence.
- `-d SET1` deletes the bytes of `SET1`, through `delete_list`.
- `-s SET1` squeezes each run of a repeated byte of `SET1` to one byte,
  through `squeeze_step`.
- `-s SET1 SET2` translates, then squeezes the bytes of `SET2`.

A set is a sequence of single bytes, the escapes `\n`, `\t` and `\\`, and
ranges such as `a-z` between two of those in ascending order. A `-` at the
start or end of a set is a literal byte.

The file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk is translated, deleted or squeezed and written
to stdout before the next read. The squeeze state, the last byte written, is
the read's accumulator, so a run that crosses a read boundary is squeezed as
one run. `squeeze_chunked` proves that two chunks give the output of one step
over their concatenation.

- **0:** The output was written.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation, an invalid set, or an empty `SET2` when
  translating, with or without `-s`. An invalid set is a descending range, an
  escape other than the three above, or a trailing backslash; stderr names
  the set as given.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim. Standard input, `-c`, `-t`, `-ds`,
character classes, `[c*n]`, `[=c=]` and octal escapes are not supported. A
first argument of `-` followed by any bytes is read as a flag, so a `SET1`
that starts with `-` is refused.

**Throughput (GAP).** Each byte is compared with every byte of a set, so the
interpreter's time grows with the set size times the file size. On a 64 KiB
file, in the unoptimized build the tests use, `-d abc` took 32 s and
`-s a` 61 s, while `-s a-z` took 385 s and `a-z A-Z` 486 s; memory stayed
under 80 MB. Two package costs set the per-byte work. For translation,
`translate_scan` walks all of `SET1` for every input byte. For squeezing,
`squeeze_step` evaluates `squeeze_drops` three times per byte: twice in
`squeeze_emit` and once in `squeeze_final`. The fix belongs to the package or
the runtime's speed, and this tool does not change when either improves. A
file of 2^53 octets or more is refused as exceeding the requested range.
