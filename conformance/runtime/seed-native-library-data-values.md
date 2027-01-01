# Native library data values — seed cases

Format: `../README.md`.
Spec: Chapters 49 §§2–7.4, 47 §1, and 46 §1.3 at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`.

## Scope and evidence boundary

This seed covers Chapter 49 §7.4 data values, second-table `Float` and
applied-pair exports, §4.2 erasure, version refusals, constructor identity
and order, canonical type and companion inputs, and native-name scheme 2.
The companion version is 8; it selects `ken-library-static-v1`. Versions
0 through 7 are refused. The saved-export format remains v0. Every valid
v8 fixture has complete, valid declaration-table entries for its exports
and reached declarations unless a case explicitly mutates a table.

The companion-version and declaration-table expectations follow Chapter 49
at the exact tip above and Architect approvals `evt_7dbyssz5crmnx`,
`evt_19c8eakqdmpj7`, and `evt_2v992m3g4ewy`. The second-table behavior
follows ruling `evt_76dsgfq2q9f9b`. These are contract expectations;
targeted program runs for second-table shapes are recorded in
`seed-native-library-generic-and-higher-order-exports.md`, but predate v8
and do not establish v8 declaration-table behavior.
The earlier v4 prototype's E0075 applied-pair refusal is not a v8
expectation: those shapes now go through the second export table.

Value observations compare accepted calls with the corresponding
single-graph build from source. Admission-only cases assert only the stated
acceptance or refusal. Do not pin diagnostics, ABI details, or implementation
behavior beyond the stated Chapter 49 observations.

## Version transition

### runtime/native-library/data-values-companion-version-gate

- promise class: normative compatibility vector.
- spec: §49 §§2, 6.
- given: independently pin each well-formed companion. Use one v8 companion
  selecting `ken-library-static-v1` and one each of v0, v1, v2, v3, v4,
  v5, v6, and v7. Keep each fixture valid under its stated encoding and
  recompute its companion hash and request pin. Use a classless v7 fixture
  so no v8-only class payload can mask the version check. The v8 control
  includes the complete declaration table required by §2.2, including any
  required `class` and `instance` entries.
- expect: the v8 companion passes step 1. The v0 through v7 companions are
  refused at step 1 as invalid companion/profile. No old version falls back
  to source or to a prior companion interpretation.
- why: the data-value contract has one current companion version, distinct
  from name-scheme version 2. The classless v7 control isolates version
  refusal from the v8 class-field encoding. A matching pin does not make an
  old version admissible.

### runtime/native-library/data-values-float-export-is-compiled-in-consumer

- promise class: durable invariant.
- spec: §49 §§4.1, 6, 7.2.
- given: L exports `add_one : Int → Int` in the first table and
  `of_float : Int → Float → Int` in the second; `of_float` returns its
  `Int` argument without using the `Float`. C calls `add_one 5` and
  `of_float 8 1.5`. Compare with the same program built from L's source.
  For the refusal,
  move `of_float` into the first table with its saved-export digest,
  claimed shape, derived name, and fixity; recompute the companion hash
  and use it as the request pin.
- expect: the valid second-table companion is accepted and both programs
  agree (`add_one 5` is `6`; `of_float 8 1.5` is `8`). The malformed
  first-table placement is refused at step 4 as an unsupported export
  shape before linking.
- why: `Float` is outside the first table's type set, but that alone does
  not forbid compiling a body in the consumer. The positive second-table
  case and the forged first-table refusal distinguish the two paths.

## Data-value observations

### runtime/native-library/data-values-record-list-crosses

- promise class: durable invariant.
- spec: §49 §§4.3, 5, 7.4.
- given: a library exports a function returning a nonempty list of records;
  each record contains a large `Int` and a `String`. The consumer calls the
  separately linked export and observes the returned list.
- expect: the list crosses in one boundary word with `word1` zero. Its large
  integer and text are nodes in the caller's activation. The accepted result
  matches the corresponding single-graph source build.
- why: this is the specified carrier and ownership observation for data that
  crosses the boundary; equal printed output alone does not assert the
  required boundary word or ownership.

### runtime/native-library/data-values-empty-list

- promise class: durable invariant.
- spec: §49 §§4.3, 7.4.
- given: a library returns an empty value of an admitted list family to a
  consumer that can match the imported family.
- expect: the boundary value is a node with the `Nil` constructor's number
  and no field. The consumer's match agrees with the single-graph build.
- why: the empty case has a specified node form, not a special absence or
  scalar encoding.

### runtime/native-library/data-values-nullary-family-constructor

- promise class: durable invariant.
- spec: §49 §§4.3, 7.4.
- given: a library returns the sole constructor of an admitted data family
  with no fields.
- expect: the boundary value is a node with that constructor's number and
  no field, and the consumer's match agrees with the single-graph build.
- why: a nullary constructor is represented by its constructor identity,
  rather than by an untagged empty value.

### runtime/native-library/data-values-equal-type-spellings-stay-distinct

- promise class: durable invariant.
- spec: §49 §§2.3, 3.2, 7.4.
- given: two libraries independently declare, in their own source, a type
  with the same spelling and a constructor with the same spelling. A consumer
  imports both types,
  calls each library's export with its own type as a control, then calls one
  export with the other library's value.
- expect: both same-library calls are accepted. The types remain distinct;
  each constructor number uses its declaring package identity. Supplying one
  library's value to the other's export is a type error.
- why: the positive controls distinguish package identity from a blanket
  refusal; source spelling does not identify a constructor across packages.

### runtime/native-library/data-values-prelude-identity

- promise class: durable invariant.
- spec: §49 §§2.3, 3.2, 7.4.
- given: a library export uses a prelude data type with constructors, and
  the consumer re-admits the saved export against its own prelude.
- expect: both sides use the same checked type and constructor identities;
  the consumer checks the prelude declaration during re-admission.
- why: prelude types are shared identities; package identity is not added
  to their constructor identity.

### runtime/native-library/data-values-function-field-is-compiled-in-consumer

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6, 7.4.
- given: L exports `drive` over public data family `Machine a`, whose
  constructor has a function-valued field, and `apply` over public record
  `Ops`, whose `op` field has type `Int → Int`. C constructs `Machine`
  and `Ops` values locally and calls both exports. Compare with the same
  program built against L's source.
- expect: `drive` and `apply` are in the second table with no native names.
  Their data-family and record names are available through the type and
  field tables. Both builds succeed and return the same values; no
  `Machine` or `Ops` value crosses the archive boundary.
- why: a function field excludes an export from the first table, not
  from the second. The consumer compiles the checked bodies locally.

### runtime/native-library/data-values-function-field-in-first-table-refused

- promise class: durable invariant.
- spec: §49 §§4.1, 6, 7.2, 7.4.
- given: start with an accepted first-table `f : F → Int`, where public
  data family `F` has an `Int` constructor field. For the refusal, keep
  the first-table entry and replace its saved export with a well-formed
  file for the same root whose re-admitted `F` has a function-valued
  constructor field. Update the saved-export digest, companion hash, and
  request pin; keep table order, type/field tables, archive, and preceding
  checks valid.
- expect: the `Int`-field control is accepted. The forged first-table
  placement is refused at step 4 as an unsupported export shape before
  linking.
- why: the consumer checks first-table shapes even when the companion's
  hash and pin agree; the same callable can be compiled from a valid
  second-table entry instead.

### runtime/native-library/data-values-borrowed-process-list-bytes

- promise class: durable invariant.
- spec: §49 §§4.3, 7.4.
- given: pass a `List Bytes` originating in process input to a separately
  compiled library function that matches and reads it.
- expect: the borrowed and copied forms produce the same specified result
  as the corresponding single-graph source build. Matching and reading work
  for both forms.
- why: source comparison supplies the result oracle; parity alone could
  accept two identically wrong forms.

## Erasure at the boundary

### runtime/native-library/data-values-family-index-not-stored

- promise class: durable invariant.
- spec: §49 §4.2; §47 §1.
- given: pass a value of an admitted indexed family across the library
  boundary. Its constructor has a relevant field whose value supplies an
  index, as well as the family parameter and index.
- expect: the family parameter and index are not stored. The constructor
  field that supplies the index remains an ordinary field.
- why: erasure follows checked family structure; it does not discard a
  relevant constructor field because the field also determines an index.

### runtime/native-library/data-values-proof-field-slot

- promise class: durable invariant.
- spec: §49 §4.2; §47 §1.
- given: pass an admitted constructor value with a proof-typed field and a
  relevant field across the boundary.
- expect: the proof argument is not evaluated. Its constructor field keeps
  its slot containing immediate `False`; the compiled consumer path does not
  read that slot.
- why: the structural assertion pins the specified field slot and its
  non-use, which a returned-value assertion alone would not observe.

### runtime/native-library/data-values-proof-second-is-carrier

- promise class: durable invariant.
- spec: §49 §4.2; §47 §1.
- given: pass a pair `(value, proof)` whose second component has sort
  `Omega`, then project its first component in the consumer.
- expect: the pair is represented by its first component; `Proj1` is runtime
  identity and the call agrees with the corresponding source build.
- why: a proof-second pair crosses as its relevant carrier, not as a pair
  with a discarded second slot.

### runtime/native-library/data-values-proof-first-keeps-second

- promise class: durable invariant.
- spec: §49 §4.2; §47 §1.
- given: pass a pair `(proof, value)` whose first component has sort
  `Omega` and whose second component is relevant.
- expect: the pair is represented as a record with only the `second` field.
  The consumer observes the same relevant value as in the source build.
- why: proof-first pairs do not collapse to the proof or discard the
  relevant second field.

## Constructor identity and shape checks

### runtime/native-library/data-values-constructor-number-ignores-unrelated-order

- promise class: durable invariant.
- spec: §49 §§3.2, 7.4.
- given: a library exports a function returning the second constructor of
  a three-constructor family. Build it twice with the declaring package
  identity and saved constructor symbols fixed. Put this family first in one
  provider input and unrelated types first in the other. Keep the consumer
  program and its declarations fixed across both links. Each consumer imports
  the matching companion and archive and matches the result.
- expect: both consumers select the second arm, as does the source build.
  The unrelated declaration order does not change the constructor number or
  match result.
- why: the constructor identity is derived from package identity and its
  saved symbol, not its position in a program-local table.

### runtime/native-library/data-values-constructor-order-shape-mismatch

- promise class: durable invariant.
- spec: §49 §§3.1, 6, 7.4.
- given: start with an accepted old-order fixture. Build a coherent
  reordered archive, companion, saved export, and pin as a positive control.
  Then use the reordered archive and companion with the old saved export and
  its matching digest bound in that companion. Pin the supplied companion
  and keep earlier checks valid.
- expect: the coherent new-order control is accepted. The mixed fixture is
  refused at step 4 with a shape mismatch: its type string describes the
  reordered family, but re-admission of the old saved export yields the
  original order.
- why: the shape check must compare the companion's type string with the
  re-admitted declaration, not only check that each artifact is internally
  well-formed.

### runtime/native-library/data-values-new-companion-old-pin-refused

- promise class: durable invariant.
- spec: §49 §§2.1, 6, 7.4.
- given: start with an accepted old-order library under its matching pin.
  Replace it with a coherent new archive and companion for the reordered
  family, while retaining the old consumer pin.
- expect: the old-order control is accepted. The new library is refused at
  step 2 as a companion mismatch.
- why: the refreshed new companion and archive do not match the consumer's
  independently held old pin.

### runtime/native-library/data-values-saved-export-swap-refused

- promise class: durable invariant.
- spec: §49 §§2.1, 6, 7.4.
- given: start with an accepted new-order fixture. Retain its matching
  companion and pin, but exchange only the saved export for the old-order
  file. Keep the companion's saved-export digest unchanged.
- expect: the original fixture is accepted. The exchanged file is refused
  at step 3 as a saved-export digest mismatch, before the type-shape check.
- why: this isolates saved-export binding from the later constructor-order
  comparison.

### runtime/native-library/data-values-consistent-constructor-reorder-accepted

- promise class: durable invariant.
- spec: §49 §§3.1, 6, 7.4.
- given: rebuild the archive, companion, saved export, and consumer pin
  consistently after changing the constructor order.
- expect: accept the linked library. A consistent constructor reorder is
  not itself prohibited.
- why: the refusal cases distinguish stale or mismatched inputs; they do
  not freeze a provider's source order across a coherent rebuild.

## Canonical identity and type-shape inputs

### runtime/native-library/data-values-native-name-scheme-v2

- promise class: normative compatibility vector.
- spec: §49 §§2, 3, 6.
- given: use a fixed v8 library fixture with one `Int → Int` export. Derive
  the expected native name independently from §3's complete preimage,
  including name-scheme version 2, profile `ken-library-static-v1`, and the
  whole field-table digest. For the negative, replace only the recorded name
  with scheme 1, then recompute the companion hash and request pin.
- expect: the recorded name is `ken_lib_v1_` plus 64 lowercase hex digits;
  the consumer accepts the independently derived name. The pinned scheme-1
  variant is refused at step 6 as an export-binding mismatch.
- why: companion version 8, profile version 1, and name-scheme version 2
  identify different parts of the contract.

### runtime/native-library/data-values-type-table-canonical-order

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6.
- given: construct a malformed v8 companion with two type-table entries
  sharing one public name but carrying distinct saved symbols. Use the
  canonical hash and pin computed after sorting by public-name bytes, then
  by the byte order of canonical symbol encodings. Present the entries in
  both orders; include a unique-name control with all other fields valid.
- expect: both permutations pass step 1 using the same companion hash. Each
  duplicate-name table refuses at step 4 as invalid; the unique-name control
  is accepted.
- why: the hash has a deterministic tie-break before step 4 rejects duplicate
  public names.

### runtime/native-library/data-values-type-shape-counts-support-families

- promise class: normative compatibility vector.
- spec: §49 §3.1; §46 §1.3.
- given: export `Vec Int n` from a family with type parameter `A` and an
  `Int` index `n`. Its saved `data` group contains a generated support family
  for `A`. Supply the
  independently computed type string for that family reach, including the
  support family. Pair it with a valid companion whose type string omits
  that declaration; refresh each envelope hash and pin.
- expect: accept the correctly counted shape. Refuse the omitted-support
  variant at step 4 as a type-shape mismatch.
- why: generated support families are declarations in the reached set.

### runtime/native-library/data-values-type-shape-does-not-count-literal

- promise class: normative compatibility vector.
- spec: §49 §3.1; §46 §1.3.
- given: Define the text constant and indexed family, then export `f`:

  ```ken
  const plain : String = "plain"

  pub data Mark (a : Type) : (s : String) → Type where {
    Plain : (_ : a) -> Mark a plain;
    Other : (s : String) -> (_ : Int) -> Mark a s
  }

  pub fn f (s : String) (m : Mark Bool s) : Int = (0 : Int)
  ```

  The saved export has a literal-table entry for `String "plain"`, and
  `plain` is a reached declaration through the `Plain` constructor target.
  The type string encodes `Bool` as the family type argument; the `String`
  index value is omitted from the family-application encoding. Supply the
  independently computed type string whose declaration set contains
  `Mark`, its generated support family, the prelude `Int` and `String`
  identities, and `plain`, but not the literal-table entry as an extra
  declaration. Pair it with an otherwise identical companion whose
  type string adds the literal symbol as an extra reached entry. Keep the
  source, saved export, archive and provider semantic hash fixed; recompute
  the companion hash and pin for each type string.
- expect: accept the correctly computed shape. Refuse the literal-counted
  variant at step 4 as a type-shape mismatch.
- why: the source constant `plain` is a reached declaration, but its text
  literal is a separate `String` literal-table entry, not another declaration
  in the type-shape reach count. An `Int` literal in a term would not exercise
  this table boundary. The provider semantic hash is held fixed; this case
  does not test its sensitivity to text-constant values.

### runtime/native-library/data-values-type-shape-excludes-export-body

- promise class: durable invariant.
- spec: §49 §3.1; §46 §1.3.
- given: build two v8 versions of one package with the same exported
  `Vec Int n` type and saved family declarations, but different function
  bodies. One body reaches an additional helper not reachable from `Vec`.
  Derive each type string from the family reach; keep each companion and pin
  valid.
- expect: both type strings are identical, and both imports pass step 4.
- why: the type-shape reach begins at the family, not at the exported
  function body.

## Applied pair names

### runtime/native-library/data-values-applied-pair-name-is-compiled-here

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6; §33 §1; §32 §3.
- given: define transparent type-level constant
  `const Two (a : Type) : Type = (_ : a) × a`, alias `def Mine = Two Int`,
  the bare pair alias `def PairInt = (_ : Int) × Int`, and
  `const Same (a : Type) : Type = a`. A library exports a function with
  type `Mine → Int` that returns the first pair field, a function with
  shape `Int → PairInt` that returns `(n, n)`, and
  `same : Int → Same Int` with body `n`. The corresponding
  consumer uses `Mine` and `PairInt` values and calls all three functions.
  For `n = 5`, both source and library calls to `Mine → Int` return `5`.
  Compare with the same program built against the library's source. Keep
  the version-8 companion, hashes, and pin valid.
- expect: the `Int → PairInt` and `Int → Same Int` functions are in
  the first table. The `Mine → Int` function is in the second table with
  no native name. Both source and library builds succeed; `Mine → Int`
  returns `5` for the `Mine` pair value `(5, 5)`. `Mine` is available
  to the consumer from the second-table root.
- why: a pair behind an applied type-level name is not a first-table
  shape, but a body with no producer refusal can be compiled from its
  saved export in the consumer. `PairInt` remains an admitted first-table
  control.

## Provenance

Clean-room provenance is first-party: the Steward's frame
`docs/program/issues/SPEC-NATIVE-LIBRARY-DATA-VALUES.md`, earlier data-value
ruling `evt_34w5wz2d3cph6`, applied-pair ruling `evt_7ed7pfhr1dwc9`, and the
v8 Chapter 49 text at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`. The second-table outcomes
follow the generic-export ruling `evt_76dsgfq2q9f9b`. The v4 applied-pair
refusal is superseded by this text. No external references, `local/refs`, or
copyleft material were consulted.
