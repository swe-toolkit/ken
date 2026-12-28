# Ken-to-Ken static library contract — seed cases

Format: `../README.md`.
Spec: `spec/40-runtime/49-library-artifact-contract.md` §§1–7.3,
at exact Spec child `4e11de0e8dbb43e03daeba75d1a84953795efcef`.
Architect design ruling: `evt_5c692qvnre7wb`.

Scope: §49 AC-1, all five §7.2 refusals, and AC-3's trust lanes. These
are Stage 2 observations required by the Stage 1 contract. The companion
is the distinct `KenNativeLibraryCompanion` v0 kind; these cases do not
make §48 profile 1's executable native status `available`.

## Evidence boundary

On assigned base `a8f3a7b2cc8afb0466281872607b3fa8267a3363`, library
emission exists, but the consumer admission and linking in §49 §6 are not
implemented. Those behaviors are specified Stage 2 expectations, not run
results. No tests, `ken check`, official conformance run, CI, publication,
or landing is claimed.

## AC-1: separate compilation

### runtime/native-library/separate-object-import

- spec: §49 §§3, 4, 6, 7.1.
- promise class: durable invariant.
- given: L provides a valid v0 companion, its listed saved-export files,
  and Linux static archive for the same bound target ABI, exporting
  `f : Int → Int` with meaning `f(x) = x + 1`. C is defined to return the
  result of calling the separately linked export `f` with its input
  (`C(x) = f(x)`); it does not compute `x + 1` locally. C's build request
  supplies L's expected `companion_hash`, obtained independently of the
  supplied files. Build C with only those files and the independent pin;
  L's source and checked-core package are absent from C's inputs. Build a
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
Expect refusal before linking in the class and step specified by §49 §7.2.
Do not pin a diagnostic code, message, or span.

### runtime/native-library/companion-pin-mismatch-refused

- spec: §49 §§2.1, 6, 7.2.
- promise class: durable invariant.
- given: start from a valid L1/C fixture. Keep L's provider identities,
  export table, and saved-export files unchanged. Supply a different
  archive that remains valid under the same target ABI and symbol-set
  rules, with a coherent companion whose archive digest binds it. Keep C's
  original expected `companion_hash`; the alternate companion's own
  fingerprint is valid.
- expect: refuse before linking at step 2 as `Companion mismatch`.
- why: the alternative companion and archive agree with each other, but
  C's independent pin still names the original envelope. Without the step
  2 comparison, all later checks would pass and the alternate archive
  would be linked.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/saved-export-digest-mismatch-refused

- spec: §49 §§2.1, 6, 7.2.
- promise class: durable invariant.
- given: start from a valid L1/C fixture. Replace one listed saved-export
  file with another valid file for the same root and admitted shape; it
  re-admits, but its bytes differ. Leave the companion, its
  `saved_export_digest`, and all other files unchanged.
- expect: the `Saved-export digest mismatch` refusal occurs at step 3,
  before linking.
- why: the companion binds the complete saved-export file, not only its
  root; the alternate file still re-admits to that root.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/archive-digest-mismatch-refused

- spec: §49 §§2.1, 6, 7.2.
- promise class: durable invariant.
- given: start from a valid L1/C fixture. Change one archive byte while
  keeping the archive well-formed and its ABI and symbol sets valid; leave
  the companion and its `native_archive_digest` unchanged.
- expect: refuse before linking at step 5 as `Archive digest mismatch`.
- why: the digest is over the exact archive bytes the consumer would
  link, not an object or extracted-content identity.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/non-prelude-assumption-refused

- spec: §49 §§6, 7.2.
- promise class: durable invariant.
- given: start from a valid pinned companion/archive fixture whose listed
  export's re-admitted closure reaches a source postulate of L. The
  postulate is not an assumption of C's own prelude; all other companion,
  saved-export, shape, archive, ABI, and symbol checks are valid.
- expect: refuse before linking at step 3 as a trust refusal.
- why: the consumer reports assumptions from its own prelude and refuses
  every other assumption in the re-admitted closure.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

### runtime/native-library/unsupported-export-shape-refused

- spec: §49 §§2.2, 4, 6, 7.2.
- promise class: durable invariant.
- given: supply an otherwise well-formed, pinned companion/archive pair
  whose checked export closure re-admits but declares shape
  `List Int → Int`. Keep all checks before step 4 valid; the companion
  hash and C's independent pin match.
- expect: refuse before linking at step 4 as `Unsupported export shape`.
- why: profile v0 admits only public, closed, non-polymorphic,
  non-dependent, effect-free functions with `Int` or `Bool` arguments
  and result. This does not claim that a conforming provider emits the
  unsupported declaration.
- evidence: specified by §49; Stage 2 behavior is not executed on this
  base.

## AC-3: trust report keeps evidence lanes separate

### runtime/native-library/trust-report-separates-lanes

- spec: §49 §§6, 7.3.
- promise class: durable invariant.
- given: C consumes the valid L1 companion/archive pair from the AC-1
  fixture and emits its trust report.
- expect: the report distinguishes:
  - checked package facts: C's consumer-re-admitted saved closure and its
    audited assumption report;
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

Clean-room result: first-party provenance is the frame
`/workspaces/ken/tmp/stw-frames982.FtSv/SPEC-LIBRARY-IMPORT-ONE-PIN.md`,
Chapter 49 at exact Spec tip `4e11de0e8dbb43e03daeba75d1a84953795efcef`,
Architect ruling `evt_5c692qvnre7wb`, and the assigned base
`a8f3a7b2cc8afb0466281872607b3fa8267a3363`. No external references,
`local/refs`, or copyleft material were consulted.
