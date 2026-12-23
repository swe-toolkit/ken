---
id: APP-COREUTILS-DATE
title: "No Ken program prints the time. Build examples/date so date [-u] [-d @SECONDS] [-I[FMT]] [-R] [+FORMAT] matches GNU in UTC"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TIME-CIVIL-DATE, SPEC-DATA-TEXT-PERCENT-TEMPLATE]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycles, process slot, deferred from cycle 4 to its contracts. Client of Data.Time.CivilDate and of the percent-template scanner. Steward measured GNU date 9.7 here, LC_ALL=C, and ran a Ken probe, 2026-12-22. Steward-framed 2026-12-22."
---

# date

## Objective

A new literate tool, `examples/date/date.ken.md`, that prints the current time
or a given Unix second in UTC, in GNU's standard forms or a `+FORMAT`.

## Settled inputs (GNU coreutils 9.7, `LC_ALL=C`)

- **Packages.** `Data.Time.CivilDate` gives the date, clock, weekday, day of
  year and three renderings. The percent-template scanner splits `+FORMAT`;
  the tool renders each directive. Neither is copied into the tool.
- **Probe**, working: `/workspaces/ken/tmp/date-probe/now.ken` reads
  `wall_now` through `host_clock` and lists the environment. `Instant` counts
  nanoseconds. `render_decimal` is specified only below 10^16, so render the
  seconds and the nanoseconds apart.
- **Operand of `-d`.** `@`, then an optional sign, digits, and an optional
  `.` with digits. A fraction rounds down: `@-1.5` is second -2 and
  nanosecond 500000000. Digits past nine are dropped. `@1.`, `@.5`, `@`,
  `@x` and `@5x` give `date: invalid date '@1.'` and so on, exit 1. The last
  `-d` wins.
- **Forms** of `-d @951782400`:

  | option | output |
  |---|---|
  | none | `Tue Feb 29 00:00:00 UTC 2000` |
  | `-R`, `--rfc-email` | `Tue, 29 Feb 2000 00:00:00 +0000` |
  | `-I`, `-Idate` | `2000-02-29` |
  | `-Ihours` | `2000-02-29T00+00:00` |
  | `-Iminutes` | `2000-02-29T00:00+00:00` |
  | `-Iseconds`, `--iso-8601=seconds` | `2000-02-29T00:00:00+00:00` |
  | `-Ins` | `2000-02-29T00:00:00,000000000+00:00` |

  Two forms, or a form and `+FORMAT`, give `date: multiple output formats
  specified`, exit 1.
- **Directives:** `% a A b B C d D e F h H I j k l m M n N p P r R s S t T u w
  x X y Y z :z Z c`, with flags `-`, `_`, `0`, `^`, `#` and a width. An
  unknown directive prints as it was written, padded to its width. Rows for
  `-d @951786305.0123`:

  | format | output | format | output |
  |---|---|---|---|
  | `%-m` | `2` | `%_H` | ` 1` |
  | `%5S` | `00005` | `%3N` | `012` |
  | `%-N` | `012300000` | `%_5N` | `0123 ` |
  | `%10s` | `0951786305` | `%10a` | `       Tue` |
  | `%010a` | `0000000Tue` | `%12T` | `    01:05:05` |
  | `%^b` | `FEB` | `%#p` | `am` |
  | `%5%` | `   %5%` | `%5Q` | `  %5Q` |

- **Operands.** Options may follow `+FORMAT`; `--` ends them. A second
  operand gives `date: extra operand '+%T'` and the usage line. With `-d`, an
  operand that lacks `+` gives GNU's three-line message.
- **Divergences**, recorded in the literate file:
  - only UTC is supported. Without `-u`, a `TZ` that is set to anything but
    empty, `UTC` or `UTC0` is an error, exit 1, because printing UTC there
    would be a wrong local time. With `TZ` unset the tool prints UTC and does
    not read `/etc/localtime`;
  - `-d` accepts only the `@` form; setting the clock, `-r`, `-f`, `-s` and
    `--resolution` are usage errors;
  - `%G %g %V %U %W %q`, the `+` flag, and `E` and `O` give a named error and
    exit 1. They must not print as unknown directives;
  - a time outside years 0000 to 9999 is an error.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every row above matches GNU's bytes, stderr and exit, except the
  listed divergences, each of which has its own row. Expected bytes are
  recorded constants. The directives without a row above get one each.
- **AC-2.** With no `-d`, `+%s` lies between two host clock reads taken around
  the run.
- **AC-3.** Mutations, each red on a named row and green on restore: round a
  negative fraction toward zero; ignore `TZ`; print a refused directive as
  written. The file states usage, divergences and authoring findings. The new
  test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop conditions

- A row cannot be met from the two packages without editing one of them.

Checks: 4 fired: the probe printed the host's current second and `TZ` from
its environment; both packages were read, CivilDate at `0bac345f2` and the
scanner by its frame only. 6 fired: the flag and width rows were measured on
a sample of directives, so AC-1 asks for a measured row for each. 8 fired: a
tool that ignores `TZ` passes every `-u` row, so its refusal is a row and a
mutation.
