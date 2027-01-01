---
id: CAT-SERVICE-GOES-ON-AFTER-A-STOP
title: "A service that is stopped and continued, as with Ctrl-Z and fg, ends. The catalog's service loop and three example programs take an interrupted wait for a lost one"
status: active
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND]
blocks: []
github: null
origin: "ergo-implementer 2026-12-31, evt_4wfwn8wwmsraf section 6, beside the same defect in nice, env and timeout. Steward ran two services and framed it the same day. L3."
---

# A service that goes on after a stop

## Objective

A program that waits in a readiness set goes on when it is stopped and
continued.

## Fixed inputs

- **Cause.** Linux ends the wait with an interruption after a stop.
  `spec/30-surface/38-ffi-io.md` §1.16.3 hands it on as `ResourceHostIO
  IOError.Interrupted` without a retry, so the program has to wait again.
- **Measured,** `STOP` and `CONT` to the whole group, scripts in
  `/workspaces/ken/tmp/stw-stopcont.nUlT/`: `line_service` under `ken run`
  (`go.py`) ends with 0 and says nothing; `kv_service` as a native program
  (`go5.py`) ends with 70 and refuses the next connection. Without the stop both
  go on, and `kv_service` answers.
- **The places that take every failed wait as the end:**
  `Application.Service.Lifecycle` (`serve_loop`, `Err _ ↦ failed a`),
  `examples/line_service`, `examples/supervisor`, `examples/datagram_probe` (two
  waits; not run).
- **The fix as made for the tools** (Architect `evt_6q7rf3876p62d`): match the
  constructor, `Err (ResourceHostIO IOError.Interrupted)`, and go round the loop
  once more; every other failure stays what it is. A deadline is computed once
  and handed on, so time spent stopped counts.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `line_service`, `supervisor` and a service of
  `Application.Service.Lifecycle` go on after `STOP` and `CONT`: a request after
  it is answered, and `TERM` then ends the program as before. Natively, and
  under `ken run` for one of them.
- **AC-2.** The idle allowance of `Lifecycle` keeps its end: a peer that is idle
  beyond it is closed although the service was stopped in between.
- **AC-3.** `Capability.System.Readiness` says in "Using it" that an interrupted
  wait is to be repeated, with the pattern.
- **Mutation.** The interruption taken as a failure again turns each row of AC-1
  red. CI is green.

## Not in scope

- A retry inside the host: §1.16.3 leaves it to the program.

Checks: 3 fired: `readiness_wait` searched in `catalog/` and `examples/`; the
users are those above, `Command` and `timeout`.
