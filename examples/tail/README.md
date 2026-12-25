# Print the last lines of a file

Run from the filesystem grant root:

```sh
ken run examples/tail/tail.ken -- [-n N] FILE
```

`FILE` is relative to that root. `tail` prints the last `N` lines of the file,
10 by default, byte for byte, as `LC_ALL=C tail -n N` does: an unterminated last
line counts as a line and is printed without an LF added, and a final LF does
not start an empty line. That is `Data.Text.Lines.tail_bytes N` of the whole
file. `-n 0` prints nothing, and an `N` at or above the number of lines prints
the whole file.

The file is read with `System.IO.readRange` from offset 0, through a 4096-octet
buffer. The read carries one `TailState`, starting from `tail_start`, and each
chunk is folded into it with `tail_step N`. At end of file `tail_finish N` of
the final state is written to stdout in one write. `tail_chunked` proves that
the state after the chunks equals the state after the whole file as one chunk,
wherever the reads split it, so the output is `tail_bytes N` of the file. The
state holds at most `N` complete lines and the bytes after the last LF, so its
size is bounded by `N` lines rather than by the file.

- **0:** The lines were printed.
- **1:** The file could not be opened or read. Stderr names it as given.
- **2:** Invalid invocation, an invalid `N`, or an `N` above 100000.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial FollowWithinScope`, so
it can read with the supplied capability but cannot write files, and it follows
a symbolic link that stays under the working directory. A link that leaves it is
refused. It uses the interpreter and makes no native parity claim. Standard
input, `-c`, `+N`, the `-nN` spelling, following a growing file and several
files are not supported.

**Ceiling on N (GAP).** `N` is a unary `Nat`, so it is capped at 100000. A file
of 2^53 octets or more is refused as exceeding the requested range.

**Time grows with the file, and faster with long or kept lines (GAP).** These
were measured locally with the debug build of `ken` on a shared machine. On a 64
KiB file of 1990 lines, the last unterminated, `tail` with the default `-n 10`
took 134 s with a peak RSS of 77 MiB, and its output equalled `LC_ALL=C tail`.
The memory stays flat because the state holds ten lines. The time is about 2 ms
per input byte. Attribution probes on the same file, run for SORT-UNIQ as copies
of the `uniq` of that time with the output step replaced, put reading and
writing low: one that read the whole file through the same 4096-octet buffer and
wrote it took 10 s, and one that also turned it into a byte list with
`bytes_to_list` and back before writing took 10 s. So most of the rest is likely
the per-byte fold of `tail_step` in the interpreter; no probe isolates it. Two
shapes of input cost far more. The pending line grows by appending one byte to a
list, so a line costs time quadratic in its length: a 4 KiB file whose third
line is 4081 octets took 540 s. And when `N` is at or above the number of lines,
every line stays in the state: on files of 25, 50 and 100 ten-octet lines, `-n
1000` took 8.7 s, 11.3 s and 31.3 s, against about 8.5 s at `-n 3`, so the extra
time grew about eightfold each time the line count doubled. On the 4 KiB test
fixture of 412 lines, `-n 1000` took 1513 s with a peak RSS of 80 MiB, and
printed the whole file. The fix belongs to the package or the runtime, not to
this tool.
