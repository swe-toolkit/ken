# ExecutableArtifactContract profiles

> Status: **DRAFT** (NC19). Profile 1 is `ExecutableArtifactContract v0`.
> Normative for the first native executable-artifact contract above
> `CheckedCorePackage v0` and `RuntimeProgram`. It defines identity binding,
> evidence lanes, unavailable
> native claims, compatibility, and loud rejection rules for closed Ken-only
> executable attempts. It does not define object emission, linker behavior,
> ABI, interop, cross-package native linking, kernel rules, trusted
> primitives, runtime IR semantics, or compiler verification.

## 1. Boundary

`ExecutableArtifactContract v0` is the report-shaped identity envelope for a
closed Ken-only executable attempt whose meaning is already represented by a
checked-core package and a runtime program:

```mermaid
flowchart LR
    package["CheckedCorePackage v0"] --> runtime["RuntimeProgram"]
    runtime --> report["runtime IR report"]
    report --> contract["ExecutableArtifactContract v0"]
    contract --> native["native executable artifact facts"]
```

The semantic authorities are exactly:

- `CheckedCorePackage v0`, for post-elaboration checked-core meaning; and
- `RuntimeProgram`, for the backend-neutral operational artifact below checked
  core.

The executable-artifact contract is not a third semantic authority. It records
which native bytes, backend facts, toolchain facts, and report hashes belong to
that exact checked-core/runtime-IR pair, or records why the native lane is
unavailable or unsupported. Native bytes, object files, report prose, backend
metadata, toolchain metadata, and provenance data must not change checked-core
or runtime-IR meaning and must not serve as Ken proof evidence.

Raw source bytes are never semantic input to this contract. Source identity may
appear only through the already-bound package/runtime/provenance artifacts. A
consumer that needs raw source to decide executable meaning violates this
chapter.

## 2. Relation to Existing Specs

This chapter composes existing boundaries rather than widening them:

- `46-checked-core-package.md` defines package kind, version,
  `core_semantic_hash`, package `artifact_hash`, metadata coverage,
  unsupported entries, and the no raw-source fallback rule. NC19 imports those
  identities; it does not reinterpret them.
- `47-erasure-runtime-ir.md` defines proof erasure, runtime IR, runtime
  metadata survival, loud unsupported-erasure rejection, and the observation
  relation to the reference interpreter. NC19 binds to the exact
  `RuntimeProgram` artifact and reports over it.
- `45-native-backend.md` defines the native backend posture: the backend is an
  outer-ring tested execution path, not a type-soundness TCB item. NC19 may
  record backend/toolchain facts but must not promote them to proof.
- `../60-security/63-supply-chain.md` separates artifact identity and
  provenance/build-origin attestations from proof re-checking. NC19 may point
  at such attestations but does not make them semantic authority.
- `../60-security/64-trust-model.md` fixes the TCB and honest limits. NC19
  adds no kernel, primitive, or postulate trust.
- `../70-behavioral/71-assumption-boundary.md` fixes no-promotion and
  status-lane discipline. NC19 preserves that discipline for native reports:
  unavailable, unsupported, tested, validated, delegated, and proved lanes stay
  distinct.

## 3. NC19 Opening Gate

NC19 is open only because the NC18 closeout recorded that the starter Ken-only
executable subset is clear for native-codegen work. The required general gate
is:

- the selected target is closed and Ken-only;
- the exact runtime artifact has a `RuntimeIrProgramReport`;
- the report's artifact identity matches the runtime artifact identity;
- the selected target is in `supported_runtime_targets`;
- the report's `native_phase_gate` is
  `ReadyForStarterKenOnlyExecutableSubset`; and
- effects, foreign boundaries, malformed authority lanes, unsupported runtime
  expressions, and comparison-unavailable targets remain outside the starter
  native-executable set.

For the NC19 work package, the opening record is the landed NC18 base
`origin/main @ 23b078e62741463d37b4eac070a8ee6b82ec94ed`. That record is a
program-phase precondition, not a new semantic input. A later contract instance
must still bind to its own exact checked-core, runtime, report, native, and
toolchain artifacts.

## 4. Contract Kind, Version, and Profile Selection

The identity and evidence rules of this chapter are distinct from the wire
profile. A profile fixes its canonical bytes and fingerprint types. Profile 1
uses the existing `(contract_kind, version)` pair; the number 1 is a profile
label, not a new wire value. Its required header is:

- `contract_kind` is the semantic value `KenExecutableArtifactContract`.
- `version` is the integer `0`.
- `producer` identifies the tool that produced the contract.
- `spec_ref` identifies this contract specification.
- `target` identifies the selected closed target by stable package-bound
  symbol or selected dependency-closure identity. This is not ordinary
  function-value identity (`41 §2.1`).
- `contract_hash` fingerprints the canonical envelope (§7).

Apply the three-way rule before executable-artifact use:

1. Reject a missing or unsupported `contract_kind` or major `version`,
   including an unknown pair, rather than falling back to a known profile.
2. Reject an unknown field outside `annotations`. It is a semantic field
   for admission purposes; a consumer does not guess its meaning or honor
   a producer flag claiming that it is ignorable. Missing required fields,
   malformed values, and unknown evidence statuses also reject.
3. For a known profile, `annotations` is an optional map from namespaced
   strings to byte strings, as in `46 §8`. Ignore unknown keys for all
   verdicts. A missing map means no annotations. No key, known or unknown,
   can decide semantic identity, authority, evidence status, availability,
   support, or acceptance. Adding a key to an otherwise valid envelope with
   recomputed artifact identity leaves those verdicts unchanged. A field
   that would affect a verdict must be semantic and requires a major bump.

There is no downgrade, inferred translation, best-effort consume mode, or
source reconstruction fallback.

**GAP on `9bae6ec6a`.** The v0 producer emits no annotations, and the
in-process validator has no slot for them and no byte reader. It can reject
an unknown semantic field, but cannot exercise the accepted annotation rule.
The Runtime annotations-lane follow-up does not block this profile or its
native-library companion.

Every required field must be present. When a fact is unavailable in NC19, the
field carries an explicit `unavailable` marker with a reason and evidence lane.
Omission is invalid and is not equivalent to unavailable.

## 5. Required Identity Bindings

An executable-artifact contract cannot describe native executable facts unless
it binds all semantic authorities first. The producer records separate bindings
and the consumer checks each in its own scope:

| Binding | Source and scope | What the consuming check protects |
|---|---|---|
| Checked core | Emitted package; stable meaning, exact package provenance, and dependency closure | Refuses a mismatch in the carried package or dependency identities |
| Runtime | Erasure result and selected target; profile-1 package provenance, not an independent digest | Refuses a binding to another package or target; has the same-package gap in §5.2 |
| Report | Runtime analysis of the bound program and target | Refuses a stale report, mismatched target verdict, or a blocked phase gate presented as ready |
| Native | Explicit unavailable or unsupported status in profile 1; `available` is reserved for a later profile that types its digest (§5.4) | Refuses an `available` claim in profile 1; in any profile, refuses native evidence outside the matching checked-core, runtime, and report bindings |
| Toolchain and provenance | Exact-run facts from their respective producers or explicit unavailable markers | Requires an evidence source or explicit marker; grants no proof authority |
| Full envelope | Contract producer; canonical composition of the bindings and statuses | Detects stale or inconsistent envelope data; does not replace any individual check |

### 5.1 Checked-Core Binding

The checked-core binding records:

- `package_kind = CheckedCorePackage`;
- checked-core package version, currently `0`;
- checked-core `package_identity`;
- checked-core `core_semantic_hash`;
- checked-core package `artifact_hash`; and
- dependency semantic hashes, either embedded or referenced by exact digest.

These values originate in the checked-core package. The v0 contract validator
checks the carried values against the supplied `RuntimeProgram`, not an
independently loaded package. Recheck the package, dependency bindings, and
applicable provenance at their own consume boundaries (`46`, `63`);
validation of this contract does not discharge those checks. The executable
contract does not recover checked-core meaning from native bytes, reports,
source paths, or toolchain facts.

### 5.2 Runtime Binding

Profile 1 binds the `RuntimeProgram` by its package identity,
`core_semantic_hash`, `artifact_hash`, and selected target. The binding also
records the evidence source. The first three fields must equal the
checked-core binding; the selected target must match the contract target.
A mismatch rejects before native-artifact use.

`runtime.artifact_hash` is the `CheckedCorePackage` artifact fingerprint
carried into `RuntimeProgram` by erasure. It is provenance, not a hash
computed over the operational artifact and not a native artifact hash.
Retain both `checked_core.artifact_hash` and `runtime.artifact_hash` as
separate slots and require equality. In v0 the validator checks both
against the same supplied program value. The slots have one source and
are not independent corroboration; removing one would change the envelope
shape and the `contract_hash` preimage.

**GAP.** Different erasure implementations can produce two `RuntimeProgram`s
from the same package for the same target with identical runtime bindings.
Profile 1 cannot distinguish them by that binding. A toolchain fact is
separate evidence, not runtime identity, and can be explicitly unavailable.
An independently hashed runtime identity is deferred to the `SPEC-ALIGN-B1`
remainder and requires a major bump (§8).

### 5.3 Report Binding

The report binding records the exact runtime-IR report used to open the native
lane:

- report kind, currently `RuntimeIrProgramReport`;
- report hash or equivalent exact identity;
- report artifact identity;
- selected target verdict;
- `native_phase_gate`; and
- evidence source for the report.

The report artifact identity must match the runtime binding. A stale report
hash, stale artifact identity, blocked native phase gate, or selected target
absent from `supported_runtime_targets` rejects any claim that a starter native
executable is available.

### 5.4 Native Artifact Binding

The native-artifact binding is required even when no native bytes exist. It has
exactly one status:

- `available`, with native artifact kind, native artifact hash, backend name,
  platform target, evidence source, and the checked-core/runtime/report
  identities it was produced from;
- `unavailable`, with a stable lane and reason; or
- `unsupported`, with a stable lane, target symbol, construct, and reason.

An `available` native artifact binding must not exist without exact matching
checked-core, runtime, and report bindings. A native artifact hash by itself is
not enough to identify an executable Ken artifact. An `unavailable` or
`unsupported` marker is part of the contract hash.

Profile 1 does not admit `available`. It fixes no algorithm or byte domain
for the native artifact hash, so an `available` status would carry a digest
that no profile-1 consumer can type, recompute or compare. A profile-1
producer emits only `unavailable` or `unsupported`, and a profile-1 consumer
rejects an `available` status at the native-artifact binding before any use.
A later profile may admit `available` only by typing this slot with an
algorithm and the exact-bytes domain of the artifact named by `kind`. That
changes a fingerprint type and requires a major bump (§8).

**GAP on `9bae6ec6a`.** The v0 producer never emits `available`: its only
native-status constructor returns `unsupported` or `unavailable`. The
in-process validator still accepts a coherent `available` status. It checks
the evidence lane, the required text, a present hash, `produced_from`
against the checked-core, runtime and report bindings, a ready phase gate,
and a supported target, but never the digest. No production path constructs
that status, so the gap has no as-built consumer.

### 5.5 Toolchain and Backend Facts

The toolchain binding records exact-run facts or explicit unavailable markers
for:

- Ken runtime/compiler component identity;
- native backend identity;
- backend verifier identity, when applicable;
- host platform target, when known;
- object emission lane;
- linker or finalizer lane; and
- provenance or build attestation identity, when present.

Every available toolchain fact names its evidence source. A missing toolchain
fact is invalid unless the field carries an explicit unavailable marker. A
toolchain fact is evidence about how the executable artifact was produced or
observed; it is never semantic authority and never Ken proof evidence.

## 6. Evidence Lanes

Each claim in the contract declares its evidence lane. NC19 recognizes:

- `semantic-authority`, reserved only for the checked-core package and runtime
  program bindings;
- `tested`, for exact-run native/backend/runtime observations;
- `validated`, for a named validator over an exact artifact, when such a
  validator exists;
- `unavailable`, for claims this phase cannot evidence; and
- `unsupported`, for targets or constructs that must fail before native
  execution.

The lane is normative. A consumer must not reinterpret an unavailable claim as
tested, an unsupported target as comparison-unavailable, a tested native run as
proved semantics, or a report gate as proof of compiler correctness. Native
bytes, tests, Ward results, and monitors cannot promote a claim to `proved`
(`71`).

The required unavailable lanes for NC19 are:

- object emission;
- linker or finalizer behavior;
- library ABI;
- C ABI;
- Rust interop;
- cross-package native linking;
- stable foreign ABI;
- host-effect or FFI execution; and
- whole-compiler proof.

If a future work package supplies exact evidence for any of these lanes, it
does so by a versioned extension, bump, or explicit translation. NC19 v0 cannot
make the lane available by prose.

## 7. Profile 1 Fingerprint Types and Hash Boundary

Profile 1 fixes the algorithm and domain by kind, major version, and slot.
Its computed fingerprints use unsigned 64-bit FNV-1a with offset basis
`0xcbf29ce484222325` and prime `0x100000001b3`. There is no per-value
algorithm identifier or dispatch.

| Slot | Algorithm | Canonical preimage domain | Boundary |
|---|---|---|---|
| `contract_hash` | FNV-1a 64 | `contract_kind = KenExecutableArtifactContract`, followed by the version and canonical contract fields | Executable contract to packaging and evidence consumers |
| `report.report_hash` and its references | FNV-1a 64 | `kind = RuntimeIrProgramReport`, followed by the canonical report fields | Runtime analysis report to executable contract and downstream evidence consumers |
| Checked-core and runtime `core_semantic_hash` references | FNV-1a 64 | Imported `CheckedCorePackage` semantic domain (`46 §3.1`) | Package meaning to runtime, report, and native evidence bindings |
| Checked-core and runtime `artifact_hash` references | FNV-1a 64 | Imported `CheckedCorePackageEnvelope` domain (`46 §3.1`) | Exact package provenance through erasure to report and native evidence bindings |

`dependency_semantic_hashes` values remain opaque strings and compare
exactly, including in this contract. A textual prefix is not an algorithm
identifier. Profile 1 types no native-artifact hash because it admits no
`available` status (§5.4). A later profile that admits one must give that
slot its own row in this table. The slot is never computed by this envelope
and never substitutes for its package, runtime, or report bindings.
Toolchain and attestation identities retain their respective evidence
scopes; this profile adds no signature or attestation format.

Profile 1 preserves the existing canonical field encodings for the contract
and the runtime report. For scalar fields these use a field name, a decimal
UTF-8 byte count, and the value; collections use canonical order and an
explicit count. These bytes are preimages, not a v0 decode interface.
`contract_hash` excludes itself and includes:

- contract kind and version;
- target identity;
- checked-core binding;
- runtime binding;
- report binding;
- native-artifact binding, including unavailable or unsupported markers;
- toolchain/backend facts or explicit unavailable markers;
- evidence lanes and evidence sources;
- required NC19 unavailable lanes; and
- compatibility/version metadata; and
- the `annotations` map when present (§4).

`contract_hash` imports checked-core and runtime fingerprints as fields; it
does not derive them from native bytes. Changing field order alone must not
change the preimage when the canonical value set is identical. A change to
a required value, evidence lane, unavailable marker, unsupported reason,
target identity, artifact fingerprint, or compatibility rule changes the
preimage. A present `annotations` map is the final section of the preimage,
after the `unknown_semantic_fields` collection (which every valid profile-1
contract encodes as empty). It is encoded as the collection
`annotations=[<n>:` , then one `entry={key=<k>:<key>;value=<v>:<value>;};`
per entry in ascending byte-wise order of the UTF-8 key, then `];`. Here
`<n>` is the decimal entry count, `<k>` and `<v>` are decimal byte counts,
and `<value>` is the raw byte string. An absent map contributes no bytes,
not even a tag or count.
Thus v0 emission keeps exactly its original preimage and fingerprint.
An added annotation changes artifact identity for the conformance pair,
not semantic meaning or status.

These fingerprints detect accidental mismatches and stale evidence between
cooperating producers. They are not authentication against an adversarial
producer; no verdict may rely on collision resistance.

Native artifact hashes, object hashes, toolchain versions, provenance
attestations, and report hashes are implementation/evidence identities. They
may participate in `contract_hash`, but they do not participate in
`core_semantic_hash` and cannot change runtime-IR meaning.

## 8. Compatibility

The compatibility rule is: preserve, bump, or translate explicitly.

**Preserve v0** only when every v0 consumer assigns the same identity/report
meaning, the same authority boundary, and the same
available/unavailable/unsupported verdicts to the same contract payload.

**Bump** the major version or use a new kind when a fingerprint type or
required value set changes, a required field is added or removed, an unknown
or optional field becomes meaningful, hash participation changes beyond an
allowed optional extension, missing versus
unavailable semantics change, authority boundaries change, or any consumer
would need source text, native bytes, or report prose to recover semantic
meaning.

**Translate explicitly** only through a named translator. The translator names
source and target versions, maps every required field, recomputes
`contract_hash`, preserves checked-core/runtime identities, conservatively
preserves or widens unavailable and unsupported lanes, and fails loudly if any
field cannot be mapped. A translator may drop annotations, but recomputes
`contract_hash` for the new contract identity. Translation is never implicit
at a consume boundary. A consumer of profile N rejects an older profile M
unless a named M-to-N translator is explicitly selected. A digest with the
same numeric value under another algorithm does not match: that algorithm
requires a different profile, which must be validated before comparison.
Archives can retain the original profile and verifier; do not reinterpret
old fingerprints as new ones.

## 9. Unsupported and Unavailable Semantics

There are three separate failure classes:

1. **Invalid contract data.** Unsupported kind/version, malformed required
   fields, missing required fields, unknown semantic fields, hash mismatch,
   stale checked-core/runtime/report/native identity, or inconsistent
   authority bindings reject the contract before executable-artifact use.
2. **Unavailable evidence.** A valid contract may record that NC19 lacks
   evidence for object, linker, ABI, interop, host-effect, FFI, or
   whole-compiler-proof claims. The marker is explicit, hashed, and cannot be
   promoted by consumer intent.
3. **Unsupported native target or construct.** A valid contract may record that
   a target or construct is outside the starter native executable subset. A
   consumer must reject before native execution and report the stable lane and
   reason.

Unavailable means "not evidenced by this phase." Unsupported means "must not
continue for this target or construct." The two states are not interchangeable.

## 10. Examples

### 10.1 Pure Supported Target

A closed pure target `main : Int` has:

- a checked-core package binding with `core_semantic_hash = Hc` and
  `artifact_hash = Ha`;
- a runtime binding with the same package identity, `core_semantic_hash =
  Hc`, and package artifact fingerprint `Ha` as the checked-core binding;
- a runtime-IR report whose carried artifact tuple matches that binding,
  whose selected target is in `supported_runtime_targets`, and whose native
  phase gate is ready;
- a native-artifact binding that is explicitly `unavailable` (profile 1
  admits no `available` status; a later profile with a typed native digest
  may admit one); and
- explicit unavailable lanes for object/linker/library/interop claims.

The contract may report tested native facts when exact-run evidence exists.
Those facts do not prove the checked-core term correct; the package/runtime
bindings remain the semantic authorities.

### 10.2 Stale Runtime Provenance

If the checked-core binding names `core_semantic_hash = Hc` but the runtime
binding names a runtime artifact produced from another package or another
`core_semantic_hash`, the contract is invalid. A matching native hash cannot
repair the mismatch.

### 10.3 Effect or Foreign Target

A target whose runtime report places effect or foreign-boundary facts outside
the starter set must not be described as starter-native-ready. The contract
records the target under an explicit unavailable or unsupported lane, depending
on the report verdict, and rejects before native execution.

### 10.4 Library or Interop Request

A request to describe a library artifact, C ABI, Rust interop surface, stable
foreign ABI, or cross-package native link as available is invalid for v0. NC19
can only record those lanes as unavailable.

## 11. Non-Goals

NC19 does not specify object emission, linker behavior, executable packaging
layout, library ABI, C ABI, Rust interop, cross-package native linking, stable
foreign ABI, host-effect execution, FFI execution, new kernel rules, trusted
primitive changes, runtime-IR semantics, backend lowering semantics, native
optimization correctness, translation validation, or whole-compiler proof.

NC19 also does not promise that every `RuntimeProgram` is native-executable. A
runtime program may be valid and still fail the executable-artifact contract
because its selected target is unsupported, comparison-unavailable, outside the
starter Ken-only subset, or missing exact evidence. Loud refusal is required.

## 12. Conformance Hooks

The conformance corpus for this chapter should mutate one dimension at a time:

- valid v0 with matching checked-core, runtime, report, and explicit native
  unavailable lanes accepts;
- valid v0 with matching checked-core, runtime, report, and exact native
  artifact identity accepts when native evidence exists;
- missing `contract_kind`, missing `version`, or unsupported `version` rejects;
- missing checked-core binding, runtime binding, report binding, or
  native-artifact binding rejects;
- checked-core/runtime package identity mismatch rejects;
- checked-core/runtime `core_semantic_hash` mismatch rejects;
- a runtime artifact fingerprint that differs from the checked-core
  provenance value rejects;
- stale report identity or report artifact identity mismatch rejects;
- an `available` native-artifact status rejects under profile 1, even with
  coherent `produced_from` bindings;
- blocked `native_phase_gate` rejects any `available` native-artifact claim;
- selected target absent from `supported_runtime_targets` rejects any starter
  executable claim;
- missing native artifact hash rejects when native artifact status is
  `available`;
- missing explicit unavailable marker rejects when native artifact status is not
  `available`;
- extension pair: an unknown namespaced key inside `annotations` accepts
  with refreshed `contract_hash` and unchanged semantic and evidence
  verdicts; an unknown obligation or trust field outside that lane rejects
  at the closed-schema check, even if the envelope fingerprint is refreshed.
  Rejecting both or accepting both fails the pair. The accepted half is a
  GAP on the v0 executable surface (§4); the rejected half is reachable
  through the in-process unknown-semantic-field map. Reachability is not
  an execution result;
- native artifact/toolchain/report facts without exact checked-core and runtime
  binding reject;
- object, linker, library ABI, C ABI, Rust interop, stable foreign ABI,
  cross-package native linking, host-effect execution, FFI execution, and
  whole-compiler proof marked `available` reject in v0;
- effect/foreign/capability/runtime-check targets cannot enter the starter
  supported native set;
- unsupported lowerability, reachable unsupported metadata, stale
  effect/foreign authority, or a transparent `RuntimeExpr::Effect` body cannot
  be reported as supported/native-ready; and
- wording or metadata that promotes tested native execution to Ken proof or
  semantic authority rejects.
