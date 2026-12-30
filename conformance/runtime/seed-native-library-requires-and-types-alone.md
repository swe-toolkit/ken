# Native library premises and standalone types — seed cases

Format: `../README.md`.
Spec basis: Chapter 49 §§2.2, 2.3, 4.1, 6, and 7.3 as composed at
UNION-62 tip `beacaadaaedfbabefc0a8ff3b155c3922af4ee6b` (blob
`1dc2716a64b6f7f4b1ca8022e2eccb93cdb3ca82`), following approved SHARES
text `e0ce001996193675d2df64c6ec9459643f611e3f` (blob
`3b1e21f5f4cd323e68581fdba3e97755750dca7e`); Architect ruling
`evt_4r94010yrm1gn` §6; amended AC-1 `evt_24jx7wk7er4qc`.

This is authored contract coverage, not executed behavior. The Chapter 49
basis is the UNION-62 composite: the approved SHARES text precedes the
REQUIRES changes in that branch. This seed covers the REQUIRES additions
and does not use a scratch composition blob as a candidate.

For each source-equivalence fixture, compare the same consumer source built
once from the library source and once with only the library archive,
companion, and bound saved exports. Compare open obligations by name and
source location, including that neither build has extra or missing entries.
The `g…` numbers inside an obligation statement may differ. A reported open
obligation does not itself refuse the build.

Each changed-companion case begins with a valid fixture. Keep the archive
and saved exports fixed, change only the named companion field, recompute
`companion_hash`, and set the independent request pin to that value. Keep all
preceding checks valid so the expected step is the first failing check.

## Source-equivalence groups

### runtime/native-library/requires-open-obligations-match-source

- promise class: durable invariant.
- spec: §49 §§2.2, 6, 7.3.
- given: L exports `small (n : Int) (x : Int) : Int` with one source
  `requires` premise `Equal Bool (leq_int n x) True`. Build the same C
  from source and against L's library alone. Exercise (a) a call with the
  proof in scope, (b) a call with no proof in scope, and (c) a call in the
  matching arm of `match leq_int n five`.
- expect: Both builds accept and produce the same program results. The
  in-scope proof and matching branch have no open-obligation line in either
  build. The call without a proof builds and reports the same obligation
  name and source location in both builds, with no extra or missing
  obligations.
- controls: The proof-in-scope call is the positive control for obligation
  discharge; the no-proof call makes the obligation observable. The matching
  branch checks the premise at a source site where it is established by the
  branch.
- why: A library call must use the premise counts as a source call does.
  The open obligation is reported, not treated as a build refusal.

### runtime/native-library/requires-multiple-and-explicit-proofs-match-source

- promise class: durable invariant.
- spec: §49 §§2.2, 6, 7.3.
- given: L exports three declarations: a function with two source
  `requires` premises; a function with one value argument, one ordinary
  proof argument, and one source premise; and a `const` with one source
  premise. For each, compare C built from source and against the library
  alone. Exercise calls with the ordinary arguments present and the source
  proofs first out of scope, then in scope.
- expect: The builds accept and return the same results. With two missing
  premises, both report the same two obligation names and locations. With
  an ordinary proof argument present and the source premise missing, both
  report the same single obligation; with the proof in scope, neither
  reports one. The constant likewise has one matching open obligation
  without its proof and none with it.
- controls: The two-premise function distinguishes premise count from a
  single obligation. The explicit proof argument distinguishes written
  proof parameters from inserted premises. Proofs in scope control that
  the rows are discharged rather than merely reported.
- why: `parameters` counts written arguments, including an ordinary proof
  argument; `premises` counts proofs inserted for source `requires`.

### runtime/native-library/types-only-library-matches-source

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 4.1, 6, 7.3.
- given: L exports only type declarations: alias `Num`, `Shape` with
  separately exported constructors `Dot` and `Box`, record `Point`, a
  parameterized data type `Tree a`, and indexed type `Row n`. C names and
  uses each type, constructs and matches the available `Shape` constructors,
  and reads a `Point` field. Compare builds from L's source and from its
  library alone.
- expect: Both builds accept and produce the same observations. The type
  table makes the public type names and exported constructor names
  available; the field table makes `Point`'s field available by name. The
  type-only archive has no members.
- controls: `Shape` constructors and the `Point` field are positive
  controls for names beyond the type roots. The alias, parameterized type,
  and indexed type exercise different reached-type forms.
- why: An exported type is installed through the type table; type exports
  have no code and do not create archive members.

### runtime/native-library/type-export-beside-linked-area

- promise class: durable invariant.
- spec: §49 §§2.3, 4.1, 6, 7.3.
- given: L exports `Shape` and its public constructors `Dot` and `Box`,
  plus a first-table `area : Shape → Int`. C constructs a `Shape`, calls
  the separately linked `area`, and matches the result. Compare source and
  library builds.
- expect: Both builds accept and return the same result. `Shape` and its
  exported constructors are available from the type table; `area` is
  linked from the first table and its archive member is present.
- controls: The linked `area` call distinguishes a type-only archive from
  this mixed export case. Constructing and matching `Shape` checks the
  type-table path alongside the linked function.
- why: A type can be exported beside a linked function whose declared type
  reaches it.

### runtime/native-library/type-without-exported-constructors-is-name-only

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.3; §33.
- given: L exports data type `Shut` but exports none of its constructors.
  C uses `Shut` in a checked type position. In a separate source and
  library consumer, request one of `Shut`'s unexported constructors by
  name.
- expect: Both builds make the type name `Shut` available and refuse the
  unexported constructor request as they do from source. No constructor
  name is added to the type table merely because its family is exported.
- controls: The successful type-position use distinguishes omission of a
  constructor from omission of the type. The attempted constructor import
  is the negative control.
- why: A type without exported constructors contributes its own public
  name, but no constructor name.

### runtime/native-library/system-io-declarations-match-source

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 4.1, 6, 7.3.
- given: Use as the requested-export population the public
  `Capability.System.IO` declarations of kinds `fn`, `proc`, `const`, and
  `theorem`. At the assigned fixture tip these are 47 declarations: 17
  functions, 8 procedures, 1 constant, and 21 theorems. Request all 47,
  including `write_all_count_fits`, from the library build. It returns
  `Prop`, so exercise its imported proposition in a consumer proof/type
  position. Also run the file-copy consumer with the source module and
  with the library alone.
- expect: Both source and library builds accept the full request and
  agree on the exercised program results. `write_all_count_fits` is
  admitted through the second export table and is usable in the consumer
  proposition. The 7 `pub data` declarations are outside this 47-member
  row; the standalone-type groups cover the type-export rule without
  asserting an all-seven census. Passed-on names in the module-level
  `export` block are not declarations of this population and follow their
  own source-import rules.
- controls: The file-copy consumer is the output control. The 46-name
  request excluding `write_all_count_fits` is the comparison control; the
  47-name request differs by that function, whose result is a type.
- why: The ruling's population is the module's public function,
  procedure, constant, and theorem declarations, not the module-level
  `export` block or the separate `pub data` set. The count 47 describes
  this fixture tip; the invariant is that the complete named population
  can be exported.

## Changed companion cases

### runtime/native-library/requires-count-one-one-refused

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6, 7.2.
- given: Use `small` with two written `Int` arguments and one source
  premise. Change its `requires` counts from `(2, 1)` to `(1, 1)`.
- expect: Step 4 refuses the companion because argument 2 is not a proof.
- controls: The valid `(2, 1)` companion is accepted; the changed companion
  has a matching hash and pin.
- why: The first premise position would instead designate the second
  integer argument.

### runtime/native-library/requires-count-three-one-refused

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6, 7.2.
- given: Use the same valid `small` fixture. Change its `requires` counts
  from `(2, 1)` to `(3, 1)`.
- expect: Step 4 refuses because the checked type takes fewer arguments.
- controls: The valid `(2, 1)` companion is the positive control; the
  changed envelope and request pin agree.
- why: The consumer traverses the stated counts against the checked type.

### runtime/native-library/requires-zero-premises-entry-invalid

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6, 7.2.
- given: Use a valid v6 companion and add a `requires` entry for a
  declaration with counts `(2, 0)`. Recompute the companion hash and pin.
- expect: Step 1 refuses the entry as invalid content.
- controls: The otherwise identical companion with no `requires` entry
  for a declaration with no source premise is accepted.
- why: A declaration with zero premises omits the entry; zero premises is
  not valid `requires` content.

### runtime/native-library/requires-entry-outside-effects-population-refused

- promise class: durable invariant.
- spec: §49 §§2.2, 2.3, 6, 7.2.
- given: Add a well-formed `requires` entry for a saved declaration
  outside the companion's `effects` population, and pin the changed
  companion.
- expect: Step 4 refuses the extra declaration entry.
- controls: The same companion without that extra entry is accepted.
- why: `requires` entries are permitted only for declarations in the
  exact `effects` population.

### runtime/native-library/missing-requires-entry-admits-but-call-needs-proof

- promise class: durable invariant.
- spec: §49 §§2.3, 6, 7.2.
- given: Start from the valid `small` fixture and omit only its `requires`
  entry. Keep the companion and request pin coherent. Call `small` with
  its two written arguments and no proof in scope.
- expect: Library admission succeeds. The call is not accepted as a
  proof-free value call; it reports `K0004`.
- controls: The valid companion with its `(2, 1)` entry reports the
  source-equivalent open obligation instead of `K0004`.
- why: An absent pair means no premise-insertion metadata, but does not
  remove the proof argument from the checked type.

### runtime/native-library/requires-two-one-to-one-two-changes-open-obligations

- promise class: normative compatibility vector.
- spec: §49 §§2.2, 6, 7.2.
- given: Use an export with one value argument, one ordinary proof
  argument, and one source premise, in that order. Its valid counts are
  `(2, 1)`. Change them to `(1, 2)` and pin the changed companion.
  Exercise a call with only the value argument and no proof in scope.
- expect: The changed pair is admitted because both designated premise
  domains classify as proofs. The call reports two open obligations.
- controls: The valid `(2, 1)` companion is accepted. The companion's
  archive and saved export remain unchanged.
- why: The consumer checks the designated domains but does not reconstruct
  the source counts; a different valid pair can change open obligations.

### runtime/native-library/missing-shape-type-binding-refused

- promise class: normative compatibility vector.
- spec: §49 §§2.3, 6, 7.2.
- given: Start from a valid companion that exports `Shape` as a type and
  has its required type-table binding. Remove only that binding and pin
  the changed companion.
- expect: Step 4 refuses the missing type binding.
- controls: The valid binding is accepted; all saved exports, archive
  bytes, and other table entries are unchanged.
- why: A type export must have its own public name bound to its own saved
  symbol in the type table.

### runtime/native-library/wrong-num-type-binding-refused

- promise class: normative compatibility vector.
- spec: §49 §§2.3, 6, 7.2.
- given: Use a `Num` public type definition whose checked type reaches a
  private `Shape` with no other type-table binding. Bind public name `Num`
  to `Shape`'s saved symbol instead of `Num`'s own symbol; recompute and
  pin the companion.
- expect: Step 4 refuses the wrong saved-symbol binding.
- controls: The correct `Num` binding is accepted with all other table
  entries unchanged.
- why: A type export is bound to its own declaration identity; a name
  cannot be redirected to another reached type.

## Mutation sensitivity expected from the implementation

These are authored mutation obligations, not reports of executed mutants.

### runtime/native-library/requires-count-installation-is-observable

- promise class: discriminating.
- spec: §49 §§2.3, 6, 7.3.
- given: Run the source-equivalence rows for groups 1 and 2 with a
  consumer variant that ignores the admitted `requires` counts.
- expect: The unchanged source-equivalence assertions fail: calls that
  should report open obligations or discharge an in-scope proof instead
  produce `K0004` in the library build. The source build remains the
  positive control.
- controls: Restore the counts and require matching open-obligation
  names and source locations, none more and none fewer.
- why: The checked type still contains the proof argument; omitting the
  insertion metadata must not masquerade as source-equivalent behavior.

### runtime/native-library/requires-premise-check-is-observable

- promise class: discriminating.
- spec: §49 §6; §49 §7.2.
- given: Run the `(1, 1)` and `(3, 1)` changed-companion cases with a
  consumer variant that skips validation of `requires` counts.
- expect: The unchanged exact step-4 refusal assertions fail for both
  variants; the mutant admits a companion that the contract requires to
  refuse.
- controls: The valid `(2, 1)` companion remains the accepted control.
- why: A later `K0004` cannot substitute for the required admission-time
  refusal.

### runtime/native-library/exported-types-are-reach-roots

- promise class: discriminating.
- spec: §49 §§2.3, 6, 7.3.
- given: Run the types-only source-equivalence group with a consumer
  variant whose table reach begins only at ordinary exports and omits
  exports that are themselves types.
- expect: The unchanged name/use assertions fail for a type that is not
  otherwise reached from an ordinary export; the source build remains the
  positive control.
- controls: The valid library build exposes the type names and
  constructors needed by the same C source, with no archive members.
- why: Exported types are explicit reach roots; behavior reachable only
  through an ordinary export would not test this rule.

## Provenance and evidence boundary

First-party provenance: Architect ruling `evt_4r94010yrm1gn`, amended
AC-1 `evt_24jx7wk7er4qc`, the Spec handoff at
`cdfae09f37df069ec9ef5c5d3816cf5ecae598b1`, the assigned issue frame,
and first principles. Group 6's membership is the 47 public
`Capability.System.IO` declarations of kinds `fn`, `proc`, `const`, and
`theorem` at that handoff tip. The 7 `pub data` declarations and the
separate module-level `export` block are not this population. No external
references or `local/refs` were consulted; there was no reference contact.
These are authored expectations. No tests, builds, runtime execution, CI,
or official conformance-runner results are claimed.
