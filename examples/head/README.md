# Print the first lines of a file

Run from the filesystem grant root:

```sh
ken run examples/head/head.ken -- [-n N] FILE
```

`FILE` is relative to that root. `head` prints the first `N` lines of the
file, 10 by default, byte for byte: the file through its `N`th LF, or the
whole file if it has fewer, unterminated last line included. That is
`Data.Text.Lines.head_bytes N` of the whole file. `-n 0` prints nothing; the
file is still opened, so a missing file is still an error.

The file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk goes through `head_step` with the number of
lines still owed, and its selected prefix is written to stdout before the next
read. `head_chunked` proves that this chunked output equals `head_bytes` of
the whole file, wherever the reads split it. When no line is owed, the step
ends the read with a step failure, `HeadDone`, which the tool reports as
success, so no read starts after the last owed LF and the rest of a large file
is never read.

- **0:** The lines were printed.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation, an invalid `N`, or an `N` above 100000.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim. Standard input, `-c`, the `-nN` spelling,
negative counts and several files are not supported.

**Ceiling on N (GAP).** The number of lines owed is a unary `Nat`, one cell
per line, built before the first read. So `N` is capped at 100000. The cap
lifts when the runtime gives `Nat` a binary representation
(RT-NAT-EVAL-BINARY for the interpreter); neither this tool nor the package
changes then. A file of 2^53 octets or more before its last owed line is
refused as exceeding the requested range.
