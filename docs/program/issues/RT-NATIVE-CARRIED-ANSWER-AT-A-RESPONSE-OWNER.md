---
id: RT-NATIVE-CARRIED-ANSWER-AT-A-RESPONSE-OWNER
title: "A native build refuses a program that reads a directory once, or looks up one name, directly in a bracket body. Accept the carried answer that these two operations give"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "foundation-implementer's native refusals (evt_5fqcpw7w0d91t); the Architect found no owner for this one (evt_214tgers1ep46). Reduced by the Steward, 2026-12-25."
---

# One directory read in a bracket body builds

## Objective

A program that uses the answer of `readDirectoryBatch` or `resolve_name`
directly in a bracket body builds, and gives the answer that `ken run` gives.

## Fixed inputs

- **The program:** open a directory with `withDirectory`, read one batch, and
  finish with a word made from the answer. `resolve_name` in the same place is
  refused in the same way.
- **The refusal,** on `b3d5b50da` and on the language union `6049eed3a`: `a
  specialized response owner did not materialize the exact FsReadDirectoryBatch
  response` (or `ResolveName`).

| Program in `/workspaces/ken/tmp/stw-tworeads.gfyM/` | Native |
|---|---|
| `d3_one_read`, `r1_one_resolve` | refused |
| `d0` to `d2`, two reads, one or both answers used | refused |
| `d5`, `d6`, a read beside a write | refused |
| `d4_two_writes` (control) | equal to `ken run` |

- **Cause, by reading only.** `static_response_shape_matches` in
  `lowering/units.rs` says which form each operation's answer has. In
  `lowering/effects.rs` three operations return `LoweringOperand::Carried`:
  `ReadinessWait`, `ResolveName` and `FsReadDirectoryBatch`. The table names
  only the first. The other two fall to its last arm, which wants a
  `Lowered::HostResult`.
- **Three places ask it:** two in `units.rs`, one in `core.rs`.
- A program that passes the answer through a recursive function builds today.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows compare both lanes for one read, two reads with both answers
  used, a read beside a write, and one lookup, on an answer that succeeds and on
  one that fails.
- **AC-2.** The table has one arm for each operation and no arm that catches the
  rest, so that a new operation does not compile until its form is stated. Each
  form is checked against what `effects.rs` returns.
- **AC-3.** Each of the two new arms put back reddens its row. CI is green.

## Stop

- An operation returns one form in one place and another form elsewhere.
- The code after the check needs the parts of a `HostResult`, so that accepting
  the carried form is not enough. Post what it needs to the Architect.

Checks: 4 fired: eight programs were built with the landed compiler and one with
the language union. 3 fired: no frame in `docs/program/issues/` names this
refusal for these operations. 8 fired: the control with two writes builds and
agrees.
