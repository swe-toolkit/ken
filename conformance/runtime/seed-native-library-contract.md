# Ken-to-Ken static library contract — seed cases

Format: `../README.md`.
Spec: `spec/40-runtime/49-library-artifact-contract.md` §§1–7.3,
from Spec child `016a3cdd2740e303b5ef6545d09c359b4cfbeb03`.
Architect design ruling: `evt_f9d1xj3awtpf`.
Architect exact-SHA `/spec` approval: `evt_78hbxammwen70`.

Scope: §49 AC-1, all four AC-2 refusals, and AC-3's trust lanes. These
are Stage 2 observations required by the Stage 1 contract. The companion
is the distinct `KenNativeLibraryCompanion` v0 kind; these cases do not
make §48 profile 1's executable native status `available`.

## Evidence boundary

On assigned base `82739fc79eaa7b0a9b42463ad82e6264504ca90f`, §49 §1
records that the `Library` target is refused and that no library emitter,
companion reader, or kernel re-check from serialized package bytes is
available. These rows are specified Stage 2 expectations, not run results.
No tests, `ken check`, official conformance run, CI, publication, or
landing is claimed.

## AC-1: separate compilation

### runtime/native-library/separate-object-import

- spec: §49 §§3, 4, 6, 7.1.
- promise class: durable invariant.
- given: L provides a valid v0 companion and Linux static archive for the
  same bound target ABI, exporting `f : Int → Int` with meaning
  `f(x) = x + 1`. C is defined to return the result of calling the
  separately linked export `f` with its input (`C(x) = f(x)`); it does
  not compute `x + 1` locally. C's build request pins L's expected
  `package_identity` and `core_semantic_hash`. Build C using only L's
  companion and archive, with L's source absent from C's inputs. Build a
  single-graph C-plus-L-source control. For the isolated link-harness
  control, hold C's exact object, target ABI, and runtime support fixed.
  Replace only the implementation behind the same derived name with a
  §4 adapter that succeeds on the same inputs and writes `x + 2`. This
  substitution is harness-only: it is not a second valid provider or
  admission route. The ordinary separate build still validates and links
  the exact archive under §49 §6; the substitution establishes no
  translation-validity claim.
- expect: both builds return `42` for `41` and
  `9223372036854775809` for `9223372036854775808`. In the separate
  build, C's object has an undefined reference to f's §3-derived native
  name and no lowered unit for f's body; an L archive member defines the
  same name. The isolated link-harness control returns `43` for `41` and
  `9223372036854775810` for `9223372036854775808`.
- why: the large input exercises the caller's big-Int arena. The symbol
  observations preserve the required object seam. The substitution
  distinguishes adapter-result dependence: a local `x + 1` with a dead
  reference, or a call whose result is discarded in favor of local
  `x + 1`, still returns the original outputs and fails the control. It
  pins no call instruction, relocation kind, or object layout.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

## AC-2: single-dimension refusals

Each refusal starts from a fresh fixture whose other §6 checks are valid.
Expect refusal before linking in the class specified by §49 §6. Do not pin
a diagnostic code, message, span, or stage beyond that contract.

### runtime/native-library/other-provider-build-refused

- spec: §49 §§3, 6, 7.2.
- promise class: durable invariant.
- given: offer C a coherent companion and archive from a second build L2
  of the same export, with different checked meaning; keep C's explicit
  provider pin to original build L1. The L2 pair is internally
  consistent.
- expect: refuse before linking as `Provider identity mismatch`.
- why: resolving the symbol through L2 does not satisfy C's independent
  pin for L1.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/archive-digest-mismatch-refused

- spec: §49 §§2.1, 6, 7.2.
- promise class: durable invariant.
- given: start from the valid L1/C fixture. Change one byte of the
  archive; leave the companion and its `native_archive_digest` unchanged.
- expect: refuse before linking as `Archive digest mismatch`.
- why: the digest is over the exact archive bytes the consumer would
  link, not an object or extracted-content identity.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/dependency-hash-mismatch-refused

- spec: §49 §§2, 6, 7.2.
- promise class: durable invariant.
- given: use a provider package whose checked closure re-checks and whose
  provider pin matches C. Its recorded semantic hash for dependency D
  differs from C's identity for D; the other companion and archive checks
  remain valid.
- expect: refuse before linking as `Dependency mismatch`.
- why: the consumer compares each imported dependency's semantic hash to
  its own corresponding dependency identity.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/unsupported-export-shape-refused

- spec: §49 §§2.2, 4, 6, 7.2.
- promise class: durable invariant.
- given: supply an otherwise well-formed companion/archive pair whose
  checked export closure re-checks but declares shape `List Int → Int`.
  Keep the provider pin and other checks valid; encode the shape and
  refresh any companion fingerprint that covers it.
- expect: refuse before linking as `Unsupported export shape`.
- why: profile v0 admits only public, closed, non-polymorphic,
  non-dependent, effect-free functions with `Int` or `Bool` arguments
  and result. The consumer refuses a supplied unsupported declaration;
  this does not claim that a conforming provider emits it.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

## AC-3: trust report keeps evidence lanes separate

### runtime/native-library/trust-report-separates-lanes

- spec: §49 §§6, 7.3.
- promise class: durable invariant.
- given: C consumes the valid L1 companion/archive pair from the AC-1
  fixture and emits its trust report.
- expect: the report distinguishes:
  - checked package facts: C's re-checked provider closure and L's
    audited, listed `trusted_base_delta`;
  - tested native behavior: the exact linked-run and single-graph AC-1
    observations;
  - unavailable: lowering pass certificates, Ken-checked validators,
    runtime-IR to Cranelift translation validation of the library object,
    native reproducibility checks, and whole-compiler proof.

  No native byte, digest, test observation, or monitor result enters `Σ`
  or upgrades a claim to `proved`.
- why: checked package meaning, empirical native behavior, and
  unavailable translation validation are different evidence lanes.
  Testing the archive and binding its digest do not prove its behavior.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

## Provenance

First-party provenance: the amended frame
`/workspaces/ken/tmp/exit-frames/SPEC-NATIVE-LIBRARY-CONTRACT.md`, the
exact Spec r3 child, Architect design ruling `evt_f9d1xj3awtpf`, and
exact `/spec` approval `evt_78hbxammwen70`. No external references,
`local/refs`, or copyleft material were consulted.
