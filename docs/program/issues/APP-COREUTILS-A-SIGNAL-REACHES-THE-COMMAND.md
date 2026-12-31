---
id: APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND
title: "A signal that ends nice, env or timeout leaves the command running, and a command can outlive its limit"
status: active
owner: ergo
size: S
tier: T1
gate: architect
depends_on: [APP-COREUTILS-NICE, APP-COREUTILS-RUN-AS-ROOT]
blocks: [CAT-COMMAND-LINE-DESCRIBED-OPTIONS, CAT-SERVICE-GOES-ON-AFTER-A-STOP]
github: null
origin: "Adversary 2026-12-30, evt_6w9e6z91e42gh (UNION-68-B). GNU measured and Steward-framed the same day. L3b."
---

# A signal reaches the command

## Objective

`nice job & kill $!` ends the job, as with GNU. So does a signal to `env` or to
`timeout`. A command never outlives the limit of `timeout` because a signal came.

## Fixed inputs

- **Today** (`ken run` and native, all three tools, TERM, INT and HUP): the tool ends
  by the signal and the command goes on. Under `timeout 1` it goes on past its limit.
  Script:
  `/workspaces/ken/tmp/adversary-scratch/signal-to-the-tool-leaves-the-command-running/run.sh
  KEN [REPO]`.
- **GNU `nice` and `env`** become the command, so every signal goes to it.
- **GNU `timeout`** (9.7; 100 runs, `/workspaces/ken/tmp/stw-sigfwd.23w7/t.py` and
  `gnu.txt`):

| Signal to `timeout` alone | The command sees | `timeout` ends with |
|---|---|---|
| TERM, INT, HUP; the command ends at it with 7 | that signal | 7 |
| the same; the command goes on and ends with 3 | that signal | 3 |
| the same, limit 0.5 s passes | that signal, then TERM | 124 |
| the same with `-k 0.3`, limit 20 s | that signal, then KILL after 0.3 s | killed (−9) |
| USR1 | nothing | killed by USR1 |

- **A signal to the whole group:** with GNU `timeout` the command can see it twice.
- **Ken has what this needs:** `with_signal_claim` with `Hangup`, `Interrupt`,
  `User1`, `User2`, `Terminate` (38 §1.16.7), a readiness set that waits for a child
  and a claim at once, and `signal_child`. `examples/supervisor` does it with TERM
  and INT, in both lanes.
- **QUIT cannot be claimed,** nor can a tool end itself by a signal.
- **All three tools start their command** through `Capability.Process.Command`
  (`catalog/packages/Capability/Process/Command.ken.md`); `until_its_end` waits, and
  `supervised` in `timeout` watches the child and the clock.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** The wait for the child, the claim and the
  clock in one place of the package, used by all three tools; and that no signal is
  lost between the start of the command and the claim, nor reaches the command
  masked.
- **AC-1.** `nice` and `env` hand on all five claimable signals, `timeout` TERM, INT
  and HUP. A row for each tool and signal: the command records what it saw, and
  either ends at it or goes on. The code of the tool is that of the command.
- **AC-2.** The rows of the table for `timeout`, with the limit and with `-k`, except
  the last. A command that ignores the signal still ends at its limit.
- **AC-3.** A command that a signal ends gives 128 and its number, as the pages say
  today. A signal that the caller had set to be ignored stays ignored, for the tool
  and for the command: one row starts the tool as `nohup` would.
- **AC-4.** The three pages state what is left: QUIT is not handed on; a signal to
  the whole group can reach the command twice; the tool ends with a code and not by
  the signal; a descriptor above 2 does not reach the command (38 §1.11). Each with a
  row, but for QUIT one row for all three tools.
- **AC-4b (added 2026-12-31, `evt_4wfwn8wwmsraf`).** After `STOP` and `CONT` each
  tool still waits for its command and ends with its code, `timeout` keeps its
  limit, and a signal reaches the command. The pages say what a late signal does:
  dropped while the claim is open, ending the tool after that. A row for each.
- **AC-5.** The existing rows of the three tools stay as they are, and `nice` still
  builds natively. The handoff says what `env` and `timeout` do. CI is green.
- **Mutation.** Leave out the handing on for one signal; end the watch of the clock
  at a signal. A row is red for each.
- **Every signal of a test goes to a process that the test itself has started,** by
  its number, never to a name or to the group of the test runner.

## Stop

- The window between the start of the command and the claim cannot be closed with the
  operations that exist. Take that to the Architect; no new host operation here.

Checks: 4 fired: the claim, the readiness set and `signal_child` were read in the
spec and in `supervisor`; whether a claim and a child fit one set in these tools was
not tried. 7 fired: GNU's answers were measured, for the signal to the tool and to
the group.
