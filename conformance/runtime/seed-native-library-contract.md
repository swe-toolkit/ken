# Ken-to-Ken static library contract — seed cases

Format: `../README.md`.
Spec: Chapter 49 §§1–7.4 and Chapter 47 §1 at exact tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`.
Original Chapter 49 seed: Spec child `4e11de0e8dbb43e03daeba75d1a84953795efcef`;
fixity amendment at `8d3a0e1e05892bb0b67d81879c7a72e72c8c8181`.
Architect rulings: `evt_5c692qvnre7wb`, `evt_6tv2n9r6bnjnm`,
`evt_34w5wz2d3cph6`, `evt_7ed7pfhr1dwc9`, and `evt_2v992m3g4ewy`.

Scope: §49 AC-1, the companion-pin, saved-export, archive-digest, trust, and
new declaration-table refusals from §7.2, AC-3's trust lanes, and fixity and
version cases below. The v8 transition and second-table `Float → Int`,
applied-pair, and function-field rows are covered by
`seed-native-library-data-values.md` and
`seed-native-library-generic-and-higher-order-exports.md`. These are Stage 2
observations required by the Stage 1 contract. The companion is
`KenNativeLibraryCompanion` version 8 with library profile
`ken-library-static-v1`; its declaration table has an `effects` entry for
each export and reached declaration. Name scheme 2 and saved-export format
v0 remain unchanged. These cases do not make §48 profile 1's executable
native status `available`.

## Original evidence boundary

On original assigned base `a8f3a7b2cc8afb0466281872607b3fa8267a3363`, library
emission exists, but the consumer admission and linking in §49 §6 are not
implemented. These are contract expectations, not run results. CV ran no
tests or official conformance runner for this replay; no CI, publication, or
landing is claimed.

## AC-1: separate compilation

### runtime/native-library/separate-object-import

- spec: §49 §§3, 4, 6, 7.1.
- promise class: durable invariant.
- given: L provides a valid version-8 companion using
  `ken-library-static-v1`, its complete declaration table, the listed
  saved-export files, and a Linux static archive for the same bound target
  ABI, exporting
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
The Float shape refusal is in `seed-native-library-data-values.md`. Do not pin
an implementation-specific diagnostic code, message, or span. Unless a case
changes them, v8 fixtures have a complete, valid declaration table; each
mutation recomputes the companion hash and request pin.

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

## Version-8 declaration-table invariants

### runtime/native-library/declaration-table-canonical-symbol-order

- spec: §49 §§2.2, 6.
- promise class: normative compatibility vector.
- given: start from a valid v8 fixture with two `effects` entries whose
  canonical saved-symbol byte order differs from their displayed-name order.
  Compute the independent companion hash and pin for canonical order. For
  the refusal, exchange only the two entries, recompute the hash and pin,
  and keep both contents and all other fields unchanged.
- expect: the canonical table is accepted. The exchanged table is refused
  at step 1 as an invalid companion/profile.
- why: declaration entries sort by canonical symbol bytes, then kind, not
  by printed names.

### runtime/native-library/declaration-entry-invalid-encoding-refused

- spec: §49 §§2.2, 6.
- promise class: durable invariant.
- given: from one valid v8 fixture, make fresh variants with: an unknown
  declaration kind; one trailing octet in an otherwise valid `effects`
  content; a non-ascending list made by reversing two distinct valid effect
  labels; and a charged-position bit other than `u64be(0)` or `u64be(1)`.
  Recompute each companion hash and request pin; keep all other fields valid.
- expect: the unmodified fixture is accepted. Each variant is refused at
  step 1 as an invalid companion/profile.
- why: the declaration-table entry kind and content have a closed,
  canonical encoding; a matching pin does not make malformed content valid.

### runtime/native-library/declaration-table-exact-population-required

- spec: §49 §§2.3, 6, 7.2.
- promise class: durable invariant.
- given: start from a valid v8 companion with a public export `inc`, a
  private type definition `Hidden = Int → Int` reached from a second-table
  export's checked type, and a private `Unused` helper in a saved-export
  closure but outside every export's declared-type reach. Make three fresh
  variants: omit `inc`'s `effects` entry; omit `Hidden`'s entry; or add an
  entry for `Unused`. Recompute the hash and request pin for each variant.
- expect: the unmodified fixture is accepted. Both omissions are refused
  at step 4 as a missing declaration entry; the extra entry is refused at
  step 4 as an extra declaration entry.
- why: the required population starts at both export tables' declared
  types, includes private reached declarations, and excludes unrelated ones.

### runtime/native-library/declaration-own-row-covers-body-effects

- spec: §49 §§2.2, 6, 7.2.
- promise class: durable invariant.
- given: use the `hello` fixture, where a private helper's body reaches
  `Console`. Start with its valid v8 `effects` entry and matching pin. For
  the refusal, remove only `Console` from `hello`'s stated own row and
  recompute the companion hash and pin. Also test a `wide` fixture whose
  stated row is a strict superset of its reached effects.
- expect: the unmodified `hello` fixture and the `wide` control are
  accepted. The `hello` variant without `Console` is refused at step 4,
  naming the export and effect as reached but unstated.
- why: the row must cover the body walk, but an over-approximation is valid.

### runtime/native-library/declaration-charged-position-lower-bound

- spec: §49 §§2.2, 6, 7.2.
- promise class: durable invariant.
- given: L defines `H (a : Type) (x : a) : Type` with constructor
  `MkH : a → H a x`, and exports a function whose checked type reaches
  `H Int 0`. In the v8 declaration table, the `H` entry has a
  two-position charged-position list. Compare the valid `[true, false]`
  vector and the `u64be(0)` all-charged encoding with a fresh fixture whose
  vector is `[false, false]`. Keep every other field valid and recompute the
  changed fixture's hash and request pin.
- expect: both positive controls pass step 4. The all-false vector is
  refused at step 4 because the first position is used in the checked
  constructor field type `a`.
- why: forwarding `x` in the constructor result is not the witness; the
  checked field type isolates the required charge on `a`. The parameter-only
  `F` from §3 has no such field-type or result-index use.

### runtime/native-library/declaration-charged-position-arity-refused

- spec: §49 §§2.2, 6.
- promise class: durable invariant.
- given: start from a valid v8 fixture reaching the two-parameter `H` and
  a non-family export `inc`. In separate variants, give `H` a well-formed
  position list of length one instead of two, and give `inc` a well-formed
  position list instead of `u64be(0)`. Recompute each companion hash and
  request pin; keep all other fields valid.
- expect: the unmodified fixture is accepted. Both variants are refused at
  step 4: the family position list has the wrong length, and the non-family
  declaration states positions.
- why: the encoding parses at step 1; step 4 checks family arity and
  requires non-families to state no positions.

## AC-3: trust report keeps evidence lanes separate

### runtime/native-library/trust-report-separates-lanes

- spec: §49 §§6, 7.3.
- promise class: durable invariant.
- given: C consumes the valid version-8 companion/archive pair from the
  AC-1 fixture and emits its trust report.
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

## Fixity in version-8 companions

The companion version is 8 and the library profile is
`ken-library-static-v1`. The native-name scheme is 2 and the saved-export
format remains v0. These cases are contract expectations, not reports of
conformance execution.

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
- given: supply a companion well-formed under the earlier version-0 schema,
  without an export fixity field. Its `companion_hash` and the request's
  independent pin match; keep the other old-version fields valid.
- expect: refuse at step 1 as an invalid companion/profile. Do not infer a
  default fixity or fall back to version 0.
- why: version 0 has no export fixity slot and is not accepted by version 8.

### runtime/native-library/version-zero-companion-with-fixity-refused

- promise class: normative compatibility vector.
- spec: §49 §§2, 2.2, 6.
- given: supply a structurally well-formed version-0 envelope with a
  syntactically valid fixity field, recomputed `companion_hash`, and matching
  independent pin. Keep the old-version fields valid.
- expect: refuse at step 1 as an invalid companion/profile; the added field
  does not make version 0 admissible.
- why: the version check is not bypassed by a field from a later format.

### runtime/native-library/version-five-missing-fixity-refused

- promise class: durable invariant.
- spec: §49 §§2, 2.2, 6.
- given: supply a version-8 companion with one export entry missing its
  required fixity. Recompute its envelope hash and request pin for the
  supplied fields; keep all other fields valid.
- expect: refuse at step 1 as an invalid required field.
- why: every version-8 export entry carries a fixity, including entries whose
  source declaration uses the default.

### runtime/native-library/fixity-precedence-out-of-range-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: supply a version-8 companion with a numeric precedence of 10 in one
  export's fixity field. Recompute the companion hash and matching request
  pin; keep other fields valid.
- expect: refuse at step 1 as an invalid field.
- why: only precedence values 0 through 9 are valid in the companion.

### runtime/native-library/fixity-association-out-of-range-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: supply a version-8 companion whose export fixity word is `infixx`.
  Recompute the companion hash and matching request pin; keep other fields
  valid.
- expect: refuse at step 1 as an invalid field.
- why: the companion admits only `infixl`, `infixr`, or `infix`.

### runtime/native-library/fixity-change-under-old-pin-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 6.
- given: start from an accepted version-8 companion and its matching pin.
  Change one valid export fixity, recompute the companion hash, but retain
  the old request pin. Keep the archive and saved exports unchanged.
- expect: refuse at step 2 as a companion mismatch.
- why: fixity is in the pinned envelope; the old pin does not authorize the
  changed declaration.

### runtime/native-library/fixity-change-under-new-pin-is-used

- promise class: durable invariant.
- spec: §49 §§2.2, 6; §33 §6.
- given: start from an accepted version-8 fixture with a library operator.
  Change its valid companion fixity, recompute the companion hash, and supply
  a matching new request pin. Keep the archive, saved exports, profile, and
  native name unchanged. Use a consumer expression whose result differs
  between the old and new fixities.
- expect: the changed companion is accepted, and grouping follows the new
  fixity field even though the archive and saved export are unchanged.
- why: this positive control shows that the consumer uses the pinned
  companion value rather than deriving fixity from the source or export.

## Provenance

Clean-room result: first-party provenance is the frame
`/workspaces/ken/tmp/stw-frames982.FtSv/SPEC-LIBRARY-IMPORT-ONE-PIN.md`,
Chapter 49 at original Spec tip `4e11de0e8dbb43e03daeba75d1a84953795efcef`,
Architect ruling `evt_5c692qvnre7wb`, and assigned base
`a8f3a7b2cc8afb0466281872607b3fa8267a3363`. The fixity amendment is
grounded in ruling `evt_6tv2n9r6bnjnm` and exact text
`8d3a0e1e05892bb0b67d81879c7a72e72c8c8181`. The data-values update is
grounded in ruling `evt_34w5wz2d3cph6` and text
`07905719c872c5770be5e39e0c7ea685baa2c1ab`. The applied-pair refinement is
first-party, from ruling `evt_7ed7pfhr1dwc9` and exact text
`9498fcf143a2f5134b51ab06efc2962692301097`. The current v8 contract is
Chapter 49 at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`, with the earlier v6 update
grounded in ruling `evt_2v992m3g4ewy`. No external references,
`local/refs`, or copyleft material were consulted.
