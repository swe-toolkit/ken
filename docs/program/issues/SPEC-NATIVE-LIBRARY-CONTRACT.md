---
id: SPEC-NATIVE-LIBRARY-CONTRACT
title: "A Library manifest target exists but native preparation refuses it, and ExecutableArtifactContract v0 marks library and cross-package native link lanes unavailable. Specify the Ken-to-Ken static library: a native archive plus a bound semantic companion, and a consumer's checked import that refuses before linking when the two do not bind"
status: merged
owner: spec
size: L
tier: T1
gate: architect
depends_on: [SPEC-ENVELOPE-VERSIONED-PROFILES]
blocks: []
github: null
origin: "Operator 2026-12-05, approving the post-Linux-ABI roadmap: \"yes to all three, frame stage 1 now\" (native libraries are the post-exit objective; this contract is framed now; only the NC28-NC36 checks the first library import needs). Briefing cut 1: docs/POST-LINUX-ABI-STEWARD-BRIEFING.md on review/post-linux-abi-briefing (aabbd2c57). Steward-filed per COORDINATION section 2."
---

# The Ken-to-Ken static library contract

## Objective

`/spec` defines what a Linux static library build emits and what a later
compilation checks before linking it, precisely enough that Stage 2 (one
separately compiled library, imported and linked) is an implementation of
this chapter with a conformance seed already written.

## Settled inputs (main `99b5501c1`)

- **The plan.** `docs/program/08-compiler-continuation.md` §6: the native
  object is not the semantic authority; a companion carries package
  identity, stable symbols, exported closures, dependency semantic hashes,
  obligations, assumptions, `trusted_base_delta` and native artifact
  hashes; an import that cannot validate the companion fails before
  linking.
- **The consume flow.** `spec/60-security/63-supply-chain.md` §2 (the
  `.keni` compiled interface) and §3 (consume = re-check).
- **The envelopes.** 46 and 48 as restated by
  SPEC-ENVELOPE-VERSIONED-PROFILES (landed `82739fc79`). 48 §10.4 and §11
  make library and cross-package link lanes unavailable in v0; annotations
  are verdict-inert, so admission-bearing bindings need their own kind.
- **The code.** `CompilerTargetKind::Library` exists
  (`compiler_driver.rs:124`); `prepare_native_target_sources` refuses any
  non-`Executable` closure (`:2368`). No `.keni` producer or consumer
  exists in `crates/`.
- **Operator scope.** Static, Linux, Ken-to-Ken first. Shared libraries,
  the C ABI, Rust wrappers, FFI, package discovery and lockfiles,
  cross-compilation are later stages.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

A new `spec/40-runtime/49-library-artifact-contract.md` defining the
distinct `KenNativeLibraryCompanion` v0 kind (Architect `evt_f9d1xj3awtpf`:
required fields, three SHA-256 slots, canonical name preimage, carrier
layout v0), a consumer cross-reference in 63 §2, a SPEC-PROGRESS row and a
CV seed. No edit to 46 or 48: §49 may say by cross-reference that 48's
native slot stays `unavailable` or `unsupported` in profile 1, and does not
type it. No crates change.

## Acceptance

- **AC-0 (Architect, before authoring; may run while the envelope WP is
  authored).** Rule the emission and linkage boundary: how an export's
  stable symbol binds to its emitted native symbol; the first admitted
  callable shapes (start from a public, pure, first-order function over
  scalars) and that every value they need crosses the seam; runtime-state
  ownership when two separately emitted objects link into one executable;
  and which NC28-NC36 checks (08 §5) the first import requires, each tied
  to a refusal or an evidence lane. Nothing outside that list is a
  prerequisite.
- **AC-1, the positive case.** The chapter's worked example: library L
  exports `f`; consumer C is built from L's archive and companion with L's
  source absent, and on two inputs gives the results a single-graph build
  gives. It is a CV seed row Stage 2 must pass.
- **AC-2, refusals before link.** Seed rows, each mapped to one failure
  class: a companion from another build of the same export; an archive
  whose native hash does not match its companion; a stale dependency
  semantic hash; an export shape outside the admitted set (unsupported).
  An implementation that links whenever the symbol resolves fails all four.
- **AC-3, trust lanes.** The consumer's trust report separates checked
  package facts, tested native behavior, and unavailable translation
  validation. Native bytes never become proof evidence.

## Stop conditions

- The binding needs new semantic content in CheckedCorePackage rather
  than a profile field. Hand back.
- An admitted callable shape needs a runtime representation change.

Checks: 4 fired: wrote the enabler on 99b5501c1: the Library kind exists
(compiler_driver.rs:124), native preparation refuses it (:2368), and
`keni` has 0 hits in crates/. 3 fired: the envelope consumers are listed
in SPEC-ENVELOPE-VERSIONED-PROFILES.
