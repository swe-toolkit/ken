---
id: LANG-HOST-ANSWERS-DESCRIBED
title: "The prelude describes what a program asks the host and what it is answered in public words, so that a theorem can speak about reading a file, and no program can make a handle"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [SPEC-HOST-MODEL]
blocks: [CAT-HOST-MODEL, LANG-HOST-MODEL-LOADED-ON-DEMAND]
github: null
origin: "Operator 2026-12-31: \"yes, schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence.\" Architect ruling evt_2h6wef57z0vg7 the same day. L3."
---

# Host answers in public words

## Objective

A source theorem can say: whatever host answers as this model says, the action
asks for this, gets this, and ends with this. The operations themselves stay
private.

## Fixed inputs

- **The contract** is `SPEC-HOST-MODEL`; the ruling is `evt_2h6wef57z0vg7`, with
  the table of definitions (`HostRequest`, `HostReply`, `HostAnswers`,
  `HostAgrees`, `run_host`, `span_told`, `buffer_told`), the laws that belong
  here and four conditions.
- **Tried on a stand-in** in `/workspaces/ken/.scratch/arch-hostmodel/` (`n1`,
  `n2`, `c2`, `c4` and the `bad` twins). The recursion of `run_host` was a
  premise there and has not been tried.
- **The pattern** for a recursion over the tree without new trust: `bind`,
  `run_state` and `all_ret_bind` in the elaborator.
- **They are ordinary checked definitions,** with a home in one package and not
  on the floor.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** `run_host` by structural recursion, without a bound on the steps,
  checked by the kernel, before anything else is written.
- **AC-1.** The laws of the contract that name private operations: `run_host` of
  `host_pure` and `host_bind`, `first_answer_agrees`, and one for each bracket
  that `cat`, `wc` and `head` use.
- **AC-2.** The premise can be met: a unit test of the elaborator constructs a
  host that agrees, from handles that carry their numbers. No program pays for
  it.
- **AC-3.** Refused, each in a row: a model that answers "open" with a count, a
  law for a bracket that does not close, a source program that names a private
  operation or makes a handle.
- **AC-4.** `trusted_base()` is the same as before. The time of `ken check` on
  an empty program, before and after, is in the handoff.
- **AC-5.** A program that uses none of this has the same native object.
- **Mutation.** A bracket whose close is left out makes its law fail. CI is
  green.

## Stop

- A definition would need a new trusted entry or a way to compare two handles.

Checks: 4 fired: every kind of law was checked on the stand-in, but for the
recursion, which is AC-0. 8 fired: conditions 1 and 3 of the ruling keep a
theorem from holding because its premise is empty.
