# Scale numbers to human-readable sizes

Run from any directory:

```sh
ken run examples/numfmt/numfmt.ken.md -- --to=SCALE [NUMBER...]
```

`numfmt` prints each `NUMBER` scaled, one per line, as `LC_ALL=C numfmt` from
GNU coreutils 9.7 does. With no `NUMBER` it reads one number per line from
standard input. `SCALE` is one of:

- `si`: powers of 1000, with the units `k M G T P E`. `1000` gives `1.0k`.
- `iec`: powers of 1024, with the units `K M G T P E`. `1024` gives `1.0K`.
- `iec-i`: as `iec`, with `i` after the unit. `1024` gives `1.0Ki`.

A number below 1000 (`si`) or 1024 is printed as it is. A larger one is
rounded up, to one decimal while the result fits in `9.9` and to an integer
above that: with `si`, `1101` gives `1.2k` and `9950` gives `10k`.

A `NUMBER` is one or more ASCII digits with a value below 2^64; leading zeros
are allowed. The first one that is not stops the run: the results before it
are printed, and stderr names it as `numfmt: invalid number: 'X'`. An empty
line on standard input is such a number. A last line without LF is scaled,
and its result has no LF, as in GNU.

The scaling is `human_size` from `Data.Text.HumanSize` (spec §89). Its laws
say that the result is the exact ceiling at the printed precision. The
options, the check of each number and the read loop are the tool's own.

- **0:** Every number was printed.
- **1:** An option was refused, `--to` was missing, or standard input could
  not be read. Stderr shows GNU's text for an unknown `SCALE` and for a
  failed read, and otherwise `usage: numfmt --to=SCALE [NUMBER...]`.
  Or a result could not be written, and stderr ends with
  `numfmt: write error: REASON`, without the reason after a refused number.
- **2:** A number was refused, and no result before it was lost.

Options may come before or after the operands, and the last `--to` wins.
After `--` every argument is an operand, so `-- -5` names `-5` as an invalid
number, while a bare `-5` is an option.

The entrypoint declares `program capabilities FS ReadOnly`, as the other
example tools do, but reads no file. `RootExecution Allow` lets root run
it. It uses the interpreter and makes no native parity claim.

**Divergences from GNU numfmt.** Measured against coreutils 9.7 under
`LC_ALL=C`:

- **Number spellings.** The tool accepts a whole operand or line of digits or
  refuses it as an invalid number, with exit 2. GNU accepts more, and it
  words some refusals differently, also with exit 2:

  | Number | Scale | GNU |
  |---|---|---|
  | `-1000`, after `--` | `si` | prints `-1.0k` |
  | `1.5` | `si` | prints `2` |
  | ` 1000` | `si` | prints ` 1.0k` |
  | `18446744073709551616` (2^64) | `si` | prints `19E` |
  | `2048 abc`, one operand | `iec` | prints `2.0K abc` |
  | `10x`, `0x10` | `iec` | `invalid suffix in input: '10x'` |
  | `1K` | `iec` | `rejecting suffix in input: '1K' (consider using --from)` |

  Every number of 2^64 or more is refused; GNU refuses only much larger ones,
  such as 10^33, as too large.
- **LF and NUL inside a number.** In an operand GNU takes an LF as the end of
  the first field, so with `iec` it prints `1000 2048` for `1000` LF `2048`
  and names `a` for `a` LF `b`. It ends a line of input at a NUL. The tool
  refuses the whole text and names it with `\n` and `\000`.
- **Rounding in E.** GNU computes in `long double`, and for 21 numbers below
  2^64 it prints one tenth too little with `iec` and `iec-i`. The tool prints
  the exact ceiling, as `ls -lh` does. The numbers, with GNU's and the tool's
  `iec` result:

  | Number | GNU | Tool |
  |---|---|---|
  | `3804640965202595021` | `3.3E` | `3.4E` |
  | `4381101717506018509` | `3.8E` | `3.9E` |
  | `4957562469809441997` | `4.3E` | `4.4E` |
  | `5534023222112865485` | `4.8E` | `4.9E` |
  | `6110483974416288973` | `5.3E` | `5.4E` |
  | `6686944726719712461` | `5.8E` | `5.9E` |
  | `7263405479023135949` | `6.3E` | `6.4E` |
  | `7609281930405190042` | `6.6E` | `6.7E` |
  | `7839866231326559437` | `6.8E` | `6.9E` |
  | `8185742682708613530` | `7.1E` | `7.2E` |
  | `8416326983629982925` | `7.3E` | `7.4E` |
  | `8762203435012037018` | `7.6E` | `7.7E` |
  | `8992787735933406413` | `7.8E` | `7.9E` |
  | `9338664187315460506` | `8.1E` | `8.2E` |
  | `9569248488236829901` | `8.3E` | `8.4E` |
  | `9915124939618883994` | `8.6E` | `8.7E` |
  | `10145709240540253389` | `8.8E` | `8.9E` |
  | `10491585691922307482` | `9.1E` | `9.2E` |
  | `10722169992843676877` | `9.3E` | `9.4E` |
  | `11068046444225730970` | `9.6E` | `9.7E` |
  | `11298630745147100365` | `9.8E` | `9.9E` |
- **Options.** The only options are `--to=SCALE` and `--`. A missing `--to`,
  `--to=none`, a separate argument as in `--to iec`, and every other option
  exit 1 with the usage line. Without `--to`, or with `--to=none`, GNU prints
  the numbers unscaled. GNU's list of valid arguments for an unknown `SCALE`
  is printed whole, so it names `none`.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `numfmt 1000 --to=si` takes `--to=si` for a number.
- **Abbreviated scales.** GNU accepts `--to=s` and `--to=iec-`, and calls
  `--to=ie` ambiguous. The tool refuses each as an invalid argument.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.

**Throughput (GAP).** The scaling computes in binary naturals built from Ken
data, so each number costs far more than in GNU. Measured locally with the
debug build of `ken`, on a shared machine: checking and start-up took about
15 s, and each number then took about 10 ms for `7`, 0.25 s for `1954000` and
1.3 to 1.7 s for `18446744073709551615`. The time is linear in the count of
numbers. The cost is in `Data.Text.HumanSize` and `Data.Numeric.Binary`, not
in this tool.
