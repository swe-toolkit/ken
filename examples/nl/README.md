# Number the lines of files

Run from the filesystem grant root:

```sh
ken run examples/nl/nl.ken -- FILE...
```

Each `FILE` is relative to that root. `nl` numbers the non-empty lines of its
files as one stream, file by file in argument order, as GNU `nl` does with its
default options. The records are `Data.Text.Lines.lines` of each whole file,
each with its LF removed, so a nonempty unterminated tail is the last record
like any other. Every output line ends with exactly one LF.

A non-empty record prints its number right-aligned in six columns, a TAB,
then the record: `a`, LF, LF, `b`, LF prints five spaces, `1`, TAB, `a`, LF,
then seven spaces and an LF, then five spaces, `2`, TAB, `b`, LF. An empty
record prints seven spaces and an LF and takes no number, so the next
non-empty record gets the number it did not. The second file is numbered from
where the first stopped. An empty file prints nothing.

The number text is `Capability.Parsing.Numeric.render_decimal`, and its law
`render_decimal_digits` is the tool's proved property: the text consists only
of decimal digits. That law does not say the text is the number's value, and
no round-trip law covers `render_decimal`. Its exact rendering is specified
below 10^16. A number counts records and a file of 2^53 octets or more is
refused, so only several files of nearly that size together could pass it.
The six-column padding, the counter and the empty-record rule are the tool's
own definitions and carry no proof.
A number wider than six digits is printed whole; this follows from the
padding's definition and is not tested, because a file of a million records
is out of reach at the cost measured below.

Each file is read with `System.IO.readRange` from offset 0, through a
4096-octet buffer. Each chunk is appended to the octets read before it, and
the records are cut once the whole file is read, so a record that spans two
reads is one numbered line. Each file's lines are printed before the next
file is read.

- **0:** Every file was read and its lines printed.
- **1:** A file could not be opened or read. Stderr names it as given, and
  the remaining files are still numbered and printed, from where the stream
  stopped.
- **2:** Invalid invocation: no file, or an option.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial`, so it can read
with the supplied capability but cannot write files. It uses the interpreter
and makes no native parity claim. Standard input is not supported: with no
file GNU `nl` reads it, and this tool exits 2. GNU `nl` treats a line of
exactly `\:`, `\:\:` or `\:\:\:` as a section delimiter; this tool numbers
such a line as text. No option is supported. An argument that starts with a
dash and has more after it is an option; a lone dash is a file name.

**Memory and time grow with the file (GAP).** On a 64 KiB file of 3501
records (65536 octets, one in seven empty, the last unterminated), run
locally with the debug build of `ken` on a shared machine, `nl` took 182 s
with a peak RSS of 958 MiB, and its output equalled GNU `nl`. This is an
end-to-end figure: reading, cutting records, numbering and the writes were
not timed separately, so no share of it is attributed to one stage. The fix
belongs to the package or the runtime, not to this tool.
