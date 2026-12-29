# Checked-core literal values — seed cases

Format: `../README.md`.
Spec: Chapter 46 §§1.3, 3.1, 3.2, and 7 at exact tip
`183663abd9b91e0666a283293b59893bb3b4061a`.
The companion consumer uses Chapter 49 §§2, 3, and 6 at exact tip
`52a2bb8ce7fe3db3b50908a4362a5ab073c38816`.

These are contract expectations. CV ran no tests or official conformance
runner for this seed; no CI, publication, or landing is claimed.

## Literal values in the semantic input

### runtime/checked-core/literal-value-in-semantic-hash

- promise class: durable invariant.
- spec: §46 §§1.3, 3.1, 3.2.
- given: for each carrier in §1.3, construct two otherwise identical
  `CheckedCorePackage v0` fixtures with a stable source declaration whose
  checked value is a literal. Use distinct legal values for each pair:
  `String` values `"one"` and `"three"`; `Bytes` values `00` and `01`;
  `Float` bit patterns `0000000000000000` and `3ff0000000000000`;
  `Float32` bit patterns `00000000` and `3f800000`; `Decimal` values with
  exponent 0 and coefficients 1 and 2; and integer values 1 and 2 for
  `Int8`, `Int16`, `Int32`, `Int64`, `UInt16`, `UInt32`, and `UInt64`.
  Keep the package identity, declaration identity, type, and all other
  semantic inputs fixed. Independently derive each literal declaration's
  bytes and the complete `core_semantic_hash` preimage.
- expect: each literal declaration encoding includes its type, the `literal`
  tag, its exact kind string, and its exact value blob. Each complete
  semantic preimage includes that declaration encoding; the paired
  preimages differ at the literal value. Each stored `core_semantic_hash`
  equals FNV-1a-64 over its independently derived semantic preimage. Do not
  require distinct 64-bit results as a collision-freedom claim.
- why: a literal's value is checked semantic meaning, not source-only or
  annotation data. The contract fixes hash participation, not collision
  freedom.
- evidence: specified by §46; checked-core producer behavior is not
  executed by this seed.

### runtime/checked-core/literal-value-binds-library-native-name

- promise class: normative compatibility vector.
- spec: §46 §§3.1, 3.2; §49 §§2, 3, 6.
- given: construct two well-formed version-6 library companions with the
  same provider package identity and export symbol. Each has complete valid
  `effects` entries for its exported declarations. Their checked packages
  differ only in the value of the `String` constant, `"one"` or `"three"`,
  and contain no records or classes. Independently derive each package's
  canonical semantic preimage and `core_semantic_hash`, then derive each
  export name from the full §49 scheme-2 preimage, including the digest of
  the encoded empty field table after the result type.
- expect: each recorded export name is `ken_lib_v1_` plus the lowercase
  SHA-256 digest of its independently derived name preimage; that preimage
  contains the corresponding provider `core_semantic_hash`. The test does
  not claim universal collision freedom for either hash.
- why: the native-name derivation consumes the provider's semantic hash,
  which in turn commits to the literal-inclusive checked declaration.
- evidence: specified by §§46 and 49; no library was built or linked by CV.

### runtime/checked-core/imported-module-literal-enters-package-hash

- promise class: durable invariant.
- spec: §46 §§3.1, 3.2.
- given: prepare two checked package fixtures containing module `H` and an
  importing module `L` in the same package. `H` declares a `String` constant
  with value `"one"` in one fixture and `"three"` in the other; `L`'s
  declarations and export are otherwise unchanged. Keep package and stable
  declaration identities fixed. Independently derive the canonical
  declaration bytes and complete semantic preimage for each package.
- expect: `H`'s literal value appears in its canonical declaration bytes
  and in the package semantic preimage in both fixtures. The preimages
  differ at that value, and each stored `core_semantic_hash` matches an
  independent FNV-1a-64 calculation over its own preimage.
- why: module placement does not turn a checked literal value into
  source-only data or remove it from the package's semantic input.
- evidence: specified by §46; no package emitter was run by CV.

### runtime/checked-core/term-values-are-not-literal-carriers

- promise class: durable invariant.
- spec: §46 §§1.3, 3.2.
- given: prepare a valid checked package with `Int`, `Char`, and `UInt8`
  values represented in term positions, alongside a supported `String`
  literal. As a paired negative, try to encode an `Int` value as an
  additional literal carrier, leaving the other semantic inputs unchanged.
- expect: the term-value package is admitted, with no additional literal
  carrier for `Int`, `Char`, or `UInt8`. The attempted `Int` literal carrier
  has no canonical encoding, so the emitter refuses that package. Do not
  pin a diagnostic code or message.
- why: §1.3 admits only its listed literal kinds and carriers; the three
  named types are represented in terms.
- evidence: specified by §46; no package emitter was run by CV.

### runtime/checked-core/earlier-v0-literal-remains-inspectable

- promise class: normative compatibility vector.
- spec: §46 §7.
- given: inspect an archived `CheckedCorePackage v0` whose literal payload
  uses the earlier encoding ending at the `literal` tag, with its stored
  fingerprints computed over that payload.
- expect: the package remains valid for inspection with its stored
  fingerprints. The shorter payload is not read as the longer literal form,
  and inspection does not claim a literal value. A current emitter writes
  only the longer form.
- why: the earlier v0 payload is retained as an inspectable historical
  encoding, not as evidence that two literals have equal values.
- evidence: specified by §46; no package reader or emitter was run by CV.
