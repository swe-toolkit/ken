---
id: SPEC-DATA-TIME-CIVIL-DATE
title: "No catalog function turns a wall-clock instant into a calendar date. Contract the UTC civil date and time of a Unix second, its inverse, and three standard renderings, as one checked package"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle runs text, filesystem, process, then depth; 2026-12-06: every package driven by a client. Cycle-4 process slot: the client is examples/date (UTC); ls -l and the HTTP Date header are later callers. Spec lane runway after SPEC-DATA-FILESYSTEM-APPARENT-USAGE. Steward measured GNU date 9.7 here 2026-12-22. Steward-framed 2026-12-22."
---

# UTC civil date and time

## Objective

Contract the proleptic Gregorian UTC date and time of a Unix second, and
its inverse, as pure total functions with a `Completion laws` list, in
one checked package. The client is the cycle-4 process tool
`examples/date` (`date -u`, `-d @N`, `-I`, `-R`). Building `date` is the
Ergo WP that follows. Reading the clock, option parsing and the general
`+FORMAT` language are not part of this WP.

## Fixed inputs (main `2b0427c40`, GNU coreutils 9.7, `LC_ALL=C`)

`Capability.Time.WallClock` returns an `Instant`, an `Int` count of
nanoseconds from the Unix epoch. The catalog has no calendar code.

`date -u -d @N '+%F %T %a %j'`:

| N | output |
|---|---|
| 0 | `1970-01-01 00:00:00 Thu 001` |
| -1 | `1969-12-31 23:59:59 Wed 365` |
| 951782400 | `2000-02-29 00:00:00 Tue 060` |
| 951868800 | `2000-03-01 00:00:00 Wed 061` |
| 4107542400 | `2100-03-01 00:00:00 Mon 060` |
| 1735689599 | `2024-12-31 23:59:59 Tue 366` |
| -2208988800 | `1900-01-01 00:00:00 Mon 001` |
| -62167219200 | `0000-01-01 00:00:00 Sat 001` |
| 253402300799 | `9999-12-31 23:59:59 Fri 365` |

The three renderings of 951782400:

- `date -u`: `Tue Feb 29 00:00:00 UTC 2000`
- `-Iseconds`: `2000-02-29T00:00:00+00:00`
- `-R`: `Tue, 29 Feb 2000 00:00:00 +0000`

A fraction rounds toward negative infinity: `-d @-1.5` gives second -2.

**Range.** Years 0000 to 9999. Outside it GNU changes the year's width
(`-001-12-31`, `+10000-01-01`), so the function refuses with a named
result instead of printing one of those forms.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

New package under `catalog/packages/Data/Time/` (the module name is the
author's), with its spec entry and seed. Time zones other than UTC, leap
seconds, week numbers and parsing a date from text are out. No `crates/`
change and no new host operation.

The number carrier is the author's, subject to the Architect. The binary
naturals of `Data.Numeric.Binary` have proved division facts, and the
range has a least day, so a count from that day avoids signed division.

## Acceptance

1. Every row and rendering above, run as a seed row through the checked
   function, matches GNU byte for byte. Both range ends and the first
   second outside each are rows.
2. Completion laws include at least:
   - **Inverse:** the day number of the date of day `n` is `n`, for every
     day in range.
   - **Step:** the date of day `n + 1` is the calendar successor of the
     date of day `n`. The successor is defined from month lengths and the
     400-year leap rule, not from the conversion.
   - **Valid:** every date produced has a month from 1 to 12 and a day
     within that month; the clock fields are below 24, 60 and 60, and
     recompose to the second of the day.
   - **Weekday:** the weekday of day `n + 1` follows that of day `n`.

   With the epoch row, the step law fixes the whole calendar. A
   conversion that treats 2100 as a leap year must fail it.
3. CV Spec vote and Architect review at the exact SHA.

## Stop condition

Hand back if the inverse or step law cannot be proved for the whole range
without a new primitive or axiom. Do not replace either with a finite
sample of days.

Checks: 4 fired: the clock operation, `Instant` and the binary division
facts exist on `2b0427c40`. 6 fired: grepped `catalog/`, `spec/` and
`examples/` for calendar code and found none. 8 fired: an inverse law
alone holds for any consistent wrong calendar, so the step law is
required beside it.
