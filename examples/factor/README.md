# Print the prime factors of numbers

Run from any directory:

```sh
ken run examples/factor/factor.ken -- NUMBER...
```

For each `NUMBER`, in order, `factor` prints one line: the number's value in
decimal, a colon, and then a space and a factor for each prime factor, in
ascending order with repetitions. The output is what `LC_ALL=C factor` from
GNU coreutils 9.7 prints for the same operands: `12` gives `12: 2 2 3`, `360`
gives `360: 2 2 2 3 3 5`, `1001` gives `1001: 7 11 13`, `97` gives `97: 97`,
and `0` and `1` give `0:` and `1:`. The line names the value, not the text,
so `007` gives `7: 7`, as in GNU.

A `NUMBER` is one or more decimal digits. The tool reads it into a `Nat` with
its own decimal fold, since the catalog has no `Nat`-to-`Int` conversion, and
renders the `Nat` values back to decimal the same way.

The factors come from `factors` in `Algorithm.Numeric.Factor`, and the
package's laws are what make the line right:

- `factor_product`: the factors multiply to the operand, for every operand
  of at least 1;
- `factor_prime`: each factor is prime;
- `factor_sorted`: the factors are in ascending order;
- `factor_zero`: 0 has no factors.

The line format and the parsing are the tool's own definitions.

- **0:** Every operand was factored.
- **1:** An operand is not a number. Stderr shows
  `factor: 'TEXT' is not a valid positive integer`, as GNU does, and the
  operands after it are still factored.
- **2:** Invalid invocation: no operand, or any argument of two or more
  octets that starts with `-`. Stderr shows `usage: factor NUMBER...`.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS ReadOnly`, as the other
example tools do, but reads no file. `RootExecution Allow` lets root run
it. It runs with `ken run`, and `ken native-build` makes a native program
of it that prints the same.

It differs from GNU `factor` in these ways:

- Without operands GNU reads numbers from standard input. The tool has no
  standard input and exits 2 with usage.
- `-h` (GNU prints exponents, `360: 2^3 3^2 5`), `--help`, `--version`, `--`
  and every other option exit 2 with usage. GNU exits 1 for an unknown
  option; this tool keeps head's scheme. GNU also reads `-5` as an option;
  it prints `'-5' is not a valid positive integer` only after `--`, which
  this tool does not accept.
- A leading `+` or leading spaces are refused as not valid, with exit 1.
  GNU reads `+12` and ` 12` as 12 and prints `12: 2 2 3` for each.
- The operand in the message is quoted with plain single quotes, whatever
  bytes it holds. GNU escapes some bytes in it.

**Time grows with the factors (GAP).** `factors` works over unary `Nat` by
trial division, so its time grows quickly with the operand's largest prime
factor and with its size. Run locally with the debug build of `ken` on a
shared machine, one run at a time, every operand above finished in 7.7 to
9.7 s, of which about 7.5 s is checking and start-up. `65536` took 85.8 s,
with a peak RSS of 424 MiB; about 74 s of that was inside `factors`, since
the same run without the call took 11.8 s. For primes the time grows roughly
with the square of the prime: `101` (10^2 + 1) took 9.1 s, `211` 13.5 s,
`401` 26.5 s and `601` 51.4 s; `809` did not finish within 70 s and `1009`
(10^3 + 9) not within 120 s. The largest prime of the form 10^k + small that
finishes within 60 s is therefore 101. The fix belongs to the package or the
runtime, not to this tool.

The native program takes 0.2 s for `1009`. It ends at the limit of its resource
profile where the unary numbers need more than that holds: `65536` needs more
than the 65536 nodes of the profile that the tests use.
