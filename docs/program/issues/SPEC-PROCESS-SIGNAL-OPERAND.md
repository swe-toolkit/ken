---
id: SPEC-PROCESS-SIGNAL-OPERAND
title: "No catalog function reads a signal operand, so timeout -s NAME and kill -s NAME have nothing to call. Contract GNU's C-locale signal-operand parse (names with or without SIG, any case, decimal numbers, RTMIN+n and RTMAX-n) as one checked package"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle runs text, filesystem, process, then depth; 2026-12-06: every package driven by a client. Process slot of cycle 3 after sleep: the client is examples/timeout (-s SIGNAL), with kill as the second caller. Spec lane runway after SPEC-TEXT-SHELL-ESCAPE-QUOTING. Steward measured GNU timeout 9.7 here 2026-12-20. Steward-framed 2026-12-20."
---

# Signal operand

## Objective

Contract GNU's reading of a signal operand in the C locale as a total
function from the operand's bytes to either a Linux signal number in
`0..64` or a refusal, with a `Completion laws` list, in one checked
package. The client is the cycle-3 process tool `examples/timeout`
(`timeout -s SIGNAL DURATION COMMAND`); `kill -s` is the second caller.
Building `timeout` is the Ergo WP that follows; it is not in this WP.

Mapping a number to a `Capability.Process.Child` `ChildSignal` case is
the client's step, not this function. `ChildSignal` has seven cases, and
this function covers the whole Linux table.

## Fixed inputs (main `b1db4fc95`, GNU coreutils 9.7, `LC_ALL=C`, x86-64)

Measured as `timeout --preserve-status -s OPERAND 0.05 sleep 0.5`. An
accepted operand exits `128 + n`, or 0 when the signal is ignored or is
0. A refusal exits 125 and writes `timeout: 'OPERAND': invalid signal`.

- **Names.** `TERM`, `SIGTERM`, `term`, `sigterm` and `Term` all give 15.
  `HUP`, `SIGHUP` and `Hup` are accepted. `EXIT` gives 0. The aliases
  `IOT`, `CLD` and `POLL` are accepted (`POLL` gives 29).
- **Numbers.** `15` and `015` both give 15, so a leading zero is decimal.
  `0` and `64` are accepted.
- **Real-time.** `RTMIN` gives 34 and `RTMAX` gives 64. `RTMIN+1` gives
  35, `RTMIN+30` and `RTMAX-1` give 64 and 63, and `RTMAX-30` gives 34.
  `Rtmin` gives 34, and `SIGRTMIN+2` gives 36.
- **Refusals.** `65`, `-1`, `+15`, ` 15` (leading space), `0x0f`, `SIG`,
  the empty operand, `FOO`, `RTMIN+31` and `RTMAX-31`.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it. Rows not
measured above (the full name table, the case of a mixed `SIG` prefix,
`RTMIN+` with a leading zero) are the author's to measure and record.

## Scope

- The package and its spec chapter. The Architect rules the home and
  names at AC-0. `Capability.Process`, beside `Child`, is the default.
- A build-side test for facts that are not laws, with its read-set rows
  in its own `scripts/ci-read-sets.d/<test-stem>.tsv` fragment, not in
  the shared `scripts/ci-read-sets.tsv`.
- Do not change `examples/`, `Capability.Process.Child`, or the refusal
  diagnostic's quoting (that is `Data.Text.OperandQuote`).

## Acceptance

- **AC-0 (Architect).** Rules the home, prefix and law list.
- **AC-1.** The chapter states the function and every law by public
  type, and the package proves the laws. CV and Architect review, then a
  Decision.
- **AC-2.** A seed with every measured row above, by value. These rows
  must hold: `sigterm` gives 15, `015` gives 15, `RTMAX-30` gives 34,
  `EXIT` gives 0, and `RTMIN+31`, `0x0f` and ` 15` are refused.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new class,
or if the Architect rules that the function belongs inside an existing
package whose contract would change.

Checks: 4 fired: the client's call is `parse_signal : Bytes -> Option
Nat` (or the Architect's home and names), returning the number that
`signal_child` needs after the client's case mapping; `ChildSignal`
exists with seven cases at `catalog/packages/Capability/Process/Child.ken.md:41`.
6 fired: the population is the operands GNU timeout 9.7 reads on this
host, measured row by row above; procps `kill` on this host is not GNU
and was not used.
