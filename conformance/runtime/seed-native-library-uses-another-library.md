# Native library dependencies — seed cases

Format: `../README.md`.
Spec: Chapter 46 §1.3 and Chapter 49 §§2.2, 2.3, 3.2, 4, 5, 6,
7.1, 7.3, and 7.5 at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`.
Ruling: Architect `evt_4k6bdr1v912hv` §§1, 3–8; amended AC-2:
Steward `evt_6r8hjtq0pms76`.

These are authored expectations, not execution results. Positive library
fixtures use v8 `ken-library-static-v1` companions; version 0 through 7
refusal is in `seed-native-library-data-values.md`. For each of the nine
source-equivalence rows, compare the same program built from the libraries'
source with the program built from the pinned archives, companions, and saved
exports. The build request supplies dependencies before dependents even when
the program source imports fewer libraries. Source imports and request pins
are separate: no library is discovered by source import.

For each changed-companion refusal, keep the archive and saved exports
fixed unless the row says otherwise. Recompute `companion_hash` and the
independent request pin after changing a companion. Keep preceding checks
valid so the stated step is the first refusal. Each pre-link refusal leaves
no output directory and does not invoke the linker.

## Source-equivalence rows

### runtime/native-library/two-calls-library-plan-match-source

- promise class: durable invariant.
- spec: §49 §§5, 6, 7.5.
- given: L exports `plan : Int → Int`; U exports `two`, whose body calls
  `L.plan` twice. Compare a program whose source imports only U with one
  whose source imports both L and U. Both requests name L before U.
- expect: Both library builds and both program builds accept and return
  the same result as the single-graph source build.
- controls: Keep the program body and the pinned L and U fixed while
  varying only whether its source imports U alone or both L and U. The
  source graph is the positive control for each.
- why: U's archive may refer to L's native export without containing its
  code; the final request supplies L explicitly.

### runtime/native-library/library-type-crosses-through-dependent-library

- promise class: durable invariant.
- spec: §46 §1.3; §49 §§2.3, 3.2, 6, 7.4, 7.5.
- given: L's root module defines and exports `Token` with two
  constructors. Make both constructor forms in L, pass a token through U
  and read it in L, match an L-made token in U, and match a U-made token
  in the program.
- expect: Both constructors remain distinguishable at every crossing and
  all results match the source build. If L's own saved name is
  `source::Token`, U's saved files use `source::library:L::Token` for
  the imported declaration, with the same component on its constructors
  and support declarations. Its identity is not recreated from U's
  import spelling.
- controls: Use both constructors at each boundary and keep each side's
  local type/use control. A same-spelled, independently declared Token is
  not a positive control for the shared library identity.
- why: The saved name makes L's checked declaration available under one
  reserved identity across U and the final consumer.

### runtime/native-library/two-dependent-libraries-share-library-type

- promise class: durable invariant.
- spec: §46 §1.3; §49 §§2.3, 3.2, 6, 7.5.
- given: U1 and U2 both use L. A token returned by one is passed to the
  other, and each distinguishes both constructors. Compare with the
  source build where the same L declaration is shared.
- expect: The token is accepted as the same checked type by both
  dependents; both arms and results agree with source.
- controls: Each U has an independent source-equivalent call to L. The
  cross-U transfer distinguishes one shared L identity from two copies.
- why: Each dependent's saved closure refers to L's existing identity,
  rather than admitting a fresh type with the same spelling.

### runtime/native-library/transitive-library-request-matches-source

- promise class: durable invariant.
- spec: §49 §§2.2, 6, 7.5.
- given: K is used by L, and L is used by U. The program source imports
  only U; its library request names K, L, and U in that order.
- expect: The separate build accepts and agrees with the source build.
  U's dependency pins and the final request account for every prerequisite
  in order.
- controls: Compare with the corresponding single-graph source program.
  Keep K, L, and U supplied in dependency order; the L/U omission and
  ordering controls are in the refusal cases below.
- why: A library request carries the transitive build closure explicitly.

### runtime/native-library/library-module-references-use-local-bound-name

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.5.
- given: U uses L's `make` and `good` on `Some.Kind`, although `Kind` is
  absent from U's export types. Compare three source-equivalent cases: U
  imports and matches `Kind` while the program does and does not import
  `Some.Kind`; then U has no direct import and composes `good (make n)`.
- expect: All cases agree with source. For a reused declaration, its own
  name and constructor names come from the applicable module or library
  table. Other references use the name under which U's files already
  bound their checked identity. Thus the reference in U may be
  `source::Some::Kind::Kind` while L's table names the same identity
  `source::library:L::Some::Kind::Kind`; this difference is not a
  disagreement.
- controls: The with/without program-import pair holds the library
  declarations fixed and varies only whether the program has loaded the
  file module. The U-without-import case checks the library-provided
  module reach.
- why: Module reach includes dependencies reached through another
  library's exported declarations, not only U's export types. Canonical
  comparison uses the established binding in U's files for non-root
  references.

### runtime/native-library/reused-record-field-name-matches-source

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.5.
- given: L defines and exports a record with named fields. U uses an L
  export that reads or returns that record; the program also reads a field
  by name.
- expect: Both projections use the same ordered field names and agree
  with source. The field identity remains the one supplied by L.
- controls: Read the same field in U and in the program. Use a record with
  distinguishable field values so swapping names changes the observation.
- why: Reusing a record declaration also reuses its field metadata; equal
  checked declaration bytes alone do not establish field-name equality.

### runtime/native-library/effectful-library-export-compiles-where-used

- promise class: durable invariant.
- spec: §49 §§4.1, 5, 7.5.
- given: L exports a function that writes to the console and has no
  first-table native name. U calls it; compare the linked build with the
  source build.
- expect: Both produce the same observable output. The effectful body is
  compiled where used in U or the program, under the ordinary Local-code
  rules; it is not claimed to be linked from L's archive.
- controls: Observe output at the host boundary. A successful build alone
  does not establish the call's behavior.
- why: An export without a native name has no code in L's archive, even
  though U can call its checked body.

### runtime/native-library/higher-order-library-call-does-not-cross-closure

- promise class: durable invariant.
- spec: §49 §§4.3, 5, 7.5.
- given: L exports first-table `plan : Int → Int`. U exports first-table
  `map_plan : List Int → List Int`, whose body uses `map plan` with `plan`
  not fully applied. A program calls `map_plan` with a list containing
  multiple distinguishable integers. Compare the mapped result with the
  single-graph source build.
- expect: The mapped results agree with source. Capture each actual
  adapter invocation using the exact §4.3 call shape: `services`, `args`,
  and `result` inputs, with status out and no additional argument. The
  program-to-U edge has one
  `List Int` carrier argument and result; each U-to-L `plan` edge has one
  `Int` carrier argument and result. The `List Int` input and result
  carriers have `word0` identifying their list nodes in the caller
  activation and `word1 = 0`; each `Int` carrier decodes as `NativeIntV1`
  for the corresponding element. The services pointer is the caller's
  `GeneratedActivationServicesV1` for that activation. No other carrier,
  closure environment, frame, or host-dispatch context appears in the
  boundary record. The `plan` function value stays local to U's `map`
  computation.
- controls: Record every adapter entry's ABI operands and pointed-to
  carrier values. An extra context argument, a non-`List Int`/`Int`
  carrier, or a services pointer other than the caller block must mismatch
  the record even if mapped outputs match. Keep the source and separate
  calls identical; multiple distinct list elements make each `plan`
  result observable.
- why: Equal mapped values alone do not show what crossed the boundary.
  The adapter invocation record is the structural oracle; the result
  comparison separately checks the computation.

### runtime/native-library/theorem-using-library-checks-as-source

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.5.
- given: U exports a theorem whose checked proof uses an export of L.
  Build U from source and from the pinned L companion, then build the
  consumer against U and L.
- expect: Both paths check the theorem against the same declaration and
  report the same audited assumptions. No test observation upgrades the
  theorem or its assumptions to `proved` beyond kernel re-admission.
- controls: Keep the theorem and its dependency fixed between source and
  library builds; the source build is the positive control.
- why: A second-library dependency changes the source of the checked
  declaration, not the kernel's proof or assumption checks.

## One definition and adapter control

### runtime/native-library/library-native-export-is-defined-once

- promise class: durable invariant.
- spec: §49 §§5, 7.1, 7.5; amended AC-2.
- given: Use U's `two` example. Inspect the ordinary U archive for an
  undefined reference to L's `plan` native name and a definition of U's
  `two` native export only; L's archive defines `plan`. Keep the exact
  program object and U archive fixed for the control.
- expect: The ordinary separate build matches source. U's archive does
  not define L's `plan` native name; L's archive provides its single
  definition. Each L native export defined in the final program has one
  definition, not a duplicate in U. Replacing only the `plan` adapter in
  an isolated link harness with a conforming adapter that adds one more
  on each call makes `two` return two more on a fitting input.
- controls: The replaced adapter succeeds with the same ABI and inputs.
  The unchanged program object and U archive isolate whether U uses
  L's returned value rather than recomputing or discarding it.
- why: The code of each export L's archive defines is once in the
  program. Undefined symbols alone do not establish that U uses the
  linked result; the adapter control makes that result observable. The
  replacement is a test harness, not an admissible provider or a proof
  about code generation.

## Pre-link dependency refusals

Each case starts from the corresponding valid pinned fixtures. Refuse
before link and leave no output directory.

### runtime/native-library/rebuilt-library-pin-mismatch

- promise class: durable invariant.
- spec: §49 §6; §49 §7.5.
- given: Rebuild L with a different body and its own valid companion and
  pin. Keep U pinned to its original L.
- expect: Step 2 refuses with `Pin`, naming U, L, and both hashes.
- controls: The original L paired with U's recorded hash is accepted.
- why: A valid new L cannot satisfy U's dependency on the earlier L.

### runtime/native-library/dependents-pinning-different-library-builds

- promise class: durable invariant.
- spec: §49 §6; §49 §7.5.
- given: U1 pins the supplied L; U2 pins another valid build of L. Supply
  one L and request U1 and U2.
- expect: Step 2 refuses U2 with `Pin`, naming U2, L, and both hashes.
- controls: Supply a matching build for each dependent in separate
  requests; each matching pair is accepted.
- why: One request cannot satisfy dependents pinned to different builds
  of the same module path.

### runtime/native-library/missing-library-requested-before-dependent

- promise class: durable invariant.
- spec: §49 §6; §49 §7.5.
- given: U's valid companion records L, but the final request omits L.
- expect: Step 2 refuses with `Missing` and names U, L, and the recorded
  hash.
- controls: The same request with L supplied before U is accepted.
- why: The consumer does not search for or load an unrequested library.

### runtime/native-library/library-request-after-dependent-refused

- promise class: durable invariant.
- spec: §49 §6; §49 §7.5.
- given: U's valid companion records L, but the request names U before L.
- expect: Step 2 refuses with `Order` and advises naming L before U.
- controls: The otherwise identical L-before-U request is accepted.
- why: A dependency must already be supplied when U is processed.

### runtime/native-library/library-plan-disagreement-refused-at-reuse

- promise class: durable invariant.
- spec: §49 §6; §49 §7.5.
- given: U was built against another `plan`. Keep U's saved exports and
  archive, change only its `library` entry to the supplied L hash, then
  recompute and pin U's companion.
- expect: Step 3 refuses the reused declaration, naming `two`, `plan`,
  and L; it does not defer the mismatch to the linker.
- controls: U built against the supplied L is accepted with its original
  saved exports and archive.
- why: Matching a rewritten dependency hash does not make U's checked
  saved closure agree with L's declaration.

### runtime/native-library/unlisted-library-group-refused

- promise class: durable invariant.
- spec: §49 §6; §49 §7.5.
- given: Remove U's `library` entry for L, recompute and pin U's
  companion, and still request L before U.
- expect: Step 3 refuses the saved group as belonging to a library U does
  not list.
- controls: U with its correct L entry and the same L-before-U request is
  accepted.
- why: The reader cannot take an existing library group unless U's
  companion names that provider.

### runtime/native-library/malformed-library-dependency-length-refused

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6, 7.5.
- given: Change only L's dependency entry content in U's companion to 31
  octets; recompute U's companion hash and independent pin.
- expect: Step 1 refuses the malformed `library` entry as an invalid
  companion/profile.
- controls: The valid 32-octet hash is accepted; all other bytes are held
  fixed.
- why: The dependency content is exactly the raw 32-octet companion hash.

### runtime/native-library/runtime-unit-library-symbol-allowlist

- promise class: durable invariant.
- spec: §49 §§5, 6, 7.5.
- given: In a focused runtime library-admission unit fixture, use the
  same archive undefined native name of L with L present in the validated
  library allowlist and absent from it. In the second variant, only the
  final request supplies L.
- expect: The listed name is allowed. The unlisted name is refused at
  step 6, before link, despite being resolvable in the final request.
- controls: Keep the archive, symbol, and profile imports fixed; vary
  only whether the provider is listed by the companion.
- why: Linker resolvability cannot replace the companion's dependency
  allowlist. This is the required unit row, not a report that it ran.

## Trust report

### runtime/native-library/dependency-trust-report-includes-unimported-library

- promise class: durable invariant.
- spec: §49 §7.3.
- given: Build a program whose source imports only U, with L in the
  request before U. Give an export of L a reached prelude assumption.
- expect: Under Checked package facts, the report lists L's exports and
  audited assumptions despite the source importing only U. It labels each
  export according to its table, includes the `assumes` line for the
  reached prelude assumption, and includes
  `U: built with the library L, companion_hash <a>` with L's validated
  hash. The Tested native behavior lane covers linked exports, not
  locally compiled bodies.
- controls: A source importing both L and U produces the same report
  facts for the same request and companions.
- why: Report population follows the library request and checked
  dependencies, not the source import list.

## Mutation obligations

These are authored mutation expectations, not reports of executed mutants.

### runtime/native-library/library-saved-names-preserve-type-identity

- promise class: discriminating.
- spec: §46 §1.3; §49 §§3.2, 6, 7.5.
- given: Run the `Token` crossing row with a consumer variant that omits
  the reserved `library:L` saved-name component for declarations imported
  from L.
- expect: The unchanged cross-boundary type-use assertion fails with a
  two-types refusal naming the distinct `Token` origins. Restoring the
  library-bound name returns the source-equivalent result.
- controls: Use the same two constructor values and the same source
  program; vary only the imported-library saved-name rule.
- why: A library import must retain L's checked identity instead of
  receiving a fresh or colliding source identity.

### runtime/native-library/module-population-includes-library-reach

- promise class: discriminating.
- spec: §49 §§2.3, 6, 7.5.
- given: Run the `Some.Kind` row with a consumer variant whose `module`
  population is derived only from export type reach, omitting the
  additional reach through declarations of another library.
- expect: The unchanged case with U's own file-module import fails to
  reuse the shared declaration; the source-equivalence assertion fails.
- controls: The full population passes the same `Some.Kind` variants,
  including the U-without-import case.
- why: The module population includes both export-type reach and the
  closure reached through another library's declarations in the exports'
  type/body reach.

### runtime/native-library/dependency-hash-is-checked

- promise class: discriminating.
- spec: §49 §6; §49 §7.5.
- given: Run the rebuilt-L pin-mismatch case with a consumer variant that
  does not compare the supplied companion hash with U's recorded
  dependency hash.
- expect: The unchanged Step 2 `Pin` assertion fails; the mutant admits
  the wrong L instead of naming U, L, and both hashes.
- controls: The matching original-L pair remains accepted.
- why: A pin must guard the selected library build, not merely a
  well-formed library request.

### runtime/native-library/library-constructor-numbers-use-imported-library

- promise class: discriminating.
- spec: §49 §§3.2, 6, 7.4, 7.5.
- given: Run the `Token` crossing row with a consumer variant that uses
  `ImportedLibraries::default()` when deriving U's constructor digests.
- expect: The unchanged match assertion fails because the imported
  constructor has another number and the match traps.
- controls: Derive U's numbers with the supplied libraries and require
  both constructor arms to match source.
- why: Constructor identity for an imported library declaration must use
  the library identity, not a default empty library set.

### runtime/native-library/take-of-rejects-unlisted-library

- promise class: discriminating.
- spec: §49 §6; §49 §7.5.
- given: Run the omitted-library-entry refusal with a consumer variant
  that does not check whether `take_of`'s provider is listed by U's
  companion.
- expect: The unchanged Step 3 refusal assertion fails because the
  library group is taken despite the missing dependency entry.
- controls: Keep the valid entry case accepted and require the
  omitted-entry case to refuse before link.
- why: A saved group belonging to L cannot be taken solely because L is
  present somewhere in the final request.

## Provenance and evidence boundary

First-party provenance: Architect ruling `evt_4k6bdr1v912hv` §8, amended
AC-2 `evt_6r8hjtq0pms76`, Chapter 46 §1.3, Chapter 49 at exact Spec tip
`a145116f25a271ee291c6b9d9e99ede211090dc0`, and first principles. No external
references or `local/refs` were consulted; there was no reference contact.
These are authored expectations. No tests, builds, runtime execution, CI, or
official conformance-runner results are claimed.
