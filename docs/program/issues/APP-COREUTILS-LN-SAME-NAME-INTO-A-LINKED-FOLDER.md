---
id: APP-COREUTILS-LN-SAME-NAME-INTO-A-LINKED-FOLDER
title: "ln -sf d/x ld, where ld leads to d, replaces a file with two names by a link to itself; GNU refuses it as the same file"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [APP-COREUTILS-LN-SAME-NAME-BY-ANOTHER-PATH]
blocks: []
github: null
origin: "Adversary evt_178r8w8nkvpw3 (hunt of the first ln repair); GNU 9.7 measured by the Steward 2026-12-28. Data loss at the name. Built by the Foundation ring, which is free; ergo-qa reviews."
---

# The directory of the new link may be a link too

## Objective

`examples/ln/ln.ken.md` never replaces a file where GNU `ln` 9.7 says `are the same
file`, however the directory of TARGET **and** the directory of the new link are
written.

## Fixed inputs

Set up as `mkdir d; echo precious > d/x; ln d/x h; ln -s d ld`. GNU 9.7:

| Command | GNU's exit | `d/x` afterwards |
|---|---|---|
| `ln -sf d/x ld`, `ln -sf d/x ld/`, `ln -f d/x ld` | 1, `ln: 'd/x' and 'ld/x' are the same file` | unchanged |
| `ln -sf d/x d` | 1, `ln: 'd/x' and 'd/x' are the same file` | unchanged |
| `ln -sf d/x ld/x` | 0 | a link with the text `d/x` |
| `ln -sf ../d/x ld` (`../d` is no folder here) | 0 | a link with the text `../d/x` |
| `ln -srf d/x ld` | 0 | a link with the text `x` |

Ken answers the first row (without `-f` alone) with exit 0 and a link to itself, and
so it does for `"$PWD/d/x"` and `../w/d/x` in the place of `d/x`, and with `-t ld`.

- **Where.** `compare_names` asks for the directory of the new link with
  `directory_of cap working (spelled spot)`, which examines the last name as it is
  spelled. GNU opens a DIRECTORY that is an operand or stands after `-t`, so a link
  is followed. A LINK that is spelled in full keeps its directory as it is spelled.
- **More commands and Ken's answers:** `run.sh` and `u40.txt` in
  `/workspaces/ken/tmp/adversary-scratch/ln-into-a-linked-folder-replaces-a-file-by-itself/`.
- **What stays** (`evt_2bn721p7eg4aq`): where GNU itself makes a link to itself, Ken
  does so too, except that an absolute TARGET, or one through `..`, in a linked
  folder is refused, as the page states.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every row of the table and every command of `run.sh` as GNU, or refused
  as the page states, with a row in `gnu.txt` for each.
- **AC-2. The class, not the case.** This is the second hole in one comparison. So
  run, beside GNU and before the handoff, every pair of: TARGET's directory written
  plainly, absolute, through `..`, through a link, with `.` or `//`; and the new link
  given by DIRECTORY, by `-t`, by DIRECTORY through a link, by that with a last `/`,
  and in full; each with `-sf`, `-f`, `-srf`, `-sfn` and `-Lf`, over a file with one
  name and with two. The handoff counts the pairs, and **none in which Ken replaces a
  file that GNU keeps** may be left. A choice of them becomes rows.
- **AC-3.** `cp -s`, `cp -l`, `cp` and `mv` into a linked folder, over the same
  set-up: run beside GNU, not only read. A loss there is reported, not repaired here.
- **Mutation.** The new link's directory examined without following: the first row of
  the table turns red. CI is green.

The rule on generated commands binds the comparison: each command runs only if every
operand, with links and `..` followed, lies in the folder that the script made
(`agent/COORDINATION.md` §12).

## Stop

- A row needs a host operation that is not there.

Checks: 7 fired: the seven commands of the table were run on GNU 9.7. 2 fired: the
comparison has two directories; the first repair looked at one, hence AC-2.
