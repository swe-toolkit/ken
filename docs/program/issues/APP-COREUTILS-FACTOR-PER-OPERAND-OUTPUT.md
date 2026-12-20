---
id: APP-COREUTILS-FACTOR-PER-OPERAND-OUTPUT
title: "examples/factor builds the whole run's output before its first write, so one slow operand withholds every earlier line and diagnostic. Defer the continuation so each operand's line is written before the next is factored"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary finding evt_51ppambdxxx49 on APP-COREUTILS-FACTOR 3405b2e5a. Ergo lane depth item. Steward-framed 2026-12-20."
---

# APP-COREUTILS-FACTOR-PER-OPERAND-OUTPUT

## Objective

`examples/factor/factor.ken` writes nothing until every operand is factored.
At `:85` and `:86` the rest of the run, `factor_each ... rest`, is passed as a
strict argument to `warn` and `report`. Building that HostIO value evaluates
`line n` for every later operand before the first `host_console` write. Defer
the continuation behind a `host_bind` lambda, as `sum` and `cksum` already do,
so each line or diagnostic is written before the next operand is factored.

## Fixed inputs

Measured by the Adversary at main 7d41a015d (debug `ken`):

- `ken run examples/factor/factor.ken -- 12 x 401` makes all three writes
  within 5 ms of each other, 27 s after exec.
- In a scratch copy with the `:86` continuation moved inside a `host_bind`
  lambda, `-- 12 401 7` writes `12:` at once and `401:` 21 s later. The cause
  is the tool's eager argument, not runtime console buffering.
- The README's GAP section records that `1009` does not finish in 120 s.

## Scope

`examples/factor/factor.ken`, its README if any sentence describes when
output appears, and `crates/ken-cli/tests/cat_coreutils_factor.rs`. No
catalog, runtime or other example change.

## Acceptance

- **AC-1.** A new test spawns `ken run` on `-- 12 1009`, reads stdout until
  the first newline with a bounded wait (no more than 60 s), asserts the line
  is `12: 2 2 3`, then kills the child. A second row, `-- x 1009`, asserts
  the stderr diagnostic for `x` arrives the same way.
- **AC-2.** Restoring the strict continuation at `:86` reddens the first row,
  and restoring it at `:85` reddens the second. The existing GNU-parity rows
  stay green.
- **AC-3.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if the deferred form still writes nothing before the slow
operand finishes. That would mean the runtime buffers console output, which
is a runtime WP, not this one.
