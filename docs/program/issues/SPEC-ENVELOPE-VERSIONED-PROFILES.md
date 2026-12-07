---
id: SPEC-ENVELOPE-VERSIONED-PROFILES
title: "CheckedCorePackage v0 and ExecutableArtifactContract v0 fuse each durable identity with one hash and reject every unknown field as a major-version break. Restate both envelopes as versioned profiles under SPEC-ALIGN-B1's three method commitments, so the native library companion can bind to them without a version fork per additive field"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [SPEC-NATIVE-LIBRARY-CONTRACT]
github: null
origin: "Operator 2026-12-05, approving the post-Linux-ABI roadmap (native libraries next; the library contract framed now; SPEC-ALIGN-B1's envelope family pulled ahead of the campaign exit; only the validation checks the first library needs): \"yes to all three, frame stage 1 now\". Carved from SPEC-ALIGN-B1 (the checked package + executable envelopes row). Briefing: docs/POST-LINUX-ABI-STEWARD-BRIEFING.md on review/post-linux-abi-briefing (aabbd2c57). Steward-filed per COORDINATION section 2."
---

# Versioned profiles for the checked-package and executable envelopes

## Objective

`spec/40-runtime/46-checked-core-package.md` and
`48-executable-artifact-contract.md` each define a versioned profile:
a major version or type identifier, canonical bytes within a version,
typed algorithm identifiers on every durable hash, and the three-way
unknown-field rule. Today's v0 emission is the first profile.

## Settled inputs (main `99b5501c1`)

- **The method.** `docs/program/issues/SPEC-ALIGN-B1.md`: the per-edge
  threat audit, the version and algorithm agility audit, the three-way
  protocol-evolution rule, "What the versioned profiles must carry", and
  its DO NOT RELAX list. Its reporting contract applies to each
  relaxation landed here.
- **The current rules.** 46 §3 (header, `core_semantic_hash`,
  `artifact_hash`), §7 (preserve, bump, translate), §8 (invalid data,
  unsupported entries, the non-semantic `annotations` lane). 48 §4
  (closed schema: an unknown semantic field rejects), §5 (bindings),
  §7 (hash boundary), §8 and §9.
- **The consumers.** `crates/ken-elaborator/src/checked_core.rs` and, in
  `crates/ken-runtime/src/`, `executable_artifact_contract.rs`,
  `executable_entrypoint_packaging.rs`, `native_execution_differential.rs`,
  `object_linker_packaging.rs` and `platform_runtime_support.rs`.
  `conformance/` has no envelope seed.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

46 and 48, plus a conformance seed for the pairs below. The other B1
families (Ward schemas, supply-chain products, the FFI buffer profile,
durable value encoding) stay in SPEC-ALIGN-B1. No crates change: the
emission on `99b5501c1` must conform to the first profile as written.

## Acceptance

- **AC-1, the binding audit.** Every hash or identity binding in 46 §3
  and 48 §5 keeps its role, or is merged only where the B1 audit row shows
  the same authority, signed scope, consumer, lifetime and attack set.
  Each durable hash that crosses a process, package or archival boundary
  names its algorithm and domain. A consumer given the same digest bytes
  under another algorithm identifier rejects; a downgrade to an older
  profile rejects.
- **AC-2, the three-way rule with conformance pairs.** In both chapters:
  an unknown semantic field rejects; unknown optional metadata under a
  known major version is preserved or ignored as the profile states; an
  unknown major version or kind rejects. A CV seed holds one pair per
  relaxation: an accepted additive-metadata envelope, and a rejected
  envelope that adds an unknown obligation or trust field. An
  implementation that ignores every unknown field fails the second.
- **AC-3, no promotion.** The DO NOT RELAX items hold verbatim in effect:
  recheck-on-consume, stable semantic identity, explicit unavailable
  evidence, and no promotion of native bytes, tests or monitors to proof.

## Stop conditions

- A profile cannot be stated without making the `99b5501c1` emission
  non-conformant. Hand back with the code delta; it becomes a Language or
  Runtime WP.
- A merge of two bindings fails the B1 audit row and no smaller relaxation
  exists. Keep both and report it.

Checks: 3 fired: grepped crates/, conformance/, catalog/, examples/ for
`KenExecutableArtifactContract` and `package_kind`; six crate consumers,
no conformance seed. 4 fired: the first profile's writable obligation is
"the bytes emitted on 99b5501c1 validate under profile 1".
