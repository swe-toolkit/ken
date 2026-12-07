---
id: RT-EXECUTABLE-CONTRACT-ANNOTATIONS-LANE
title: "ExecutableArtifactContract v0 has no slot for optional metadata, so the §48 profile-1 accepted annotation row has no executable surface, and its validator accepts an `available` native status whose digest profile 1 cannot type. Add the optional `annotations` lane (no bytes when absent, ignored by every verdict) and reject `available` at the native-artifact binding"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: [SPEC-ENVELOPE-VERSIONED-PROFILES]
blocks: []
github: null
origin: "Architect ENVELOPE-VERSIONED-PROFILES AC-0 ruling (evt_x2k09xh07ty3) and CV-blocker ruling (evt_6k8q0n3ardx5k), scope routes: non-blocking Runtime follow-up. Steward-filed per COORDINATION section 2."
---

# The executable contract carries the §48 annotations lane

## Objective

The §48 profile-1 accepted annotation row from the envelope WP's seed runs
and passes, and every existing `contract_hash` is unchanged. A profile-1 contract with an
`available` native status rejects at the native-artifact binding.

## Settled inputs (re-check anchors on the landed base)

- `crates/ken-runtime/src/executable_artifact_contract.rs`: the contract is
  built and validated in process. `canonical_contract_bytes` is a hash
  preimage only; no decoder exists. `validate_closed_schema` rejects every
  non-empty `unknown_semantic_fields` entry.
- The lane's shape is §46's: `annotations: BTreeMap<String, Vec<u8>>`
  (`checked_core.rs:200`). Namespaced string keys, byte values, optional.
- Rules from §48 as landed by the envelope WP: no verdict branches on an
  annotation; unknown keys are ignored; a present lane participates in
  `contract_hash`; an absent lane contributes no bytes (exact encoding: §48
  §7). Profile 1 admits no `available` native status (§48 §5.4).
- The validator accepts a coherent `available` status today (its match arm
  near `:565`); the only producer, `native_status_from_report` (~`:864`),
  never emits one. Tests below `#[cfg(test)]` build `available` statuses to
  exercise coherence checks.

## Acceptance

- **AC-1.** The seed's §48 accepted row runs: a contract plus one unknown
  namespaced annotation validates, its verdicts equal the same contract's
  without it, and its `contract_hash` differs. The rejected row (an unknown
  field outside the lane) still rejects at the closed-schema stage.
- **AC-1b.** An `available` native status with coherent `produced_from`
  bindings rejects at the native-artifact binding. The tests that build
  `available` to exercise coherence checks are reworked so each check is
  still reached; AC-0 (implementer, with the leader) names them first.
- **AC-2.** An unchanged-hash row: the `contract_hash` of a contract with no
  annotations equals its value on base, for every fixture that builds on
  base. A mutation that lets a verdict read an annotation turns AC-1 red;
  restore it byte-identically.
- **AC-3.** Touched package targets pass by name, and Full CI is green on
  the exact candidate.

## Stop conditions

- Any base `contract_hash` changes.
- The landed §48 text differs from the rules above. Report the line.
