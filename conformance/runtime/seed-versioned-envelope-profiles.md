# Versioned envelope profile evolution

Format: `../README.md`.
Spec: `spec/40-runtime/46-checked-core-package.md` §§3.1, 4, 7, 8,
11; `spec/40-runtime/48-executable-artifact-contract.md` §§4, 7, 8,
12.

Scope: the AC-2 accepted-metadata/rejected-semantic-field pairs for the two
envelopes, plus the Profile-1 §48 refusal of `available` native-artifact
status (AC-1). This seed does not claim coverage of the remaining AC-1 or AC-3
requirements.

## Evidence boundary and provenance

These are conformance expectations, not run results. No test, official
conformance execution, or CI result is claimed.

The §48 accepted case is PREDICTED/SPECIFIED. It has no executable surface on
base `9bae6ec6a679ac0141eb71c67cb04693360bd929`: the v0 contract has neither
an annotations field nor a byte reader. The §48 rejected case is reachable in
process through `unknown_semantic_fields` and `validate_closed_schema`; this
seed does not claim that it was executed.

On §46, the checked-core model has a typed `annotations` map. Its canonical
artifact encoding includes that map, while the semantic fingerprint is over
the semantic inputs. This grounds accepted-case reachability in the typed
lane, not in a claim of execution. The rejected unknown-field case has a GAP
on the base: the typed package model has no generic unknown-field carrier or
serialized-package reader. `validate_semantic_contract` validates
known semantic references. Its
adjacent reachable refusal for a reference to a missing symbol is not an
unknown-field refusal. The specified rejection therefore is not measured by
this surface.

Provenance is first-party: the exact Spec child at
`3bf3aa4b0b5a025accf927ceccc6dd029ea00482`, Architect ruling
`evt_x2k09xh07ty3`, spec-author handoff `evt_7ack2gx06h76e`, and the checked-in
frame `/workspaces/ken/tmp/exit-frames/SPEC-ENVELOPE-VERSIONED-PROFILES.md`.
The added §48 refusal row follows Architect ruling `evt_6k8q0n3ardx5k` and
Spec child `e09c199ad2a7fb56d12bf451a2df6c45a994455f`. No external references,
`local/refs`, or copyleft material were consulted.

For each mutation, refresh the affected profile identity before evaluation.
A stale fingerprint is not the intended rejection for an unknown semantic
field.

## CheckedCorePackage profile 1

### Unknown namespaced annotation is accepted

- promise class: durable invariant.
- spec: `46` §§3.1, 4, 8, 11.
- given: start with a valid profile-1 package. Add the previously unknown key
  `org.example.review-note` with a byte-string value in `annotations`.
  Recompute `artifact_hash` from the changed envelope; leave semantic inputs
  unchanged.
- expect: the package is accepted. `core_semantic_hash` is unchanged and
  `artifact_hash` is recomputed and differs from the original. The
  consumer may preserve the unknown entry or ignore its value; it does not
  change checked meaning,
  authority, obligations, trust, lowerability, or status.
- why: `annotations` is the designated optional-metadata lane. Blanket
  rejection of unknown metadata in this lane violates the profile.
- reachability: the base has the typed `CheckedCoreArtifactInputs.annotations`
  map and includes it in canonical artifact bytes. This is a source-level
  reachability observation, not an execution result.

### Unknown obligation or trust field outside the lane is rejected

- promise class: durable invariant.
- spec: `46` §§4, 8, 11.
- given: start with a valid profile-1 package and add an unknown semantic field
  outside `annotations`, such as `future.trust_requirement`, carrying an
  additional trust requirement. Present internally consistent profile
  fingerprints for the changed envelope wherever the profile defines them.
- expect: reject the package as invalid before semantic use. Do not accept the
  field by treating it as optional metadata.
- why: fields that can affect obligation or trust meaning are semantic, not
  annotations. Blanket ignore accepts the forbidden arm.
- reachability: GAP on base `9bae6ec6a679ac0141eb71c67cb04693360bd929`.
  The typed package and artifact-input structs cannot represent an unknown
  top-level field, and no serialized-package reader exposes one. The rejection
  is specified but not executable through the current surface; refreshing the
  unknown field's fingerprint is likewise not available on this surface.

## ExecutableArtifactContract profile 1

### Unknown namespaced annotation is accepted

- promise class: durable invariant.
- spec: `48` §§4, 7, 8, 12.
- evidence: PREDICTED/SPECIFIED; no executable surface on base
  `9bae6ec6a679ac0141eb71c67cb04693360bd929`.
- given: start with a valid profile-1 contract. Add the previously unknown
  key `org.example.review-note` with a byte-string value in `annotations` and
  recompute `contract_hash` over the changed envelope.
- expect: the contract is accepted with the same semantic, authority, report,
  native-availability, support, and evidence verdicts as its original form.
  The refreshed `contract_hash` differs; the annotation may be retained or
  ignored for interpretation.
- why: profile 1 allows unknown annotation keys but forbids them from deciding
  any verdict. Blanket rejection fails the allowed arm.
- reachability: no §48 annotation field or byte reader exists on the base, so
  this is a predicted contract pair, not a measured behavior.

### Unknown obligation or trust field outside the lane is rejected

- promise class: durable invariant.
- spec: `48` §§4, 7, 8, 12.
- given: start with a valid profile-1 contract. Add
  `future.trust_requirement` with a value naming an additional trust
  requirement to `unknown_semantic_fields`, outside `annotations`. Recompute
  `contract_hash` over the changed contract.
- expect: reject at the closed-schema check as an unknown semantic field,
  before executable-artifact use. The refreshed hash does not make the field
  optional.
- why: a consumer that ignores every unknown field accepts this forbidden
  trust-affecting arm. The allowed metadata lane is the only unknown-field
  exception.
- reachability: the in-process field and closed-schema validator are present
  on base. This row is specified and reachable, but no execution is claimed.

### Profile 1 rejects `available` native-artifact status

- promise class: durable invariant.
- spec: `48` §§5, 5.4, 7, 12.
- given: start with a valid profile-1 contract with an explicit
  `unavailable` native-artifact status, a ready phase gate, and a supported
  target. Keep the checked-core, runtime, report, target, and other contract
  facts fixed. Build the paired variant with status `available`, nonempty
  kind, backend, platform target, and evidence source, a present artifact
  hash, a positive available evidence lane, and `produced_from` exactly
  matching the checked-core, runtime, and report bindings. Recompute
  `contract_hash`.
- expect: the `unavailable` control is accepted; the `available` variant is
  rejected at `NativeArtifactBinding` before use. Do not pin a diagnostic.
- why: Profile 1 has no native-hash algorithm or byte-domain slot, so it does
  not admit a native-availability claim. A later profile must type the digest
  before accepting `available`.
- reachability: SPECIFIED; in-process-reachable by source inspection on base
  `9bae6ec6a679ac0141eb71c67cb04693360bd929`; production-producer GAP; not run.
  The current validator has an `Available` arm that can accept a coherent
  value. On base, executing this paired `available` variant would be accepted
  by the v0 validator and fail the specified refusal. This is a source-derived
  prediction, not an execution result. The v0 producer constructs only
  `unavailable` or `unsupported` statuses.

## Pair discrimination

For each envelope, a blanket-reject implementation fails the accepted
annotation case. A blanket-ignore implementation accepts the rejected
obligation/trust-field case. Either behavior violates the three-way rule.
For §48, the accepted case remains predicted until an executable annotation
surface exists. For §46, the rejected case remains a GAP until an unknown-field
input surface can reach a closed-schema refusal.
