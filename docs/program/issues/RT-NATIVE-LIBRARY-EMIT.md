---
id: RT-NATIVE-LIBRARY-EMIT
title: "Native preparation refuses every non-Executable target, so a Library target emits nothing. Emit the spec 49 v0 static library: a Linux archive whose only Global symbols are the derived adapters for its admitted exports, plus a KenNativeLibraryCompanion v0 that binds it"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [SPEC-NATIVE-LIBRARY-CONTRACT]
blocks: [RT-NATIVE-LIBRARY-SAVED-EXPORTS, LANG-NATIVE-LIBRARY-CHECKED-IMPORT, SPEC-LIBRARY-IMPORT-ONE-PIN, RT-NATIVE-LIBRARY-FUNCTION-ARGUMENT-IN-A-RECURSION]
github: null
origin: "Native libraries Stage 2, producer half (operator 2026-12-05, approving the post-Linux-ABI roadmap: \"yes to all three\"). Stage 1 landed ddee00d42. Sequenced after the Linux ABI exit WPs: release to the first free ring that owns object emission. Steward-filed per COORDINATION section 2."
---

# Emit the v0 static library

## Objective

`ken native-build --library EXPORT... SOURCE OUT` writes an archive and companion
that satisfy spec 49 §§2-5, and a test harness that links the archive alone gets
`f`'s checked results through the adapter. The design is ruled in
`evt_3xg2pv80h3284`: the companion holds the provider's identities, not the
provider package.

## Settled inputs (main `ddee00d42`; re-check at release)

- **The contract.** `spec/40-runtime/49-library-artifact-contract.md`:
  companion fields and digests §2, the native name §3, the admitted shape
  and carrier layout §4, the archive boundary §5. Architect rulings
  `evt_77rw4phyd9w1` (linkage boundary) and `evt_f9d1xj3awtpf` (companion
  kind, SHA-256 slots, name preimage, carrier layout).
- **The refusal.** `prepare_native_target_sources`
  (`crates/ken-elaborator/src/compiler_driver.rs:2353`) refuses a closure
  whose kind is not `Executable`.
- **The provider binding.** `CheckedCorePackage` and its identity
  accessors are in `crates/ken-elaborator/src/checked_core.rs`.
- **The seed.** `conformance/runtime/seed-native-library-contract.md`
  (the consumer rows are the successor's).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The library build path in the driver and object emission: one Global
adapter per admitted export, its checked target and helpers Local, the
archive, and the companion. No consumer, no link of a library into an
executable, no spec change.

## Acceptance

- **AC-0 (D0, Architect).** Name where the adapter is lowered and how the
  archive is written, and record the concrete import set the first
  emitted object needs (§5 leaves it to Stage 2). State whether the
  existing executable emitter can be reused without changing any
  executable's artifact.
- **AC-1.** Library L (`f : Int → Int`, `f(x) = x + 1`) builds. Its
  archive defines exactly one Global, the §3-derived name, and no `main`,
  `ken_nc23_entrypoint`, initializer, mutable global or runtime-support
  member; its undefined symbols are within the recorded import set. The
  companion's `companion_hash` and `native_archive_digest` recompute from
  the bytes. A harness that links the archive with runtime support and
  calls the adapter gets `42` for `41` and `9223372036854775809` for
  `9223372036854775808`.
- **AC-2.** A Library export of shape `List Int → Int` is refused at the
  producer as unsupported. A mutation that makes the adapter return
  `x + 2`, or exports the checked target Global, turns AC-1 red; restore
  it byte-identically. Executable artifacts that build on base are
  unchanged. Touched package targets pass by name and Full CI is green on
  the exact candidate.

## Stop conditions

- The adapter needs a change to `NativeIntV1`, the services layout or the
  trap encoding.
- The archive cannot meet §5 without a runtime-support member or global.
