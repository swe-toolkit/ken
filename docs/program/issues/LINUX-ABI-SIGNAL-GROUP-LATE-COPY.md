---
id: LINUX-ABI-SIGNAL-GROUP-LATE-COPY
title: "Under `ken run`, a signal sent to the process group reaches the worker directly and again through the parent's forwarding; when the forwarded copy lands after a claim has released, the worker dies by default action during cleanup, so no Ken program can promise a clean exit on a terminal Ctrl-C or a killpg. Rule and build the host change that makes one group send act at most once on the worker"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_6fsw7zrz4cp4w on e71f5b980 (PX12-SIGNALFD-LANGUAGE), measured: group SIGUSR1 with a late relay kills the released worker (signal=Some(10)); pid-only control exits 0. LINUX-ABI-EXIT-SUPERVISOR AC-0 evt_7n3p9h5b40eaa §5: exit 0 under a group SIGTERM is not expressible on this base and needs a host repair. Operator: \"Order the linux ABI campaign as you see fit.\" Steward-filed per COORDINATION section 2."
---

# One group signal acts at most once on the worker

## Objective

A Ken program under `ken run` that claims a signal, takes one delivery of
it, releases the claim and returns, exits by its own result when that
signal was sent once to the whole process group. That holds however late
the parent's forwarding runs. A pid-directed send keeps today's behaviour.
Spec 38 §1.10 states the new delivery contract.

## Settled inputs (main `c189709dc`; anchors re-checked at release)

- **Two paths in.** The CLI parent spawns the worker in the parent's own
  process group (`crates/ken-cli/src/worker_process.rs:132-135`, no
  `process_group`), so a group send reaches the worker directly. The
  parent also reads its own copy from its signalfd and forwards it
  (`forward_one`, `:278`).
- **Release exposes the copy.** Claim settlement discards pending signals
  and then unblocks the added set (`crates/ken-host/src/effect_v1/signal.rs`
  Drop, `:246-:259`). A copy forwarded after that runs the default action.
- **The contract admits it today.** Spec 38 §1.10 "Parent forwarding"
  (`38-ffi-io.md:1074`) and "Delivery boundaries" (`:1093`) allow one or
  two deliveries inside a claim and say nothing about a copy after
  release.
- **Measured.** The Adversary's group-send row with a stopped parent dies
  with `signal=Some(10)`; the worker-only control with the same
  stop/continue exits 0; 12 of 12 natural-timing group sends exit 0. The
  test and fixture are untracked in the Adversary worktree
  (`zz_adv_signal_group_duplicate.rs`, `zz_adv_signal_group_cleanup.ken`);
  rewrite them in the tree, do not copy that worktree.
- **The mechanism is an AC-0 call.** Candidates include a separate process
  group for the worker with the parent as the only forwarder, or
  forwarding that cannot outlive a released claim. The ruling must cover
  terminal job control (foreground group, `SIGTTIN`/`SIGTTOU`) and the
  parent-death lifeline.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The host and CLI change AC-0 rules, the spec 38 §1.10 text, the rows
below, and the status lines. No new Ken operation, no catalog change, no
kernel change.

## Acceptance

- **AC-0 (Architect, before code).** Rules the mechanism, its effect on
  terminal job control and on the lifeline, and the §1.10 text. Spec
  enclave writes the text; CV reviews it.
- **AC-1.** The group-send row with a delayed parent (the Adversary's
  stop/continue shape) exits 0 on the repaired candidate and dies by
  signal on the base. A pid-directed control exits 0 on both.
- **AC-2.** Inside one claim, one group send is observed by
  `signal_claim_take` at most as §1.10 states after the repair, with a row
  for that count.
- **AC-3.** The existing signal rows (`signal_acceptance.rs`,
  `abi_s5_terminal_signal_disposition.rs`, `px10_signal_child.rs`) pass by
  name on the exact candidate. Full-workspace CI is green on it.

## Stop conditions

- The fix needs a new Ken operation or a change to a claim's public type.
- It changes what a pid-directed send does to the worker.
- It breaks terminal job control or the parent-death lifeline in a way
  AC-0 did not rule.
- A row depends on timing finer than a stopped parent can force.

Checks: 4 fired. I read `worker_process.rs` spawn and `forward_one`, the
claim Drop in `signal.rs`, and spec 38 §1.10 on `c189709dc`. 3 fired. No
issue node covers group delivery; LINUX-ABI-EXIT-SUPERVISOR carries it as
a residual only. 8 fired. AC-1's base-versus-candidate pair differs only
in the build; the pid control separates the relay from the stop/continue.
