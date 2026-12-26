---
id: APP-COREUTILS-CP-LINK-OUT-OF-THE-SOURCE
title: "cp -r refuses a copy whose target goes through the source and leaves it again by a link, and cp -rn says nothing where GNU reports a directory that was already copied"
status: merged
owner: ergo
size: S
tier: T2
gate: qa
depends_on: [APP-COREUTILS-CP-THREE-DIFFERENCES]
blocks: []
github: null
origin: "adversary evt_7nrsyxnkr4vnf on e5dfb7bc7. Steward-framed 2026-12-26."
---

# cp judges the target by where it ends

## Objective

`examples/cp/cp.ken.md` answers both cases below as GNU 9.7 does.

## Fixed inputs

Repro: `/workspaces/ken/tmp/adversary-scratch/cp-link-out-of-source/run.sh KEN
REPO`, seven commands beside GNU, three minutes. In case 1 `d/up` is a link to
`../y`, an empty folder beside `d`. In case 2 `a/lz` is a link to the folder
`z`.

| Case | Command | GNU | The tool |
|---|---|---|---|
| 1 | `cp -r d d/up` | makes `y/d`, exit 0 | refused as a copy "into itself", exit 1 |
| 1 | `cp -r d d/up/n` | makes `y/n`, exit 0 | the same refusal |
| 1, control | `cp -r d d/s` | the message, exit 1 | the same |
| 2 | `cp -rn a/lz/ z .` | `will not create hard link './z' to directory './lz'`, exit 1 | no message, exit 0 |
| 2, control | the same without `-n` | `'z' and './z' are the same file`, exit 1 | the same |

- **Cause of 1:** `unless_inside` asks `leads_through` about every prefix of the
  target's text. The prefix `d` is the source, although the next part of the
  path leaves it.
- **Cause of 2:** `directory_problem` answers `Skip` before `walk_problem` looks
  at the folders copied so far.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows for the five commands, with the expected text taken from GNU,
  and for a link inside the source that leads to another folder inside it, which
  is still refused.
- **AC-2.** The text of the tool says what is now asked, in place of "each
  directory on the way to the copy".
- **AC-3.** A mutation of each repair reddens its own row. A copy that is really
  inside its source never starts: no row may make a folder inside `d`. CI is
  green.

## Stop

- Deciding where the target ends needs a host operation the tool does not have.
  Then refuse as now and state it in "Divergences from GNU" with a row.
