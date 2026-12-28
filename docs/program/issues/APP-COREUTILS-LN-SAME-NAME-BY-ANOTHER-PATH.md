---
id: APP-COREUTILS-LN-SAME-NAME-BY-ANOTHER-PATH
title: "ln -sf with an absolute TARGET, or one through .., replaces a file with two names by a link to itself: the name loses its file, exit 0 and no message"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-LN]
blocks: [APP-COREUTILS-LN-SAME-NAME-INTO-A-LINKED-FOLDER]
github: null
origin: "Adversary evt_61nsz8nw8q42f (hunt of UNION-38). Steward-framed 2026-12-28. L3b."
---

# The same name, reached by another path

## Objective

`ln -sf TARGET NAME` never replaces a file where GNU refuses because TARGET and NAME
are the same file, however TARGET is spelled and however many names the file has.

Where a path goes through a link, GNU itself makes a link to itself in some cases.
Those stay as GNU, except an absolute path through a linked directory, which the tool
cannot look at: it refuses (Steward `evt_2bn721p7eg4aq`).

## Fixed inputs (GNU 9.7 beside `examples/ln` of UNION-38)

`f` and `f2` are two names of one file, and the working directory is `w`.

| command | GNU | today |
|---|---|---|
| `ln -sf $PWD/f f` | `'<PWD>/f' and 'f' are the same file`, exit 1 | exit 0; `f` is a link to itself |
| `ln -sf $PWD/f .` | `'<PWD>/f' and './f' are the same file`, exit 1 | the same loss |
| `ln -sf ../w/f f` | `'../w/f' and 'f' are the same file`, exit 1 | the same loss |
| `ln -sf f f`; `ln -sf $PWD/f f` where `f` has one name | refused | refused |
| `ln -sf $PWD/x2 f`, another file | `f` is replaced | `f` is replaced |

- **Cause, by reading.** `look` finds the file with the resolver. For a file with
  more names, `compare_names` (`examples/ln/ln.ken.md:1206`) then examines the
  directory of TARGET as it is spelled. The host refuses an absolute path and one
  with `..`, and `same_if_one` turns every error into `Different`.
- **Ten cases to run:** `run.sh [KEN] [LN.KEN.MD]` in
  `/workspaces/ken/tmp/adversary-scratch/ln-replaces-a-file-by-a-link-to-itself/`,
  with the output of both tools in `u38.txt`. Read that folder; do not write in it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The rows of the table equal GNU in exit, message and what is left, with
  the file's contents checked. Expected answers are recorded constants.
- **AC-2.** An error while the directories are compared never means "another file".
  If the tool cannot tell, it refuses and the entry stays. Both `Err` arms of
  `same_if_one` have a row, or the text says what makes one unreachable.
- **AC-3.** Each other place in `ln`, `cp` and `mv` where an error while two files
  are compared leads to a replacement is named in the handoff, with its row or its
  reason.
- **Mutation.** An error means `Different` again: AC-1 turns red. CI is green.

## Stop

- The repair needs a host operation that is not there.

Checks: 2 fired: `same_if_one` has two `Err` arms; only the first was seen to be
reached. 8 fired: the control with one name passes today, so the number of names
decides, not the spelling alone.
