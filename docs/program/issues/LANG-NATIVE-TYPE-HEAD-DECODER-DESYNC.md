---
id: LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC
title: "native-build reports malformed checked declaration bytes for some valid indexed matches. The bytes are fine: the type-head reader stops partway through a head it does not know and its caller reads on from there"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5634fryxfvbxq finding 5; the cause is confirmed by reading at bda82a246. Steward-framed 2026-12-23."
---

# An unknown type head is skipped whole

## Objective

A native build that cannot read a match's type names that limit. It never
reports valid bytes as malformed.

## Fixed inputs (main `bda82a246`)

- In `head_spine_sort_kind` (`checked_core.rs`), the inner `head_and_arity`
  returns `None` for a head other than `const` or `ind_former` after reading
  only its tag. Its `app` arm then calls `skip_term` from inside that head.
- The user sees `E0075 malformed checked declaration bytes ... unsupported term
  tag "symbol"`. With `None` returned at once, the reported programs get the
  proper refusal, `unreadable_match_motive_sort` (reported, not rerun).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A program that reaches this today is refused with
  `unreadable_match_motive_sort` naming its declaration. Reverting the repair
  brings back `E0075`.
- **AC-2.** Every other reader in the file that can return after reading only a
  tag, while its caller reads on, is listed in the handoff and repaired the
  same way.
- **AC-3.** Really malformed bytes are still reported as malformed.

Out: building these programs. Say in the handoff what that would need.

Checks: 2 fired: the early return and the caller that reads on were both read.
