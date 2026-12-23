---
id: CI-BUILD-QUEUE-FIRST-COME
title: "Waiting local builds are served at random, so an unlucky one can wait an hour while later ones pass it. Make scripts/ken-cargo serve them in the order they arrived"
status: active
owner: verify
size: S
tier: T2
gate: verify-qa
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-23, answering the Steward's question whether Verify may make the build queue first come, first served: yes. Steward-framed 2026-12-23."
---

# A build queue in order of arrival

## Objective

A `ken-cargo` run that arrives first starts first. QA is the fleet's
bottleneck, and its runs wait in this queue.

## Fixed inputs (main `a56f93056`, `scripts/ken-cargo`)

- Waiting jobs poll GNU `sem`, and a free slot goes to whichever polls next.
- With two slots, one `ken-cargo test` queues twice: for
  `build-runtime-support-archive`, then for cargo.
- Each worktree runs its own copy of the script, so old copies run beside the
  new one for days. With a different lock, up to four builds could run at once
  and exhaust memory. The slots stay the `sem --id ken-build` slots, and the
  order is decided in front of them.

## Deliverable

One queue place for each `ken-cargo` invocation, served in order of arrival,
that covers both the archive and the cargo command. `KEN_BUILD_SLOTS` keeps its
meaning and its default of 2.

## Acceptance

- **AC-1.** With a stand-in for cargo, its own lock name and the slots full,
  five waiting jobs start in the order they arrived, never more than two at
  once.
- **AC-2.** A waiting job ended with `kill -9` does not block those behind it. A
  running one frees its slot.
- **AC-3.** A nested call inside a held slot still runs at once. An old copy of
  the script beside the new one never makes a third build.
- **AC-4.** With the ordering removed, AC-1 fails. `docs/ops/compute-budget.md`
  says how the queue works.

## Stop

It needs a background service, or a change to the number of slots.

Checks: 2 fired: the lock is taken at `ensure_support_archive` and at the final
`exec`, and both are covered.
