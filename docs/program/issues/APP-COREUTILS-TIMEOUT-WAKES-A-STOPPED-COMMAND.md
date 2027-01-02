---
id: APP-COREUTILS-TIMEOUT-WAKES-A-STOPPED-COMMAND
title: "timeout never ends when its command is stopped at the time limit. GNU sends CONT after its signal, and Ken has no word for CONT"
status: active
owner: ergo
size: S
tier: T1
gate: architect
depends_on: [APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND, CAT-SERVICE-GOES-ON-AFTER-A-STOP]
blocks: []
github: null
origin: "Adversary 2026-12-31, evt_3f8wgvndqd089 (UNION-82). Steward-framed the same day. L3b."
---

# A stopped command ends at its limit

## Objective

`timeout 2 COMMAND` ends at two seconds, whether `COMMAND` runs or is stopped.

## Fixed inputs

- **Measured** with a command that stops itself, `ken run` and native alike:

| Call | GNU 9.7 | Ken |
|---|---|---|
| `timeout 2 COMMAND` | ends at 2.0 s with 124 | still runs after 8 s |
| `timeout 30 COMMAND`, TERM to `timeout` | ends at once | still runs after 6 s |
| `timeout -k 1 2 COMMAND` | ends at 2.0 s with 124 | ends at 3.0 s with 137 |

- **Cause:** a signal other than KILL waits in a stopped process until CONT
  comes. The page sends one signal (`reply_to` in `examples/timeout`).
- **`CommandReply` takes a list of signals,** but `ChildSignal` has seven cases
  and no CONT (spec 38 §1.11.4; `prelude.rs`; `ken-host`).
- **`nice` and `env` are right as they are:** GNU adds nothing there.
- **Repro:** `run.py` in
  `/workspaces/ken/tmp/adversary-scratch/timeout-of-a-stopped-command-does-not-end/`,
  about 45 s. Copy it before running it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Spec, then Architect), before code.** `SignalContinue` joins
  `ChildSignal`, with its row in the taxonomy. It needs no new right: who may
  end a child may wake it.
- **AC-1.** The three calls of the table end as with GNU, under `ken run` and
  natively. After KILL, and for `-s CONT`, no second signal is sent, as GNU does.
- **AC-2.** `timeout -s CONT` works, and D1 on the page no longer names it.
- **AC-3.** A running command gets the CONT too and notices nothing: the recorded
  rows of `timeout` stay.
- **AC-4.** The loop of `Command` waits through `await_readiness` of
  `Capability.System.Readiness`, and the arm of `seen_in` for an interrupted wait
  goes (Architect `evt_1t9fyb688n51q`, 3). The rows of STOP and CONT stay green.
- **Mutation.** The CONT taken out turns the first call red. CI is green.

## Stop

- GNU's rule for the second signal cannot be measured from outside.

Checks: 2 fired: `sends` below `reply_to` is the only other place of the page
that sends. 6 fired: `nice` and `env` compared with GNU by the Adversary.
