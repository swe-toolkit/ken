---
id: RT-FS-CHANGE-MODE-OF-THE-ROOT
title: "A Ken program may set the times of its working directory and may not set its mode: cp -a d/. . and chmod 755 . fail"
status: active
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [RT-FS-SET-TIMES]
blocks: []
github: null
origin: "ergo-implementer 2026-12-29, evt_3w597xfehpye5 (cp). Steward-framed 2026-12-29. L3."
---

# The mode of the root directory

## Objective

`change_mode` and `change_entry_mode` act on the root directory of the authority, as
`set_times` does, in `ken run` and natively.

## Fixed inputs

- **Today** both give `InvalidInput` for the root, by the text of spec 38 §1.12, also
  when the path is `.` or a link that leads to the root.
- **What it costs.** `cp -a d/. .` copies everything and then ends with exit 1 and
  `preserving permissions for './.': Invalid argument`. GNU gives the working
  directory the mode of `d`. It is a common command.
- **The neighbour.** `set_times` and `set_entry_times` allow the root (ruling
  `evt_5af6z6knr8v6g`).
- `examples/chmod/chmod.ken.md` and the page of `cp` state the refusal as a
  divergence. Look in every other tool that calls the operation.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether anything stands against it: a program
  that takes away its own search right for the root; a root bound to `~/`; the right
  that is asked for.
- **AC-1.** Rows in both lanes for `.`, `./.`, and a link that leads to the root: the
  mode is set and read back; without the right it is refused.
- **AC-2.** After a program has taken the search right from its root, its next
  operation on a name below the root gets the answer that Linux gives, in both lanes.
  For `.` the answer is the one that Linux gives for a directory held open
  (`evt_6yxs8kw0frqgk`).
- **AC-3.** The divergences that name this refusal go from the pages of the tools,
  and their rows show GNU's answer. Two others stay in `chmod`, each with its own
  row: `chmod 000 . .` and `chmod -v 4600 .` (`evt_6yxs8kw0frqgk`). The page of `cp`
  changes with its own package.
- **Mutation:** the root is refused natively only; red in AC-1. CI is green.

## Stop

- It needs a new right.

Checks: 3 fired: spec 38 was searched for the root's rules; writes and `change_mode`
are the two refusals, and `set_times` is not among them.
