---
id: RT-NATIVE-CHILDREN-RESULTS-SHARED
title: "A native fold that matches its list of children twice, or reads one child of a pair twice, still computes the child again at each read: 30 levels do not end"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-RESULT-SHARED, LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT, LANG-NATIVE-RESULT-WRITTEN-AT-EACH-READ-GROWS-THE-BUILD]
blocks: [RT-NATIVE-A-CHILD-NOBODY-READS-IS-COMPUTED, RT-NATIVE-TWO-CONTAINERS-MATCHED-TWICE-ARE-REFUSED]
github: null
origin: "Architect evt_5mpvtbc1ft7qp and evt_22bcsv9ywr3vf section 4; runtime-implementer evt_64n6ydsbpahbe section 5. Steward-framed 2026-12-31. L1."
---

# Each child's result is computed once, also in a container

## Objective

A native fold computes the result of each child at most once, whichever way the arm
reaches it, and the work grows with the number of nodes.

## Fixed inputs

`RT-NATIVE-RECURSIVE-RESULT-SHARED` binds a recursive result that is read more than
once, if its variable holds the result of one child. Three kinds are left out by its
condition `is_one_result` (`omega_erasure.rs`), and each still doubles at every
level. The programs are in `/workspaces/ken/tmp/shared-kinds/`. The fourth kind is
left out because the result can fault; its programs are in
`/workspaces/ken/.scratch/arch-outer/p/`.

| Kind | Program | Native at 30 levels |
|---|---|---|
| one container is matched twice in the arm | `ev_twice` (5 levels: `ev_twice5`) | no end in 10 s of processor time |
| one child of a pair with two children is read twice | `two_twice30` (`two_twice`) | no end in 10 s of processor time |
| a pair is the answer for a child in a pair | `pair_in_pair` | not measured; the small program is right |
| a result that can fault is read under more than one condition (Architect `evt_53tm29625951d` section 2) | `two_if`; `cond_fault`, in the turns of an inner fold | no end in 8 s at 32 levels |

- `ken run` answers `ev_twice` (96) and `two_twice30` (141) at once. The small
  programs give the same answer in both lanes.
- `rest_twice` matches the rest of the list twice. `two_each` reads each child of a
  pair once and has nothing to share.
- **Why they are left out:** the variable of the evidence holds the results of
  several children, and native code has no value for them together. Binding it is
  refused with E0074, also for programs that build today.
- **A result is evaluated where it is read** (Architect `evt_3gq440yggpy6n`; 42 §3.3
  with `LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT`). A result that can fault may
  not be bound in front of a decision that avoids it. That package leaves such a
  result computed at each read where no such place exists, and names the gap in its
  test header. Its answer in these programs must stay as it is.
- **The Architect's lead:** the type alone cannot tell a pair as an answer from two
  children in a pair. The kernel's `RecursiveShape`, carried to the evidence, can.
- **The fourth kind cannot be bound in front:** a run that reads the result under no
  condition may not fault. With a leaf that cannot fault, `cond_fault` ends at once.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: how the shape of a recursive field reaches the
place that binds, and what is bound for a container: the result of the child that a
match on it opens, not the container's evidence. For the fourth kind AC-0 says
whether a value that is computed at its first read is worth its cost, or whether the
kind stays a stated gap. Then the repair.

## Acceptance

- **AC-1.** `ev_twice`, `two_twice30` and a form of `pair_in_pair` with 30 levels end
  within 10 s of processor time and equal `ken run`. `rest_twice` and `ev_twice5` do
  too.
- **AC-2.** The fewest nodes for `ev_twice` grow by a constant for each level.
- **AC-3.** `two_each`, and an arm that reads each child once, keep their object.
- **AC-4.** A child whose result faults and is read only in an arm that is not taken
  gives no fault, in both lanes.
- **AC-5.** `two_if` and `cond_fault` with 32 levels end within 10 s of processor
  time and equal `ken run`, or AC-0 has left them out by name.
- **Mutation.** The new binding off turns AC-1 red; the evidence itself bound turns
  `two_each` red with E0074. CI is green.

## Stop

- A program that builds today is refused.
- A trusted part of the kernel would have to change.

Checks: 4 fired: the programs are the Architect's and were built with the switchable
compiler of the package before; I ran all seven again in both lanes (`t.sh`).
7 fired: `two_each` is the counterexample that the narrower rule was made for, and it
is a control here.
