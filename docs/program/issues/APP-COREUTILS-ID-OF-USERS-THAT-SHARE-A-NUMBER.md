---
id: APP-COREUTILS-ID-OF-USERS-THAT-SHARE-A-NUMBER
title: "The page of id does not say that GNU prints other groups for users that share a number, and the test records Ken's answer as GNU's"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WHOAMI-GROUPS]
blocks: []
github: null
origin: "Adversary evt_6qg1qz6bjwvhv (hunt of UNION-51), 2026-12-29. Steward-framed 2026-12-29. L3b."
---

# What GNU says about two users with one number

## Objective

The recorded rows are what GNU prints with the system's own library, and the pages of
`id` and `groups` state where Ken differs. Ken's answer does not change.

## Fixed inputs (`2b386838f`)

`root` is user 0 with group 0; `toor` is user 0 with group 27, and also in 998.

| Command | GNU 9.7 | Ken |
|---|---|---|
| `id toor` | `uid=0(root) gid=27(sudo) groups=0(root),998(docker)` | `... groups=27(sudo),998(docker)` |
| `id -G toor` | `27 0 998` | `27 998` |

- **Why Ken keeps its answer:** `toor` is not in group 0. GNU's output fits a second
  look-up of the user by number.
- **Why the test did not see it:** `getgrouplist` of the test's own library
  (`accounts.c`) leaves out the group it is given when it knows the user. The
  system's function puts that group first. So `fixtures/coreutils_id/gnu.txt` holds
  `groups=27(sudo),998(docker)` as GNU's.
- **`groups` has the same:** its record says `toor : sudo docker`; with the group
  first, GNU prints `toor : sudo root docker`.
- Commands: `/workspaces/ken/tmp/adversary-scratch/id-of-users-that-share-a-number/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The test's library answers `getgrouplist` as the system's does, measured
  for a known user, an unknown one, and a group that the user is in already. GNU is
  recorded again behind it.
- **AC-2.** Every record that changes is named in the handoff. Those of users that
  share a number become rows of a stated divergence, for `id` and for `groups`.
- **AC-3.** Both pages state the divergence with its reason.
- **Mutation.** With the old `getgrouplist` a recorded row is red. CI is green.

## Stop

- A record changes for users that share no number: report it first.

Checks: 8 fired: today's row passes with the difference and without it.
