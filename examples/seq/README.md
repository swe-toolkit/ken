# Print a sequence of integers

Run it with no filesystem access needed:

```sh
ken run examples/seq/seq.ken -- [-s SEP] [-w] [FIRST [INCREMENT]] LAST
```

`seq` prints the integers FIRST, FIRST + INCREMENT, and so on while they do
not pass LAST, as GNU `seq` does with `LC_ALL=C`. FIRST and INCREMENT
default to 1. A negative INCREMENT counts down, and a sequence that starts
past LAST prints nothing: `seq 1 0` prints nothing and exits 0. SEP goes
between values, not after the last one, and one LF ends the output when a
value was printed, so `seq -s, 3` prints `1,2,3` and an LF. SEP defaults to
LF. The values are written up to 100 at a time, so a long sequence
streams.

The values are `Int`, which is arbitrary precision, so a sequence past 2^64
stays exact: `seq 18446744073709551615 18446744073709551617` prints the
three values.

**`-w` width.** Under `-w` every value is padded with zeros to one width,
and a negative value's zeros go after its minus sign. As in GNU `seq`, the
width comes from the FIRST and LAST operands as written, not from the
printed values: it is the length of the wider of the two, counting a minus
sign and leading zeros and not counting a plus sign. INCREMENT does not
count. So `seq -w -3 3` prints `-3` through `03`, `seq -w 1 4 10` prints
`01`, `05` and `09`, and `seq -w 001 3` prints `001` through `003`.

Options come before the operands. `-s` takes the rest of its cluster or the
next argument as SEP, `-w` may share a cluster with it (`-ws,`), and `--`
ends the options. An argument that is a dash followed by a digit is a
negative operand, and the first operand ends the options, so an option
after it is an invalid operand.

An operand is an optional sign and decimal digits.
`Capability.Parsing.Numeric.parse_int_chars` parses a minus sign and the
digits. It takes no plus sign, so the tool drops a leading plus and parses
the rest with `parse_nat_chars`, which refuses a second sign.

- **0:** The sequence was printed.
- **1:** INCREMENT is zero. Stderr is `seq: invalid Zero increment value:`
  and the operand as given in quotes, the first line GNU prints.
- **2:** Invalid invocation: no LAST, more than three operands, an operand
  that is not an integer, an unsupported option, or `-s` with no SEP. Stderr
  is the usage line.
- **3:** A write to stdout failed.

The entrypoint declares `program capabilities FS APartial`, as the other
tools do, and never uses the filesystem. It uses the interpreter and makes
no native parity claim.

## Divergences from GNU seq

- **Integers only.** GNU accepts floating point: `seq 1.5`, `seq 1e2`,
  `seq 0x10` and `seq -w -.5 2` all print. The tool exits 2 with the usage
  line for any operand that is not an optional sign and decimal digits,
  leading or trailing blanks included.
- **Exit codes.** GNU exits 1 for every invalid invocation and for a write
  error. The tool exits 2 and 3, as the other tools here do.
- **Messages.** The usage line replaces GNU's error and `Try 'seq --help'`
  lines. The zero-increment message is GNU's first line only.
- **Exact where GNU rounds.** GNU keeps values exact past 2^64 only on its
  plain path, as in the row above. Under `-w`, with a negative value, or with
  an increment past 2^64 it computes in `long double`, which is exact only to
  2^64: `seq -w 18446744073709551615 18446744073709551617` prints
  `18446744073709551616` twice, and `seq -18446744073709551617
  -18446744073709551615` starts at `-18446744073709551616`. The tool computes
  in `Int` and prints the exact values.
- **No negative zero.** GNU keeps a negative zero: `seq -w -0 1` prints
  `-0` and `01`. `Int` has none, so the tool prints `00` and `01`, and
  `seq -0 1` prints `0` and `1`.
- **Not supported:** `-f FORMAT` and the long options `--separator`,
  `--equal-width`, `--format`, `--help` and `--version`.

## Authoring findings

- **A console write costs far more than rendering a value.** Writing each
  value on its own, `seq 10000` took 653 s in the debug interpreter, at a
  peak RSS of 57 MiB, against about 5 s to render 1000 values with the
  write removed. So the tool renders up to 100 values and writes them in one
  write, and `seq 10000` then took 36.5 s at 55 MiB, its 48894 octets equal
  to GNU's. Both runs were local, on a shared machine. The per-write cost
  was not traced to a crate.
- **No `Int` to `Nat` bridge, so every loop needs a structural bound.**
  `Int` has no destructor, so the sequence cannot recurse on the count of
  values. The tool bounds the run instead: each printed value lies between
  FIRST and LAST, so with L the length of the wider operand text there are
  at most 2 * 10^L + 1 values. A block of depth L runs ten blocks of one
  less depth, down to a batch of 100 values, so it covers up to 100 * 10^L
  values. A block does nothing once the sequence has passed LAST. A unary
  `Nat` count was not an option, because a large count would allocate all
  of its cells before the first value printed. The cause is the opaque `Int` noted in
  `catalog/packages/Capability/Parsing/Numeric.ken.md` section 4.
- **`render_decimal` is specified only below 10^16.** The catalog renderer
  in `Capability.Parsing.Numeric` runs on a fixed digit fuel, and its
  package states its output only below 10^16, so it cannot carry the 2^64
  row. The tool renders locally with `div_int` and `mod_int`, and
  its fuel is the same operand width bound. A total `show_int` is the
  package's named fast-follow.
- **No `Int` to `UInt8` conversion, and `intToChar` returns an `Option`.**
  A digit's output byte comes from the byte string `b"0123456789"`, walked
  by the digit value. Turning operand bytes into the `List Char` the parser
  takes goes through `intToChar`, whose `None` case cannot happen for a byte
  but must still be handled.
