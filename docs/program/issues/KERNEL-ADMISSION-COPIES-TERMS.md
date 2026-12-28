---
id: KERNEL-ADMISSION-COPIES-TERMS
title: "The kernel spends three quarters of its checking time on copying and freeing terms: every ken check, ken run and native build pays for it"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "language-implementer 2026-12-28 (evt_76895087k08za, measured for saved modules); the Architect asks to look at the copies before an allocator (evt_5grgxa0m0t45a). Steward-framed 2026-12-28."
---

# The kernel checks without copying whole terms

## Objective

Admission of the catalog takes at most half of today's processor time. The kernel
accepts and refuses exactly what it does today.

## Fixed inputs

- **Measured** on the 1,215 imported declarations of `wc`, by stack samples of a
  release build (`/workspaces/ken/tmp/language-saved/`, `who.py p/s-admit.txt`):
  75.8% of the time is copying, allocating and freeing. The callers that ask for
  most of it:

| Caller | Share of the whole time |
|---|---|
| `conv::whnf_progress_mode` | 21.4% |
| `check::check` | 8.9% |
| `check::infer` | 7.8% |
| `inductive::peel_app` | 5.7% |
| `GlobalEnv::transparent_body` | 3.8% |

- **Why a copy is dear:** `Term` holds its parts in `Box`, so a copy is a copy of
  the whole tree.
- **What it is worth:** with another allocator, `ken check` of `wc` takes 3.3 s
  instead of 4.5 s. That treats the symptom and adds a dependency. It is not this
  package.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, to the Architect before code:** which copies go and how: a look at the
term where a copy is made only to look, shared parts, or both. Name what changes
in the trusted code and why the change cannot alter a verdict.

Then the change. If shared parts and fewer copies are two landings, propose the
split.

## Acceptance

- **AC-1.** Admission of the imports of `wc`, `cp`, `pr` and `date` takes at most
  half of the processor time of the base, in a release build. The handoff gives
  both numbers, and the largest memory in use of `ken check` for each.
- **AC-2.** The kernel's tests are unchanged and green, and its conformance rows
  too. The saved exports of the four programs have the same octets as before.
- **AC-3.** A deep term, one whose depth the kernel accepts today, is still
  accepted on the same stack, and freeing it does not overflow.
- CI is green.

## Stop

- The gain needs a cache of verdicts, or anything else that the kernel would have
  to believe.

Checks: 3 fired: no issue file names this cost. 8 fired: the share of copying is
of admission alone; a gain is measured in processor time and not in the share.
