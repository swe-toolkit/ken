---
id: RT-HOST-FACTS-OF-THE-SYSTEM
title: "A Ken program cannot ask what system it runs on, how many processors it may use, or as which user it runs: uname, nproc, arch and id cannot be written"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [RT-FS-TEXT-OF-A-LINK]
blocks: [APP-COREUTILS-UNAME, APP-COREUTILS-NPROC]
github: null
origin: "Steward 2026-12-27, runway of the process slot in the coreutils cycle (operator 2026-12-18): every process tool that is left needs a fact that no operation gives."
---

# Ask the system about itself

## Objective

A Ken program reads three facts, in `ken run` and natively, with the same answer:

1. the five texts of the `uname` system call: system, node, release, version,
   machine;
2. how many processors this process may run on, and how many the system has;
3. the numbers of its user and groups: real and effective user, real and effective
   group, and the list of further groups.

## Fixed inputs

- **What exists:** no operation of `HostOpV1` (`crates/ken-host/src/effect_v1.rs`)
  gives any of these. `ProcessInput` holds the arguments, the environment and the
  working directory, and nothing else.
- **Who needs it:** `uname` (framed, waits for this), `nproc`, `arch`, and `id`
  with `-u`, `-g` and `-G`. Any program that divides its work needs the second
  fact.
- **They only read.** None changes the system, none takes a path, and none waits.
- **They can change while a program runs:** the node name, and the processors that
  the process may use. A value taken once at the start would be wrong later.
- **What the calls return is octets.** A node name need not be UTF-8.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The operations, their types and spec text, and one catalog module that exports
them. **AC-0 settles first, by the Architect:** one operation or three; whether
they are ambient as `ClockWallNow` is, or need a right, since they tell a program
about the machine and the user; their family and effect label; and what an error
looks like where the system refuses.

## Acceptance

- **AC-1.** Rows in both lanes: the five texts equal what `uname -s`, `-n`, `-r`,
  `-v` and `-m` print on the same machine; the processors under `taskset -c 0`,
  where the first number is 1 and the second is not changed; the numbers equal
  `id -u`, `-g` and `-G`.
- **AC-2.** Mutations, each red in its row: two of the texts change places; the
  number of processors is the system's and not the process's; the effective user
  is given for the real one, in a unit row of the dispatcher where the two differ.
- **AC-3.** Text of spec 38 and seeds land with the code. The arm and the program
  in `cat_every_host_operation_runs_natively` are there. CI is green.

## Not in this package

Names of users and groups, which come from the system's own look-up; setting any
of these facts.

## Stop

- It needs a new authority or a change to ADR 0017.

Checks: 3 fired: `HostOpV1`, spec 38 and the catalog were searched for the
system's name, the processors and the user; the only hit is a `getpid` inside the
host's own probe. 4 fired: every process tool left was held against the operations
that exist.
