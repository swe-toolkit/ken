---
id: RT-CONSOLE-READ-SIZE-LIMIT-SHARED
title: "A console read of a huge size aborts a native program, and the interpreter silently clamps it. Give both lanes one stated size rule"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-CONSOLE-READ-CARRIED-SIZE]
blocks: []
github: null
origin: "verify-implementer evt_70mz2jbxntg5, measured under RT-NATIVE-CONSOLE-READ-CARRIED-SIZE; the Steward split it (evt_4h7b14jh68eyq). Clients: head -c and any tool whose read size is an option. Steward-framed 2026-12-22."
---

# One size rule for a console read

## Objective

`read ConsoleStream.Stdin n` means the same thing in the interpreter and in a
native build for every `Int`, and no size aborts the process.

## Fixed inputs (main `66f4b198c`)

- **Measured**, stdin a file of 100,000 octets, literal sizes:

  | size | interpreter | native |
  |---|---|---|
  | 65537 | 65536 octets | 65537 octets |
  | 2^64 | 65536 octets | `Err` |
  | negative | 0 octets | `Err` |
  | 10^14 | 65536 octets | abort, exit 134 |

  Programs and scripts: `/workspaces/ken/tmp/console-read-carried/`.
- **Cause.** `read_limit` (`ken-interp/src/eval.rs`) clamps to 0..65536 before
  it builds the request. The native backend's `console_read`
  (`ken-host/src/abi_v1.rs`) has no limit and runs `vec![0; limit]`.
- **Precedent.** `EntropyRandomBytes` has one limit,
  `MAX_ENTROPY_REQUEST_BYTES_V1`, checked in the shared executor
  (`ken-host/src/effect_v1.rs`) that both lanes call.
- **Spec 38** gives the type of `read` and no size rule.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## AC-0, the Architect's

State the rule for a negative size and for a size above the limit. Proposed:

- negative: `Err IOError.InvalidInput`, with no read, as spec 38 does for
  other malformed operands. The interpreter's empty chunk hides a mistake;
- above 65536: a read of at most 65536 octets. A read may already be short,
  so a caller that loops to `Eof` stays correct.

## Acceptance

- **AC-1.** Interpreter and native agree in stdout and exit for -1, 0, 1,
  65535, 65536, 65537, 10^14 and 2^64, each as a literal and as a size parsed
  from an argument. Expected values are recorded constants.
- **AC-2.** The upper limit is one named constant, read by both lanes in the
  shared executor. Removing that check reddens the 65537 row in both lanes.
- **AC-3.** Spec 38 states the rule, with one conformance row for a negative
  size and one above the limit. CI is green.

## Stop

- A landed client depends on a clamped negative size.
- The rule needs a new `IOError` constructor.

Checks: 3 fired: grepped `examples/` and `catalog/` for console reads; `sort`
and `numfmt` pass 4096, and `tree_mirror` passes 4097 minus an offset it keeps
at or below 4096, so no client leaves 1..4097. 7 fired: of the host operations
that size an allocation from a request, entropy has a limit and buffers have a
budget.
