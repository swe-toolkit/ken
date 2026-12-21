---
id: LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT
title: "datagram_probe native-build stops at oriented_segment_split, idle_events template 45: a recursive call targets a declaration whose oriented matches open more than one root segment. Plan such a callee so the recursive call lowers"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT]
blocks: []
github: null
origin: "Successor split off LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT R6 by Architect ruling evt_5rvc1n0q6913r (2026-12-20). L1b language. Steward-framed 2026-12-20."
---

# A recursive callee with more than one root segment

## Objective

`ken native-build examples/datagram_probe/datagram_probe.ken` gets past
`oriented_segment_split` at `idle_events`, recursive call template 45. A
recursive call to a declaration whose oriented matches open more than one
root segment lowers to native code with interpreter parity, and no other
refusal is weakened.

## Settled inputs

- **Release.** When LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT lands. Its R6
  tip `c8a58f213` is the measurement base; start from main after it lands.
- **The check.** `erasure.rs` `finish()` (lines 3934-3966 at `c8a58f213`).
  A recursive call's callee frames are the frames whose `declaration ==
  seed.callee`, and all must share one `segment_site_id`, or it raises
  `oriented_segment_split`. Nothing in the rule involves a HostIO argument or
  a thunk.
- **The wall** (Architect `evt_5rvc1n0q6913r`). `idle_events` has two
  top-level oriented matches in sibling branches: frame 22 at
  `[1,1,1,1,0,1,0,1,0,1,0]` and frame 23 at
  `[1,1,1,1,0,1,0,1,1,1,0,1,0,3]`, diverging at index 8. Neither encloses
  the other, so each opens its own DistinguishedRoot segment. At base the
  split was hidden because `host_computation_argument` is raised earlier,
  during lowering.
- **This is a new design question.** It starts its own §1a count at 0.

## Acceptance

- **AC-0.** Architect design ruling before any production edit: how a
  recursive call instantiates a callee whose root matches lie in sibling
  branches (one segment chosen per path taken, or another rule), stated as
  the plan rows and Runtime markers the call must carry.
- **AC-1.** A minimal fixture: a recursive declaration with two sibling
  top-level oriented matches, called recursively, native-builds with
  native/interpreter parity on exit and stdout for each branch. It is red at
  the measurement base with `oriented_segment_split`. The datagram row moves
  past template 45; report its next refusal or its artifact hashes.
- **AC-2.** Restoring the single-segment requirement reddens AC-1's fixture
  by name. A callee whose matches nest (one segment) is unchanged.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv`
  row. CI is green.

## Stops

Hand back if:
- the fix needs a kernel change, a new HostIO primitive or a `catalog/` edit;
- a branch's frames would lower under the caller's frame;
- the minimal fixture cannot reproduce the split without HostIO: report the
  smallest fixture that does.

## §1b hard-stop inventory

§1a count 0.

Checks: 4 fired: the refusal kind, template and frame paths are quoted from
the Architect's measured ruling at `c8a58f213`, and the check is read at
erasure.rs 3934-3966 on that tip.
