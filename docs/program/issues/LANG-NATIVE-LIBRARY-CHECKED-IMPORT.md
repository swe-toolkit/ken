---
id: LANG-NATIVE-LIBRARY-CHECKED-IMPORT
title: "No consumer can import a separately compiled Ken library. Build an executable against a v0 library archive and companion with the provider's source absent: run the spec 49 section 6 checks in order, refuse before linking on any failure, and link the exact checked archive"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LIBRARY-EMIT, KERNEL-RECHECK-SAVED-EXPORT, SPEC-SAVED-EXPORT-FORMAT]
blocks: []
github: null
origin: "Native libraries Stage 2, consumer half (operator 2026-12-05, approving the post-Linux-ABI roadmap: \"yes to all three\"). Stage 1 landed ddee00d42. Sequenced after RT-NATIVE-LIBRARY-EMIT lands and after the Linux ABI exit WPs. Steward-filed per COORDINATION section 2."
---

# Import and link one checked library

## Objective

Consumer C, built from L's archive and companion alone, passes every row
of `conformance/runtime/seed-native-library-contract.md`.

## Settled inputs (re-check at release, on a base carrying the emitter)

- **The contract.** `spec/40-runtime/49-library-artifact-contract.md` §6
  (the seven checks, in order, before link) and §7 (AC-1 to AC-3).
- **The provider.** RT-NATIVE-LIBRARY-EMIT's archive and companion for L.
- **The re-check.** `ConsumedCheckedCorePackage`
  (`crates/ken-elaborator/src/checked_core.rs`) exists. §49 §1 says no
  kernel re-check from serialized package bytes was available at Stage 1.
- **The seed.** One AC-1 row, four AC-2 refusals, the AC-3 trust lanes.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The build request's provider pin, the §6 checks, the consumer's undefined
reference to the derived name, the multi-object link, and the trust
report. No change to the emitter, the companion format or the spec.

## Acceptance

- **AC-0 (D0, Architect).** Rule how step 3 re-checks each imported
  export's closure from the supplied package, and where the pin enters the
  build request. If step 3 needs a kernel or package-format change, say
  so: that is a separate node, not this one. Two points more (Architect,
  `evt_3xg2pv80h3284`): how the provider's checked closure travels, since the
  emitter's companion holds only its identities and spec 49 §2 lists the package
  itself; and the eight names a library may import, which then stand in §5.
- **AC-1.** The seed's separate-object row: both builds return `42` and
  `9223372036854775809`; C's object references the derived name and has
  no lowered unit for `f`; the `x + 2` link-harness control returns `43`
  and `9223372036854775810`.
- **AC-2.** The four refusals each report their own step before the
  linker runs. A mutation that skips the archive digest check lets the
  one-byte row link; restore it byte-identically. The trust report has
  exactly the three AC-3 lanes. Touched package targets pass by name and
  Full CI is green on the exact candidate.

## Stop conditions

- Step 3 needs kernel or checked-package format work (AC-0 names it).
- Linking needs a second runtime or a change to the emitter's archive.
