# Ken-to-Ken static library contract — seed cases

Format: `../README.md`.
Spec: `spec/40-runtime/49-library-artifact-contract.md` §§1–7.3,
at exact Spec child `4e11de0e8dbb43e03daeba75d1a84953795efcef`.
Fixity amendment: Chapter 49 §§2, 2.2, 6 and Chapter 33 §6 at exact
candidate `8d3a0e1e05892bb0b67d81879c7a72e72c8c8181`.
Architect rulings: `evt_5c692qvnre7wb` and `evt_6tv2n9r6bnjnm`.

Scope: §49 AC-1, all five §7.2 refusals, AC-3's trust lanes, and the fixity
and companion-version cases below. These are Stage 2 observations required
by the Stage 1 contract. The companion is `KenNativeLibraryCompanion`
version 1 with library profile `ken-library-static-v0`; name scheme v0 and
saved-export format v0 remain unchanged. These cases do not make §48 profile
1's executable native status `available`.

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
- given: L provides a valid version-1 companion using
  `ken-library-static-v0`, its listed saved-export files, and a Linux static
  archive for the same bound target ABI, exporting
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
- why: profile `ken-library-static-v0` admits only public, closed,
  non-polymorphic, non-dependent, effect-free functions with `Int` or `Bool`
  arguments and result. This does not claim that a conforming provider emits
  the unsupported declaration.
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

## Fixity in version-1 companions

The companion version is 1 and the library profile remains
`ken-library-static-v0`. The native-name scheme and saved-export format also
remain v0. These cases are contract expectations, not reports of conformance
execution.

### runtime/native-library/library-operators-match-source-fixity

- promise class: durable invariant.
- spec: §49 §§2, 2.2, 6; §33 §6; §32 §6.
- given: a library exports user operators declared `infixl`, `infixr`, and
  `infix N`, plus one operator without a fixity declaration. The left- and
  right-associative operators subtract `Int` operands and are each used in a
  two-operator chain; use one `infix N` occurrence and a chain for the
  undeclared operator. Compare each linked call with its single-graph source
  build.
- expect: linked and source builds agree on grouping and results. The
  undeclared operator uses the default `infixl 9` fixity, so its chain is
  left-associated.
- why: a separately compiled export takes its grouping policy from the
  companion; the default is based on the resolved identity with no declaration.

### runtime/native-library/library-fixity-travels-through-alias-and-reexport

- promise class: durable invariant.
- spec: §49 §§2.2, 6; §33 §§3.2, 4.3, 6.
- given: import one library operator through `import P as Q`. Import a
  second library operator into a consumer-side module and re-export it. In the
  consumer, use both in expressions whose grouping distinguishes their
  declared fixities, and compare with source imports.
- expect: both paths use the declaring operator's fixity and match the source
  results; neither aliasing nor re-exporting restores a default fixity.
- why: these are distinct routes to the same canonical operator identity,
  which carries the declared fixity.

### runtime/native-library/nonassociative-library-chain-refused

- promise class: durable invariant.
- spec: §49 §6; §33 §6; §32 §6.
- given: declare a library operator with `infix N` and use it twice in one
  unparenthesized chain. Build the corresponding source-import control.
- expect: both builds refuse the chain with the same diagnostic text.
- why: the library import must preserve the source operator's non-associative
  grouping rule; do not pin a particular diagnostic string.

### runtime/native-library/version-zero-companion-without-fixity-refused

- promise class: normative compatibility vector.
- spec: §49 §§2, 6.
- given: supply a well-formed version-0 companion without an export fixity
  field, with its own `companion_hash` and the request's independent pin
  matching. Keep the other fields valid for the old version.
- expect: refuse at step 1 as an invalid companion/profile. Do not infer a
  default fixity or fall back to version 0.
- why: version 0 has no export fixity slot and is not accepted by version 1.

### runtime/native-library/version-zero-companion-with-fixity-refused

- promise class: normative compatibility vector.
- spec: §49 §§2, 2.2, 6.
- given: supply a well-formed version-0 companion that includes a fixity
  field, with a recomputed companion hash and matching independent pin.
- expect: refuse at step 1 as an invalid companion/profile; the added field
  does not make version 0 admissible.
- why: the version check is not bypassed by a field from a later format.

### runtime/native-library/version-one-missing-fixity-refused

- promise class: durable invariant.
- spec: §49 §§2, 2.2, 6.
- given: supply a version-1 companion with one export entry missing its
  required fixity. Recompute its envelope hash and request pin for the
  supplied fields; keep all other fields valid.
- expect: refuse at step 1 as an invalid required field.
- why: every version-1 export entry carries a fixity, including entries whose
  source declaration uses the default.

### runtime/native-library/fixity-precedence-out-of-range-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: supply a version-1 companion with a numeric precedence of 10 in one
  export's fixity field. Recompute the companion hash and matching request
  pin; keep other fields valid.
- expect: refuse at step 1 as an invalid field.
- why: only precedence values 0 through 9 are valid in the companion.

### runtime/native-library/fixity-association-out-of-range-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: supply a version-1 companion whose export fixity word is `infixx`.
  Recompute the companion hash and matching request pin; keep other fields
  valid.
- expect: refuse at step 1 as an invalid field.
- why: the companion admits only `infixl`, `infixr`, or `infix`.

### runtime/native-library/fixity-change-under-old-pin-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: start from an accepted version-1 companion and its matching pin.
  Change one valid export fixity, recompute the companion hash, but retain
  the old request pin. Keep the archive and saved exports unchanged.
- expect: refuse at step 2 as a companion mismatch.
- why: fixity is in the pinned envelope; the old pin does not authorize the
  changed declaration.

### runtime/native-library/fixity-change-under-new-pin-is-used

- promise class: durable invariant.
- spec: §49 §§2.2, 6; §33 §6.
- given: start from an accepted version-1 fixture with a library operator.
  Change its valid companion fixity, recompute the companion hash, and supply
  a matching new request pin. Keep the archive, saved exports, profile, and
  native name unchanged. Use a consumer expression whose result differs
  between the old and new fixities.
- expect: the changed companion is accepted, and grouping follows the new
  fixity field even though the archive and saved export are unchanged.
- why: this positive control shows that the consumer uses the pinned
  companion value rather than deriving fixity from the source or export.

### runtime/native-library/fixity-addition-preserves-archive-and-saved-exports

- promise class: normative compatibility vector.
- spec: §49 §§2, 2.2, 3, 6.
- given: build the same library source and target with the pre-fixity
  compiler and with the version-1 compiler. Keep source declarations and
  build settings fixed.
- expect: the archive bytes, version-0 saved-export bytes, and derived native
  names are identical. The version-1 companion is the changed artifact and
  carries the fixity fields.
- why: the Architect's fixity ruling keeps the archive, saved exports,
  profile, and native names unchanged; the companion is fixity's format home.

## Provenance

Clean-room result: first-party provenance is the frame
`/workspaces/ken/tmp/stw-frames982.FtSv/SPEC-LIBRARY-IMPORT-ONE-PIN.md`,
Chapter 49 at original Spec tip `4e11de0e8dbb43e03daeba75d1a84953795efcef`,
Architect ruling `evt_5c692qvnre7wb`, and the assigned base
`a8f3a7b2cc8afb0466281872607b3fa8267a3363`. The fixity amendment is grounded
in the Architect's exact ruling `evt_6tv2n9r6bnjnm` and the text at
`8d3a0e1e05892bb0b67d81879c7a72e72c8c8181`. No external references,
`local/refs`, or copyleft material were consulted.
