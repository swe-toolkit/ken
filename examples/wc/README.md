# Count lines, words and bytes

Run from the filesystem grant root:

```sh
ken run examples/wc/wc.ken -- FILE...
```

Each `FILE` is relative to that root. For each one, in order, `wc` prints
`lines words bytes FILE`, separated by single spaces. After more than one file
it prints the column sums as `lines words bytes total`. The counts are those
of `Data.Text.Lines.count_bytes` over the whole file: a line is an LF, so an
unterminated last line is not counted; a word is a run of bytes other than HT,
LF, VT, FF, CR and SP; every byte counts.

Each file is read with `System.IO.foldFile`, which reads it with `readRange`
from offset 0 through a 4096-octet buffer. Each chunk is folded into the
`Counts` carried from the chunk before, so a word or line that spans two reads
is counted once.
`count_chunked` proves that this chunked count equals the count of the whole
file, wherever the reads split it.

- **0:** Every file was counted.
- **1:** A file could not be opened or read. The lines of the files before it
  have been printed; stderr carries GNU's message, `wc: NAME: REASON`, and no
  total is printed. NAME is quoted only when it needs quoting, as GNU quotes it.
  REASON is the C library's text for the host error. CapabilityDenied and
  Revoked print `Capability denied` and `Capability revoked`. A host error this
  tool does not name prints `Unrecognized error` where GNU prints the C
  library's text, and so does a failure with no errno. For a directory GNU wc
  also prints a line of zero counts on stdout; this tool prints only the
  message.
- **2:** Invalid invocation (no file).
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim. Standard input and the `-l`, `-w` and `-c`
selectors are not supported, and the columns are not padded.

**Memory and time grow with the file (GAP).** `Counts` holds unary `Nat`s, so
the counts of a file take memory in proportion to its size, one cell per byte
seen and per line and word. On a 1 MiB file of mixed words and whitespace, run
locally with the debug build of `ken` on a shared machine, `wc` took 690 s
with a peak RSS of 656 MiB (a second run: 710 s, 655 MiB). The same program
with `Counts` restarted at each 4096-octet chunk, so that no count passes
4096, took 594 s with a peak RSS of 84 MiB. So the unary counts cost about 570
bytes of memory per input byte and about 14% of the time; the rest of the
time is the interpreter's per-byte fold, about 0.57 ms per byte, which any
representation of `Counts` pays. The memory cost lifts when the runtime gives
`Nat` a binary representation (RT-NAT-EVAL-BINARY for the interpreter);
neither this tool nor the package changes then. A file of 2^53 octets or more
is refused as exceeding the requested range.
