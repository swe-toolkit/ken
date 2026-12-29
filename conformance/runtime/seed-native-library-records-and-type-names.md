# Native-library records and type names — seed cases

Format: `../README.md`.
Spec: Chapters 46 §§3.1, 3.2, 5.1, 7 and 49 §§2–3, 6, 7.2 at
exact tip `183663abd9b91e0666a283293b59893bb3b4061a`.

These are contract expectations. No product tests, native-library build,
official conformance runner, or CI run was done for this seed.

## Type names and field access

### runtime/native-library/records-type-names-reached-declared-types

- promise class: durable invariant.
- spec: §49 §§2.3, 6; §46 §1.3.
- given: L declares a public record `Point`, a public data family `Shade`
  with exported constructors, and the transparent type definitions
  `Pair2 = Int × Int`, `Opt a = Result String a`, `Op = Int → Int`,
  `Take = Point → Int`, and `Step = Int → Int`. L exports values of
  `Point` and `Shade`, `g : Op`, `h : Take`, `pair : Int → Pair2`, and
  `opt : Int → Opt Int`. No export's declared checked type names `Step`.
  Compare consumers built from L's source and from L's companion and saved
  exports.
- expect: the type table binds exactly the reached names `Point`, `Shade`,
  its exported constructors, `Pair2`, `Opt`, `Op`, and `Take` to their saved
  symbols. It includes names reached through a parameterized type definition
  and a definition naming a whole function type. `Step` is not in the table.
  The consumer can name the listed types, call the exports, and match
  `Shade`; its observations agree with both the source build and the
  corresponding `ken run` results.
- why: the roots are constants and families in each export's declared
  checked type, before shape unfolding. They are not limited to the
  admitted argument and result shapes or to names in an export body.

### runtime/native-library/records-type-names-through-data-and-list

- promise class: durable invariant.
- spec: §49 §§2.3, 6; §46 §1.3.
- given: L exports an admitted data family whose constructor contains a
  `Point`, and an admitted `List Point` value. The consumer matches the
  family and list, then projects a `Point` field from each reached record.
  Compare with the same program built from L's source.
- expect: the type table names the reached data family, its exported
  constructors, and the reached public `Point`. The field table carries
  `Point`'s field names even when it is reached inside the data family or
  list. Both paths accept and
  return the same values as the source build and corresponding `ken run`.
- why: record reach is transitive through checked type declarations and
  data-family parameters, not limited to a top-level record export.

### runtime/native-library/records-type-names-and-shape-reach-differ

- promise class: durable invariant.
- spec: §49 §§2.3, 3.1, 6.
- given: compare two otherwise identical libraries with the same export
  symbol and body. In one, the export's declared type is `Op`, where
  `Op = Int → Int`; in the other, it is written as `Int → Int`. Keep the
  type-shape-reachable families and all their declarations unchanged.
- expect: both type strings are identical. Only the named-alias library
  lists `Op` in its type table. Both imports accept and preserve the same
  callable behavior.
- why: §2.3's name reach starts from declared types before unfolding;
  §3.1's type-shape reach starts from admitted family shapes.

### runtime/native-library/records-body-only-name-is-not-reached

- promise class: durable invariant.
- spec: §49 §2.3.
- given: an exported `f : Int → Int` has a checked body that calls a
  private helper whose checked type uses a private record. The helper is
  present in the re-admitted saved-export closure. Compare it with a
  separate export whose declared type directly uses that same record.
- expect: the first fixture has no field-table entry for the body-only
  record. In the control, the record is reached and its ordered fields are
  listed. The type-table and field-table decisions follow the declared
  export types, not the body closure.
- why: the explicit root is the export's declared checked type; body-only
  dependencies do not add name-table entries.

### runtime/native-library/records-private-type-keeps-fields

- promise class: durable invariant.
- spec: §49 §§2.3, 6.
- given: L declares a private record `Hidden { value : Int }` and exports
  `hide : Int → Hidden`. The consumer calls `hide` and projects `value`.
  Also try to name `Hidden` in the consumer. Compare with the corresponding
  source build.
- expect: the field table carries `Hidden`'s ordered field name, but the
  type table does not publish `Hidden`. Projection of `value` succeeds and
  agrees with the source build; naming `Hidden` is refused.
- why: a private record's value and field projection cross the boundary
  without publishing a type name.

### runtime/native-library/records-omitted-public-types-are-reported

- promise class: durable invariant.
- spec: §49 §2.3.
- given: L contains an unreached public data type `Dormant` with a public
  constructor, an unreached public type definition `Step`, a public class
  `Tagged` reached through a constant in an exported type index, and an
  unselected public function. Keep a reached non-class type and record as
  positive controls. Build the library.
- expect: the build succeeds. Neither `Dormant` nor `Tagged` is in the
  type table; `Tagged` is not in the field table, even when reached. The
  producer output contains one stderr line and one returned omission entry
  per omitted public type name, including `Dormant`, `Step`, and `Tagged`.
  Each line has a reason, but its literal spelling and line order are not
  pinned. No constructor is reported separately, unselected functions are
  not reported, and reached names are not reported as omitted.
- why: public-name omission is reported without changing the build result
  or confusing a reached class with a record available to the consumer.

## Checked field names and package identity

### runtime/native-library/records-checked-field-names-metadata

- promise class: durable invariant.
- spec: §46 §5.1.
- given: construct checked-package fixtures containing an admitted record
  and an admitted class, each with ordered fields. Independently derive the
  canonical semantic inputs and `core_semantic_hash` for each fixture.
  Also make a pair differing only in one record's field name or order.
- expect: `semantic.metadata` has a `CheckedFieldNamesV1` entry with one
  row per record and class, keyed by stable symbol and carrying its `record`
  or `class` kind and field names in declaration order, without repeating
  field types. The row set is ordered by stable symbol, not source
  declaration order. Each complete semantic preimage contains this
  entry and its `core_semantic_hash` matches the independently derived
  FNV-1a-64 value. The paired preimages differ at the field-name entry;
  do not assert general collision freedom for FNV-1a-64.
- why: ordered field names are checked semantic metadata, but the entry
  does not populate record/Sigma or class/instance lowering metadata.

### runtime/native-library/records-metadata-does-not-change-saved-formats

- promise class: normative compatibility vector.
- spec: §46 §§1.3, 5.1; §49 §2.
- given: build the same record-bearing source both with and without the
  checked-core field-name metadata entry. Compare their saved-export files
  and saved-module artifacts. Keep the record declarations and their own
  saved-module field lists fixed.
- expect: the checked-core package remains version 0 and the saved export
  remains version 0. The saved-export bytes and saved-module field lists
  are unchanged; the saved export does not embed `CheckedFieldNamesV1`.
  The companion field table remains a separate artifact field.
- why: this entry is checked-core semantic metadata, not a change to saved
  modules or the version-0 saved-export format.

### runtime/native-library/records-class-metadata-is-not-consumer-fields

- promise class: durable invariant.
- spec: §46 §5.1; §49 §§2.3, 6.
- given: use the `Tagged`/`At` library whose exported type index reaches
  `Tagged` through `step : Tagged Bool → Int`. Keep its package identity
  fixed. In the second otherwise equivalent library, rename the `tag` field
  to `label` and update its instance and projection names. Independently
  derive both package semantic preimages and provider hashes.
- expect: each checked package's `CheckedFieldNamesV1` includes the
  `Tagged` class row and its ordered fields. The companion type table and
  field table contain no `Tagged` entry. Both builds succeed. Each provider
  hash and native name matches an independent derivation, and the two
  derived native names differ for this fixed class-field pair.
- why: class fields are semantic checked-package metadata, but a library
  class is not registered as a class or record in its consumer.

### runtime/native-library/records-reversed-declaration-order-preserves-identity

- promise class: durable invariant.
- spec: §46 §§3.1, 3.2, 5.1; §49 §§2.2, 3.
- given: build two packages with the same package identity, stable symbols,
  declarations, and two records, but reverse the records' source
  declaration order. Independently derive the semantic inputs and companion
  tables.
- expect: the semantic inputs and `core_semantic_hash` are identical.
  `CheckedFieldNamesV1` and the companion field table have the same
  stable-symbol order, and the derived native names are identical.
- why: local declaration order is not semantic identity or canonical table
  order.

### runtime/native-library/records-no-record-class-preserves-package-hash

- promise class: normative compatibility vector.
- spec: §46 §§5.1, 7; §49 §§2.1, 2.2, 3.
- given: take a checked package with no admitted record or class and no
  `CheckedFieldNamesV1` entry. Compare its earlier version-0 package with
  the current emitter's package for the same semantic inputs, including a
  `Int → Int` export. Derive the companion's empty field table and a native
  name independently.
- expect: the metadata entry remains omitted and the package's
  `core_semantic_hash` is unchanged. The companion encodes the empty field
  table as its zero entry count, hashes that entire encoding, and appends
  the 32 raw digest octets after the result type in the scheme-2 native-name
  preimage. Do not treat an earlier package without the entry as evidence
  about field names when it contains records or classes.
- why: adding the metadata does not perturb packages with no record or
  class; an empty companion table remains an encoded, name-bound value.

## Field-table validation and native-name binding

### runtime/native-library/records-field-table-canonical-encoding

- promise class: normative compatibility vector.
- spec: §49 §§2.1, 2.2, 3.
- given: use a version-4 companion with two reached records whose stable
  symbols sort in the opposite order from their source declarations. Derive
  the field-table bytes and the native-name preimage independently.
- expect: the field table begins with its `u64be` entry count and entries
  sorted by canonical saved-symbol byte order. Each entry encodes its symbol,
  `u64be` field count, and each field name with `enc` in declaration order.
  Its SHA-256 covers the entire table encoding, including the count. The
  native-name preimage appends the 32 raw digest bytes after the result
  type.
- why: canonical field bytes are an input to the pinned companion and every
  derived native name; source declaration order is not their encoding.

### runtime/native-library/records-field-table-digest-binds-native-names

- promise class: normative compatibility vector.
- spec: §49 §§2.1, 2.2, 3, 6, 7.2.
- given: start from an accepted version-4 fixture with reached records
  `Point { x : Int, y : Int }` and `Meter { value : Int }`. Keep the
  archive and saved exports fixed. For each mutation below, recompute the
  companion hash and use it as the request pin; keep earlier checks valid.
  The first three mutations retain the original recorded native names.
- expect: the unmodified fixture is accepted. Each listed mutation refuses
  at step 6 as `native-name mismatch`:
  - exchange `Point`'s two field names;
  - rename `Meter`'s one field;
  - omit one record entry.
  If `Point`'s names are exchanged and the recorded native names are
  rederived for the changed table, step 6 refuses as an archive Global
  symbol mismatch. No refusal is deferred to the linker.
- why: the native-name preimage binds the digest of the entire ordered
  field table, and the archive must define the recomputed export names.

### runtime/native-library/records-field-table-structure-refusals

- promise class: durable invariant.
- spec: §49 §§2.2, 6, 7.2.
- given: start from a valid version-4 companion and pin. For each row,
  make only the stated field-table change, recompute the companion hash,
  and use that value as the pin. Keep preceding checks valid.
- expect: each independent fixture refuses at step 4:
  - add one field name to an entry: field count mismatch;
  - repeat a field name while keeping the count: duplicate field name;
  - use a record symbol present in the re-admitted saved-export closure
    but outside the exports' declared-type reach: unreached field-table
    symbol;
  - use a reached symbol whose declaration has no required record body:
    invalid record body.
  These refusals occur before linking.
- why: a valid envelope hash does not make a malformed or unreachable
  field-table entry valid.

### runtime/native-library/records-and-field-changes-bind-native-names

- promise class: durable invariant.
- spec: §46 §5.1; §49 §§2.1, 2.2, 3, 7.2.
- given: make two otherwise equivalent libraries whose reached record
  differs only in field-name order, and another pair differing only in a
  field name. Keep each package identity fixed within its pair and derive
  each companion and native name from its own checked package and field
  table.
- expect: each pair has distinct derived native names. The companion
  field-table digest and the provider's `core_semantic_hash` are each
  derived from their specified inputs; the test does not attribute a name
  difference to only one when both inputs change.
- why: changing a record's field identity is semantic and changes the
  library's native binding; the preceding mutation case isolates the
  field-table digest's contribution.

## Provenance

First-party provenance is the frame
`docs/program/issues/LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES.md` at
`622b0699e7bf66506087b7a315ece4906371566d`, the complete AC-0 ruling
`evt_7dbyssz5crmnx`, the class-exclusion refinement `evt_19c8eakqdmpj7`,
and the exact specification tip above. No external references,
`local/refs`, or copyleft material were consulted.

Checks: 6 fired: the field-table contract has eight independent refusal
rows; the seed retains all eight with their specified step and refusal
class. The class exclusion is separate: checked package metadata includes
it while the native-library tables exclude it.
