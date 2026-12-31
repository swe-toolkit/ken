# Native library sharing of catalog types — conformance seed

Format: `../README.md`.
Spec: Chapter 49 §§2.2, 2.3, 3.2, 6, and 7.4 at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`.
Rulings: `evt_wmw3fcef35q8` and Architect `evt_4ek9yjhjecebv`.

These are authored expectations, not execution results. The fixtures compare
accepted library calls with the corresponding single-graph source build.
Only Ken's first-party spec and catalog are used.

## Sharing file-module declarations

### runtime/native-library/catalog-module-shares-with-program

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: L exports `good : Validation Int Int → Int`, using the public
  data family `Validation` from file module `Data.Sums.Validation`. It
  returns the `Valid` payload and returns `0` for `Invalid`. M imports
  `Data.Sums.Validation`, constructs both `Valid Int Int 7` and
  `Invalid Int Int 3`, and calls `good`. Keep all effects and module
  entries valid and pinned.
- expect: the linked results are `7` and `0`, matching the source build.
  The program and library use the same checked identities for `Validation`,
  `Valid`, and `Invalid`.
- why: a declaration from the same file module is reused, not admitted as a
  second type with a coincidentally equal spelling.

### runtime/native-library/catalog-module-reach-is-transitive

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: repeat the preceding fixture, but M imports a file module
  `Data.ValidationFacade` that imports and republishes
  `Data.Sums.Validation`; M does not import `Data.Sums.Validation` directly.
  Keep the `module` entry path for `Validation` as
  `Data.Sums.Validation`, not `Data.ValidationFacade`.
- expect: the source and library builds still agree on both constructor
  arms and `good (Valid Int Int 7)` still gives `7`.
- why: module reach follows the source import graph, not only direct imports.

### runtime/native-library/two-archives-share-catalog-module

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: linked library A exports `make`, returning a value of
  `Validation Int Int` from `Data.Sums.Validation`. Linked library B exports
  `read`, accepting that type and distinguishing `Valid` from `Invalid`.
  Compare with source builds both when M imports the file module and when M
  does not import it.
- expect: A's value is accepted by B in both cases; results match the
  corresponding source builds and both constructor arms remain distinct.
- why: the first library supplies the module identity and the later library
  reuses it, with or without a program-side module already loaded.

### runtime/native-library/two-archives-share-input-chunk

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: use the preceding two-archive arrangement with values of
  `InputChunk` from `Capability.System.IO`; A makes the value and B reads
  it. Compare source and linked builds, with and without M's own import of
  `Capability.System.IO`.
- expect: both constructor arms and results agree with source in all four
  builds.
- why: a type reached through a file module crosses the same archive seam
  as an ordinary catalog data family.

### runtime/native-library/reused-module-rejects-added-constructor

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: start with an accepted fixture where the program and L use the
  same `Data.Sums.Validation`. For a fresh provider catalog, add one
  constructor to the reached family. Rebuild its saved exports and archive,
  declaration and module entries, companion hash, and independent pin; keep
  the consumer catalog unchanged.
- expect: the unchanged pair is accepted. The changed pair is refused at
  step 3 before linking, naming the differing declaration.
- why: a module entry does not make different canonical declarations the
  same type.

### runtime/native-library/reused-module-rejects-exchanged-constructors

- spec: §49 §6; §49 §7.4.
- promise class: durable invariant.
- given: start with an accepted reached family having two constructors
  with the same field types. In a fresh catalog, exchange their declaration
  order without changing their names or fields. Rebuild and repin every
  provider artifact; keep the consumer declaration fixed.
- expect: the unchanged control is accepted. The exchanged declarations
  are refused at step 3 before linking, even though the constructors have
  equal shapes.
- why: comparison uses the existing declaration's constructor names and
  order, not names assigned by position from the incoming file.

### runtime/native-library/reused-module-checks-record-field-names

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: L and M reach the same `Point` record from one file module. The
  record has two `Int` fields, `x` and `y`. In a fresh provider catalog,
  exchange only the field names; keep declaration octets and all other
  fields equal. Recompute the field table, companion hash, and pin.
- expect: the unchanged control is accepted. The field-name variant is
  refused at step 4 before linking as a reused-declaration metadata
  disagreement.
- why: checked declaration octets do not contain ordered record field
  names.

### runtime/native-library/reused-module-checks-effect-metadata

- spec: §49 §§2.2, 2.3, 6, 7.4; §36 §1.
- promise class: durable invariant.
- given: L and M reach a record `Ops` from one file module; its `op` field
  has type `Int →[Console] Int`. In a fresh provider catalog, change only
  that carried row to the empty row. Keep saved symbols, declaration
  octets, and all other table fields fixed; recompute the `effects` entry,
  companion hash, and pin.
- expect: the unchanged control is accepted. The changed carried row is
  refused at step 4 before linking as a reused-declaration metadata
  disagreement.
- why: effect metadata is not recovered from checked declaration octets.

### runtime/native-library/body-only-catalog-declaration-stays-local

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: the catalogs for L and M differ only in a helper function body
  from `Data.Sums.Utility`. L's exported `f : Int → Int` calls that helper
  in its body, but neither its declared type nor any reached type mentions
  the helper. M also calls its own `Utility.step` directly. Compare each
  library build with its corresponding source build.
- expect: both builds succeed. The library export and M's direct call
  produce their respective distinguishable answers, matching source.
- why: body-only reach does not add a module entry or share that
  declaration.

### runtime/native-library/second-library-names-first-origin

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: libraries A and B use different declarations of the same reached
  catalog type. M does not import that module. Give A and B valid
  `module` entries and complete pinned companions, then request A before B.
- expect: A is admitted; B is refused at step 3 before linking. The
  diagnostic names the differing qualified declaration and says its
  existing identity came from library A.
- why: the second library is compared against the first declaration
  already installed in the consumer.

### runtime/native-library/own-source-same-name-reports-both-origins

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: L defines `Token` in its own source and exports a function that
  accepts `Token`. M defines its own `Token` with the same spelling and
  shape, then passes its value to L's function.
- expect: the build reports K0004 and includes the line
  `Token of the library L and Token of this program are two types`.
- why: same-spelled library-own-source and program declarations remain
  distinct and diagnostics name both origins.

### runtime/native-library/inline-module-does-not-share-with-file-module

- spec: §49 §§2.3, 3.2, 6, 7.4; §33 §§3, 4.
- promise class: durable invariant.
- given: T's own source declares a type in an inline module. M loads a
  file module whose type has the same saved-symbol shape and canonical
  declaration content. T's inline declaration has no `module` entry. Try
  to pass M's value where T's type is required, with positive controls
  that use each type on its own side.
- expect: both local controls succeed. The cross-type use fails; no
  module identity is inferred from matching symbol shape or content.
- why: an inline module is not a file module and does not authorize
  sharing.

### runtime/native-library/module-entry-exact-population

- spec: §49 §§2.2, 2.3, 6.
- promise class: durable invariant.
- given: start from an accepted v8 fixture whose first-table and
  second-table exports each have declared types reaching file-module
  declarations; the second-table type also reaches a private declaration.
  M loads each true declaring module, including `Data.Sums.Validation`.
  Keep one module entry per saved symbol even when both roots reach it.
  Make independent variants that omit the private declaration's module
  entry, add an entry for an unrelated declaration, shorten the path to
  `Data.Sums` when the declaring file module is `Data.Sums.Validation`, or
  change a file-module data type or definition's path to a well-formed
  dotted path that is not a proper prefix of its saved symbol. Recompute
  each hash and pin.
- expect: the baseline is accepted. An omitted or unrelated entry is
  refused as an invalid population. The shortened prefix path is refused
  at step 4 with both module origins named; the non-prefix data-type or
  definition path is refused by the prefix rule.
- why: every reached non-prelude declaration needs its exact declaring
  file-module path. Only instances and proposition-typed declarations are
  exempt from the prefix rule; unrelated declarations and other paths are
  not admitted.

### runtime/native-library/module-entry-instance-origin-is-not-symbol-prefix

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: In a valid v8 companion, `Algorithm.Searching.OrderedSearch`
  declares `ListMembership` and its `Membership (ListMembership a)`
  instance. The instance's saved symbol is under the class identity in
  `Core.Classes.Membership`, while
  its `module` entry names `Algorithm.Searching.OrderedSearch`. L exports
  a function that calls the `Membership` method for `ListMembership Bool`,
  resolving to this instance. M loads the file module, constructs a
  `ListMembership Bool` value containing `[False, True]`, and asks
  membership of `True` through L. Keep all other v8 entries valid and
  complete, with matching hashes and pins.
- expect: the library is admitted and the result is `True`, matching the
  source build.
- why: an instance entry may name the file module that declares the
  instance even when that path is not a prefix of its class-derived symbol.

### runtime/native-library/module-entry-proof-origin-is-not-symbol-prefix

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: In a valid v8 companion, L imports `Data.Collections.Derived`
  and exports a public theorem whose proof uses attached proof
  `list_append::assoc`. The proof's saved
  symbol is under `Data.Collections.List.list_append`, but its declaration
  and `module` entry path are `Data.Collections.Derived`. M loads that file
  module and uses L's theorem in a proposition. Keep all other v8 entries
  valid and complete, with matching hashes and pins.
- expect: the library is admitted and the theorem is accepted, matching the
  source build.
- why: an attached proof has a proposition type and is named after its
  subject; its declaring module path need not prefix the saved symbol.

### runtime/native-library/module-entry-wrong-path-names-both-origins

- spec: §49 §6; §49 §7.4.
- promise class: durable invariant.
- given: start from the accepted instance and attached-proof fixtures
  above, and the `Kind` data-type fixture with `Kind` declared in
  `Some.Kind`. In separate variants, change only the `module` entry path
  for the instance to `Other.OrderedSearch`, the proof to `Other.Derived`,
  or `Kind` to the prefix path `Some`. In each program, load the declaration
  from its actual module and repin the changed companion.
- expect: each variant is refused at step 4. The diagnostic names both
  the module claimed by the library and the actual module already loaded
  by the program.
- why: the prefix exception does not authorize a declaration already
  present under a different module identity.

### runtime/native-library/module-entry-other-kind-data-type-stays-refused

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: L's saved closure reaches data type `Kind` from file module
  `Some.Kind`; M loads `Some.Kind`. In a fresh v8 companion, change only
  `Kind`'s `module` entry path to the well-formed path `Other.Kind`, then
  recompute the hash and request pin.
- expect: the variant is refused at step 4 because `Kind` is a data type
  and `Other.Kind` is not its declaring module. The error says
  `Kind: it is no declaration of the module Other.Kind`; the exception
  does not apply.
- controls: the unchanged `Some.Kind` path is accepted.
- why: a data type remains subject to the proper-prefix rule, and a
  wrong-path rejection must not be explained by broadening the exception.

### runtime/native-library/all-library-pins-before-module-reach

- spec: §49 §6.
- promise class: durable invariant.
- given: A is valid but would disagree at step 3 with a module already
  loaded by M. B has a well-formed companion with a stale independent pin.
  Request A before B, keeping both archives and saved exports present. A
  matching B pin is the control for A's step-3 refusal.
- expect: with the matching B pin, A is refused at step 3. With the stale
  B pin, refuse B at step 2 before processing A's module comparison.
- why: steps 1 and 2 run for all supplied libraries before any library's
  remaining admission checks.

### runtime/native-library/module-load-order-refused

- spec: §49 §6; §49 §7.4; §33 §3.2.
- promise class: durable invariant.
- given: source module `Some.X` imports library T. Library B supplies a
  module entry for a declaration of `Some.X`. Request B before T, then
  compare with the otherwise identical request ordered T before B.
- expect: B-before-T is refused when `Some.X` would be loaded later, with
  the advice `Some.X was built into the library B; name the library T,
  which Some.X imports, before B`. T-before-B builds and agrees with
  source.
- why: the consumer loads reachable program modules before the library
  whose imports make them loadable, and does not admit a second copy.

### runtime/native-library/prelude-names-pass-through-type-table

- spec: §49 §§2.3, 6, 7.4.
- promise class: durable invariant.
- given: a library module publicly passes through prelude `Bool` under
  the distinct names `Bool` and `Truth`, its constructor `True`, and
  `readAt`, along with an actual local export. The `--library` request
  names `readAt` and the actual export. M uses `readAt` as its own
  prelude binding to read a file with known contents.
- expect: the producer accepts the request and notes that every program
  has `readAt`. The type table binds the passed names to existing prelude
  symbols; none is an export or has a saved-export file or native name.
  M builds and reads the expected contents using the same prelude identity.
- why: prelude names pass through as bindings, not as library exports.

### runtime/native-library/prelude-type-table-rejects-unavailable-bindings

- spec: §49 §2.3; §49 §6.
- promise class: durable invariant.
- given: start from the accepted prelude pass-through fixture. In separate
  v8 variants, point a type-table name at (a) a well-formed prelude symbol
  absent from the consumer prelude, or (b) a prelude declaration in the
  consumer's `private_ids` set. Recompute each companion hash and pin.
- expect: the accepted fixture builds. Both variants are refused at step 4
  as an invalid type table.
- why: a passed name must resolve to a public declaration of the consumer's
  own prelude.

### runtime/native-library/file-module-constructor-number-shared

- spec: §49 §§3.2, 6, 7.4.
- promise class: durable invariant.
- given: two libraries built with different package identities export a
  function returning the second constructor of the same file-module
  family. Keep the module path and saved constructor symbols fixed, but
  place unrelated declarations before the family in one package input.
  Link each object and match the returned value.
- expect: both objects use the same constructor number and the consumer
  selects the second arm in both builds, matching source.
- why: a file-module constructor uses the module identity case, not the
  provider package identity or declaration order.

## Companion and consumer boundary cases

### runtime/native-library/module-kind-order-is-canonical

- spec: §49 §2.2; §49 §6.
- promise class: normative compatibility vector.
- given: start from a valid v8 declaration table with both `effects` and
  `module` entries for the same saved symbol, in canonical UTF-8 kind
  order. Make fresh variants that reverse those entries or duplicate the
  `module` key. Recompute each companion hash and independent pin; keep all
  other fields valid.
- expect: the original table is accepted. The reversed and duplicate
  variants are refused at step 1 as invalid companion/profile.
- why: distinct kinds may share a symbol, but each (symbol, kind) key is
  unique and the kind bytes break ordering ties.

### runtime/native-library/module-entry-content-is-canonical

- spec: §49 §§2.2, 6.
- promise class: normative compatibility vector.
- given: start from a valid v8 companion whose `module` entry content is
  `enc("Data.Sums.Validation")`. Compare with fresh variants whose content
  has a truncated `enc` length or has a trailing octet. Recompute each
  companion hash and request pin; keep every other field valid. Also
  change the version from 8 to 7 in a separate classless fixture whose
  remaining fields are valid under version 7, then repin.
- expect: the valid v8 fixture is accepted. Each malformed-content
  variant and the v7 variant is refused at step 1 as an invalid
  companion/profile.
- why: version 8 recognizes `module`, but only with its exact canonical
  path encoding; the v7 version is no longer admitted.

### runtime/native-library/catalog-function-is-not-reexported-as-export

- spec: §49 §2.3; §49 §7.4.
- promise class: durable invariant.
- given: L's `--library` request names an actual local export and
  `validation_map`, which L imported from catalog module
  `Data.Sums.Validation` rather than defining in L.
- expect: the local-export-only request is accepted. Adding
  `validation_map` to it is refused by the producer as a catalog-function
  export. M can import `validation_map` from `Data.Sums.Validation`
  directly instead.
- why: only prelude bindings pass through the library type table as
  built-in names; catalog functions keep their own module import.

### runtime/native-library/reused-module-compares-literal-symbols

- spec: §49 §§2.3, 6.
- promise class: durable invariant.
- given: a file module declares an indexed family whose constructor
  result uses a literal index, and a recursive family whose checked group
  includes generated support declarations. Build L and M with the same
  file module but different local declaration order for unrelated items,
  so the literal's producer-local `GlobalId` differs. L returns a value
  that M matches after the library is linked.
- expect: the declarations are reused, the literal is resolved by its
  derived saved symbol, generated support families follow the host
  family's module, and the linked result matches the source build.
- why: group identity includes support families and referenced literals;
  local declaration indices do not identify them.

### runtime/native-library/module-sharing-requires-runtime-abi-v2

- spec: §49 §§3.2, 6.
- promise class: normative compatibility vector.
- given: build the same module-sharing fixture once with
  `LIBRARY_ABI_PROTOCOL` 1 and once with protocol 2; keep each
  companion/archive pair internally matched and all other checks valid.
- expect: protocol 1 is refused at step 6 as an ABI mismatch. Protocol 2
  is accepted and uses the module constructor-number rule.
- why: the constructor identity preimage changes from package identity to
  module identity, so the runtime-support ABI advances to 2.

## Mutation obligations

These are authored mutation obligations, not executed mutant results.

- Remove the prefix exceptions: the accepted instance and attached-proof
  rows must refuse because their valid module paths are not symbol prefixes.
- Apply the exception to every declaration kind: the `Other.Kind` data-type
  row must fail because its expected no-declaration-of-`Other.Kind` diagnostic
  no longer fires.

Checks: 2 fired: module reuse reaches step 3; step-3 declaration identity
and step-4 module-path and metadata refusals are separate. 5 fired: the
`Validation` fixture has its module and `effects` entries; prelude names
have prelude symbols; a module entry carries a path distinct from its saved
symbol. 6 fired: all 16 new §7.4 rows have a case, plus module encoding,
exact path and population, instance and attached-proof path exceptions,
both-origin refusal, the `Other.Kind` data-type discriminator, prelude
symbol refusal and aliases, all-library step ordering, kind-key ordering,
export eligibility, literal/support identity, and ABI-version checks.
