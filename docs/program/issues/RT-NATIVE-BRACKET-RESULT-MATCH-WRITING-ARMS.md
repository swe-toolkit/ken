---
id: RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS
title: "native-build refuses a program that writes to the console in two arms of a match on a bracket's result, and calls it a compiler bug (N0003). That is the ordinary way to use withBuffer or with_socket_accept_nonblocking"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS]
blocks: [LINUX-ABI-EXIT-TREE-MIRROR]
github: null
origin: "Adversary evt_1sn4qmz8ffzaz on 84386576a; older than that landing. Reproduced by the Steward on 84386576a. L1b. Steward-framed 2026-12-22."
---

# A bracket's result match may write in every arm

## Objective

A checked program that settles a bracket by writing in more than one arm of
the match on its result builds natively and prints what `ken run` prints.

## Fixed inputs (main `84386576a`)

- **The program** is `/workspaces/ken/tmp/bracket-refusal-probe/v2.ken`. A
  helper `nested` binds a bracket action and matches its result. The
  `Ok _` arm, which covers three constructors, writes and then settles.
- **The refusal:** `N0003`, "one checked-IH invocation resolves more than one
  authorized environment transport". `ken check` accepts the program, and
  `ken run` exits 0.
- **`tree_mirror` stops here.** With the K-capture join rule it refuses with
  this message, word for word (`evt_6qaqndbjp5b5p`). Whether the cause is the
  same is not measured.
- **The control** `v2c.ken` writes in no arm. It builds and exits 0.
- **By the Adversary's runs:** a write in one single-constructor arm builds; a
  write in all three arms is refused. `with_socket_accept_nonblocking` is
  refused the same way when the caller prints a word for each outcome.
- **The site:** `checked_ih_environment_transport_for_invocation`
  (`planning/static_transition/aggregates.rs:5304`) allows one transport. A
  reader beside it (`:5245`) resolves an issued alternative set. Whether these
  transports form such a set is not known.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: which transports match, what tells them
apart, and the repair. Name also the invocation in `tree_mirror` that has the
two transports, and say whether it has `v2.ken`'s shape. Then the repair.

## Acceptance

- **AC-1.** `v2.ken`, a form that writes in all three arms, and an
  `with_socket_accept_nonblocking` program that prints a different word for
  each outcome build natively and equal the interpreter. Each arm that a run
  can reach is taken by some row. `tree_mirror`'s sentinel row moves to its
  next first refusal, quoted verbatim, or `tree_mirror` builds.
- **AC-2.** A set of transports that is not one issued set is still refused;
  name the row. CI is green.
- **Mutation.** Choosing the first matching transport reddens an AC-1 row by
  its output, not by a refusal.

## Stop

- The repair picks a transport by order or by first match.

Checks: 4 fired: the shape is checked Ken source, and I built it. 8 fired:
wrong output is what a first-match repair gives, so AC-1's arms print
different words.
