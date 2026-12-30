# Print the lines of files in reverse

Run from the filesystem grant root:

```sh
ken run examples/tac/tac.ken -- FILE...
```

Each `FILE` is relative to that root. `tac` prints each file's records in
reverse order, file by file in argument order, as GNU `tac` does with its
default separator. The records are `Data.Text.Lines.lines` of the whole file:
each ends just after its LF, and a nonempty unterminated tail is the last
record. Each record is printed as it was read, LF included, so an
unterminated last record is printed first and gets no LF: `a`, LF, `b`
prints `ba` and one LF. Each file is reversed on its own, so a record never
joins one from the next file. An empty file prints nothing.

The order is `Data.Collections.Derived.reverse`, and its two laws are the
tool's proved properties: `reverse::perm` says the printed records of a file
are a permutation of its records, each appearing as often as in the file,
and `reverse::involutive` says that reversing the printed records gives back
the file's records in their order.

Each file is read with `System.IO.foldFile`, from offset 0 and at most 4096
octets at a time. Each chunk is appended to the octets read before it, and the
records are cut once the whole file is read, so a record that spans two reads is
one record. A file's records are written before the next file is read. Nothing of
a file that fails part way is printed.

- **0:** Every file was printed.
- **1:** A file could not be opened or read. Stderr carries GNU's message, and
  the files after it are still printed. A file that cannot be opened gives `tac:
  failed to open NAME for reading: REASON`, with NAME always quoted. A file that
  opens and then fails to read, such as a directory, gives `tac: NAME: read
  error: REASON`, with NAME quoted only when it needs quoting. NAME is quoted as
  GNU quotes it. REASON is the C library's text for the host error.
  Ken's own refusals, such as for an absolute path, `..` or a symbolic link that
  leaves the working directory, print `Capability denied` or `Capability
  revoked`; GNU opens such a path. A failure with no errno prints `Unrecognized
  error`.
  For a directory GNU tac seeks before it reads, so its errno depends on the
  filesystem and may be `Invalid argument` or `Is a directory`; this tool reads,
  and prints `Is a directory`.
- **2:** Invalid invocation: no file, or an option.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial FollowWithinScope`, so
it can read with the supplied capability but cannot write files, and it follows
a symbolic link that stays under the working directory. A link that leaves it is
refused. `RootExecution Allow` lets root run it. It uses the interpreter and
makes no native parity claim. Standard input and the `-b`, `-r` and `-s` options
are not supported. An argument that starts with a dash and has more after it is
an option; a lone dash is a file name.

**Memory and time grow with the file (GAP).** On a 64 KiB file of 1886
records (65509 octets), run locally with the debug build of `ken` on a shared
machine, `tac` took 193 s with a peak RSS of 957 MiB, and its output equalled
GNU `tac`. This is an end-to-end figure: reading, cutting records, the
reversal and the writes were not timed separately, so no share of it is
attributed to one stage. The fix belongs to the package or the runtime, not
to this tool. A file of 2^53 octets or more is refused as exceeding the
requested range.
