# Native library data values — seed cases

Format: `../README.md`.
Spec: Chapter 49 §§2–7.4, Chapter 47 §1, and Chapter 46 §1.3 at exact
text tip `183663abd9b91e0666a283293b59893bb3b4061a`.

## Scope and evidence boundary

This seed covers Chapter 49 §7.4 data values, §4.1 applied-pair shape
refusal, §4.2 erasure, the `Float` shape and version refusals, constructor
identity and order, canonical type and companion inputs, and native-name
scheme 2. The companion version is 4; it selects `ken-library-static-v1`.
Versions 0, 1, 2 and 3 are refused. The saved-export format remains v0.

The companion-version expectations follow the current Chapter 49 text and
Architect approvals `evt_7dbyssz5crmnx` and `evt_19c8eakqdmpj7`. The
applied-pair expectation follows ruling `evt_7ed7pfhr1dwc9`. These are
contract expectations, not conformance-run results. CV ran no suite tests or
official conformance runner.
Focused `native-build` probes on
runtime candidate `d6ae56079` refused applied `Two Int` and wrapped `Mine`
with E0075; the bare `PairInt` and applied non-pair `Same Int` controls built.
The ruling's `def Two (a : Type)` shorthand did not parse, so the seed uses a
checked `const` type-level function instead. E0075 is not the profile-specific
refusal and is not pinned by these cases.

Value observations compare accepted calls with the corresponding
single-graph build from source. Admission-only cases assert only the stated
acceptance or refusal. Do not pin diagnostics, ABI details, or implementation
behavior beyond the stated Chapter 49 observations.

## Version transition

### runtime/native-library/data-values-companion-version-gate

- promise class: normative compatibility vector.
- spec: §49 §§2, 6.
- given: independently pin each well-formed companion. Use one v4 companion
  selecting `ken-library-static-v1` and one each of v0, v1, v2, and v3. Each
  companion hash and its request pin agree; every other field is internally
  consistent for its stated version.
- expect: the v4 companion passes step 1. The v0, v1, v2, and v3
  companions are refused at step 1 as invalid companion/profile. No old
  version falls back to source or to a prior companion interpretation.
- why: the data-value contract has one current companion version, distinct
  from name-scheme version 2. A matching pin does not make an old
  version admissible; changing these version values requires a spec revision.

### runtime/native-library/data-values-float-export-refused

- promise class: normative compatibility vector.
- spec: §49 §§4.1, 6, 7.2.
- given: start with an accepted v4 fixture for an `Int → Int` export. Use a
  corresponding v4 fixture whose checked export shape is `Float → Int`;
  regenerate its companion, archive, hashes, and request pin; all checks
  other than shape admission are valid.
- expect: the `Int → Int` control is accepted. The `Float → Int` export is
  refused at step 4 as an unsupported shape before linking.
- why: `Float` is outside the profile's admitted type set. The control
  distinguishes this shape refusal from rejecting all exports.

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
- given: two libraries independently declare a type with the same spelling
  and a constructor with the same spelling. A consumer imports both types,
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

### runtime/native-library/data-values-function-field-producer-refused

- promise class: durable invariant.
- spec: §49 §§4.1, 7.4.
- given: in one library, try to export a function using an admitted family
  with an `Int` field, and a corresponding function using a family whose
  field is a function.
- expect: the `Int`-field export is accepted. The producer refuses the
  function-field export.
- why: the positive control distinguishes the shape refusal from a blanket
  producer refusal; function fields are outside the admitted closure.

### runtime/native-library/data-values-function-field-consumer-refused

- promise class: durable invariant.
- spec: §49 §§4.1, 6, 7.4.
- given: start with a valid companion for an export whose family has an
  `Int` field; keep its archive and pin valid as the control. Then present a
  well-formed, pinned companion whose re-admitted export uses a family with
  a function-valued field, keeping earlier checks valid.
- expect: the control is accepted. The consumer refuses the function-field
  shape at step 4 before linking.
- why: the accepted control distinguishes shape checking from blanket
  consumer refusal; the failure is not a linker result.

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
- given: use a fixed v4 library fixture with one `Int → Int` export. Derive
  the expected native name independently from §3's complete preimage,
  including name-scheme version 2, profile `ken-library-static-v1`, and the
  whole field-table digest. For the negative, replace only the recorded name
  with scheme 1, then recompute the companion hash and request pin.
- expect: the recorded name is `ken_lib_v1_` plus 64 lowercase hex digits;
  the consumer accepts the independently derived name. The pinned scheme-1
  variant is refused at step 6 as an export-binding mismatch.
- why: companion version 4, profile version 1, and name-scheme version 2
  identify different parts of the contract.

### runtime/native-library/data-values-type-table-canonical-order

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6.
- given: construct a malformed v4 companion with two type-table entries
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
- given: build two v4 versions of one package with the same exported
  `Vec Int n` type and saved family declarations, but different function
  bodies. One body reaches an additional helper not reachable from `Vec`.
  Derive each type string from the family reach; keep each companion and pin
  valid.
- expect: both type strings are identical, and both imports pass step 4.
- why: the type-shape reach begins at the family, not at the exported
  function body.

## Applied pair names

### runtime/native-library/data-values-applied-pair-name-refused

- promise class: durable invariant.
- spec: §49 §§4.1, 6; §33 §1; §32 §3.
- given: define transparent type-level constants
  `const Two : (a : Type) → Type = λ a. (_ : a) × a` and
  `const Same : (a : Type) → Type = λ a. a`, a bare alias
  `def Mine = Two Int`, and a bare pair alias
  `def PairInt = (_ : Int) × Int`. In separate v4 provider fixtures, export
  functions with the same pair body `(n, n)` for `Two Int`, `Mine`, and
  `PairInt`; also export `same (n : Int) : Same Int = n`. Keep all other
  profile and ABI conditions valid. For consumer checks, supply corresponding
  structurally valid, pinned v4 companion/archive/saved-export fixtures with
  consistent hashes, symbols, and ABI bindings; the applied-name exports are
  supplied as saved-export inputs, not emitted by the provider.
- expect: both provider and consumer accept the `PairInt` and `Same Int`
  controls. The provider refuses `Two Int` and `Mine` before emitting a
  linkable library. The consumer refuses those applied-pair shapes at step 4
  before linking. Do not pin a diagnostic code, message, or span.
- why: the pair and its `Int` parts are unchanged; only the unfolding path
  includes an applied name. `Mine` tests a bare wrapper around the applied
  step, while `Same Int` shows that applied non-pair types remain admitted.
  The separate proof-second row remains admitted.

## Provenance

Clean-room provenance is first-party: the Steward's frame
`docs/program/issues/SPEC-NATIVE-LIBRARY-DATA-VALUES.md`, version-2 text
`07905719c872c5770be5e39e0c7ea685baa2c1ab` on approved fixity base
`067b22652f76cbf4e900c7505a9760c878416cf0`, Architect rulings
`evt_6tv2n9r6bnjnm`, `evt_34w5wz2d3cph6`, and `evt_7ed7pfhr1dwc9`, and
applied-pair text tip `9498fcf143a2f5134b51ab06efc2962692301097`. Original
seed commit `b6de816a03d86bc8e9802cdae9c6e8f758f5afd2` replays unchanged in
`079`; this review adds canonical-input and applied-pair cases. No external
references, `local/refs`, or copyleft material were consulted.
