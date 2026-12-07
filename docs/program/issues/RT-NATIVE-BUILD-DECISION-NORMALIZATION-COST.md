---
id: RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST
title: "ken native-build of the unified datagram_probe program never reaches a refusal or an artifact: native executable-body normalization of the pure package declaration decide_member (a proof-carrying decision over request_id_eq) grows past 2.6 GB with or without THAW-COST A's fold rule. Bound that normalization so the program reaches its first native refusal or artifact within the THAW-COST budget class"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect DATAGRAM-PROBE AC-3 ruling (evt_cpq1d0baf0mc) item 4, from the Foundation implementer's AC-3 measurements (evt_66600h0nxpaw6). Steward-filed per COORDINATION section 2."
---

# Native normalization of a proof-carrying decision stays bounded

## Objective

The unified `datagram_probe` program native-builds to its first refusal
or artifact within the THAW-COST budget class.

## Settled inputs (main `7167ffc62`; anchors re-checked at release)

- **The witness.** `/workspaces/ken/tmp/foundation-datagram-active/
  app.orig.ken` (sha256 prefix e5178299) with `DatagramProbe.ken.md` from
  Foundation WIP `b00787743`, built against main's catalog. Copy both into
  the WP's fixtures; they are not tracked.
- **The locus (Architect D0, MEASURED).** Closure selection and the
  barrier environment finish at 16.5 s; `address_frames` normalizes at
  once; normalization of `decide_member` starts at about 16.5 s, never
  ends, and is killed at about 2.6 GB. Identical with THAW-COST A's fold
  on (55-declaration fold set) and off, so Increment A does not release
  it. Archive: `.scratch/architect-rulings/datagram-ac3-d0/`.
- **Reachability.** `decide_member` is reached through `client_step`
  (on outstanding and retired), not `responder_step`. A client-unreachable
  mutation reaches the responder's E0084 in 35 s. Its first executable
  content is `decide_cons` over `request_id_eq (DecEq_instance_List
  UInt8)` with its sound and complete fields, `trunc_intro`,
  `elim_trunc` and `contradict_decision`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native executable-body normalization (or the earlier stage AC-0 names)
for the measured shape, with rows. No kernel trust change, and no change
to the catalog source of `DatagramProbe`.

## Acceptance

- **AC-0 (D0, Architect).** Attribute the growth: which unfoldings inside
  `decide_member`'s normalization explode (δ through `decide_cons`, the
  dictionary projections, the proof fields under `IdPresent` and
  `IdAbsent`). Rule whether a structural repair keeps erased proof
  positions folded, as the sibling of THAW-COST A's fold rule, and the
  minimal row for the shape.
- **AC-1.** The witness reaches its first refusal or artifact within the
  THAW-COST budget class. PREDICTED first refusal: the responder's E0084,
  unless PX12-NATIVE-REARM-NONBLOCKING-PARITY Inc 2 has landed. A minimal
  row pins the shape; a mutation reverting the repair restores unbounded
  growth under a memory cap, and is restored byte-identically. Every
  program that built on base keeps a byte-identical artifact.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

The native sentinel or differential for `datagram_probe` lands in the WP
that holds its native arm, LINUX-ABI-EXIT-SERVICE-SUPERVISOR.

## Stop conditions

- The repair needs a kernel trust change or changes which terms convert.
- AC-0 measures the witness stopping at a further producer before any
  refusal. It returns to the Steward with that line.
