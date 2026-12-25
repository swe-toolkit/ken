---
id: CAT-DATA-TEXT-BACKSLASH-ESCAPE-CONSTANT-STACK
title: "The escape decoder uses stack for every octet, so a native echo -e dies on a STRING longer than about 300 octets. Decode with an accumulator, and prove that the result is the same"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK]
blocks: []
github: null
origin: "Measured by ergo-implementer in APP-COREUTILS-ECHO (evt_54cr9kf3j9dag, da25cdc30). L3 components; verified coreutils, operator 2026-12-11. Steward-framed 2026-12-23."
---

# Decode a long escaped string in constant stack

## Objective

A native program decodes an escaped string of any length on the usual 8 MiB
stack. `echo -e` and `printf` are the clients.

## Fixed inputs (measured on `dc7dc701c`)

- A native `echo -e` with one STRING of more than 315 octets dies of SIGSEGV
  on an 8 MiB stack. With an unlimited stack, 5,000 octets work. Native code
  uses about 26 KB of stack per octet. The interpreter decoded 20,000 octets.
- With the stack repair of `RT-NATIVE-UNIT-FRAME-SIZE` R2 (`1d7b14a71`), the
  limit is 592 octets (`evt_3s0wzk9ak53xa`).
- **Cause:** in `Data.Text.BackslashEscape`, `follow_output` appends each
  step's octets to the result of the recursive call, so the calls nest.
  `escape_end` and `follow_end` make only tail calls.
- `escape_output` is the function that the package's laws speak about.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The public decoders compute their output through a function that carries the
octets so far, reversed, and makes only tail calls. `escape_output` stays as
the definition in the laws. One proof shows that the two give the same octets
for every dialect, state and input, and the existing laws keep their
statements.

## Acceptance

- **AC-1.** The equality proof checks, `trusted_base()` is unchanged, and no
  existing law is weakened or removed.
- **AC-2.** A native program decodes 20,000 octets on an 8 MiB stack, with
  `\c` near the end, and matches `ken run`. The same row fails on the base.
- **AC-3.** Two mutants fail: the final reversal removed, and an octet dropped
  at `\c`. `echo`'s own tests pass, and its document no longer states the
  limit.

## Stop

- The tail calls between the two functions still use stack for each octet
  after `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK`: stop to the Architect.

Checks: 2 fired: read both recursions in the package; only the output one
nests. 8 fired: 315 and 592 octets are both far below the 20,000 in AC-2,
so the base fails that row.
