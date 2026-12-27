# Saved-export re-admission seed cases

Format: `../../README.md`. These cases pin the reader for saved-export v0 in
`spec/40-runtime/46-checked-core-package.md §1.3`. AC-4 covers each reader
refusal class and an accepted export. `Unsupported` is a writer refusal, not a
reader refusal, so it is outside this set.

For file mutations, the supplied expected digest is stated per case. Unless a
case changes the reader environment, begin with a valid export and a matching
reader prelude. Reader-row labels below are function names in the approved-base
`cat_saved_export_recheck.rs`; they do not claim a seed or row has been run.

## saved-export/error-kind

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 1
- given: A valid export with its kind string changed to `KenOther`; provide the
  SHA-256 digest of the changed octets.
- expect: `error(Kind)` before the digest or body is considered.
- why: A decoded kind other than `KenSavedExport` is a kind refusal.
- reader row: `an_unknown_version_and_another_kind_are_named`

## saved-export/error-version

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 1
- given: A valid `KenSavedExport` header with version `1`; provide the
  SHA-256 digest of the changed octets.
- expect: `error(Version)` before the digest or body is considered.
- why: The known kind with an unsupported version is refused as a version
  mismatch.
- reader row: `an_unknown_version_and_another_kind_are_named`

## saved-export/error-digest

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 2
- given: A valid export and its expected digest, with the last body octet
  changed while the original expected digest is retained and the header stays
  intact.
- expect: `error(Digest)` before parsing the changed body.
- why: The digest covers the entire supplied file and is compared before body
  parsing.
- reader row: `one_changed_octet_is_refused_by_the_digest`

## saved-export/error-structure

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 1 and 3
- given: A valid export truncated after its kind and version fields but before
  its root symbol; provide the SHA-256 digest of the truncated octets.
- expect: `error(Structure)` when the body cannot be decoded.
- why: A malformed body is refused structurally, not as a digest mismatch.
- reader row: `a_file_cut_short_is_refused_at_every_length`

## saved-export/error-not-a-prelude

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 4
- given: A valid export and digest supplied to a reader environment containing
  a stably named declaration outside that environment's pre-source snapshot.
- expect: `error(NotAPrelude)` before declaration admission.
- why: The reader accepts only its own bare prelude as the admission context.
- reader row: `an_environment_with_a_program_in_it_is_no_prelude`

## saved-export/error-prelude

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 4
- given: A valid export whose listed prelude declaration digest differs from
  the reader's canonical digest; the expected whole-file digest matches the
  supplied file.
- expect: `error(Prelude)`.
- why: A file cannot substitute a different prelude declaration under the
  saved identity.
- reader row: `another_prelude_is_refused`

## saved-export/error-literal

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Literal payloads
  and Admission and refusal order 5
- given: A structurally valid string literal entry whose UTF-8 bytes are valid
  but not NFC; the expected whole-file digest matches the supplied file.
- expect: `error(Literal)`.
- why: Literal values must match the one canonical form for their checked
  carrier.
- reader row: `a_literal_that_the_elaborator_does_not_make_is_refused`

## saved-export/error-unknown-name

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 6
- given: A file whose root definition refers to a source declaration omitted
  from the file's admitted groups; the expected digest matches the file.
- expect: `error(UnknownName)` naming the missing reference.
- why: A reference must resolve to a name already admitted with the required
  role.
- reader row: `a_dependency_left_out_is_refused_by_its_name`

## saved-export/error-scope

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 6
- given: A data declaration with a constructor term containing a de Bruijn
  index outside its specified telescope; the expected digest matches the file.
- expect: `error(Scope)` before kernel admission.
- why: Every encoded term must be well-formed in its specified local context.
- reader row: `an_index_out_of_scope_in_a_constructor_is_refused`

## saved-export/error-kernel

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 6
- given: A well-scoped declaration whose body does not have its declared type;
  the expected digest matches the file.
- expect: `error(Kernel)` at that declaration.
- why: Re-admission uses the existing kernel and cannot trust a saved proof
  body.
- reader row: `a_term_that_does_not_have_its_type_is_refused_by_the_kernel`

## saved-export/error-compare

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 7
- given: A data declaration that the kernel admits, with its saved
  `recursive_positions` changed from the fields derived by the kernel; the
  expected digest matches the file.
- expect: `error(Compare)` for the declaration after admission.
- why: Successful admission does not excuse a payload that differs from the
  declaration reconstructed under its saved name.
- reader row: `a_changed_recursive_position_is_refused_by_the_comparison`

## saved-export/error-reach

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 8
- given: A valid export with an extra listed postulate that the root does not
  use; the expected digest matches the file.
- expect: `error(Reach)` identifying the extra symbol as listed but unused.
- why: The listed declarations and literals must equal the root's checked
  dependency closure.
- reader row: `an_assumption_that_nothing_uses_is_refused`

## saved-export/error-names

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 4
- given: A valid export and digest supplied with a reader environment that
  cannot produce a stable name for an identity required by its name table.
- expect: `error(Names)` while constructing the reader's name table.
- why: A reader that cannot name the identities it must compare cannot safely
  admit the file. This is distinct from a file containing an unknown name.

## saved-export/accepted-assumption-report

- spec: `spec/40-runtime/46-checked-core-package.md §1.3`, Admission and
  refusal order 9
- given: A valid export rooted at an opaque declaration `claim : Flag`
  representing an open obligation, with the reachable postulate included and
  the whole-file digest supplied correctly.
- expect: The reader accepts and reports `claim` as an ordinary assumption,
  with its statement. The report does not label it open or discharged, and
  acceptance does not establish `proved`.
- why: A reachable opaque declaration is re-admitted and reported honestly;
  the file carries no obligation-status field.
- reader row: `a_changed_assumption_is_reported_with_its_statement`
